//! Rendering configuration, camera framing (including smooth-follow), and output formats.

use qwirkle_core::{BoardSnapshot, Bounds, Coord};
use serde::{Deserialize, Serialize};

use crate::palette::{RenderColorMode, Theme};

/// Controls viewport bounds across snapshots or video frames.
#[derive(Copy, Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum CameraMode {
    #[default]
    FitSnapshot,
    FixedBounds(Bounds),
    /// Smoothly eases zoom-out and pan toward the growing board bounds across video frames.
    SmoothFollow {
        min_span: u32,
        smoothing: f32,
    },
    /// Explicit floating-point viewport (used internally by `SmoothFollow`).
    FloatRect {
        min_x: f32,
        min_y: f32,
        span_x: f32,
        span_y: f32,
        width_px: u32,
        height_px: u32,
    },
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
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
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
    #[serde(default)]
    pub transparent_bg: bool,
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
            transparent_bg: false,
            camera: CameraMode::FitSnapshot,
        }
    }
}

/// Resolved floating-point viewport mapping grid coordinates to canvas pixels.
#[derive(Copy, Clone, PartialEq, Debug)]
pub struct Viewport {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
    pub cell_size: f32,
    pub width_px: u32,
    pub height_px: u32,
}

impl Viewport {
    pub fn from_snapshot(snapshot: &BoardSnapshot, opts: &RenderOptions) -> Self {
        match opts.camera {
            CameraMode::FloatRect {
                min_x,
                min_y,
                span_x,
                span_y,
                width_px,
                height_px,
            } => {
                let sx = span_x.max(1.0);
                let sy = span_y.max(1.0);
                let cell_size = (width_px as f32 / sx).min(height_px as f32 / sy);
                let actual_span_x = width_px as f32 / cell_size;
                let actual_span_y = height_px as f32 / cell_size;
                let cx = min_x + sx * 0.5;
                let cy = min_y + sy * 0.5;
                Self {
                    min_x: cx - actual_span_x * 0.5,
                    min_y: cy - actual_span_y * 0.5,
                    max_x: cx + actual_span_x * 0.5,
                    max_y: cy + actual_span_y * 0.5,
                    cell_size,
                    width_px,
                    height_px,
                }
            }
            CameraMode::FixedBounds(base) => Self::from_bounds(base, opts),
            CameraMode::FitSnapshot | CameraMode::SmoothFollow { .. } => {
                let base = snapshot.bounds.unwrap_or(Bounds::single(Coord::new(0, 0)));
                Self::from_bounds(base, opts)
            }
        }
    }

    fn from_bounds(base: Bounds, opts: &RenderOptions) -> Self {
        let bounds = base.padded(opts.padding_cells.max(0));
        let mut cell_size = opts.cell_size.max(4);
        if let Some(max_dim) = opts.max_dim {
            let max_cells = bounds.width().max(bounds.height()).max(1);
            cell_size = cell_size.min((max_dim / max_cells).max(4));
        }
        let width_px = bounds.width().saturating_mul(cell_size);
        let height_px = bounds.height().saturating_mul(cell_size);
        Self {
            min_x: bounds.min_x as f32,
            min_y: bounds.min_y as f32,
            max_x: (bounds.max_x + 1) as f32,
            max_y: (bounds.max_y + 1) as f32,
            cell_size: cell_size as f32,
            width_px,
            height_px,
        }
    }

    pub fn cell_origin(&self, coord: Coord) -> (f32, f32) {
        let x = (coord.x as f32 - self.min_x) * self.cell_size;
        let y = (coord.y as f32 - self.min_y) * self.cell_size;
        (x, y)
    }

    pub fn contains(&self, coord: Coord) -> bool {
        let x = coord.x as f32;
        let y = coord.y as f32;
        x + 1.0 >= self.min_x && x <= self.max_x && y + 1.0 >= self.min_y && y <= self.max_y
    }

    pub fn visible_grid_range(&self) -> (i32, i32, i32, i32) {
        (
            self.min_x.floor() as i32,
            self.max_x.ceil() as i32,
            self.min_y.floor() as i32,
            self.max_y.ceil() as i32,
        )
    }
}
