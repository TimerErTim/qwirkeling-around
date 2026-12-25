//! WFC propagation, entropy-driven collapse, bounded backtracking, and pull/push generator.

use std::collections::VecDeque;

use qwirkle_core::{
    Axis, BoardSnapshot, CellDomainDelta, Coord, GenerationEvent, HighlightKind, Observer,
    PlacedTile, RunStatus, TileMask, WfcOutcome, allowed_tiles_for_line,
};
use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use serde_json::json;
use thiserror::Error;

use crate::grid::WfcGrid;
use crate::guide::{AffinityGuide, CollapseGuide, UniformGuide};

const MAX_BACKTRACK_STACK: usize = 256;
const RESTART_SALT: u64 = 0x9E37_79B9_7F4A_7C15;

/// Cell selection heuristic for WFC collapse steps.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WfcSelectionMode {
    /// Choose the lowest-entropy uncollapsed cell anywhere on the grid.
    #[default]
    GlobalMinEntropy,
    /// Prefer lowest-entropy uncollapsed cells orthogonally adjacent to a collapsed tile.
    FrontierMinEntropy,
}

/// Configuration for [`WfcGenerator`].
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct WfcConfig {
    pub width: usize,
    pub height: usize,
    pub seed: u64,
    pub empty_weight: f64,
    pub selection_mode: WfcSelectionMode,
    pub max_backtracks: usize,
    pub max_restarts: usize,
    pub max_steps: Option<usize>,
    /// When using `FrontierMinEntropy`, collapse remaining uncollapsed cells to `Empty`
    /// once the connected island seals itself off.
    pub stop_when_frontier_empty: bool,
}

impl Default for WfcConfig {
    fn default() -> Self {
        Self {
            width: 16,
            height: 16,
            seed: 42,
            empty_weight: 6.0,
            selection_mode: WfcSelectionMode::GlobalMinEntropy,
            max_backtracks: 64,
            max_restarts: 8,
            max_steps: None,
            stop_when_frontier_empty: false,
        }
    }
}

/// Returned when constraint propagation reaches an empty domain or illegal committed run.
#[derive(Error, Debug, Copy, Clone, Eq, PartialEq)]
#[error("WFC contradiction at ({}, {})", coord.x, coord.y)]
pub struct Contradiction {
    pub coord: Coord,
}

/// Propagates Qwirkle line constraints from `initial` coordinates until a fixed point.
///
/// Returns the deduplicated list of coordinates whose masks changed during propagation.
/// Soundness invariant: only cells with `!allows_empty()` are treated as committed run members.
/// Boundary cells adjacent to committed runs never have `EMPTY_BIT` removed; only incompatible
/// tile bits are pruned.
pub fn propagate(grid: &mut WfcGrid, initial: &[Coord]) -> Result<Vec<Coord>, Contradiction> {
    let total = grid.total_cells();
    let mut queue = VecDeque::with_capacity(initial.len().max(16));
    let mut in_queue = vec![false; total];
    let mut touched = vec![false; total];
    let mut changed_coords = Vec::new();

    for &c in initial {
        if grid.in_bounds(c) {
            let idx = grid.index_of(c);
            if !in_queue[idx] {
                in_queue[idx] = true;
                queue.push_back(c);
            }
        }
    }

    let mut run_collapsed = Vec::with_capacity(7);
    let mut bridge_collapsed = Vec::with_capacity(7);

    while let Some(c) = queue.pop_front() {
        let c_idx = grid.index_of(c);
        in_queue[c_idx] = false;

        let c_mask = grid.get(c);
        if c_mask.is_empty() {
            return Err(Contradiction { coord: c });
        }
        if c_mask.allows_empty() {
            continue;
        }

        for axis in Axis::ALL {
            let mut start_delta = 0i32;
            while {
                let p = c.offset(axis, start_delta - 1);
                grid.in_bounds(p) && !grid.get(p).allows_empty()
            } {
                start_delta -= 1;
            }
            let mut end_delta = 0i32;
            while {
                let p = c.offset(axis, end_delta + 1);
                grid.in_bounds(p) && !grid.get(p).allows_empty()
            } {
                end_delta += 1;
            }

            let run_len = (end_delta - start_delta + 1) as usize;
            if run_len > 6 {
                return Err(Contradiction { coord: c });
            }

            run_collapsed.clear();
            for d in start_delta..=end_delta {
                let p = c.offset(axis, d);
                if let Some(tile) = grid.get(p).single_tile() {
                    run_collapsed.push(tile);
                }
            }

            let Some(run_allowed) = allowed_tiles_for_line(&run_collapsed) else {
                return Err(Contradiction { coord: c });
            };
            let uncollapsed_in_r = run_len - run_collapsed.len();
            if uncollapsed_in_r as u32 > run_allowed.count_tiles() {
                return Err(Contradiction { coord: c });
            }

            // Narrow every uncollapsed committed cell inside the run.
            for d in start_delta..=end_delta {
                let p = c.offset(axis, d);
                let old = grid.get(p);
                if old.is_collapsed() {
                    continue;
                }
                let new_mask = TileMask(old.0 & run_allowed.0);
                if new_mask.is_empty() {
                    return Err(Contradiction { coord: p });
                }
                if new_mask != old {
                    grid.set(p, new_mask);
                    let idx = grid.index_of(p);
                    if !touched[idx] {
                        touched[idx] = true;
                        changed_coords.push(p);
                    }
                    if !in_queue[idx] {
                        in_queue[idx] = true;
                        queue.push_back(p);
                    }
                }
            }

            // Narrow the two immediate boundary cells (keeping EMPTY_BIT intact).
            for (boundary_delta, step_dir) in [(start_delta - 1, -1i32), (end_delta + 1, 1i32)] {
                let b = c.offset(axis, boundary_delta);
                if !grid.in_bounds(b) {
                    continue;
                }
                let old_b = grid.get(b);
                if old_b.is_collapsed_empty() {
                    continue;
                }

                // Scan any committed non-empty run immediately beyond `b`.
                bridge_collapsed.clear();
                bridge_collapsed.extend_from_slice(&run_collapsed);
                let mut far_len = 0usize;
                let mut far_uncollapsed = 0usize;
                let mut far_pos = boundary_delta + step_dir;
                while {
                    let p = c.offset(axis, far_pos);
                    grid.in_bounds(p) && !grid.get(p).allows_empty()
                } {
                    let p = c.offset(axis, far_pos);
                    far_len += 1;
                    if let Some(tile) = grid.get(p).single_tile() {
                        bridge_collapsed.push(tile);
                    } else {
                        far_uncollapsed += 1;
                    }
                    far_pos += step_dir;
                }

                let combined_len = run_len + 1 + far_len;
                let bridge_allowed = if combined_len > 6 {
                    TileMask::NONE
                } else {
                    match allowed_tiles_for_line(&bridge_collapsed) {
                        None => TileMask::NONE,
                        Some(allowed) => {
                            let need = (uncollapsed_in_r + far_uncollapsed + 1) as u32;
                            if need > allowed.count_tiles() {
                                TileMask::NONE
                            } else {
                                allowed
                            }
                        }
                    }
                };

                let new_b =
                    TileMask((old_b.0 & TileMask::EMPTY_BIT) | (old_b.0 & bridge_allowed.0));
                if new_b.is_empty() {
                    return Err(Contradiction { coord: b });
                }
                if new_b != old_b {
                    grid.set(b, new_b);
                    let idx = grid.index_of(b);
                    if !touched[idx] {
                        touched[idx] = true;
                        changed_coords.push(b);
                    }
                    if !in_queue[idx] {
                        in_queue[idx] = true;
                        queue.push_back(b);
                    }
                }
            }
        }
    }

    Ok(changed_coords)
}

enum NextSelection {
    Cell(Coord, f64, u32),
    SealRemainingEmpty,
    Done,
}

#[derive(Clone)]
struct Checkpoint {
    cells: Vec<TileMask>,
    placed_len: usize,
    coord: Coord,
    remaining_mask: TileMask,
}

/// Wave Function Collapse generator supporting pull (`step`/`snapshot`) and push (`Observer`) APIs.
pub struct WfcGenerator<G: CollapseGuide> {
    config: WfcConfig,
    guide: G,
    grid: WfcGrid,
    rng: ChaCha8Rng,
    placed: Vec<PlacedTile>,
    backtrack_stack: VecDeque<Checkpoint>,
    step_index: usize,
    backtrack_count: usize,
    total_backtracks: usize,
    restart_count: usize,
    finished: bool,
    status: RunStatus,
    last_highlighted: Vec<Coord>,
    last_highlight_kind: HighlightKind,
    last_propagated: Vec<Coord>,
    last_completed_qwirkles: Vec<Vec<Coord>>,
}

impl WfcGenerator<UniformGuide> {
    pub fn uniform(config: WfcConfig) -> Self {
        let guide = UniformGuide::with_empty_weight(config.empty_weight);
        Self::new(config, guide)
    }
}

impl WfcGenerator<AffinityGuide> {
    pub fn affinity(config: WfcConfig, line_bonus: f64) -> Self {
        let guide = AffinityGuide::new(config.empty_weight, line_bonus, 12.0);
        Self::new(config, guide)
    }
}

impl<G: CollapseGuide> WfcGenerator<G> {
    pub fn new(config: WfcConfig, guide: G) -> Self {
        let grid = WfcGrid::new(config.width, config.height);
        let rng = ChaCha8Rng::seed_from_u64(config.seed);
        Self {
            config,
            guide,
            grid,
            rng,
            placed: Vec::new(),
            backtrack_stack: VecDeque::new(),
            step_index: 0,
            backtrack_count: 0,
            total_backtracks: 0,
            restart_count: 0,
            finished: false,
            status: RunStatus::Completed,
            last_highlighted: Vec::new(),
            last_highlight_kind: HighlightKind::TilePlaced,
            last_propagated: Vec::new(),
            last_completed_qwirkles: Vec::new(),
        }
    }

    pub fn config(&self) -> &WfcConfig {
        &self.config
    }

    pub fn grid(&self) -> &WfcGrid {
        &self.grid
    }

    pub fn placed(&self) -> &[PlacedTile] {
        &self.placed
    }

    pub fn step_index(&self) -> usize {
        self.step_index
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn status(&self) -> &RunStatus {
        &self.status
    }

    pub fn total_backtracks(&self) -> usize {
        self.total_backtracks
    }

    pub fn restart_count(&self) -> usize {
        self.restart_count
    }

    /// Performs one WFC collapse step (or backtrack/restart on contradiction).
    pub fn step(&mut self) -> Option<GenerationEvent> {
        if self.finished {
            return None;
        }
        if let Some(max) = self.config.max_steps
            && self.step_index >= max
        {
            self.finished = true;
            self.status = RunStatus::MaxStepsReached;
            return None;
        }

        // Seed the center cell with a tile when starting in frontier mode so an island always grows.
        let force_tile_seed = self.config.selection_mode == WfcSelectionMode::FrontierMinEntropy
            && self.placed.is_empty()
            && self.grid.collapsed_count() == 0;

        let (coord, entropy_before, candidates_before) = if force_tile_seed {
            let center = Coord::new(
                (self.grid.width() / 2) as i32,
                (self.grid.height() / 2) as i32,
            );
            let mask = self.grid.get(center).without_empty();
            let weights = self.guide.state_weights(&self.grid, center);
            (center, shannon_entropy(mask, &weights), mask.count_states())
        } else {
            match self.select_next_cell() {
                NextSelection::Cell(c, e, n) => (c, e, n),
                NextSelection::SealRemainingEmpty => return self.seal_remaining_empty(),
                NextSelection::Done => {
                    self.finished = true;
                    self.status = RunStatus::Completed;
                    return None;
                }
            }
        };

        let full_mask = self.grid.get(coord);
        let sample_mask = if force_tile_seed {
            full_mask.without_empty()
        } else {
            full_mask
        };
        let weights = self.guide.state_weights(&self.grid, coord);
        let chosen_bit = sample_masked_bit(sample_mask, &weights, &mut self.rng);
        let chosen_mask = TileMask(chosen_bit);
        let remaining_mask = TileMask(full_mask.0 & !chosen_bit);
        let pre_step_cells = self.grid.cells().to_vec();

        // Save checkpoint before mutating grid (skip when backtracking is disabled).
        if self.config.max_backtracks > 0 {
            if self.backtrack_stack.len() >= MAX_BACKTRACK_STACK {
                self.backtrack_stack.pop_front();
            }
            self.backtrack_stack.push_back(Checkpoint {
                cells: pre_step_cells.clone(),
                placed_len: self.placed.len(),
                coord,
                remaining_mask,
            });
        }

        self.grid.set(coord, chosen_mask);
        match propagate(&mut self.grid, &[coord]) {
            Ok(prop_coords) => {
                let outcome = if chosen_bit == TileMask::EMPTY_BIT {
                    self.last_highlight_kind = HighlightKind::SealedEmpty;
                    WfcOutcome::CollapsedEmpty
                } else {
                    self.last_highlight_kind = HighlightKind::TilePlaced;
                    let tile = chosen_mask
                        .single_tile()
                        .expect("chosen bit must represent a valid tile");
                    self.placed.push(PlacedTile {
                        coord,
                        tile,
                        step_index: self.step_index,
                        player_id: None,
                    });
                    WfcOutcome::CollapsedTile { tile }
                };

                let mut domain_deltas = Vec::with_capacity(prop_coords.len() + 1);
                if full_mask != chosen_mask {
                    domain_deltas.push(CellDomainDelta {
                        coord,
                        before_mask: full_mask.0,
                        after_mask: chosen_mask.0,
                    });
                }
                self.last_propagated.clear();
                for p in prop_coords {
                    let idx = self.grid.index_of(p);
                    let before = pre_step_cells[idx].0;
                    let after = self.grid.cells()[idx].0;
                    if before != after {
                        domain_deltas.push(CellDomainDelta {
                            coord: p,
                            before_mask: before,
                            after_mask: after,
                        });
                        if p != coord {
                            self.last_propagated.push(p);
                        }
                    }
                }
                let completed_qwirkles = if chosen_bit != TileMask::EMPTY_BIT {
                    self.detect_completed_qwirkles(coord)
                } else {
                    Vec::new()
                };
                self.last_completed_qwirkles = completed_qwirkles.clone();
                self.last_highlighted.clear();
                self.last_highlighted.push(coord);

                let event = GenerationEvent::WfcStep {
                    step_index: self.step_index,
                    coord,
                    outcome,
                    entropy_before,
                    candidates_before,
                    propagated_cells: self.last_propagated.len(),
                    collapsed_count: self.grid.collapsed_count(),
                    total_cells: self.grid.total_cells(),
                    domain_deltas,
                    completed_qwirkles,
                };
                self.step_index += 1;
                Some(event)
            }
            Err(_) => Some(self.handle_contradiction(
                coord,
                entropy_before,
                candidates_before,
                &pre_step_cells,
            )),
        }
    }

    fn seal_remaining_empty(&mut self) -> Option<GenerationEvent> {
        let mut domain_deltas = Vec::new();
        let mut sealed_coords = Vec::new();
        for idx in 0..self.grid.total_cells() {
            let before = self.grid.cells()[idx];
            if !before.is_collapsed() {
                let coord = self.grid.coord_of(idx);
                self.grid.set(coord, TileMask::EMPTY_ONLY);
                domain_deltas.push(CellDomainDelta {
                    coord,
                    before_mask: before.0,
                    after_mask: TileMask::EMPTY_ONLY.0,
                });
                sealed_coords.push(coord);
            }
        }
        self.finished = true;
        self.status = RunStatus::Completed;
        let &first_coord = sealed_coords.first()?;
        self.last_highlight_kind = HighlightKind::SealedEmpty;
        self.last_highlighted.clear();
        self.last_highlighted.push(first_coord);
        self.last_propagated = sealed_coords[1..].to_vec();
        self.last_completed_qwirkles.clear();

        let event = GenerationEvent::WfcStep {
            step_index: self.step_index,
            coord: first_coord,
            outcome: WfcOutcome::CollapsedEmpty,
            entropy_before: 0.0,
            candidates_before: 0,
            propagated_cells: self.last_propagated.len(),
            collapsed_count: self.grid.collapsed_count(),
            total_cells: self.grid.total_cells(),
            domain_deltas,
            completed_qwirkles: Vec::new(),
        };
        self.step_index += 1;
        Some(event)
    }

    fn select_next_cell(&mut self) -> NextSelection {
        let mut best: Option<(f64, Coord, f64, u32)> = None;
        let use_frontier = self.config.selection_mode == WfcSelectionMode::FrontierMinEntropy;
        let uniform_empty = self.guide.uniform_empty_weight();

        if use_frontier {
            let mut found_frontier = false;
            for idx in 0..self.grid.total_cells() {
                let mask = self.grid.cells()[idx];
                if mask.is_collapsed() {
                    continue;
                }
                let coord = self.grid.coord_of(idx);
                if !self.is_adjacent_to_tile(coord) {
                    continue;
                }
                found_frontier = true;
                let entropy = if let Some(w_e) = uniform_empty {
                    fast_uniform_entropy(mask, w_e)
                } else {
                    let weights = self.guide.state_weights(&self.grid, coord);
                    shannon_entropy(mask, &weights)
                };
                let jitter = self.rng.random::<f64>() * 1e-6;
                let key = entropy + jitter;
                if best.is_none_or(|(bk, _, _, _)| key < bk) {
                    best = Some((key, coord, entropy, mask.count_states()));
                }
            }
            if !found_frontier {
                if self.config.stop_when_frontier_empty && !self.placed.is_empty() {
                    return NextSelection::SealRemainingEmpty;
                }
            } else {
                return match best {
                    Some((_, c, e, n)) => NextSelection::Cell(c, e, n),
                    None => NextSelection::Done,
                };
            }
        }

        for idx in 0..self.grid.total_cells() {
            let mask = self.grid.cells()[idx];
            if mask.is_collapsed() {
                continue;
            }
            let coord = self.grid.coord_of(idx);
            let entropy = if let Some(w_e) = uniform_empty {
                fast_uniform_entropy(mask, w_e)
            } else {
                let weights = self.guide.state_weights(&self.grid, coord);
                shannon_entropy(mask, &weights)
            };
            let jitter = self.rng.random::<f64>() * 1e-6;
            let key = entropy + jitter;
            if best.is_none_or(|(bk, _, _, _)| key < bk) {
                best = Some((key, coord, entropy, mask.count_states()));
            }
        }
        match best {
            Some((_, c, e, n)) => NextSelection::Cell(c, e, n),
            None => NextSelection::Done,
        }
    }

    fn is_adjacent_to_tile(&self, coord: Coord) -> bool {
        coord
            .neighbors4()
            .into_iter()
            .any(|nb| self.grid.in_bounds(nb) && self.grid.get(nb).single_tile().is_some())
    }

    fn detect_completed_qwirkles(&self, origin: Coord) -> Vec<Vec<Coord>> {
        let mut out = Vec::new();
        for axis in Axis::ALL {
            let mut lo = 0i32;
            while {
                let p = origin.offset(axis, lo - 1);
                self.grid.in_bounds(p) && self.grid.get(p).single_tile().is_some()
            } {
                lo -= 1;
            }
            let mut hi = 0i32;
            while {
                let p = origin.offset(axis, hi + 1);
                self.grid.in_bounds(p) && self.grid.get(p).single_tile().is_some()
            } {
                hi += 1;
            }
            if hi - lo + 1 == 6 {
                let mut coords = Vec::with_capacity(6);
                for d in lo..=hi {
                    coords.push(origin.offset(axis, d));
                }
                out.push(coords);
            }
        }
        out
    }

    fn handle_contradiction(
        &mut self,
        trigger: Coord,
        entropy_before: f64,
        candidates_before: u32,
        pre_step_cells: &[TileMask],
    ) -> GenerationEvent {
        self.backtrack_count += 1;
        self.total_backtracks += 1;
        let mut last_coord = trigger;
        let mut recovered = false;

        while self.backtrack_count <= self.config.max_backtracks {
            let Some(cp) = self.backtrack_stack.pop_back() else {
                break;
            };
            *self.grid.cells_mut() = cp.cells;
            self.placed.truncate(cp.placed_len);
            last_coord = cp.coord;

            if !cp.remaining_mask.is_empty() {
                self.grid.set(cp.coord, cp.remaining_mask);
                if propagate(&mut self.grid, &[cp.coord]).is_ok() {
                    // If narrowing collapsed the cell into a single tile, record it.
                    if let Some(tile) = self.grid.get(cp.coord).single_tile() {
                        self.placed.push(PlacedTile {
                            coord: cp.coord,
                            tile,
                            step_index: self.step_index,
                            player_id: None,
                        });
                    }
                    recovered = true;
                    break;
                }
            }
            self.backtrack_count += 1;
            self.total_backtracks += 1;
        }

        let mut restarted = false;
        let mut domain_deltas = Vec::new();
        self.last_propagated.clear();
        self.last_completed_qwirkles.clear();

        if !recovered {
            if self.restart_count < self.config.max_restarts {
                self.restart_count += 1;
                self.grid = WfcGrid::new(self.config.width, self.config.height);
                self.placed.clear();
                self.backtrack_stack.clear();
                self.backtrack_count = 0;
                let next_seed = self
                    .config
                    .seed
                    .wrapping_add((self.restart_count as u64).wrapping_mul(RESTART_SALT));
                self.rng = ChaCha8Rng::seed_from_u64(next_seed);
                restarted = true;
            } else {
                self.finished = true;
                self.status = RunStatus::Failed {
                    reason: "WFC exhausted backtracks and restarts".to_string(),
                };
            }
        } else {
            for (idx, (&before, &after)) in pre_step_cells
                .iter()
                .zip(self.grid.cells().iter())
                .enumerate()
            {
                if before != after {
                    let c = self.grid.coord_of(idx);
                    domain_deltas.push(CellDomainDelta {
                        coord: c,
                        before_mask: before.0,
                        after_mask: after.0,
                    });
                    if c != last_coord {
                        self.last_propagated.push(c);
                    }
                }
            }
        }

        let propagated_cells = self.last_propagated.len();
        self.last_highlighted.clear();
        self.last_highlighted.push(last_coord);
        self.last_highlight_kind = HighlightKind::Contradiction;

        let event = GenerationEvent::WfcStep {
            step_index: self.step_index,
            coord: last_coord,
            outcome: WfcOutcome::Contradiction {
                backtrack_count: self.total_backtracks,
                restarted,
            },
            entropy_before,
            candidates_before,
            propagated_cells,
            collapsed_count: self.grid.collapsed_count(),
            total_cells: self.grid.total_cells(),
            domain_deltas,
            completed_qwirkles: Vec::new(),
        };
        self.step_index += 1;
        event
    }

    /// Captures a snapshot including live `cell_domains` for superposition/entropy rendering.
    pub fn snapshot(&self) -> BoardSnapshot {
        let mut tiles = self.placed.clone();
        tiles.sort_by_key(|p| (p.coord.y, p.coord.x, p.step_index));
        BoardSnapshot {
            step_index: self.step_index,
            bounds: Some(self.grid.bounds()),
            tiles,
            anchors: Vec::new(),
            highlighted: self.last_highlighted.clone(),
            highlight_kind: self.last_highlight_kind,
            propagated: self.last_propagated.clone(),
            completed_qwirkles: self.last_completed_qwirkles.clone(),
            cell_domains: Some(self.grid.domain_views()),
            metrics: self.grid.to_board().structural_metrics(),
        }
    }

    /// Runs WFC to completion, emitting events and lazy snapshots to `observer`.
    pub fn run_with_observer<O: Observer + ?Sized>(&mut self, observer: &mut O) {
        let policy = observer.snapshot_policy();
        let start_event = GenerationEvent::RunStarted {
            generator: "qwirkle_wfc".to_string(),
            seed: self.config.seed,
            metadata: json!({
                "width": self.config.width,
                "height": self.config.height,
                "empty_weight": self.config.empty_weight,
                "selection_mode": self.config.selection_mode,
                "max_backtracks": self.config.max_backtracks,
                "max_restarts": self.config.max_restarts,
                "stop_when_frontier_empty": self.config.stop_when_frontier_empty,
            }),
        };
        observer.on_event(&start_event, None);

        while let Some(event) = self.step() {
            let snap = if policy.should_capture(self.step_index, false) {
                Some(self.snapshot())
            } else {
                None
            };
            observer.on_event(&event, snap.as_ref());
        }

        let metrics = self.grid.to_board().structural_metrics();
        let finish_event = GenerationEvent::RunFinished {
            total_steps: self.step_index,
            total_tiles_placed: self.grid.collapsed_tile_count(),
            status: self.status.clone(),
            summary: json!({
                "collapsed_count": self.grid.collapsed_count(),
                "total_cells": self.grid.total_cells(),
                "total_backtracks": self.total_backtracks,
                "restart_count": self.restart_count,
                "qwirkle_count": metrics.qwirkle_count,
                "perimeter": metrics.perimeter,
                "occupied_ratio": metrics.occupied_ratio,
                "compactness": metrics.compactness,
            }),
        };
        let final_snap = if policy.should_capture(self.step_index, true) {
            Some(self.snapshot())
        } else {
            None
        };
        observer.on_event(&finish_event, final_snap.as_ref());
    }
}

fn fast_uniform_entropy(mask: TileMask, empty_weight: f64) -> f64 {
    let k = mask.count_tiles() as f64;
    let w_e = if mask.allows_empty() {
        empty_weight.max(0.0)
    } else {
        0.0
    };
    let sum = k + w_e;
    if sum <= 0.0 {
        return 0.0;
    }
    let e_term = if w_e > 0.0 { w_e * w_e.ln() } else { 0.0 };
    sum.ln() - (e_term / sum)
}

fn shannon_entropy(mask: TileMask, weights: &[f64; 37]) -> f64 {
    let mut sum = 0.0;
    let mut sum_w_log_w = 0.0;
    let mut bits = mask.0 & TileMask::ALL_STATES.0;
    while bits != 0 {
        let idx = bits.trailing_zeros() as usize;
        bits &= bits - 1;
        let w = weights[idx].max(0.0);
        if w > 0.0 {
            sum += w;
            sum_w_log_w += w * w.ln();
        }
    }
    if sum <= 0.0 {
        return 0.0;
    }
    sum.ln() - (sum_w_log_w / sum)
}

fn sample_masked_bit(mask: TileMask, weights: &[f64; 37], rng: &mut ChaCha8Rng) -> u64 {
    let mut bits = mask.0 & TileMask::ALL_STATES.0;
    let mut total_w = 0.0;
    let mut count = 0usize;
    while bits != 0 {
        let idx = bits.trailing_zeros() as usize;
        bits &= bits - 1;
        total_w += weights[idx].max(0.0);
        count += 1;
    }
    if count == 0 {
        return 0;
    }
    if total_w <= 0.0 {
        let pick = rng.random_range(0..count);
        let mut b = mask.0 & TileMask::ALL_STATES.0;
        for _ in 0..pick {
            b &= b - 1;
        }
        return 1u64 << b.trailing_zeros();
    }

    let mut target = rng.random::<f64>() * total_w;
    let mut b = mask.0 & TileMask::ALL_STATES.0;
    let mut last_bit = 0u64;
    while b != 0 {
        let idx = b.trailing_zeros() as usize;
        let bit = 1u64 << idx;
        last_bit = bit;
        b &= b - 1;
        let w = weights[idx].max(0.0);
        if target < w {
            return bit;
        }
        target -= w;
    }
    last_bit
}

#[cfg(test)]
mod tests {
    use super::*;
    use qwirkle_core::{Color, RecordingObserver, Shape, SnapshotPolicy, Tile};

    #[test]
    fn propagation_forces_gap_empty_and_caps_length_six() {
        // Incompatible tiles separated by 1 cell must force the gap to EMPTY_ONLY.
        let mut g = WfcGrid::new(5, 1);
        g.set(
            Coord::new(0, 0),
            TileMask::from_tile(Tile::new(Color::Red, Shape::Circle)),
        );
        g.set(
            Coord::new(2, 0),
            TileMask::from_tile(Tile::new(Color::Blue, Shape::Square)),
        );
        propagate(&mut g, &[Coord::new(0, 0), Coord::new(2, 0)]).unwrap();
        assert_eq!(g.get(Coord::new(1, 0)), TileMask::EMPTY_ONLY);

        // Length-6 line forces both end neighbors to EMPTY_ONLY.
        let mut g6 = WfcGrid::new(8, 1);
        for (i, &shape) in Shape::ALL.iter().enumerate() {
            g6.set(
                Coord::new(i as i32 + 1, 0),
                TileMask::from_tile(Tile::new(Color::Green, shape)),
            );
        }
        propagate(&mut g6, &[Coord::new(1, 0)]).unwrap();
        assert_eq!(g6.get(Coord::new(0, 0)), TileMask::EMPTY_ONLY);
        assert_eq!(g6.get(Coord::new(7, 0)), TileMask::EMPTY_ONLY);

        // Axis lock on 2 tiles restricts uncollapsed boundary to matching attribute only.
        let mut ga = WfcGrid::new(4, 1);
        ga.set(
            Coord::new(0, 0),
            TileMask::from_tile(Tile::new(Color::Red, Shape::Circle)),
        );
        ga.set(
            Coord::new(1, 0),
            TileMask::from_tile(Tile::new(Color::Red, Shape::Square)),
        );
        propagate(&mut ga, &[Coord::new(0, 0), Coord::new(1, 0)]).unwrap();
        let next = ga.get(Coord::new(2, 0));
        assert!(next.allows_empty());
        assert_eq!(next.count_tiles(), 4);
        assert!(next.contains_tile(Tile::new(Color::Red, Shape::Diamond)));
        assert!(!next.contains_tile(Tile::new(Color::Blue, Shape::Circle)));
    }

    #[test]
    fn wfc_produces_legal_deterministic_grids_across_modes() {
        for mode in [
            WfcSelectionMode::GlobalMinEntropy,
            WfcSelectionMode::FrontierMinEntropy,
        ] {
            for stop_frontier in [false, true] {
                if mode == WfcSelectionMode::GlobalMinEntropy && stop_frontier {
                    continue;
                }
                for seed in [1u64, 42, 777] {
                    let cfg = WfcConfig {
                        width: 8,
                        height: 8,
                        seed,
                        empty_weight: 6.0,
                        selection_mode: mode,
                        stop_when_frontier_empty: stop_frontier,
                        ..WfcConfig::default()
                    };
                    let mut g1 = WfcGenerator::uniform(cfg.clone());
                    let mut r1 = RecordingObserver::new(SnapshotPolicy::FinalOnly);
                    g1.run_with_observer(&mut r1);
                    assert_eq!(
                        *g1.status(),
                        RunStatus::Completed,
                        "mode={mode:?} seed={seed}"
                    );
                    assert!(
                        g1.grid().to_board().validate_full_state().is_ok(),
                        "illegal WFC grid for mode={mode:?} seed={seed}"
                    );

                    // Determinism check.
                    let mut g2 = WfcGenerator::uniform(cfg);
                    let mut r2 = RecordingObserver::new(SnapshotPolicy::FinalOnly);
                    g2.run_with_observer(&mut r2);
                    assert_eq!(g1.grid().cells(), g2.grid().cells());
                    assert_eq!(r1.into_trace().records.len(), r2.into_trace().records.len());
                }
            }
        }

        // Medium 16x16 grid check.
        let mut g16 = WfcGenerator::uniform(WfcConfig {
            width: 16,
            height: 16,
            seed: 42,
            ..WfcConfig::default()
        });
        let mut rec = RecordingObserver::new(SnapshotPolicy::FinalOnly);
        g16.run_with_observer(&mut rec);
        assert_eq!(*g16.status(), RunStatus::Completed);
        assert!(g16.grid().to_board().validate_full_state().is_ok());
    }

    #[test]
    fn wfc_low_empty_weight_stress_stays_legal() {
        let mut wfc = WfcGenerator::uniform(WfcConfig {
            width: 8,
            height: 8,
            seed: 13,
            empty_weight: 0.5,
            max_backtracks: 128,
            max_restarts: 16,
            ..WfcConfig::default()
        });
        let mut rec = RecordingObserver::new(SnapshotPolicy::FinalOnly);
        wfc.run_with_observer(&mut rec);
        assert_eq!(*wfc.status(), RunStatus::Completed);
        assert!(wfc.grid().to_board().validate_full_state().is_ok());
    }

    #[test]
    fn fast_uniform_entropy_matches_general_entropy() {
        let masks = [
            TileMask::ALL_STATES,
            TileMask::ALL_TILES,
            TileMask::SAME_COLOR[0].with_empty(),
            TileMask::SAME_SHAPE[3],
            TileMask::EMPTY_ONLY,
            TileMask::from_tile(Tile::new(Color::Blue, Shape::Diamond)),
        ];
        for empty_weight in [0.0, 0.5, 2.5, 6.0] {
            let guide = UniformGuide::with_empty_weight(empty_weight);
            let grid = WfcGrid::new(1, 1);
            let weights = guide.state_weights(&grid, Coord::new(0, 0));
            for mask in masks {
                let fast = fast_uniform_entropy(mask, empty_weight);
                let full = shannon_entropy(mask, &weights);
                assert!(
                    (fast - full).abs() < 1e-12,
                    "mask={mask:?} empty_weight={empty_weight} fast={fast} full={full}"
                );
            }
        }
    }

    #[test]
    fn affinity_guide_produces_legal_board() {
        let mut wfc = WfcGenerator::affinity(
            WfcConfig {
                width: 16,
                height: 16,
                seed: 42,
                empty_weight: 2.5,
                selection_mode: WfcSelectionMode::FrontierMinEntropy,
                ..WfcConfig::default()
            },
            2.5,
        );
        let mut rec = RecordingObserver::new(SnapshotPolicy::FinalOnly);
        wfc.run_with_observer(&mut rec);
        assert_eq!(*wfc.status(), RunStatus::Completed);
        assert!(wfc.grid().to_board().validate_full_state().is_ok());
    }

    #[test]
    fn wfc_delta_replay_matches_final_grid_exactly() {
        let cases = [
            (6.0, 42u64, WfcSelectionMode::GlobalMinEntropy, false),
            (0.5, 13u64, WfcSelectionMode::GlobalMinEntropy, false),
            (6.0, 42u64, WfcSelectionMode::FrontierMinEntropy, true),
            (6.0, 777u64, WfcSelectionMode::FrontierMinEntropy, true),
        ];
        for (empty_weight, seed, selection_mode, stop_when_frontier_empty) in cases {
            let cfg = WfcConfig {
                width: 12,
                height: 12,
                seed,
                empty_weight,
                selection_mode,
                stop_when_frontier_empty,
                max_backtracks: 128,
                max_restarts: 16,
                ..WfcConfig::default()
            };
            let mut wfc = WfcGenerator::uniform(cfg);
            let mut rec = RecordingObserver::new(SnapshotPolicy::FinalOnly);
            wfc.run_with_observer(&mut rec);
            assert_eq!(*wfc.status(), RunStatus::Completed);
            let trace = rec.into_trace();
            assert_eq!(trace.format_version, 2);

            let mut replay = vec![TileMask::ALL_STATES; 12 * 12];
            for r in &trace.records {
                if let GenerationEvent::WfcStep {
                    outcome,
                    domain_deltas,
                    ..
                } = &r.event
                {
                    if matches!(
                        outcome,
                        WfcOutcome::Contradiction {
                            restarted: true,
                            ..
                        }
                    ) {
                        replay.fill(TileMask::ALL_STATES);
                    } else {
                        for d in domain_deltas {
                            let idx = (d.coord.y as usize) * 12 + (d.coord.x as usize);
                            assert_eq!(
                                replay[idx].0, d.before_mask,
                                "delta before_mask mismatch at {:?} (mode={selection_mode:?} seed={seed})",
                                d.coord
                            );
                            replay[idx] = TileMask(d.after_mask);
                        }
                    }
                }
            }
            assert_eq!(
                replay.as_slice(),
                wfc.grid().cells(),
                "replay mismatch for mode={selection_mode:?} seed={seed} stop_frontier={stop_when_frontier_empty}"
            );
        }
    }
}
