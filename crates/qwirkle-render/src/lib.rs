//! SVG and PNG renderers, studio visual modes, smooth-follow camera, wipe transitions,
//! comparison sheets, and publication-grade SVG telemetry charts.

pub mod chart;
pub mod compare;
pub mod geometry;
pub mod observer;
pub mod options;
pub mod palette;
pub mod raster;
pub mod svg;
pub mod wipe;

pub use chart::{
    ChartMetric, ChartSeries, load_csv_series, render_line_chart_svg, write_line_chart_svg,
};
pub use compare::render_comparison_png;
pub use observer::{FrameExportObserver, render_trace_frames};
pub use options::{CameraMode, FrameFormat, RenderOptions};
pub use palette::{Palette, RenderColorMode, Rgb, Theme};
pub use raster::{render_png_pixmap, write_png};
pub use svg::{render_svg, write_svg};
pub use wipe::render_mode_wipe_frames;

use thiserror::Error;

#[derive(Error, Debug)]
pub enum RenderError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid canvas dimensions: {width}x{height}")]
    InvalidDimensions { width: u32, height: u32 },
    #[error("failed to allocate or encode PNG pixmap: {0}")]
    Png(String),
    #[error("invalid chart data: {0}")]
    Chart(String),
}
