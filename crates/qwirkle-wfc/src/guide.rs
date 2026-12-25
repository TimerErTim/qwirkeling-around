//! Pluggable state-weighting trait for WFC (future hook for ANN-guided WFC and MCTS).

use qwirkle_core::{Axis, Coord};

use crate::grid::WfcGrid;

/// Provides unmasked nonnegative weights for the 37 cell states (`0..36` = tiles, `36` = empty).
///
/// The WFC generator always applies the hard domain bitmask before normalizing/sampling,
/// guaranteeing 100% legal outputs regardless of guide quality.
pub trait CollapseGuide {
    fn state_weights(&self, grid: &WfcGrid, coord: Coord) -> [f64; 37];

    /// Optional fast-path when all 36 tiles share equal weight `1.0` and `Empty` has weight `w`.
    fn uniform_empty_weight(&self) -> Option<f64> {
        None
    }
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

    fn uniform_empty_weight(&self) -> Option<f64> {
        if self.tile_weights.iter().all(|&w| (w - 1.0).abs() == 0.0) {
            Some(self.empty_weight)
        } else {
            None
        }
    }
}

/// Heuristic guide that rewards extending orthogonal runs and completing 6-tile Qwirkles.
#[derive(Clone, Debug)]
pub struct AffinityGuide {
    pub empty_weight: f64,
    pub line_bonus: f64,
    pub qwirkle_bonus: f64,
}

impl Default for AffinityGuide {
    fn default() -> Self {
        Self {
            empty_weight: 2.5,
            line_bonus: 2.5,
            qwirkle_bonus: 12.0,
        }
    }
}

impl AffinityGuide {
    pub fn new(empty_weight: f64, line_bonus: f64, qwirkle_bonus: f64) -> Self {
        Self {
            empty_weight: empty_weight.max(0.0),
            line_bonus: line_bonus.max(0.0),
            qwirkle_bonus: qwirkle_bonus.max(0.0),
        }
    }

    fn adjacent_run_len(grid: &WfcGrid, coord: Coord, axis: Axis) -> usize {
        let mut total = 0usize;
        for dir in [-1i32, 1i32] {
            let mut step = 1i32;
            while {
                let p = coord.offset(axis, dir * step);
                grid.in_bounds(p) && !grid.get(p).allows_empty()
            } {
                total += 1;
                step += 1;
            }
        }
        total
    }
}

impl CollapseGuide for AffinityGuide {
    fn state_weights(&self, grid: &WfcGrid, coord: Coord) -> [f64; 37] {
        let h_len = Self::adjacent_run_len(grid, coord, Axis::Horizontal);
        let v_len = Self::adjacent_run_len(grid, coord, Axis::Vertical);

        let (tile_w, empty_w) = if h_len == 5 || v_len == 5 {
            (
                1.0 + self.line_bonus * (h_len + v_len) as f64 + self.qwirkle_bonus,
                self.empty_weight * 0.25,
            )
        } else if h_len > 0 || v_len > 0 {
            (
                1.0 + self.line_bonus * (h_len + v_len) as f64,
                self.empty_weight,
            )
        } else {
            (1.0, self.empty_weight)
        };

        let mut weights = [tile_w; 37];
        weights[36] = empty_w;
        weights
    }
}
