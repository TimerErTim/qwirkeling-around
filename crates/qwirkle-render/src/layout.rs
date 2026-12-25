//! Shared tile, pip, capsule, and highlight layout math for SVG and PNG renderers.

use qwirkle_core::{Coord, HighlightKind};

use crate::options::Viewport;
use crate::palette::{Palette, Rgb};

/// Geometry metrics for drawing a single tile cell at `cell_size`.
#[derive(Copy, Clone, Debug)]
pub struct TileMetrics {
    pub pad: f32,
    pub size: f32,
    pub rx: f32,
    pub shadow_off: f32,
    pub border_w: f32,
    pub bevel_inset: f32,
    pub bevel_w: f32,
    pub relief_off: f32,
}

impl TileMetrics {
    pub fn for_cell_size(cs: f32, show_age_border: bool) -> Self {
        let pad = if cs < 12.0 { cs * 0.03 } else { cs * 0.08 };
        let size = (cs - pad * 2.0).max(1.0);
        let rx = if cs < 12.0 { 0.0 } else { cs * 0.04 };
        let shadow_off = (cs * 0.08).clamp(2.0, 5.0);
        let border_w = if cs < 12.0 {
            0.6
        } else if show_age_border {
            (cs * 0.075).clamp(1.8, 3.6)
        } else {
            (cs * 0.06).clamp(1.5, 3.0)
        };
        let bevel_inset = (border_w * 0.85).max(1.5);
        let bevel_w = (cs * 0.032).clamp(1.0, 2.0);
        let relief_off = (cs * 0.03).clamp(1.2, 2.2);
        Self {
            pad,
            size,
            rx,
            shadow_off,
            border_w,
            bevel_inset,
            bevel_w,
            relief_off,
        }
    }
}

/// Grid metrics for the 6x6 WFC superposition pip matrix inside a cell.
#[derive(Copy, Clone, Debug)]
pub struct PipMetrics {
    pub inset: f32,
    pub step: f32,
    pub pip: f32,
    pub pip_off: f32,
}

impl PipMetrics {
    pub fn for_cell_size(cs: f32) -> Self {
        let inset = cs * 0.14;
        let span = (cs - inset * 2.0).max(1.0);
        let step = span / 6.0;
        let pip = (step * 0.68).max(1.2);
        let pip_off = (step - pip) * 0.5;
        Self {
            inset,
            step,
            pip,
            pip_off,
        }
    }

    pub fn pip_pos(self, ox: f32, oy: f32, color_u8: u8, shape_u8: u8) -> (f32, f32) {
        let px = ox + self.inset + shape_u8 as f32 * self.step + self.pip_off;
        let py = oy + self.inset + color_u8 as f32 * self.step + self.pip_off;
        (px, py)
    }
}

/// Positioned symbol slot inside a constrained WFC superposition cell.
#[derive(Copy, Clone, Debug)]
pub struct ConstrainedSlot {
    pub x: f32,
    pub y: f32,
    pub box_size: f32,
    pub step: f32,
}

/// Adaptive packed grid layout for legal Qwirkle shape symbols inside a constrained WFC cell.
#[derive(Copy, Clone, Debug)]
pub struct ConstrainedGridLayout {
    cs: f32,
    count: usize,
    cols: usize,
    rows: usize,
    pub step: f32,
    box_size: f32,
}

impl ConstrainedGridLayout {
    pub fn for_cell(cs: f32, count: usize) -> Self {
        let count = count.max(1);
        let inset = cs * 0.11;
        let span = (cs - inset * 2.0).max(1.0);
        let cols = (count as f32).sqrt().ceil().max(1.0) as usize;
        let rows = count.div_ceil(cols).max(1);
        let step = span / (cols.max(rows) as f32);
        let box_size = (step * 1.16).min(cs * 0.68);
        Self {
            cs,
            count,
            cols,
            rows,
            step,
            box_size,
        }
    }

    fn center_of(&self, ox: f32, oy: f32, index: usize) -> (f32, f32) {
        let row = index / self.cols;
        let col = index % self.cols;
        let row_len = if row + 1 == self.rows {
            self.count - row * self.cols
        } else {
            self.cols
        };
        let row_w = row_len as f32 * self.step;
        let grid_h = self.rows as f32 * self.step;
        let cx = ox + self.cs * 0.5 - row_w * 0.5 + (col as f32 + 0.5) * self.step;
        let cy = oy + self.cs * 0.5 - grid_h * 0.5 + (row as f32 + 0.5) * self.step;
        (cx, cy)
    }

    pub fn slot(&self, ox: f32, oy: f32, index: usize) -> ConstrainedSlot {
        let (cx, cy) = self.center_of(ox, oy, index);
        ConstrainedSlot {
            x: cx - self.box_size * 0.5,
            y: cy - self.box_size * 0.5,
            box_size: self.box_size,
            step: self.step,
        }
    }

    pub fn pip_rect(&self, ox: f32, oy: f32, index: usize) -> (f32, f32, f32) {
        let (cx, cy) = self.center_of(ox, oy, index);
        let pip = (self.step * 0.72).max(1.0);
        (cx - pip * 0.5, cy - pip * 0.5, pip)
    }
}

/// Bounding pixel rect `(x, y, width, height)` enclosing a completed Qwirkle line.
pub fn line_capsule_rect(line: &[Coord], vp: &Viewport) -> Option<(f32, f32, f32, f32)> {
    let &first = line.first()?;
    let cs = vp.cell_size;
    let pad = cs * 0.02;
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
    Some((ox + pad, oy + pad, w, h))
}

/// Maps a semantic [`HighlightKind`] to its palette accent color.
pub fn highlight_color(pal: Palette, kind: HighlightKind) -> Rgb {
    match kind {
        HighlightKind::TilePlaced => pal.highlight,
        HighlightKind::SealedEmpty => pal.anchor,
        HighlightKind::Contradiction => pal.contradiction,
    }
}
