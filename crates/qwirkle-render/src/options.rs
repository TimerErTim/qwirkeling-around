//! Rendering configuration, camera framing, and output frame formats.

use qwirkle_core::{BoardSnapshot, Bounds, Coord};
use serde::{Deserialize, Serialize};

use crate::palette::{RenderColorMode, Theme};

/// Controls viewport bounds across snapshots or video frames.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum CameraMode {
    #[default]
    FitSnapshot,
    FixedBounds(Bounds),
}

/// Output image format for frame sequences.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrameFormat {
    #[default]
    Png,
    Svg,
    Both,
}

/// Shared rendering parameters for both SVG and PNG backends.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
pub struct RenderOptions {
    pub cell_size: u32,
    pub padding_cells: i32,
    pub theme: Theme,
    pub color_mode: RenderColorMode,
    pub max_dim: Option<u32>,
    pub show_grid: bool,
    pub show_anchors: bool,
    pub show_highlights: bool,
    pub show_wfc_domains: bool,
    pub show_age_border: bool,
    pub camera: CameraMode,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            cell_size: 48,
            padding_cells: 1,
            theme: Theme::Dark,
            color_mode: RenderColorMode::Qwirkle,
            max_dim: None,
            show_grid: true,
            show_anchors: false,
            show_highlights: true,
            show_wfc_domains: true,
            show_age_border: false,
            camera: CameraMode::FitSnapshot,
        }
    }
}

/// Resolved integer canvas bounds and pixel dimensions.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct Viewport {
    pub bounds: Bounds,
    pub cell_size: u32,
    pub width_px: u32,
    pub height_px: u32,
}

impl Viewport {
    pub fn from_snapshot(snapshot: &BoardSnapshot, opts: &RenderOptions) -> Self {
        let base = match opts.camera {
            CameraMode::FixedBounds(b) => b,
            CameraMode::FitSnapshot => snapshot.bounds.unwrap_or(Bounds::single(Coord::new(0, 0))),
        };
        let bounds = base.padded(opts.padding_cells.max(0));
        let mut cell_size = opts.cell_size.max(4);
        if let Some(max_dim) = opts.max_dim {
            let max_cells = bounds.width().max(bounds.height()).max(1);
            cell_size = cell_size.min((max_dim / max_cells).max(4));
        }
        let width_px = bounds.width().saturating_mul(cell_size);
        let height_px = bounds.height().saturating_mul(cell_size);
        Self {
            bounds,
            cell_size,
            width_px,
            height_px,
        }
    }

    pub fn cell_origin(&self, coord: Coord) -> (f32, f32) {
        let x = (coord.x - self.bounds.min_x) as f32 * self.cell_size as f32;
        let y = (coord.y - self.bounds.min_y) as f32 * self.cell_size as f32;
        (x, y)
    }

    pub fn contains(&self, coord: Coord) -> bool {
        coord.x >= self.bounds.min_x
            && coord.x <= self.bounds.max_x
            && coord.y >= self.bounds.min_y
            && coord.y <= self.bounds.max_y
    }
}
