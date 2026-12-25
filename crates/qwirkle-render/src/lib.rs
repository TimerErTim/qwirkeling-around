//! SVG and PNG renderers plus frame-exporting observers for Qwirkle and WFC snapshots.

pub mod geometry;
pub mod observer;
pub mod options;
pub mod palette;
pub mod raster;
pub mod svg;

pub use observer::{FrameExportObserver, render_trace_frames};
pub use options::{CameraMode, FrameFormat, RenderOptions};
pub use palette::{Palette, RenderColorMode, Rgb, Theme};
pub use raster::{render_png_pixmap, write_png};
pub use svg::{render_svg, write_svg};

use thiserror::Error;

#[derive(Error, Debug)]
pub enum RenderError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid canvas dimensions: {width}x{height}")]
    InvalidDimensions { width: u32, height: u32 },
    #[error("failed to allocate or encode PNG pixmap: {0}")]
    Png(String),
}
