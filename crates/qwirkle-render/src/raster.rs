//! Anti-aliased PNG renderer built on `tiny-skia` matching [`crate::svg`] silhouettes.

use std::fs;
use std::path::Path;

use qwirkle_core::{BoardSnapshot, PlacedTile, Shape, TileMask};
use tiny_skia::{
    Color as SkiaColor, FillRule, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform,
};

use crate::RenderError;
use crate::geometry::{ShapeGeometry, clover_lobes, shape_geometry};
use crate::options::{RenderOptions, Viewport};
use crate::palette::{Palette, RenderColorMode, Rgb};

const MAX_DIM_PX: u32 = 16_384;

fn skia_color(rgb: Rgb, alpha: f32) -> SkiaColor {
    SkiaColor::from_rgba(
        rgb.r as f32 / 255.0,
        rgb.g as f32 / 255.0,
        rgb.b as f32 / 255.0,
        alpha.clamp(0.0, 1.0),
    )
    .expect("valid normalized color")
}

fn fill_paint(rgb: Rgb, alpha: f32) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(skia_color(rgb, alpha));
    paint.anti_alias = true;
    paint
}

fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    let k = 0.552_284_8 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

/// Renders a [`BoardSnapshot`] into an RGBA [`Pixmap`].
pub fn render_png_pixmap(
    snapshot: &BoardSnapshot,
    opts: &RenderOptions,
) -> Result<Pixmap, RenderError> {
    let vp = Viewport::from_snapshot(snapshot, opts);
    if vp.width_px == 0
        || vp.height_px == 0
        || vp.width_px > MAX_DIM_PX
        || vp.height_px > MAX_DIM_PX
    {
        return Err(RenderError::InvalidDimensions {
            width: vp.width_px,
            height: vp.height_px,
        });
    }

    let mut pixmap =
        Pixmap::new(vp.width_px, vp.height_px).ok_or(RenderError::InvalidDimensions {
            width: vp.width_px,
            height: vp.height_px,
        })?;
    let pal = Palette::for_theme(opts.theme);
    pixmap.fill(skia_color(pal.background, 1.0));

    let cs = vp.cell_size as f32;
    let id = Transform::identity();

    // Grid lines (suppressed automatically on dense sub-12px cells).
    if opts.show_grid && vp.cell_size >= 12 {
        let grid_paint = fill_paint(pal.grid_line, 1.0);
        for x in 0..=vp.bounds.width() {
            let px = x as f32 * cs;
            if let Some(rect) = Rect::from_xywh(px, 0.0, 1.0, vp.height_px as f32) {
                pixmap.fill_rect(rect, &grid_paint, id, None);
            }
        }
        for y in 0..=vp.bounds.height() {
            let py = y as f32 * cs;
            if let Some(rect) = Rect::from_xywh(0.0, py, vp.width_px as f32, 1.0) {
                pixmap.fill_rect(rect, &grid_paint, id, None);
            }
        }
    }

    // WFC entropy & superposition mini-dots.
    if opts.show_wfc_domains
        && let Some(domains) = &snapshot.cell_domains
    {
        for dom in domains {
            if dom.collapsed || !vp.contains(dom.coord) {
                continue;
            }
            let (ox, oy) = vp.cell_origin(dom.coord);
            let t = (dom.tile_candidates as f32 / 36.0).clamp(0.0, 1.0);
            let bg = pal.entropy_low.lerp(pal.entropy_high, t);
            if let Some(path) = rounded_rect_path(ox + 1.0, oy + 1.0, cs - 2.0, cs - 2.0, cs * 0.08)
            {
                pixmap.fill_path(&path, &fill_paint(bg, 0.55), FillRule::Winding, id, None);
            }
            let mask = TileMask(dom.mask);
            let inset = cs * 0.14;
            let span = cs - inset * 2.0;
            let step = span / 6.0;
            let dot_r = (step * 0.34).max(0.8);
            for tile in mask.iter_tiles() {
                let c = tile.color_u8() as f32;
                let s = tile.shape_u8() as f32;
                let cx = ox + inset + (s + 0.5) * step;
                let cy = oy + inset + (c + 0.5) * step;
                if let Some(circle) = PathBuilder::from_circle(cx, cy, dot_r) {
                    pixmap.fill_path(
                        &circle,
                        &fill_paint(pal.tile_color(tile.color()), 1.0),
                        FillRule::Winding,
                        id,
                        None,
                    );
                }
            }
        }
    }

    // Optional anchor markers.
    if opts.show_anchors {
        let anchor_paint = fill_paint(pal.anchor, 0.65);
        let r = (cs * 0.10).max(1.5);
        for &coord in &snapshot.anchors {
            if !vp.contains(coord) {
                continue;
            }
            let (ox, oy) = vp.cell_origin(coord);
            if let Some(circle) = PathBuilder::from_circle(ox + cs * 0.5, oy + cs * 0.5, r) {
                pixmap.fill_path(&circle, &anchor_paint, FillRule::Winding, id, None);
            }
        }
    }

    // Tiles.
    let max_step = snapshot
        .tiles
        .iter()
        .map(|t| t.step_index)
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    for pt in &snapshot.tiles {
        if !vp.contains(pt.coord) {
            continue;
        }
        draw_tile_pixmap(
            &mut pixmap,
            pt,
            &vp,
            pal,
            opts.color_mode,
            opts.show_age_border,
            max_step,
        );
    }

    // Highlights.
    if opts.show_highlights {
        let hi_paint = fill_paint(pal.highlight, 1.0);
        let stroke = Stroke {
            width: (cs * 0.065).max(1.5),
            ..Stroke::default()
        };
        for &coord in &snapshot.highlighted {
            if !vp.contains(coord) {
                continue;
            }
            let (ox, oy) = vp.cell_origin(coord);
            let pad = cs * 0.04;
            let size = cs - pad * 2.0;
            if let Some(path) = rounded_rect_path(ox + pad, oy + pad, size, size, cs * 0.16) {
                pixmap.stroke_path(&path, &hi_paint, &stroke, id, None);
            }
        }
    }

    Ok(pixmap)
}

fn draw_tile_pixmap(
    pixmap: &mut Pixmap,
    pt: &PlacedTile,
    vp: &Viewport,
    pal: Palette,
    color_mode: RenderColorMode,
    show_age_border: bool,
    max_step: f32,
) {
    let cs = vp.cell_size as f32;
    let (ox, oy) = vp.cell_origin(pt.coord);
    let pad = if vp.cell_size < 12 {
        cs * 0.04
    } else {
        cs * 0.07
    };
    let size = cs - pad * 2.0;
    let rx = cs * 0.14;
    let id = Transform::identity();
    let (tile_fill, shape_fill) = pal.resolve_tile_colors(
        color_mode,
        pt.tile.color(),
        pt.step_index,
        pt.player_id,
        max_step,
    );

    if let Some(path) = rounded_rect_path(ox + pad, oy + pad, size, size, rx) {
        pixmap.fill_path(
            &path,
            &fill_paint(tile_fill, 1.0),
            FillRule::Winding,
            id,
            None,
        );
        let border = if show_age_border {
            pal.age_early
                .lerp(pal.age_late, pt.step_index as f32 / max_step)
        } else if color_mode == RenderColorMode::Qwirkle {
            pal.tile_border
        } else {
            tile_fill.lerp(pal.background, 0.35)
        };
        let stroke = Stroke {
            width: if vp.cell_size < 12 {
                0.5
            } else if show_age_border {
                (cs * 0.06).max(1.5)
            } else {
                (cs * 0.03).max(1.0)
            },
            ..Stroke::default()
        };
        pixmap.stroke_path(&path, &fill_paint(border, 1.0), &stroke, id, None);
    }

    let paint = fill_paint(shape_fill, 1.0);
    draw_shape_pixmap(pixmap, pt.tile.shape(), ox + pad, oy + pad, size, &paint);
}

fn draw_shape_pixmap(
    pixmap: &mut Pixmap,
    shape: Shape,
    x: f32,
    y: f32,
    size: f32,
    paint: &Paint<'_>,
) {
    let id = Transform::identity();
    match shape_geometry(shape) {
        ShapeGeometry::Circle { cx, cy, r } => {
            if let Some(path) = PathBuilder::from_circle(x + cx * size, y + cy * size, r * size) {
                pixmap.fill_path(&path, paint, FillRule::Winding, id, None);
            }
        }
        ShapeGeometry::Polygon(verts) => {
            let mut pb = PathBuilder::new();
            for (i, (vx, vy)) in verts.into_iter().enumerate() {
                let px = x + vx * size;
                let py = y + vy * size;
                if i == 0 {
                    pb.move_to(px, py);
                } else {
                    pb.line_to(px, py);
                }
            }
            pb.close();
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, paint, FillRule::Winding, id, None);
            }
        }
        ShapeGeometry::Clover {
            center_r,
            lobe_offset,
            lobe_r,
        } => {
            if let Some(center) =
                PathBuilder::from_circle(x + 0.5 * size, y + 0.5 * size, center_r * size)
            {
                pixmap.fill_path(&center, paint, FillRule::Winding, id, None);
            }
            for (lx, ly) in clover_lobes(lobe_offset) {
                if let Some(lobe) =
                    PathBuilder::from_circle(x + lx * size, y + ly * size, lobe_r * size)
                {
                    pixmap.fill_path(&lobe, paint, FillRule::Winding, id, None);
                }
            }
        }
    }
}

/// Renders `snapshot` to a PNG file at `path`, creating parent directories as needed.
pub fn write_png(
    path: &Path,
    snapshot: &BoardSnapshot,
    opts: &RenderOptions,
) -> Result<(), RenderError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let pixmap = render_png_pixmap(snapshot, opts)?;
    pixmap
        .save_png(path)
        .map_err(|e| RenderError::Png(e.to_string()))?;
    Ok(())
}
