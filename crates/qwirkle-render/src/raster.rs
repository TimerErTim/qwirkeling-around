//! Anti-aliased PNG renderer in a raw neobrutalist tactical grid style.

use std::path::Path;

use qwirkle_core::{BoardSnapshot, Coord, PlacedTile, Shape, TileMask, ensure_parent_dir};
use tiny_skia::{
    Color as SkiaColor, FillRule, LineCap, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform,
};

use crate::RenderError;
use crate::geometry::{ShapeGeometry, clover_lobes, shape_geometry};
use crate::layout::{
    ConstrainedGridLayout, PipMetrics, TileMetrics, highlight_color, line_capsule_rect,
};
use crate::options::{RenderOptions, Viewport};
use crate::palette::{Palette, RenderColorMode, Rgb};

const MAX_DIM_PX: u32 = 16_384;

pub fn skia_color(rgb: Rgb, alpha: f32) -> SkiaColor {
    SkiaColor::from_rgba(
        rgb.r as f32 / 255.0,
        rgb.g as f32 / 255.0,
        rgb.b as f32 / 255.0,
        alpha.clamp(0.0, 1.0),
    )
    .expect("valid normalized color")
}

pub fn fill_paint(rgb: Rgb, alpha: f32) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(skia_color(rgb, alpha));
    paint.anti_alias = true;
    paint
}

pub fn sharp_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    if r <= 0.25 {
        let mut pb = PathBuilder::new();
        pb.move_to(x, y);
        pb.line_to(x + w, y);
        pb.line_to(x + w, y + h);
        pb.line_to(x, y + h);
        pb.close();
        return pb.finish();
    }
    let r = r.min(w * 0.5).min(h * 0.5);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.line_to(x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.line_to(x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.line_to(x, y + h - r);
    pb.line_to(x, y + r);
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
    if !opts.transparent_bg {
        pixmap.fill(skia_color(pal.bg_base, 1.0));
    }

    let cs = vp.cell_size;
    let id = Transform::identity();

    // Crosshair grid (when cells >= 14px).
    if opts.show_grid && cs >= 14.0 {
        let (gx0, gx1, gy0, gy1) = vp.visible_grid_range();
        let grid_paint = fill_paint(pal.grid_line, 1.0);
        let tick_paint = fill_paint(pal.grid_dot, 1.0);
        for x in gx0..=gx1 {
            let px = (x as f32 - vp.min_x) * cs;
            if let Some(rect) = Rect::from_xywh(px, 0.0, 1.0, vp.height_px as f32) {
                pixmap.fill_rect(rect, &grid_paint, id, None);
            }
        }
        for y in gy0..=gy1 {
            let py = (y as f32 - vp.min_y) * cs;
            if let Some(rect) = Rect::from_xywh(0.0, py, vp.width_px as f32, 1.0) {
                pixmap.fill_rect(rect, &grid_paint, id, None);
            }
        }
        let tick = 3.0f32.min(cs * 0.12);
        for y in gy0..=gy1 {
            let py = (y as f32 - vp.min_y) * cs;
            for x in gx0..=gx1 {
                let px = (x as f32 - vp.min_x) * cs;
                if let Some(h) = Rect::from_xywh(px - tick, py - 0.5, tick * 2.0, 1.0) {
                    pixmap.fill_rect(h, &tick_paint, id, None);
                }
                if let Some(v) = Rect::from_xywh(px - 0.5, py - tick, 1.0, tick * 2.0) {
                    pixmap.fill_rect(v, &tick_paint, id, None);
                }
            }
        }
    }

    // WFC domain overlays: explicit recessed `x` cells for sealed-empty, dimmed 36-pip
    // unconstrained cells, and bright constrained neighbor cells.
    if opts.show_wfc_domains
        && let Some(domains) = &snapshot.cell_domains
    {
        let thin_stroke = Stroke {
            width: 1.5,
            ..Stroke::default()
        };
        let sealed_stroke = Stroke {
            width: 1.0,
            ..Stroke::default()
        };
        let cross_stroke = Stroke {
            width: 1.4,
            ..Stroke::default()
        };
        let sealed_bg_paint = fill_paint(pal.sealed_bg, 1.0);
        let grid_paint = fill_paint(pal.grid_line, 1.0);
        let cross_paint = fill_paint(pal.grid_dot, 1.0);
        let ink_paint = fill_paint(pal.ink, 1.0);
        for dom in domains {
            if !vp.contains(dom.coord) {
                continue;
            }
            let (ox, oy) = vp.cell_origin(dom.coord);
            if dom.collapsed {
                if dom.tile_candidates == 0 && cs >= 14.0 {
                    if let Some(path) = sharp_rect_path(
                        ox + 1.5,
                        oy + 1.5,
                        (cs - 3.0).max(1.0),
                        (cs - 3.0).max(1.0),
                        0.0,
                    ) {
                        pixmap.fill_path(&path, &sealed_bg_paint, FillRule::Winding, id, None);
                        pixmap.stroke_path(&path, &grid_paint, &sealed_stroke, id, None);
                    }
                    let inset = cs * 0.28;
                    let mut pb = PathBuilder::new();
                    pb.move_to(ox + inset, oy + inset);
                    pb.line_to(ox + cs - inset, oy + cs - inset);
                    pb.move_to(ox + cs - inset, oy + inset);
                    pb.line_to(ox + inset, oy + cs - inset);
                    if let Some(x_path) = pb.finish() {
                        pixmap.stroke_path(&x_path, &cross_paint, &cross_stroke, id, None);
                    }
                }
                continue;
            }
            let constrained = dom.tile_candidates < 36;
            let bg = if constrained {
                pal.entropy_low
            } else {
                pal.entropy_high
            };
            let pip_alpha = if constrained { 1.0 } else { 0.42 };
            if let Some(path) = sharp_rect_path(
                ox + 1.5,
                oy + 1.5,
                (cs - 3.0).max(1.0),
                (cs - 3.0).max(1.0),
                0.0,
            ) {
                pixmap.fill_path(&path, &fill_paint(bg, 1.0), FillRule::Winding, id, None);
                pixmap.stroke_path(&path, &ink_paint, &thin_stroke, id, None);
            }
            let mask = TileMask(dom.mask);
            if constrained && dom.tile_candidates > 0 {
                let grid = ConstrainedGridLayout::for_cell(cs, dom.tile_candidates as usize);
                if grid.step >= 4.0 {
                    for (i, tile) in mask.iter_tiles().enumerate() {
                        let slot = grid.slot(ox, oy, i);
                        draw_shape_pixmap(
                            &mut pixmap,
                            tile.shape(),
                            slot.x,
                            slot.y,
                            slot.box_size,
                            &fill_paint(pal.tile_color(tile.color()), 1.0),
                        );
                    }
                } else {
                    for (i, tile) in mask.iter_tiles().enumerate() {
                        let (px, py, pip) = grid.pip_rect(ox, oy, i);
                        if let Some(rect) = Rect::from_xywh(px, py, pip, pip) {
                            pixmap.fill_rect(
                                rect,
                                &fill_paint(pal.tile_color(tile.color()), 1.0),
                                id,
                                None,
                            );
                        }
                    }
                }
            } else {
                let pips = PipMetrics::for_cell_size(cs);
                let pip = pips.pip;
                for tile in mask.iter_tiles() {
                    let (px, py) = pips.pip_pos(ox, oy, tile.color_u8(), tile.shape_u8());
                    if let Some(rect) = Rect::from_xywh(px, py, pip, pip) {
                        pixmap.fill_rect(
                            rect,
                            &fill_paint(pal.tile_color(tile.color()), pip_alpha),
                            id,
                            None,
                        );
                    }
                }
            }
        }
    }

    // Anchors: sharp diamond markers.
    if opts.show_anchors {
        let anchor_paint = fill_paint(pal.anchor, 1.0);
        let ink_paint = fill_paint(pal.ink, 1.0);
        let stroke = Stroke {
            width: 1.4,
            ..Stroke::default()
        };
        let r = (cs * 0.13).max(2.0);
        for &coord in &snapshot.anchors {
            if !vp.contains(coord) {
                continue;
            }
            let (ox, oy) = vp.cell_origin(coord);
            let cx = ox + cs * 0.5;
            let cy = oy + cs * 0.5;
            let mut pb = PathBuilder::new();
            pb.move_to(cx, cy - r);
            pb.line_to(cx + r, cy);
            pb.line_to(cx, cy + r);
            pb.line_to(cx - r, cy);
            pb.close();
            if let Some(path) = pb.finish() {
                pixmap.fill_path(&path, &anchor_paint, FillRule::Winding, id, None);
                if cs >= 16.0 {
                    pixmap.stroke_path(&path, &ink_paint, &stroke, id, None);
                }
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
        draw_tile_pixmap(&mut pixmap, pt, &vp, pal, opts, max_step);
    }

    // Completed 6-tile Qwirkle celebration frames.
    if opts.show_highlights && !snapshot.completed_qwirkles.is_empty() {
        draw_qwirkle_rails_pixmap(&mut pixmap, &snapshot.completed_qwirkles, &vp, pal);
    }

    // Cyan cursor frames strictly mark cells pruned on this step.
    if opts.show_highlights && !snapshot.propagated.is_empty() {
        let prop_paint = fill_paint(pal.propagated, 1.0);
        let ink_paint = fill_paint(pal.ink, 1.0);
        let sw = (cs * 0.065).clamp(1.6, 3.0);
        for &coord in &snapshot.propagated {
            if !vp.contains(coord) {
                continue;
            }
            draw_cursor_pixmap(
                &mut pixmap,
                coord,
                &vp,
                cs,
                &prop_paint,
                &ink_paint,
                sw,
                cs * 0.04,
            );
        }
    }

    // Primary active step cursor colored by semantic HighlightKind.
    if opts.show_highlights {
        let hi_rgb = highlight_color(pal, snapshot.highlight_kind);
        let hi_paint = fill_paint(hi_rgb, 1.0);
        let ink_paint = fill_paint(pal.ink, 1.0);
        let sw = (cs * 0.08).clamp(2.0, 4.0);
        for &coord in &snapshot.highlighted {
            if !vp.contains(coord) {
                continue;
            }
            draw_cursor_pixmap(
                &mut pixmap,
                coord,
                &vp,
                cs,
                &hi_paint,
                &ink_paint,
                sw,
                cs * 0.025,
            );
        }
    }

    Ok(pixmap)
}

fn draw_tile_pixmap(
    pixmap: &mut Pixmap,
    pt: &PlacedTile,
    vp: &Viewport,
    pal: Palette,
    opts: &RenderOptions,
    max_step: f32,
) {
    let cs = vp.cell_size;
    let (ox, oy) = vp.cell_origin(pt.coord);
    let tm = TileMetrics::for_cell_size(cs, opts.show_age_border);
    let pad = tm.pad;
    let size = tm.size;
    let rx = tm.rx;
    let id = Transform::identity();
    let (tile_fill, shape_fill, shape_alpha) = pal.resolve_tile_colors(
        opts.color_mode,
        pt.tile.color(),
        pt.step_index,
        pt.player_id,
        max_step,
    );

    // Hard opaque offset drop shadow.
    if cs >= 14.0 {
        let sh = tm.shadow_off;
        if let Some(shadow_path) = sharp_rect_path(ox + pad + sh, oy + pad + sh, size, size, rx) {
            pixmap.fill_path(
                &shadow_path,
                &fill_paint(pal.shadow, 1.0),
                FillRule::Winding,
                id,
                None,
            );
        }
    }

    let border_w = tm.border_w;
    if let Some(path) = sharp_rect_path(ox + pad, oy + pad, size, size, rx) {
        pixmap.fill_path(
            &path,
            &fill_paint(tile_fill, 1.0),
            FillRule::Winding,
            id,
            None,
        );
        let border = if opts.show_age_border {
            pal.age_early
                .lerp(pal.age_late, pt.step_index as f32 / max_step)
        } else {
            pal.ink
        };
        let stroke = Stroke {
            width: border_w,
            ..Stroke::default()
        };
        pixmap.stroke_path(&path, &fill_paint(border, 1.0), &stroke, id, None);
    }

    // Top + left inner bevel inside border.
    if cs >= 14.0 {
        let bevel = if opts.color_mode == RenderColorMode::Qwirkle {
            pal.tile_bevel
        } else {
            tile_fill.lerp(Rgb::new(244, 239, 226), 0.28)
        };
        let inset = tm.bevel_inset;
        let mut pb = PathBuilder::new();
        pb.move_to(ox + pad + inset, oy + pad + size - inset);
        pb.line_to(ox + pad + inset, oy + pad + inset);
        pb.line_to(ox + pad + size - inset, oy + pad + inset);
        if let Some(bevel_path) = pb.finish() {
            let stroke = Stroke {
                width: tm.bevel_w,
                line_cap: LineCap::Square,
                ..Stroke::default()
            };
            pixmap.stroke_path(&bevel_path, &fill_paint(bevel, 1.0), &stroke, id, None);
        }
    }

    // Hard dark shape offset relief in Qwirkle mode.
    if opts.color_mode == RenderColorMode::Qwirkle && cs >= 18.0 {
        let relief = tm.relief_off;
        let relief_paint = fill_paint(pal.ink, 0.85);
        draw_shape_pixmap(
            pixmap,
            pt.tile.shape(),
            ox + pad + relief,
            oy + pad + relief,
            size,
            &relief_paint,
        );
    }

    let paint = fill_paint(shape_fill, shape_alpha);
    draw_shape_pixmap(pixmap, pt.tile.shape(), ox + pad, oy + pad, size, &paint);
}

fn draw_qwirkle_rails_pixmap(
    pixmap: &mut Pixmap,
    lines: &[Vec<Coord>],
    vp: &Viewport,
    pal: Palette,
) {
    let cs = vp.cell_size;
    let id = Transform::identity();
    let ink_paint = fill_paint(pal.ink, 1.0);
    let outer_paint = fill_paint(pal.qwirkle_rail, 1.0);
    let inner_paint = fill_paint(pal.qwirkle_rail_inner, 1.0);
    let ink_stroke = Stroke {
        width: (cs * 0.16).max(4.0),
        ..Stroke::default()
    };
    let outer_stroke = Stroke {
        width: (cs * 0.10).max(2.6),
        ..Stroke::default()
    };
    let inner_stroke = Stroke {
        width: (cs * 0.04).max(1.1),
        ..Stroke::default()
    };

    for line in lines {
        let Some((x, y, w, h)) = line_capsule_rect(line, vp) else {
            continue;
        };
        if let Some(path) = sharp_rect_path(x, y, w, h, 0.0) {
            pixmap.stroke_path(&path, &ink_paint, &ink_stroke, id, None);
            pixmap.stroke_path(&path, &outer_paint, &outer_stroke, id, None);
            pixmap.stroke_path(&path, &inner_paint, &inner_stroke, id, None);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_cursor_pixmap(
    pixmap: &mut Pixmap,
    coord: Coord,
    vp: &Viewport,
    cs: f32,
    paint: &Paint<'_>,
    ink_paint: &Paint<'_>,
    stroke_w: f32,
    pad: f32,
) {
    let (ox, oy) = vp.cell_origin(coord);
    let size = (cs - pad * 2.0).max(1.0);
    if let Some(path) = sharp_rect_path(ox + pad, oy + pad, size, size, 0.0) {
        let ink_stroke = Stroke {
            width: stroke_w + 2.0,
            ..Stroke::default()
        };
        let color_stroke = Stroke {
            width: stroke_w,
            ..Stroke::default()
        };
        let id = Transform::identity();
        pixmap.stroke_path(&path, ink_paint, &ink_stroke, id, None);
        pixmap.stroke_path(&path, paint, &color_stroke, id, None);
    }
}

pub fn draw_shape_pixmap(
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

/// Converts a `tiny-skia` premultiplied RGBA pixmap into straight RGBA bytes for video encoders.
pub fn unpremultiply_rgba(pixmap: &Pixmap, dst: &mut Vec<u8>) {
    let src = pixmap.data();
    dst.resize(src.len(), 0);
    for (s, d) in src
        .as_chunks::<4>()
        .0
        .iter()
        .zip(dst.as_chunks_mut::<4>().0.iter_mut())
    {
        let a = s[3];
        if a == 0 {
            d[0] = 0;
            d[1] = 0;
            d[2] = 0;
            d[3] = 0;
        } else if a == 255 {
            d.copy_from_slice(s);
        } else {
            let a_u = a as u32;
            let half = a_u / 2;
            d[0] = ((s[0] as u32 * 255 + half) / a_u).min(255) as u8;
            d[1] = ((s[1] as u32 * 255 + half) / a_u).min(255) as u8;
            d[2] = ((s[2] as u32 * 255 + half) / a_u).min(255) as u8;
            d[3] = a;
        }
    }
}

/// Renders `snapshot` to a PNG file at `path`, creating parent directories as needed.
pub fn write_png(
    path: &Path,
    snapshot: &BoardSnapshot,
    opts: &RenderOptions,
) -> Result<(), RenderError> {
    ensure_parent_dir(path)?;
    let pixmap = render_png_pixmap(snapshot, opts)?;
    pixmap
        .save_png(path)
        .map_err(|e| RenderError::Png(e.to_string()))?;
    Ok(())
}
