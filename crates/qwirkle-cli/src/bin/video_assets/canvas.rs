//! Shared neobrutalist motion-graphics drawing primitives on transparent `tiny-skia` pixmaps.

use qwirkle_core::{Bounds, Coord, PlacedTile, Tile, TileMask};
use qwirkle_render::layout::{ConstrainedGridLayout, PipMetrics, TileMetrics};
use qwirkle_render::raster::{draw_shape_pixmap, fill_paint, sharp_rect_path};
use qwirkle_render::{Palette, RenderColorMode, Rgb};
use tiny_skia::{FillRule, LineCap, PathBuilder, Pixmap, Rect, Stroke, Transform};

use crate::easing::spring_pop;
use crate::font::{FontKind, FontSet, TextAlign};

pub const PAL: Palette = Palette::DARK;

/// Floating-point board camera in grid coordinates.
#[derive(Copy, Clone, Debug)]
pub struct Camera {
    pub cx: f32,
    pub cy: f32,
    pub cell_size: f32,
    pub vx: f32,
    pub vy: f32,
    pub vw: f32,
    pub vh: f32,
}

impl Camera {
    pub fn fit_bounds(b: Bounds, pad_cells: f32, vx: f32, vy: f32, vw: f32, vh: f32) -> Self {
        let span_x = (b.width() as f32 + pad_cells * 2.0).max(1.0);
        let span_y = (b.height() as f32 + pad_cells * 2.0).max(1.0);
        let cs = (vw / span_x).min(vh / span_y);
        Self {
            cx: (b.min_x + b.max_x + 1) as f32 * 0.5,
            cy: (b.min_y + b.max_y + 1) as f32 * 0.5,
            cell_size: cs,
            vx,
            vy,
            vw,
            vh,
        }
    }

    pub fn cell_origin(&self, c: Coord) -> (f32, f32) {
        let x = self.vx + self.vw * 0.5 + (c.x as f32 - self.cx) * self.cell_size;
        let y = self.vy + self.vh * 0.5 + (c.y as f32 - self.cy) * self.cell_size;
        (x, y)
    }

    pub fn cell_center(&self, c: Coord) -> (f32, f32) {
        let (x, y) = self.cell_origin(c);
        (x + self.cell_size * 0.5, y + self.cell_size * 0.5)
    }

    pub fn visible(&self, c: Coord) -> bool {
        let (x, y) = self.cell_origin(c);
        let cs = self.cell_size;
        x + cs >= self.vx - 4.0
            && x <= self.vx + self.vw + 4.0
            && y + cs >= self.vy - 4.0
            && y <= self.vy + self.vh + 4.0
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_panel(
    pm: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    fill: Rgb,
    stripe: Option<Rgb>,
    alpha: f32,
) {
    draw_panel_shadow(pm, x, y, w, h, fill, stripe, 5.0, 3.0, alpha);
}

#[allow(clippy::too_many_arguments)]
pub fn draw_panel_shadow(
    pm: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    fill: Rgb,
    stripe: Option<Rgb>,
    shadow_off: f32,
    border_w: f32,
    alpha: f32,
) {
    if alpha <= 0.004 || w <= 1.0 || h <= 1.0 {
        return;
    }
    let id = Transform::identity();
    if shadow_off > 0.0
        && let Some(sh) = sharp_rect_path(x + shadow_off, y + shadow_off, w, h, 0.0)
    {
        pm.fill_path(
            &sh,
            &fill_paint(PAL.shadow, alpha),
            FillRule::Winding,
            id,
            None,
        );
    }
    if let Some(body) = sharp_rect_path(x, y, w, h, 0.0) {
        pm.fill_path(&body, &fill_paint(fill, alpha), FillRule::Winding, id, None);
        if let Some(s_rgb) = stripe {
            let sh = (h * 0.09).clamp(5.0, 9.0);
            if let Some(rect) = Rect::from_xywh(x + 1.0, y + 1.0, (w - 2.0).max(1.0), sh) {
                pm.fill_rect(rect, &fill_paint(s_rgb, alpha), id, None);
            }
            if let Some(line) = Rect::from_xywh(x + 1.0, y + 1.0 + sh, (w - 2.0).max(1.0), 2.0) {
                pm.fill_rect(line, &fill_paint(PAL.ink, alpha), id, None);
            }
        }
        if border_w > 0.0 {
            let st = Stroke {
                width: border_w,
                ..Stroke::default()
            };
            pm.stroke_path(&body, &fill_paint(PAL.ink, alpha), &st, id, None);
        }
    }
}

/// Auto-sized neobrutalist badge anchored at top-left `(x, y)`. Returns badge `(w, h)`.
#[allow(clippy::too_many_arguments)]
pub fn draw_badge(
    pm: &mut Pixmap,
    fonts: &FontSet,
    x: f32,
    y: f32,
    text: &str,
    bg: Rgb,
    fg: Rgb,
    size_px: f32,
    alpha: f32,
) -> (f32, f32) {
    let ls = size_px * 0.06;
    let tw = fonts.measure(FontKind::MonoBold, size_px, ls, text);
    let pad_x = (size_px * 0.8).max(10.0);
    let h = (size_px * 1.95).max(26.0);
    let w = tw + pad_x * 2.0;
    if alpha > 0.004 {
        draw_panel_shadow(pm, x, y, w, h, bg, None, 3.0, 2.5, alpha);
        let bl = fonts.centered_baseline(FontKind::MonoBold, size_px, y, h);
        fonts.draw_text(
            pm,
            FontKind::MonoBold,
            size_px,
            ls,
            x + pad_x,
            bl,
            TextAlign::Left,
            text,
            fg,
            alpha,
            None,
            None,
        );
    }
    (w, h)
}

#[allow(clippy::too_many_arguments)]
pub fn draw_badge_centered(
    pm: &mut Pixmap,
    fonts: &FontSet,
    cx: f32,
    cy: f32,
    text: &str,
    bg: Rgb,
    fg: Rgb,
    size_px: f32,
    alpha: f32,
) -> (f32, f32) {
    let ls = size_px * 0.06;
    let tw = fonts.measure(FontKind::MonoBold, size_px, ls, text);
    let pad_x = (size_px * 0.8).max(10.0);
    let h = (size_px * 1.95).max(26.0);
    let w = tw + pad_x * 2.0;
    draw_badge(
        pm,
        fonts,
        cx - w * 0.5,
        cy - h * 0.5,
        text,
        bg,
        fg,
        size_px,
        alpha,
    )
}

/// Draws a single animated Qwirkle tile centered at `(cx, cy)` with optional scale/offset/alpha.
#[allow(clippy::too_many_arguments)]
pub fn draw_tile_anim(
    pm: &mut Pixmap,
    cx: f32,
    cy: f32,
    cell_size: f32,
    tile: Tile,
    mode: RenderColorMode,
    step_index: usize,
    player_id: Option<usize>,
    max_step: f32,
    scale: f32,
    y_off: f32,
    alpha: f32,
) {
    if alpha <= 0.004 || scale <= 0.02 {
        return;
    }
    let cs = cell_size * scale;
    let ox = cx - cs * 0.5;
    let oy = cy - cs * 0.5 + y_off;
    let tm = TileMetrics::for_cell_size(cs, false);
    let pad = tm.pad;
    let size = tm.size;
    let rx = tm.rx;
    let id = Transform::identity();
    let (tile_fill, shape_fill, shape_alpha) =
        PAL.resolve_tile_colors(mode, tile.color(), step_index, player_id, max_step);

    // Hard offset drop shadow.
    if cs >= 12.0 {
        let sh = tm.shadow_off;
        if let Some(shadow_path) = sharp_rect_path(ox + pad + sh, oy + pad + sh, size, size, rx) {
            pm.fill_path(
                &shadow_path,
                &fill_paint(PAL.shadow, alpha),
                FillRule::Winding,
                id,
                None,
            );
        }
    }

    if let Some(path) = sharp_rect_path(ox + pad, oy + pad, size, size, rx) {
        pm.fill_path(
            &path,
            &fill_paint(tile_fill, alpha),
            FillRule::Winding,
            id,
            None,
        );
        let stroke = Stroke {
            width: tm.border_w,
            ..Stroke::default()
        };
        pm.stroke_path(&path, &fill_paint(PAL.ink, alpha), &stroke, id, None);
    }

    if cs >= 14.0 {
        let bevel = if mode == RenderColorMode::Qwirkle {
            PAL.tile_bevel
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
            pm.stroke_path(&bevel_path, &fill_paint(bevel, alpha), &stroke, id, None);
        }
    }

    if mode == RenderColorMode::Qwirkle && cs >= 16.0 {
        let relief = tm.relief_off;
        let relief_paint = fill_paint(PAL.ink, alpha * 0.85);
        draw_shape_pixmap(
            pm,
            tile.shape(),
            ox + pad + relief,
            oy + pad + relief,
            size,
            &relief_paint,
        );
    }

    let paint = fill_paint(shape_fill, shape_alpha * alpha);
    draw_shape_pixmap(pm, tile.shape(), ox + pad, oy + pad, size, &paint);
}

/// Draws a tile at exact grid cell origin `(ox, oy)` scaled around cell center.
#[allow(clippy::too_many_arguments)]
pub fn draw_tile_cell(
    pm: &mut Pixmap,
    ox: f32,
    oy: f32,
    cs: f32,
    tile: Tile,
    mode: RenderColorMode,
    step_index: usize,
    player_id: Option<usize>,
    max_step: f32,
    scale: f32,
    alpha: f32,
) {
    draw_tile_anim(
        pm,
        ox + cs * 0.5,
        oy + cs * 0.5,
        cs,
        tile,
        mode,
        step_index,
        player_id,
        max_step,
        scale,
        0.0,
        alpha,
    );
}

/// Draws a crisp double-rail gold Qwirkle frame around a rectangle enclosing 6 tiles.
pub fn draw_qwirkle_rail(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, cs: f32, alpha: f32) {
    if alpha <= 0.004 {
        return;
    }
    let id = Transform::identity();
    if let Some(path) = sharp_rect_path(x, y, w, h, 0.0) {
        let s_ink = Stroke {
            width: (cs * 0.17).max(4.0),
            ..Stroke::default()
        };
        let s_out = Stroke {
            width: (cs * 0.105).max(2.6),
            ..Stroke::default()
        };
        let s_in = Stroke {
            width: (cs * 0.04).max(1.2),
            ..Stroke::default()
        };
        pm.stroke_path(&path, &fill_paint(PAL.ink, alpha), &s_ink, id, None);
        pm.stroke_path(
            &path,
            &fill_paint(PAL.qwirkle_rail, alpha),
            &s_out,
            id,
            None,
        );
        pm.stroke_path(
            &path,
            &fill_paint(PAL.qwirkle_rail_inner, alpha),
            &s_in,
            id,
            None,
        );
    }
}

pub fn draw_qwirkle_rail_line(pm: &mut Pixmap, line: &[Coord], cam: &Camera, alpha: f32) {
    let Some(&first) = line.first() else {
        return;
    };
    let mut min_x = first.x;
    let mut max_x = first.x;
    let mut min_y = first.y;
    let mut max_y = first.y;
    for &c in line {
        min_x = min_x.min(c.x);
        max_x = max_x.max(c.x);
        min_y = min_y.min(c.y);
        max_y = max_y.max(c.y);
    }
    let (ox, oy) = cam.cell_origin(Coord::new(min_x, min_y));
    let cs = cam.cell_size;
    let pad = cs * 0.02;
    let w = (max_x - min_x + 1) as f32 * cs - pad * 2.0;
    let h = (max_y - min_y + 1) as f32 * cs - pad * 2.0;
    draw_qwirkle_rail(pm, ox + pad, oy + pad, w, h, cs, alpha);
}

#[allow(clippy::too_many_arguments)]
pub fn draw_cursor_frame(
    pm: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: Rgb,
    stroke_w: f32,
    alpha: f32,
) {
    if alpha <= 0.004 || w <= 1.0 || h <= 1.0 {
        return;
    }
    if let Some(path) = sharp_rect_path(x, y, w, h, 0.0) {
        let id = Transform::identity();
        let s_ink = Stroke {
            width: stroke_w + 2.4,
            ..Stroke::default()
        };
        let s_col = Stroke {
            width: stroke_w,
            ..Stroke::default()
        };
        pm.stroke_path(&path, &fill_paint(PAL.ink, alpha), &s_ink, id, None);
        pm.stroke_path(&path, &fill_paint(color, alpha), &s_col, id, None);
    }
}

pub fn draw_diamond_anchor(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, color: Rgb, alpha: f32) {
    if alpha <= 0.004 || r <= 0.5 {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy - r);
    pb.line_to(cx + r, cy);
    pb.line_to(cx, cy + r);
    pb.line_to(cx - r, cy);
    pb.close();
    if let Some(path) = pb.finish() {
        let id = Transform::identity();
        pm.fill_path(
            &path,
            &fill_paint(color, alpha),
            FillRule::Winding,
            id,
            None,
        );
        let st = Stroke {
            width: (r * 0.24).clamp(1.2, 2.6),
            ..Stroke::default()
        };
        pm.stroke_path(&path, &fill_paint(PAL.ink, alpha), &st, id, None);
    }
}

/// Draws a WFC cell (collapsed tile, sealed empty `x`, constrained symbols, or 36-pip matrix).
#[allow(clippy::too_many_arguments)]
pub fn draw_wfc_cell(
    pm: &mut Pixmap,
    x: f32,
    y: f32,
    cs: f32,
    mask: TileMask,
    collapsed: bool,
    step_index: usize,
    scale: f32,
    alpha: f32,
    draw_sealed_x: bool,
) {
    if alpha <= 0.004 {
        return;
    }
    let id = Transform::identity();
    if collapsed {
        if let Some(tile) = mask.single_tile() {
            draw_tile_cell(
                pm,
                x,
                y,
                cs,
                tile,
                RenderColorMode::Qwirkle,
                step_index,
                None,
                1.0,
                scale,
                alpha,
            );
        } else if draw_sealed_x && cs >= 8.0 {
            let inset_box = (cs * 0.05).max(1.0);
            let bw = (cs - inset_box * 2.0).max(1.0);
            if let Some(path) = sharp_rect_path(x + inset_box, y + inset_box, bw, bw, 0.0) {
                pm.fill_path(
                    &path,
                    &fill_paint(PAL.sealed_bg, alpha * 0.92),
                    FillRule::Winding,
                    id,
                    None,
                );
                let st = Stroke {
                    width: (cs * 0.03).clamp(0.8, 1.8),
                    ..Stroke::default()
                };
                pm.stroke_path(&path, &fill_paint(PAL.grid_line, alpha), &st, id, None);
            }
            if cs >= 14.0 {
                let inset = cs * 0.29;
                let mut pb = PathBuilder::new();
                pb.move_to(x + inset, y + inset);
                pb.line_to(x + cs - inset, y + cs - inset);
                pb.move_to(x + cs - inset, y + inset);
                pb.line_to(x + inset, y + cs - inset);
                if let Some(xp) = pb.finish() {
                    let st = Stroke {
                        width: (cs * 0.06).clamp(1.2, 3.0),
                        line_cap: LineCap::Square,
                        ..Stroke::default()
                    };
                    pm.stroke_path(&xp, &fill_paint(PAL.grid_dot, alpha), &st, id, None);
                }
            }
        }
        return;
    }

    let count = mask.count_tiles();
    let constrained = count < 36;
    let bg = if constrained {
        PAL.entropy_low
    } else {
        PAL.entropy_high
    };
    let box_pad = (cs * 0.05).max(1.0);
    let bw = (cs - box_pad * 2.0).max(1.0);
    if let Some(path) = sharp_rect_path(x + box_pad, y + box_pad, bw, bw, 0.0) {
        pm.fill_path(
            &path,
            &fill_paint(bg, alpha * 0.95),
            FillRule::Winding,
            id,
            None,
        );
        let st = Stroke {
            width: (cs * 0.035).clamp(0.9, 2.2),
            ..Stroke::default()
        };
        pm.stroke_path(&path, &fill_paint(PAL.ink, alpha), &st, id, None);
    }
    if constrained && count > 0 {
        let grid = ConstrainedGridLayout::for_cell(cs, count as usize);
        if grid.step >= 3.8 {
            for (i, tile) in mask.iter_tiles().enumerate() {
                let slot = grid.slot(x, y, i);
                draw_shape_pixmap(
                    pm,
                    tile.shape(),
                    slot.x,
                    slot.y,
                    slot.box_size,
                    &fill_paint(PAL.tile_color(tile.color()), alpha),
                );
            }
        } else {
            for (i, tile) in mask.iter_tiles().enumerate() {
                let (px, py, pip) = grid.pip_rect(x, y, i);
                if let Some(rect) = Rect::from_xywh(px, py, pip, pip) {
                    pm.fill_rect(
                        rect,
                        &fill_paint(PAL.tile_color(tile.color()), alpha),
                        id,
                        None,
                    );
                }
            }
        }
    } else {
        let pips = PipMetrics::for_cell_size(cs);
        let pip_alpha = alpha * 0.45;
        for tile in mask.iter_tiles() {
            let (px, py) = pips.pip_pos(x, y, tile.color_u8(), tile.shape_u8());
            if let Some(rect) = Rect::from_xywh(px, py, pips.pip, pips.pip) {
                pm.fill_rect(
                    rect,
                    &fill_paint(PAL.tile_color(tile.color()), pip_alpha),
                    id,
                    None,
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_arrow(
    pm: &mut Pixmap,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: Rgb,
    stroke_w: f32,
    head_len: f32,
    progress: f32,
    alpha: f32,
) {
    let p = progress.clamp(0.0, 1.0);
    if p <= 0.01 || alpha <= 0.004 {
        return;
    }
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let ux = dx / len;
    let uy = dy / len;
    let ex = x0 + dx * p;
    let ey = y0 + dy * p;
    let shaft_end_x = ex - ux * head_len * 0.55;
    let shaft_end_y = ey - uy * head_len * 0.55;
    let id = Transform::identity();

    let mut pb = PathBuilder::new();
    pb.move_to(x0, y0);
    pb.line_to(
        if len * p > head_len { shaft_end_x } else { ex },
        if len * p > head_len { shaft_end_y } else { ey },
    );
    if let Some(line) = pb.finish() {
        let s_ink = Stroke {
            width: stroke_w + 3.0,
            line_cap: LineCap::Square,
            ..Stroke::default()
        };
        let s_col = Stroke {
            width: stroke_w,
            line_cap: LineCap::Square,
            ..Stroke::default()
        };
        pm.stroke_path(&line, &fill_paint(PAL.ink, alpha), &s_ink, id, None);
        pm.stroke_path(&line, &fill_paint(color, alpha), &s_col, id, None);
    }

    if p > 0.15 {
        let px = -uy;
        let py = ux;
        let hw = head_len * 0.58;
        let mut hpb = PathBuilder::new();
        hpb.move_to(ex, ey);
        hpb.line_to(ex - ux * head_len + px * hw, ey - uy * head_len + py * hw);
        hpb.line_to(ex - ux * head_len - px * hw, ey - uy * head_len - py * hw);
        hpb.close();
        if let Some(head) = hpb.finish() {
            pm.fill_path(
                &head,
                &fill_paint(color, alpha),
                FillRule::Winding,
                id,
                None,
            );
            let st = Stroke {
                width: 2.2,
                ..Stroke::default()
            };
            pm.stroke_path(&head, &fill_paint(PAL.ink, alpha), &st, id, None);
        }
    }
}

pub fn draw_check_icon(pm: &mut Pixmap, cx: f32, cy: f32, size: f32, color: Rgb, alpha: f32) {
    if alpha <= 0.004 {
        return;
    }
    let r = size * 0.5;
    draw_panel_shadow(pm, cx - r, cy - r, size, size, color, None, 3.0, 2.5, alpha);
    let mut pb = PathBuilder::new();
    pb.move_to(cx - r * 0.48, cy + r * 0.02);
    pb.line_to(cx - r * 0.12, cy + r * 0.40);
    pb.line_to(cx + r * 0.50, cy - r * 0.34);
    if let Some(path) = pb.finish() {
        let st = Stroke {
            width: (size * 0.16).clamp(3.0, 7.0),
            line_cap: LineCap::Square,
            ..Stroke::default()
        };
        pm.stroke_path(
            &path,
            &fill_paint(PAL.ink, alpha),
            &st,
            Transform::identity(),
            None,
        );
    }
}

pub fn draw_cross_icon(pm: &mut Pixmap, cx: f32, cy: f32, size: f32, color: Rgb, alpha: f32) {
    if alpha <= 0.004 {
        return;
    }
    let r = size * 0.5;
    draw_panel_shadow(pm, cx - r, cy - r, size, size, color, None, 3.0, 2.5, alpha);
    let d = r * 0.42;
    let mut pb = PathBuilder::new();
    pb.move_to(cx - d, cy - d);
    pb.line_to(cx + d, cy + d);
    pb.move_to(cx + d, cy - d);
    pb.line_to(cx - d, cy + d);
    if let Some(path) = pb.finish() {
        let st = Stroke {
            width: (size * 0.16).clamp(3.0, 7.0),
            line_cap: LineCap::Square,
            ..Stroke::default()
        };
        pm.stroke_path(
            &path,
            &fill_paint(PAL.text_primary, alpha),
            &st,
            Transform::identity(),
            None,
        );
    }
}

pub fn draw_warning_icon(pm: &mut Pixmap, cx: f32, cy: f32, size: f32, alpha: f32) {
    if alpha <= 0.004 {
        return;
    }
    let r = size * 0.5;
    let mut pb = PathBuilder::new();
    pb.move_to(cx, cy - r);
    pb.line_to(cx + r * 1.08, cy + r * 0.85);
    pb.line_to(cx - r * 1.08, cy + r * 0.85);
    pb.close();
    if let Some(path) = pb.finish() {
        let id = Transform::identity();
        pm.fill_path(
            &path,
            &fill_paint(PAL.shadow, alpha),
            FillRule::Winding,
            Transform::from_translate(3.0, 3.0),
            None,
        );
        pm.fill_path(
            &path,
            &fill_paint(PAL.contradiction, alpha),
            FillRule::Winding,
            id,
            None,
        );
        let st = Stroke {
            width: 2.5,
            ..Stroke::default()
        };
        pm.stroke_path(&path, &fill_paint(PAL.ink, alpha), &st, id, None);
    }
    if let Some(bar) = Rect::from_xywh(cx - size * 0.06, cy - size * 0.22, size * 0.12, size * 0.34)
    {
        pm.fill_rect(
            bar,
            &fill_paint(PAL.text_primary, alpha),
            Transform::identity(),
            None,
        );
    }
    if let Some(dot) = Rect::from_xywh(cx - size * 0.06, cy + size * 0.20, size * 0.12, size * 0.12)
    {
        pm.fill_rect(
            dot,
            &fill_paint(PAL.text_primary, alpha),
            Transform::identity(),
            None,
        );
    }
}

/// Renders a growing board from `history[..visible_count]` with spring pop-in on newly placed tiles.
#[allow(clippy::too_many_arguments)]
pub fn render_history_animated(
    pm: &mut Pixmap,
    history: &[PlacedTile],
    visible_count: usize,
    pop_progress: f32,
    last_placed_start: usize,
    cam: &Camera,
    mode: RenderColorMode,
    max_step: f32,
    alpha: f32,
) {
    let cs = cam.cell_size;
    let slice = &history[..visible_count.min(history.len())];
    for (idx, pt) in slice.iter().enumerate() {
        if !cam.visible(pt.coord) {
            continue;
        }
        let (ox, oy) = cam.cell_origin(pt.coord);
        let scale = if idx >= last_placed_start {
            spring_pop(pop_progress).clamp(0.05, 1.15)
        } else {
            1.0
        };
        draw_tile_cell(
            pm,
            ox,
            oy,
            cs,
            pt.tile,
            mode,
            pt.step_index,
            pt.player_id,
            max_step,
            scale,
            alpha,
        );
    }
}

/// Composites a transparent premultiplied pixmap over a warm tavern checkerboard for preview inspection.
pub fn composite_checkerboard(src: &Pixmap, tile_px: u32) -> Pixmap {
    let w = src.width();
    let h = src.height();
    let mut out = Pixmap::new(w, h).expect("valid preview pixmap");
    let c0 = [78u8, 66, 56, 255];
    let c1 = [54u8, 46, 39, 255];
    let dst = out.data_mut();
    let s = src.data();
    for y in 0..h {
        let cy = (y / tile_px.max(4)) & 1;
        for x in 0..w {
            let cx = (x / tile_px.max(4)) & 1;
            let bg = if (cx ^ cy) == 0 { c0 } else { c1 };
            let i = ((y * w + x) * 4) as usize;
            let a = s[i + 3] as u32;
            let inv = 255 - a;
            // src is premultiplied RGBA
            dst[i] = (s[i] as u32 + (bg[0] as u32 * inv + 127) / 255).min(255) as u8;
            dst[i + 1] = (s[i + 1] as u32 + (bg[1] as u32 * inv + 127) / 255).min(255) as u8;
            dst[i + 2] = (s[i + 2] as u32 + (bg[2] as u32 * inv + 127) / 255).min(255) as u8;
            dst[i + 3] = 255;
        }
    }
    out
}

/// High-contrast floating text with thick pitch-ink outline + hard offset shadow for alpha video.
#[allow(clippy::too_many_arguments)]
pub fn draw_outlined_text(
    pm: &mut Pixmap,
    fonts: &FontSet,
    kind: FontKind,
    size_px: f32,
    letter_spacing: f32,
    x: f32,
    baseline_y: f32,
    align: TextAlign,
    text: &str,
    fill: Rgb,
    alpha: f32,
) {
    let outline_w = (size_px * 0.22).clamp(3.0, 6.5);
    let sh_off = (size_px * 0.08).clamp(2.0, 4.0);
    fonts.draw_text(
        pm,
        kind,
        size_px,
        letter_spacing,
        x,
        baseline_y,
        align,
        text,
        fill,
        alpha,
        Some((PAL.ink, outline_w)),
        Some((PAL.shadow, sh_off, sh_off)),
    );
}

/// Draws a crisp ink-outlined horizontal or vertical bar directly on transparent alpha.
#[allow(clippy::too_many_arguments)]
pub fn draw_outlined_rect_bar(
    pm: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    fill: Rgb,
    border_w: f32,
    alpha: f32,
) {
    draw_panel_shadow(pm, x, y, w, h, fill, None, 2.5, border_w, alpha);
}

/// Draws an ink-outlined line segment so floating chart axes stay crisp over any video backdrop.
#[allow(clippy::too_many_arguments)]
pub fn draw_outlined_line(
    pm: &mut Pixmap,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: Rgb,
    width: f32,
    alpha: f32,
) {
    if alpha <= 0.004 {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(x0, y0);
    pb.line_to(x1, y1);
    if let Some(path) = pb.finish() {
        let id = Transform::identity();
        let s_ink = Stroke {
            width: width + 3.0,
            line_cap: LineCap::Square,
            ..Stroke::default()
        };
        let s_col = Stroke {
            width,
            line_cap: LineCap::Square,
            ..Stroke::default()
        };
        pm.stroke_path(&path, &fill_paint(PAL.ink, alpha), &s_ink, id, None);
        pm.stroke_path(&path, &fill_paint(color, alpha), &s_col, id, None);
    }
}

/// Smoothly fills a vertical gradient bar (used for Age Heatmap colorbar).
pub fn draw_heatmap_colorbar(
    pm: &mut Pixmap,
    fonts: &FontSet,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    alpha: f32,
) {
    draw_panel_shadow(pm, x, y, w, h, PAL.tile_body, None, 4.0, 2.5, alpha);
    let inner_x = x + 3.0;
    let inner_w = (w - 6.0).max(1.0);
    let inner_h = (h - 6.0).max(1.0);
    let steps = (inner_h as usize).max(1);
    let id = Transform::identity();
    for i in 0..steps {
        let t = i as f32 / steps as f32;
        let col = Palette::age_heatmap_color(t);
        let ry = y + 3.0 + i as f32;
        if let Some(rect) = Rect::from_xywh(inner_x, ry, inner_w, 1.5) {
            pm.fill_rect(rect, &fill_paint(col, alpha), id, None);
        }
    }
    draw_outlined_text(
        pm,
        fonts,
        FontKind::MonoBold,
        15.0,
        0.8,
        x + w * 0.5,
        y - 12.0,
        TextAlign::Center,
        "EARLY",
        PAL.text_primary,
        alpha,
    );
    draw_outlined_text(
        pm,
        fonts,
        FontKind::MonoBold,
        15.0,
        0.8,
        x + w * 0.5,
        y + h + 24.0,
        TextAlign::Center,
        "LATE",
        PAL.text_primary,
        alpha,
    );
}
