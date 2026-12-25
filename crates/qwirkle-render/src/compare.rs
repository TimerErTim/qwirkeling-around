//! Side-by-side comparison sheet composer with hard-shadowed neobrutalist panel frames.

use std::fs;
use std::path::Path;

use qwirkle_core::BoardSnapshot;
use tiny_skia::{FilterQuality, Paint, Pixmap, PixmapPaint, Rect, Stroke, Transform};

use crate::RenderError;
use crate::options::RenderOptions;
use crate::palette::Palette;
use crate::raster::{render_png_pixmap, skia_color};

/// Renders multiple snapshots into equal-height hard-framed side-by-side panels in one PNG.
pub fn render_comparison_png(
    snapshots: &[&BoardSnapshot],
    out_path: &Path,
    opts: &RenderOptions,
    gap_px: u32,
) -> Result<(), RenderError> {
    if snapshots.is_empty() {
        return Err(RenderError::InvalidDimensions {
            width: 0,
            height: 0,
        });
    }

    let mut panels: Vec<Pixmap> = Vec::with_capacity(snapshots.len());
    for snap in snapshots {
        panels.push(render_png_pixmap(snap, opts)?);
    }

    let target_h = panels.iter().map(Pixmap::height).max().unwrap_or(1).max(1);
    let mut scaled_widths = Vec::with_capacity(panels.len());
    let mut total_w = gap_px.saturating_mul((panels.len() + 1) as u32);
    for p in &panels {
        let scale = target_h as f32 / p.height().max(1) as f32;
        let sw = ((p.width() as f32) * scale).round().max(1.0) as u32;
        scaled_widths.push((sw, scale));
        total_w = total_w.saturating_add(sw);
    }
    let total_h = target_h.saturating_add(gap_px.saturating_mul(2));

    let mut canvas = Pixmap::new(total_w, total_h).ok_or(RenderError::InvalidDimensions {
        width: total_w,
        height: total_h,
    })?;
    let pal = Palette::for_theme(opts.theme);
    canvas.fill(skia_color(pal.bg_base, 1.0));

    let mut shadow_paint = Paint::default();
    shadow_paint.set_color(skia_color(pal.shadow, 1.0));
    let mut ink_paint = Paint::default();
    ink_paint.set_color(skia_color(pal.ink, 1.0));
    let border_stroke = Stroke {
        width: 3.0,
        ..Stroke::default()
    };
    let draw_paint = PixmapPaint {
        opacity: 1.0,
        quality: FilterQuality::Bilinear,
        ..PixmapPaint::default()
    };

    let mut cursor_x = gap_px;
    for (panel, &(sw, scale)) in panels.iter().zip(scaled_widths.iter()) {
        // Hard (+6, +6) opaque drop shadow behind each panel.
        if let Some(sh) = Rect::from_xywh(
            cursor_x as f32 + 6.0,
            gap_px as f32 + 6.0,
            sw as f32,
            target_h as f32,
        ) {
            canvas.fill_rect(sh, &shadow_paint, Transform::identity(), None);
        }
        let transform =
            Transform::from_scale(scale, scale).post_translate(cursor_x as f32, gap_px as f32);
        canvas.draw_pixmap(0, 0, panel.as_ref(), &draw_paint, transform, None);

        // Thick 3px pitch-ink frame around each panel.
        let mut pb = tiny_skia::PathBuilder::new();
        let px = cursor_x as f32;
        let py = gap_px as f32;
        pb.move_to(px, py);
        pb.line_to(px + sw as f32, py);
        pb.line_to(px + sw as f32, py + target_h as f32);
        pb.line_to(px, py + target_h as f32);
        pb.close();
        if let Some(border_path) = pb.finish() {
            canvas.stroke_path(
                &border_path,
                &ink_paint,
                &border_stroke,
                Transform::identity(),
                None,
            );
        }
        cursor_x = cursor_x.saturating_add(sw).saturating_add(gap_px);
    }

    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    canvas
        .save_png(out_path)
        .map_err(|e| RenderError::Png(e.to_string()))?;
    Ok(())
}
