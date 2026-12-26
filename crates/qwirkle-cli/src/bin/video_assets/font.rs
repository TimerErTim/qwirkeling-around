//! TrueType vector text rasterization onto `tiny-skia` pixmaps using `ttf-parser`.

use std::fs;

use anyhow::{Context, Result};
use qwirkle_render::Rgb;
use qwirkle_render::raster::fill_paint;
use tiny_skia::{FillRule, PathBuilder, Pixmap, Stroke, Transform};
use ttf_parser::{Face, OutlineBuilder};

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum FontKind {
    MonoBold,
    DisplayBlack,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

/// Loaded font bytes shared across threads (`Face` is parsed cheaply from borrowed bytes).
pub struct FontSet {
    mono_bold: Vec<u8>,
    display_black: Vec<u8>,
}

impl FontSet {
    pub fn load() -> Result<Self> {
        let mono_bold = load_first_available(
            &[
                "/usr/share/fonts/Adwaita/AdwaitaMono-Bold.ttf",
                "/usr/share/fonts/truetype/FreeMonoBold.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
                "/usr/share/fonts/truetype/liberation/LiberationMono-Bold.ttf",
                "/usr/share/fonts/truetype/NotoSans-Bold.ttf",
            ],
            "MonoBold",
        )?;
        let display_black = load_first_available(
            &[
                "/usr/share/fonts/truetype/NotoSans-Black.ttf",
                "/usr/share/fonts/truetype/Lato-Black.ttf",
                "/usr/share/fonts/truetype/NotoSans-Bold.ttf",
                "/usr/share/fonts/Adwaita/AdwaitaMono-Bold.ttf",
            ],
            "DisplayBlack",
        )?;

        // Validate faces once up front.
        Face::parse(&mono_bold, 0).context("invalid MonoBold font")?;
        Face::parse(&display_black, 0).context("invalid DisplayBlack font")?;

        Ok(Self {
            mono_bold,
            display_black,
        })
    }

    fn face(&self, kind: FontKind) -> Face<'_> {
        let data = match kind {
            FontKind::MonoBold => &self.mono_bold,
            FontKind::DisplayBlack => &self.display_black,
        };
        Face::parse(data, 0).expect("pre-validated font face")
    }

    pub fn measure(&self, kind: FontKind, size_px: f32, letter_spacing: f32, text: &str) -> f32 {
        let face = self.face(kind);
        let scale = size_px / face.units_per_em().max(1) as f32;
        let mut width = 0.0f32;
        let chars: Vec<char> = text.chars().collect();
        for (i, &ch) in chars.iter().enumerate() {
            let gid = face.glyph_index(ch).or_else(|| face.glyph_index('?'));
            if let Some(gid) = gid {
                width += face.glyph_hor_advance(gid).unwrap_or(0) as f32 * scale;
            } else {
                width += size_px * 0.55;
            }
            if i + 1 < chars.len() {
                width += letter_spacing;
            }
        }
        width
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_text(
        &self,
        pm: &mut Pixmap,
        kind: FontKind,
        size_px: f32,
        letter_spacing: f32,
        x: f32,
        baseline_y: f32,
        align: TextAlign,
        text: &str,
        fill: Rgb,
        alpha: f32,
        outline: Option<(Rgb, f32)>,
        shadow: Option<(Rgb, f32, f32)>,
    ) {
        if text.is_empty() || alpha <= 0.004 {
            return;
        }
        let face = self.face(kind);
        let scale = size_px / face.units_per_em().max(1) as f32;
        let total_w = self.measure(kind, size_px, letter_spacing, text);
        let start_x = match align {
            TextAlign::Left => x,
            TextAlign::Center => x - total_w * 0.5,
            TextAlign::Right => x - total_w,
        };

        let mut pb = PathBuilder::new();
        let mut pen_x = start_x;
        let chars: Vec<char> = text.chars().collect();
        for (i, &ch) in chars.iter().enumerate() {
            let gid = face.glyph_index(ch).or_else(|| face.glyph_index('?'));
            if let Some(gid) = gid {
                let mut builder = SkiaOutline {
                    pb: &mut pb,
                    ox: pen_x,
                    oy: baseline_y,
                    scale,
                };
                let _ = face.outline_glyph(gid, &mut builder);
                pen_x += face.glyph_hor_advance(gid).unwrap_or(0) as f32 * scale;
            } else {
                pen_x += size_px * 0.55;
            }
            if i + 1 < chars.len() {
                pen_x += letter_spacing;
            }
        }

        let Some(path) = pb.finish() else {
            return;
        };
        let id = Transform::identity();
        if let Some((sh_rgb, dx, dy)) = shadow {
            let tr = Transform::from_translate(dx, dy);
            pm.fill_path(
                &path,
                &fill_paint(sh_rgb, alpha),
                FillRule::Winding,
                tr,
                None,
            );
        }
        if let Some((st_rgb, st_w)) = outline {
            let stroke = Stroke {
                width: st_w,
                ..Stroke::default()
            };
            pm.stroke_path(&path, &fill_paint(st_rgb, alpha), &stroke, id, None);
        }
        pm.fill_path(&path, &fill_paint(fill, alpha), FillRule::Winding, id, None);
    }

    /// Returns a convenient baseline offset so text looks optically centered inside a box height.
    pub fn centered_baseline(&self, kind: FontKind, size_px: f32, box_y: f32, box_h: f32) -> f32 {
        let face = self.face(kind);
        let scale = size_px / face.units_per_em().max(1) as f32;
        let cap = face
            .capital_height()
            .unwrap_or((face.ascender() as f32 * 0.72) as i16) as f32
            * scale;
        box_y + (box_h + cap) * 0.5
    }
}

fn load_first_available(paths: &[&str], label: &str) -> Result<Vec<u8>> {
    for p in paths {
        if let Ok(bytes) = fs::read(p) {
            return Ok(bytes);
        }
    }
    anyhow::bail!("no font found for {label}; checked {paths:?}")
}

struct SkiaOutline<'a> {
    pb: &'a mut PathBuilder,
    ox: f32,
    oy: f32,
    scale: f32,
}

impl OutlineBuilder for SkiaOutline<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pb
            .move_to(self.ox + x * self.scale, self.oy - y * self.scale);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.pb
            .line_to(self.ox + x * self.scale, self.oy - y * self.scale);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.pb.quad_to(
            self.ox + x1 * self.scale,
            self.oy - y1 * self.scale,
            self.ox + x * self.scale,
            self.oy - y * self.scale,
        );
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.pb.cubic_to(
            self.ox + x1 * self.scale,
            self.oy - y1 * self.scale,
            self.ox + x2 * self.scale,
            self.oy - y2 * self.scale,
            self.ox + x * self.scale,
            self.oy - y * self.scale,
        );
    }

    fn close(&mut self) {
        self.pb.close();
    }
}
