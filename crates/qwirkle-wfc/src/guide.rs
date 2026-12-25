//! Pluggable state-weighting trait for WFC (future hook for ANN-guided WFC and MCTS).

use qwirkle_core::Coord;

use crate::grid::WfcGrid;

/// Provides unmasked nonnegative weights for the 37 cell states (`0..36` = tiles, `36` = empty).
///
/// The WFC generator always applies the hard domain bitmask before normalizing/sampling,
/// guaranteeing 100% legal outputs regardless of guide quality.
pub trait CollapseGuide {
    fn state_weights(&self, grid: &WfcGrid, coord: Coord) -> [f64; 37];
}

/// Static independent weights for each tile plus `Empty`.
#[derive(Clone, Debug)]
pub struct UniformGuide {
    pub tile_weights: [f64; 36],
    pub empty_weight: f64,
}

impl Default for UniformGuide {
    fn default() -> Self {
        Self::with_empty_weight(6.0)
    }
}

impl UniformGuide {
    pub fn with_empty_weight(empty_weight: f64) -> Self {
        Self {
            tile_weights: [1.0; 36],
            empty_weight: empty_weight.max(0.0),
        }
    }
}

impl CollapseGuide for UniformGuide {
    fn state_weights(&self, _grid: &WfcGrid, _coord: Coord) -> [f64; 37] {
        let mut weights = [0.0; 37];
        weights[..36].copy_from_slice(&self.tile_weights);
        weights[36] = self.empty_weight;
        weights
    }
}
