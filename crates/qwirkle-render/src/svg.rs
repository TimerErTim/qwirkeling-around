//! Self-contained SVG renderer in a raw neobrutalist tactical grid style.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use qwirkle_core::{BoardSnapshot, Coord, HighlightKind, PlacedTile, Shape, TileMask};

use crate::RenderError;
use crate::geometry::{ShapeGeometry, clover_lobes, shape_geometry};
use crate::options::{RenderOptions, Viewport};
use crate::palette::{Palette, RenderColorMode, Rgb};

/// Renders a [`BoardSnapshot`] to an SVG document string.
pub fn render_svg(snapshot: &BoardSnapshot, opts: &RenderOptions) -> String {
    let vp = Viewport::from_snapshot(snapshot, opts);
    let pal = Palette::for_theme(opts.theme);
    let cs = vp.cell_size;
    let max_step = snapshot
        .tiles
        .iter()
        .map(|t| t.step_index)
        .max()
        .unwrap_or(1)
        .max(1) as f32;

    let mut out = String::with_capacity(8192);
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}" width="{}" height="{}">"#,
        vp.width_px, vp.height_px, vp.width_px, vp.height_px
    );
    let _ = writeln!(
        out,
        r#"<rect width="100%" height="100%" fill="{}"/>"#,
        pal.bg_base.to_hex()
    );

    // Crosshair grid (when cells >= 14px).
    if opts.show_grid && cs >= 14.0 {
        let (gx0, gx1, gy0, gy1) = vp.visible_grid_range();
        let line_hex = pal.grid_line.to_hex();
        let tick_hex = pal.grid_dot.to_hex();
        for x in gx0..=gx1 {
            let px = (x as f32 - vp.min_x) * cs;
            let _ = writeln!(
                out,
                r#"<line x1="{px:.2}" y1="0" x2="{px:.2}" y2="{}" stroke="{line_hex}" stroke-width="1"/>"#,
                vp.height_px
            );
        }
        for y in gy0..=gy1 {
            let py = (y as f32 - vp.min_y) * cs;
            let _ = writeln!(
                out,
                r#"<line x1="0" y1="{py:.2}" x2="{}" y2="{py:.2}" stroke="{line_hex}" stroke-width="1"/>"#,
                vp.width_px
            );
        }
        let tick = 3.0f32.min(cs * 0.12);
        for y in gy0..=gy1 {
            let py = (y as f32 - vp.min_y) * cs;
            for x in gx0..=gx1 {
                let px = (x as f32 - vp.min_x) * cs;
                let _ = writeln!(
                    out,
                    r#"<path d="M{:.2},{py:.2}h{:.2}M{px:.2},{:.2}v{:.2}" stroke="{tick_hex}" stroke-width="1"/>"#,
                    px - tick,
                    tick * 2.0,
                    py - tick,
                    tick * 2.0
                );
            }
        }
    }

    // WFC domain overlays: explicit recessed `x` cells for sealed-empty, dimmed 36-pip
    // unconstrained cells, and bright constrained neighbor cells.
    if opts.show_wfc_domains
        && let Some(domains) = &snapshot.cell_domains
    {
        let sealed_bg = pal.sealed_bg.to_hex();
        let grid_hex = pal.grid_line.to_hex();
        let cross_hex = pal.grid_dot.to_hex();
        let ink_hex = pal.ink.to_hex();
        for dom in domains {
            if !vp.contains(dom.coord) {
                continue;
            }
            let (ox, oy) = vp.cell_origin(dom.coord);
            if dom.collapsed {
                if dom.tile_candidates == 0 && cs >= 14.0 {
                    let inset = cs * 0.28;
                    let _ = writeln!(
                        out,
                        r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" fill="{sealed_bg}" stroke="{grid_hex}" stroke-width="1"/>"#,
                        ox + 1.5,
                        oy + 1.5,
                        (cs - 3.0).max(1.0),
                        (cs - 3.0).max(1.0)
                    );
                    let _ = writeln!(
                        out,
                        r#"<path d="M{:.2},{:.2}L{:.2},{:.2}M{:.2},{:.2}L{:.2},{:.2}" stroke="{cross_hex}" stroke-width="1.4"/>"#,
                        ox + inset,
                        oy + inset,
                        ox + cs - inset,
                        oy + cs - inset,
                        ox + cs - inset,
                        oy + inset,
                        ox + inset,
                        oy + cs - inset
                    );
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
            let _ = writeln!(
                out,
                r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" fill="{}" stroke="{ink_hex}" stroke-width="1.5"/>"#,
                ox + 1.5,
                oy + 1.5,
                (cs - 3.0).max(1.0),
                (cs - 3.0).max(1.0),
                bg.to_hex()
            );
            let mask = TileMask(dom.mask);
            let inset = cs * 0.14;
            let span = (cs - inset * 2.0).max(1.0);
            let step = span / 6.0;
            let pip = (step * 0.68).max(1.2);
            let pip_off = (step - pip) * 0.5;
            let op = if pip_alpha < 0.99 {
                format!(r#" opacity="{pip_alpha:.2}""#)
            } else {
                String::new()
            };
            for tile in mask.iter_tiles() {
                let c = tile.color_u8() as f32;
                let s = tile.shape_u8() as f32;
                let px = ox + inset + s * step + pip_off;
                let py = oy + inset + c * step + pip_off;
                let _ = writeln!(
                    out,
                    r#"<rect x="{px:.2}" y="{py:.2}" width="{pip:.2}" height="{pip:.2}" fill="{}"{op}/>"#,
                    pal.tile_color(tile.color()).to_hex()
                );
            }
        }
    }

    // Anchors: sharp diamond markers.
    if opts.show_anchors {
        let anchor_hex = pal.anchor.to_hex();
        let ink_hex = pal.ink.to_hex();
        let r = (cs * 0.13).max(2.0);
        let sw = if cs >= 16.0 { 1.4 } else { 0.0 };
        for &coord in &snapshot.anchors {
            if !vp.contains(coord) {
                continue;
            }
            let (ox, oy) = vp.cell_origin(coord);
            let cx = ox + cs * 0.5;
            let cy = oy + cs * 0.5;
            let stroke_attr = if sw > 0.0 {
                format!(r#" stroke="{ink_hex}" stroke-width="{sw:.1}""#)
            } else {
                String::new()
            };
            let _ = writeln!(
                out,
                r#"<polygon points="{cx:.2},{:.2} {:.2},{cy:.2} {cx:.2},{:.2} {:.2},{cy:.2}" fill="{anchor_hex}"{stroke_attr}/>"#,
                cy - r,
                cx + r,
                cy + r,
                cx - r
            );
        }
    }

    // Tiles.
    for pt in &snapshot.tiles {
        if !vp.contains(pt.coord) {
            continue;
        }
        write_tile_svg(&mut out, pt, &vp, pal, opts, max_step);
    }

    // Completed 6-tile Qwirkle celebration frames.
    if opts.show_highlights && !snapshot.completed_qwirkles.is_empty() {
        draw_qwirkle_rails_svg(&mut out, &snapshot.completed_qwirkles, &vp, pal);
    }

    // Cyan cursor frames strictly mark cells pruned on this step.
    if opts.show_highlights && !snapshot.propagated.is_empty() {
        let prop_hex = pal.propagated.to_hex();
        let ink_hex = pal.ink.to_hex();
        let sw = (cs * 0.065).clamp(1.6, 3.0);
        for &coord in &snapshot.propagated {
            if !vp.contains(coord) {
                continue;
            }
            draw_cursor_svg(&mut out, coord, &vp, cs, &prop_hex, &ink_hex, sw, cs * 0.04);
        }
    }

    // Primary active step cursor colored by semantic HighlightKind.
    if opts.show_highlights {
        let hi_rgb = match snapshot.highlight_kind {
            HighlightKind::TilePlaced => pal.highlight,
            HighlightKind::SealedEmpty => pal.anchor,
            HighlightKind::Contradiction => pal.contradiction,
        };
        let hi_hex = hi_rgb.to_hex();
        let ink_hex = pal.ink.to_hex();
        let sw = (cs * 0.08).clamp(2.0, 4.0);
        for &coord in &snapshot.highlighted {
            if !vp.contains(coord) {
                continue;
            }
            draw_cursor_svg(&mut out, coord, &vp, cs, &hi_hex, &ink_hex, sw, cs * 0.025);
        }
    }

    let _ = writeln!(out, "</svg>");
    out
}

fn write_tile_svg(
    out: &mut String,
    pt: &PlacedTile,
    vp: &Viewport,
    pal: Palette,
    opts: &RenderOptions,
    max_step: f32,
) {
    let cs = vp.cell_size;
    let (ox, oy) = vp.cell_origin(pt.coord);
    let pad = if cs < 12.0 { cs * 0.03 } else { cs * 0.08 };
    let size = (cs - pad * 2.0).max(1.0);
    let rx = if cs < 12.0 { 0.0 } else { cs * 0.04 };
    let (tile_fill, shape_fill, shape_alpha) = pal.resolve_tile_colors(
        opts.color_mode,
        pt.tile.color(),
        pt.step_index,
        pt.player_id,
        max_step,
    );

    // Hard opaque offset drop shadow.
    if cs >= 14.0 {
        let sh = (cs * 0.08).clamp(2.0, 5.0);
        let _ = writeln!(
            out,
            r#"<rect x="{:.2}" y="{:.2}" width="{size:.2}" height="{size:.2}" rx="{rx:.2}" fill="{}"/>"#,
            ox + pad + sh,
            oy + pad + sh,
            pal.shadow.to_hex()
        );
    }

    let border: Rgb = if opts.show_age_border {
        pal.age_early
            .lerp(pal.age_late, pt.step_index as f32 / max_step)
    } else {
        pal.ink
    };
    let border_w = if cs < 12.0 {
        0.6
    } else if opts.show_age_border {
        (cs * 0.075).clamp(1.8, 3.6)
    } else {
        (cs * 0.06).clamp(1.5, 3.0)
    };
    let _ = writeln!(
        out,
        r#"<rect x="{:.2}" y="{:.2}" width="{size:.2}" height="{size:.2}" rx="{rx:.2}" fill="{}" stroke="{}" stroke-width="{border_w:.2}"/>"#,
        ox + pad,
        oy + pad,
        tile_fill.to_hex(),
        border.to_hex()
    );

    // Top + left inner bevel inside border.
    if cs >= 14.0 {
        let bevel = if opts.color_mode == RenderColorMode::Qwirkle {
            pal.tile_bevel
        } else {
            tile_fill.lerp(Rgb::new(244, 239, 226), 0.28)
        };
        let inset = (border_w * 0.85).max(1.5);
        let _ = writeln!(
            out,
            r#"<path d="M{:.2},{:.2} L{:.2},{:.2} L{:.2},{:.2}" fill="none" stroke="{}" stroke-width="{:.2}"/>"#,
            ox + pad + inset,
            oy + pad + size - inset,
            ox + pad + inset,
            oy + pad + inset,
            ox + pad + size - inset,
            oy + pad + inset,
            bevel.to_hex(),
            (cs * 0.032).clamp(1.0, 2.0)
        );
    }

    // Hard dark shape offset relief in Qwirkle mode.
    if opts.color_mode == RenderColorMode::Qwirkle && cs >= 18.0 {
        let relief = (cs * 0.03).clamp(1.2, 2.2);
        write_shape_svg(
            out,
            pt.tile.shape(),
            ox + pad + relief,
            oy + pad + relief,
            size,
            &pal.ink.to_hex(),
            0.85,
        );
    }

    let shape_hex = shape_fill.to_hex();
    write_shape_svg(
        out,
        pt.tile.shape(),
        ox + pad,
        oy + pad,
        size,
        &shape_hex,
        shape_alpha,
    );
}

fn write_shape_svg(
    out: &mut String,
    shape: Shape,
    x: f32,
    y: f32,
    size: f32,
    fill: &str,
    alpha: f32,
) {
    let op = if (alpha - 1.0).abs() < 0.001 {
        String::new()
    } else {
        format!(r#" opacity="{alpha:.2}""#)
    };
    match shape_geometry(shape) {
        ShapeGeometry::Circle { cx, cy, r } => {
            let _ = writeln!(
                out,
                r#"<circle cx="{:.2}" cy="{:.2}" r="{:.2}" fill="{fill}"{op}/>"#,
                x + cx * size,
                y + cy * size,
                r * size
            );
        }
        ShapeGeometry::Polygon(verts) => {
            let pts: Vec<String> = verts
                .into_iter()
                .map(|(vx, vy)| format!("{:.2},{:.2}", x + vx * size, y + vy * size))
                .collect();
            let _ = writeln!(
                out,
                r#"<polygon points="{}" fill="{fill}"{op}/>"#,
                pts.join(" ")
            );
        }
        ShapeGeometry::Clover {
            center_r,
            lobe_offset,
            lobe_r,
        } => {
            let _ = writeln!(
                out,
                r#"<circle cx="{:.2}" cy="{:.2}" r="{:.2}" fill="{fill}"{op}/>"#,
                x + 0.5 * size,
                y + 0.5 * size,
                center_r * size
            );
            for (lx, ly) in clover_lobes(lobe_offset) {
                let _ = writeln!(
                    out,
                    r#"<circle cx="{:.2}" cy="{:.2}" r="{:.2}" fill="{fill}"{op}/>"#,
                    x + lx * size,
                    y + ly * size,
                    lobe_r * size
                );
            }
        }
    }
}

fn draw_qwirkle_rails_svg(out: &mut String, lines: &[Vec<Coord>], vp: &Viewport, pal: Palette) {
    let cs = vp.cell_size;
    let pad = cs * 0.02;
    let ink_hex = pal.ink.to_hex();
    let outer_hex = pal.qwirkle_rail.to_hex();
    let inner_hex = pal.qwirkle_rail_inner.to_hex();
    for line in lines {
        let Some(&first) = line.first() else {
            continue;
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
        let (ox, oy) = vp.cell_origin(Coord::new(min_x, min_y));
        let w = (max_x - min_x + 1) as f32 * cs - pad * 2.0;
        let h = (max_y - min_y + 1) as f32 * cs - pad * 2.0;
        let _ = writeln!(
            out,
            r#"<rect x="{:.2}" y="{:.2}" width="{w:.2}" height="{h:.2}" fill="none" stroke="{ink_hex}" stroke-width="{:.2}"/>"#,
            ox + pad,
            oy + pad,
            (cs * 0.16).max(4.0)
        );
        let _ = writeln!(
            out,
            r#"<rect x="{:.2}" y="{:.2}" width="{w:.2}" height="{h:.2}" fill="none" stroke="{outer_hex}" stroke-width="{:.2}"/>"#,
            ox + pad,
            oy + pad,
            (cs * 0.10).max(2.6)
        );
        let _ = writeln!(
            out,
            r#"<rect x="{:.2}" y="{:.2}" width="{w:.2}" height="{h:.2}" fill="none" stroke="{inner_hex}" stroke-width="{:.2}"/>"#,
            ox + pad,
            oy + pad,
            (cs * 0.04).max(1.1)
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_cursor_svg(
    out: &mut String,
    coord: Coord,
    vp: &Viewport,
    cs: f32,
    color: &str,
    ink: &str,
    stroke_w: f32,
    pad: f32,
) {
    let (ox, oy) = vp.cell_origin(coord);
    let size = (cs - pad * 2.0).max(1.0);
    let _ = writeln!(
        out,
        r#"<rect x="{:.2}" y="{:.2}" width="{size:.2}" height="{size:.2}" fill="none" stroke="{ink}" stroke-width="{:.2}"/>"#,
        ox + pad,
        oy + pad,
        stroke_w + 2.0
    );
    let _ = writeln!(
        out,
        r#"<rect x="{:.2}" y="{:.2}" width="{size:.2}" height="{size:.2}" fill="none" stroke="{color}" stroke-width="{stroke_w:.2}"/>"#,
        ox + pad,
        oy + pad
    );
}

/// Writes an SVG render of `snapshot` to `path`, creating parent directories as needed.
pub fn write_svg(
    path: &Path,
    snapshot: &BoardSnapshot,
    opts: &RenderOptions,
) -> Result<(), RenderError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let svg = render_svg(snapshot, opts);
    fs::write(path, svg)?;
    Ok(())
}
