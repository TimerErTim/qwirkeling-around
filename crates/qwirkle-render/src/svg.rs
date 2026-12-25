//! Self-contained SVG renderer for crisp blog figures and scalable exports.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use qwirkle_core::{BoardSnapshot, Color, Coord, PlacedTile, Shape, TileMask};

use crate::RenderError;
use crate::geometry::{ShapeGeometry, clover_lobes, shape_geometry};
use crate::options::{RenderOptions, Viewport};
use crate::palette::{Palette, RenderColorMode, Rgb};

/// Renders a [`BoardSnapshot`] to an SVG document string.
pub fn render_svg(snapshot: &BoardSnapshot, opts: &RenderOptions) -> String {
    let vp = Viewport::from_snapshot(snapshot, opts);
    let pal = Palette::for_theme(opts.theme);
    let cs = vp.cell_size as f32;
    let max_step = snapshot
        .tiles
        .iter()
        .map(|t| t.step_index)
        .max()
        .unwrap_or(1)
        .max(1) as f32;

    let mut out = String::with_capacity(4096);
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}" width="{}" height="{}">"#,
        vp.width_px, vp.height_px, vp.width_px, vp.height_px
    );
    let _ = writeln!(
        out,
        r#"<rect width="100%" height="100%" fill="{}"/>"#,
        pal.background.to_hex()
    );

    if opts.show_grid && vp.cell_size >= 12 {
        let stroke = pal.grid_line.to_hex();
        for x in 0..=vp.bounds.width() {
            let px = x * vp.cell_size;
            let _ = writeln!(
                out,
                r#"<line x1="{px}" y1="0" x2="{px}" y2="{}" stroke="{stroke}" stroke-width="1"/>"#,
                vp.height_px
            );
        }
        for y in 0..=vp.bounds.height() {
            let py = y * vp.cell_size;
            let _ = writeln!(
                out,
                r#"<line x1="0" y1="{py}" x2="{}" y2="{py}" stroke="{stroke}" stroke-width="1"/>"#,
                vp.width_px
            );
        }
    }

    // WFC entropy & superposition mini-dots under uncollapsed cells.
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
            let _ = writeln!(
                out,
                r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="{:.2}" fill="{}" opacity="0.55"/>"#,
                ox + 1.0,
                oy + 1.0,
                cs - 2.0,
                cs - 2.0,
                cs * 0.08,
                bg.to_hex()
            );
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
                let _ = writeln!(
                    out,
                    r#"<circle cx="{cx:.2}" cy="{cy:.2}" r="{dot_r:.2}" fill="{}"/>"#,
                    pal.tile_color(tile.color()).to_hex()
                );
            }
        }
    }

    // Optional anchor markers.
    if opts.show_anchors {
        let anchor_hex = pal.anchor.to_hex();
        let r = (cs * 0.10).max(1.5);
        for &coord in &snapshot.anchors {
            if !vp.contains(coord) {
                continue;
            }
            let (ox, oy) = vp.cell_origin(coord);
            let _ = writeln!(
                out,
                r#"<circle cx="{:.2}" cy="{:.2}" r="{r:.2}" fill="{anchor_hex}" opacity="0.65"/>"#,
                ox + cs * 0.5,
                oy + cs * 0.5
            );
        }
    }

    // Tiles.
    for pt in &snapshot.tiles {
        if !vp.contains(pt.coord) {
            continue;
        }
        write_tile_svg(
            &mut out,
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
        let hi_hex = pal.highlight.to_hex();
        let stroke_w = (cs * 0.065).max(1.5);
        for &coord in &snapshot.highlighted {
            if !vp.contains(coord) {
                continue;
            }
            draw_highlight_svg(&mut out, coord, &vp, cs, &hi_hex, stroke_w);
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
    let (tile_fill, shape_fill) = pal.resolve_tile_colors(
        color_mode,
        pt.tile.color(),
        pt.step_index,
        pt.player_id,
        max_step,
    );
    let border: Rgb = if show_age_border {
        pal.age_early
            .lerp(pal.age_late, pt.step_index as f32 / max_step)
    } else if color_mode == RenderColorMode::Qwirkle {
        pal.tile_border
    } else {
        tile_fill.lerp(pal.background, 0.35)
    };
    let border_w = if vp.cell_size < 12 {
        0.5
    } else if show_age_border {
        (cs * 0.06).max(1.5)
    } else {
        (cs * 0.03).max(1.0)
    };
    let _ = writeln!(
        out,
        r#"<rect x="{:.2}" y="{:.2}" width="{size:.2}" height="{size:.2}" rx="{rx:.2}" fill="{}" stroke="{}" stroke-width="{border_w:.2}"/>"#,
        ox + pad,
        oy + pad,
        tile_fill.to_hex(),
        border.to_hex()
    );

    let fill = shape_fill.to_hex();
    write_shape_svg(out, pt.tile.shape(), ox + pad, oy + pad, size, &fill);
}

fn write_shape_svg(out: &mut String, shape: Shape, x: f32, y: f32, size: f32, fill: &str) {
    match shape_geometry(shape) {
        ShapeGeometry::Circle { cx, cy, r } => {
            let _ = writeln!(
                out,
                r#"<circle cx="{:.2}" cy="{:.2}" r="{:.2}" fill="{fill}"/>"#,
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
                r#"<polygon points="{}" fill="{fill}"/>"#,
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
                r#"<circle cx="{:.2}" cy="{:.2}" r="{:.2}" fill="{fill}"/>"#,
                x + 0.5 * size,
                y + 0.5 * size,
                center_r * size
            );
            for (lx, ly) in clover_lobes(lobe_offset) {
                let _ = writeln!(
                    out,
                    r#"<circle cx="{:.2}" cy="{:.2}" r="{:.2}" fill="{fill}"/>"#,
                    x + lx * size,
                    y + ly * size,
                    lobe_r * size
                );
            }
        }
    }
}

fn draw_highlight_svg(
    out: &mut String,
    coord: Coord,
    vp: &Viewport,
    cs: f32,
    color: &str,
    stroke_w: f32,
) {
    let (ox, oy) = vp.cell_origin(coord);
    let pad = cs * 0.04;
    let size = cs - pad * 2.0;
    let rx = cs * 0.16;
    let _ = writeln!(
        out,
        r#"<rect x="{:.2}" y="{:.2}" width="{size:.2}" height="{size:.2}" rx="{rx:.2}" fill="none" stroke="{color}" stroke-width="{stroke_w:.2}"/>"#,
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

// Keep Color import used cleanly for future color legend helpers.
const _COLOR_COUNT: usize = Color::ALL.len();
