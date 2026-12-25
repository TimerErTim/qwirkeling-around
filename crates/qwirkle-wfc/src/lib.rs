//! Wave Function Collapse (WFC) generator for Qwirkle grids with sound line propagation,
//! pluggable collapse guides, bounded backtracking, and pull/push observability.

pub mod generator;
pub mod grid;
pub mod guide;

pub use generator::{Contradiction, WfcConfig, WfcGenerator, WfcSelectionMode, propagate};
pub use grid::WfcGrid;
pub use guide::{AffinityGuide, CollapseGuide, UniformGuide};
