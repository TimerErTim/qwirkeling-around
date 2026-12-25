//! Sparse unbounded Qwirkle board, orthogonal anchors, and cross-check bitmasks.

use rustc_hash::{FxHashMap, FxHashSet};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::{Axis, Bounds, Coord, Tile, TileMask, allowed_tiles_for_line};
use crate::observer::StepMetrics;

/// Precomputed line constraints at an empty anchor cell.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct CrossCheck {
    /// Allowed tiles based on existing vertical neighbors (constrains horizontal moves).
    pub vertical_allowed: TileMask,
    /// Number of adjacent existing tiles along the vertical axis (0..=6).
    pub vertical_len: u8,
    /// Allowed tiles based on existing horizontal neighbors (constrains vertical moves).
    pub horizontal_allowed: TileMask,
    /// Number of adjacent existing tiles along the horizontal axis (0..=6).
    pub horizontal_len: u8,
}

impl Default for CrossCheck {
    fn default() -> Self {
        Self {
            vertical_allowed: TileMask::ALL_TILES,
            vertical_len: 0,
            horizontal_allowed: TileMask::ALL_TILES,
            horizontal_len: 0,
        }
    }
}

impl CrossCheck {
    /// Returns the allowed tile mask constraining a tile placed as part of a move along `axis`.
    pub const fn allowed_for_move_axis(self, axis: Axis) -> TileMask {
        match axis {
            Axis::Horizontal => self.vertical_allowed,
            Axis::Vertical => self.horizontal_allowed,
        }
    }

    /// Returns the existing perpendicular neighbor count for a move along `axis`.
    pub const fn cross_len_for_move_axis(self, axis: Axis) -> u8 {
        match axis {
            Axis::Horizontal => self.vertical_len,
            Axis::Vertical => self.horizontal_len,
        }
    }
}

/// Errors returned when validating or applying a Qwirkle move or board state.
#[derive(Error, Debug, Clone, Eq, PartialEq)]
pub enum BoardError {
    #[error("move must place at least one tile")]
    EmptyMove,
    #[error("cell ({}, {}) is already occupied", .0.x, .0.y)]
    CellOccupied(Coord),
    #[error("move contains duplicate target coordinates")]
    DuplicateCoord,
    #[error("placed tiles must be collinear")]
    NotCollinear,
    #[error("placed tiles must form a single contiguous segment")]
    NotContiguous,
    #[error("move must touch at least one existing tile")]
    NotAnchored,
    #[error("line violates Qwirkle color/shape/uniqueness rules")]
    InvalidLine,
    #[error("line exceeds maximum length of 6")]
    TooLong,
}

/// Exact score breakdown for a legal placement.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct PlacementScore {
    pub points: u32,
    pub qwirkles: u8,
    pub five_lines_created: u8,
}

/// Complete line coordinates and score produced by a Qwirkle placement (for Motion Canvas animations).
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
pub struct ScoredLine {
    pub coords: Vec<Coord>,
    pub axis: Axis,
    pub points: u32,
    pub is_qwirkle: bool,
}

/// Sparse unbounded Qwirkle board with incremental anchors and cross-check bitmasks.
#[derive(Clone, Debug, Default)]
pub struct Board {
    tiles: FxHashMap<Coord, Tile>,
    anchors: FxHashSet<Coord>,
    cross_checks: FxHashMap<Coord, CrossCheck>,
    bounds: Option<Bounds>,
}

impl Board {
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a board directly from `(Coord, Tile)` entries without validating move order.
    /// Useful for validating finished WFC outputs via [`Board::validate_full_state`].
    pub fn from_tiles(entries: impl IntoIterator<Item = (Coord, Tile)>) -> Self {
        let mut board = Self::new();
        for (coord, tile) in entries {
            board.insert_unchecked(coord, tile);
        }
        board.recompute_all_anchors_and_checks();
        board
    }

    pub fn insert_unchecked(&mut self, coord: Coord, tile: Tile) {
        self.tiles.insert(coord, tile);
        match &mut self.bounds {
            Some(b) => b.expand(coord),
            None => self.bounds = Some(Bounds::single(coord)),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    pub fn get(&self, coord: Coord) -> Option<Tile> {
        self.tiles.get(&coord).copied()
    }

    pub fn tiles(&self) -> &FxHashMap<Coord, Tile> {
        &self.tiles
    }

    pub fn anchors(&self) -> &FxHashSet<Coord> {
        &self.anchors
    }

    pub fn cross_check(&self, coord: Coord) -> CrossCheck {
        self.cross_checks.get(&coord).copied().unwrap_or_default()
    }

    pub fn bounds(&self) -> Option<Bounds> {
        self.bounds
    }

    /// Single source of truth for move legality and exact scoring.
    pub fn validate_and_score_move(
        &self,
        placements: &[(Coord, Tile)],
    ) -> Result<PlacementScore, BoardError> {
        if placements.is_empty() {
            return Err(BoardError::EmptyMove);
        }
        if placements.len() > 6 {
            return Err(BoardError::TooLong);
        }

        let mut placed_map: FxHashMap<Coord, Tile> = FxHashMap::default();
        for &(coord, tile) in placements {
            if self.tiles.contains_key(&coord) {
                return Err(BoardError::CellOccupied(coord));
            }
            if placed_map.insert(coord, tile).is_some() {
                return Err(BoardError::DuplicateCoord);
            }
        }

        let first = placements[0].0;
        let all_same_y = placements.iter().all(|&(c, _)| c.y == first.y);
        let all_same_x = placements.iter().all(|&(c, _)| c.x == first.x);
        let axis = if all_same_y {
            Axis::Horizontal
        } else if all_same_x {
            Axis::Vertical
        } else {
            return Err(BoardError::NotCollinear);
        };

        if !self.is_empty() && !placements.iter().any(|&(c, _)| self.anchors.contains(&c)) {
            return Err(BoardError::NotAnchored);
        }

        // Check contiguity along `axis`.
        let coord_val = |c: Coord| match axis {
            Axis::Horizontal => c.x,
            Axis::Vertical => c.y,
        };
        let fixed_val = match axis {
            Axis::Horizontal => first.y,
            Axis::Vertical => first.x,
        };
        let make_coord = |pos: i32| match axis {
            Axis::Horizontal => Coord::new(pos, fixed_val),
            Axis::Vertical => Coord::new(fixed_val, pos),
        };

        let min_pos = placements.iter().map(|&(c, _)| coord_val(c)).min().unwrap();
        let max_pos = placements.iter().map(|&(c, _)| coord_val(c)).max().unwrap();
        for pos in min_pos..=max_pos {
            let c = make_coord(pos);
            if !placed_map.contains_key(&c) && !self.tiles.contains_key(&c) {
                return Err(BoardError::NotContiguous);
            }
        }

        // Extend main line over existing tiles in both directions.
        let mut full_lo = min_pos;
        while self.tiles.contains_key(&make_coord(full_lo - 1)) {
            full_lo -= 1;
        }
        let mut full_hi = max_pos;
        while self.tiles.contains_key(&make_coord(full_hi + 1)) {
            full_hi += 1;
        }

        let main_len = (full_hi - full_lo + 1) as usize;
        if main_len > 6 {
            return Err(BoardError::TooLong);
        }
        let mut main_tiles = Vec::with_capacity(main_len);
        for pos in full_lo..=full_hi {
            let c = make_coord(pos);
            let tile = placed_map
                .get(&c)
                .copied()
                .or_else(|| self.tiles.get(&c).copied())
                .expect("segment is contiguous");
            main_tiles.push(tile);
        }
        if allowed_tiles_for_line(&main_tiles).is_none() {
            return Err(BoardError::InvalidLine);
        }

        let mut score = PlacementScore::default();
        if self.is_empty() || main_len >= 2 {
            score.points += main_len as u32;
            if main_len == 6 {
                score.points += 6;
                score.qwirkles += 1;
            } else if main_len == 5 {
                score.five_lines_created += 1;
            }
        }

        // Validate and score perpendicular cross-lines for each placed tile.
        let perp = axis.perpendicular();
        for &(coord, tile) in placements {
            let mut cross_tiles = vec![tile];
            let mut step = 1;
            while let Some(&t) = self.tiles.get(&coord.offset(perp, -step)) {
                cross_tiles.push(t);
                step += 1;
            }
            step = 1;
            while let Some(&t) = self.tiles.get(&coord.offset(perp, step)) {
                cross_tiles.push(t);
                step += 1;
            }
            let cross_len = cross_tiles.len();
            if cross_len > 6 {
                return Err(BoardError::TooLong);
            }
            if allowed_tiles_for_line(&cross_tiles).is_none() {
                return Err(BoardError::InvalidLine);
            }
            if !self.is_empty() && cross_len >= 2 {
                score.points += cross_len as u32;
                if cross_len == 6 {
                    score.points += 6;
                    score.qwirkles += 1;
                } else if cross_len == 5 {
                    score.five_lines_created += 1;
                }
            }
        }

        Ok(score)
    }

    /// Validates, applies a move, and incrementally updates anchors and affected run endpoints.
    pub fn apply_move(
        &mut self,
        placements: &[(Coord, Tile)],
    ) -> Result<PlacementScore, BoardError> {
        let score = self.validate_and_score_move(placements)?;

        for &(coord, tile) in placements {
            self.insert_unchecked(coord, tile);
            self.anchors.remove(&coord);
            self.cross_checks.remove(&coord);
        }

        let mut dirty_anchors: FxHashSet<Coord> = FxHashSet::default();
        for &(coord, _) in placements {
            for nb in coord.neighbors4() {
                if !self.tiles.contains_key(&nb) {
                    self.anchors.insert(nb);
                    dirty_anchors.insert(nb);
                }
            }
            // Recompute cross-checks at both empty endpoints of the full horizontal
            // and vertical runs containing this placed tile.
            for axis in Axis::ALL {
                let mut lo = 0;
                while self.tiles.contains_key(&coord.offset(axis, lo - 1)) {
                    lo -= 1;
                }
                let mut hi = 0;
                while self.tiles.contains_key(&coord.offset(axis, hi + 1)) {
                    hi += 1;
                }
                let left_end = coord.offset(axis, lo - 1);
                let right_end = coord.offset(axis, hi + 1);
                if !self.tiles.contains_key(&left_end) {
                    self.anchors.insert(left_end);
                    dirty_anchors.insert(left_end);
                }
                if !self.tiles.contains_key(&right_end) {
                    self.anchors.insert(right_end);
                    dirty_anchors.insert(right_end);
                }
            }
        }

        for anchor in dirty_anchors {
            let cc = self.compute_cross_check(anchor);
            self.cross_checks.insert(anchor, cc);
        }

        Ok(score)
    }

    /// Collects exact sorted coordinates of every line scored by `placements`.
    /// Must be called immediately after [`Board::apply_move`].
    pub fn collect_scored_lines(
        &self,
        placements: &[(Coord, Tile)],
        was_empty: bool,
    ) -> Vec<ScoredLine> {
        if placements.is_empty() {
            return Vec::new();
        }
        let first = placements[0].0;
        let axis = if placements.iter().all(|&(c, _)| c.y == first.y) {
            Axis::Horizontal
        } else {
            Axis::Vertical
        };

        let mut lines = Vec::new();
        let main_coords = self.collect_maximal_run(first, axis);
        if was_empty || main_coords.len() >= 2 {
            let is_qwirkle = main_coords.len() == 6;
            let points = main_coords.len() as u32 + if is_qwirkle { 6 } else { 0 };
            lines.push(ScoredLine {
                coords: main_coords,
                axis,
                points,
                is_qwirkle,
            });
        }

        if !was_empty {
            let perp = axis.perpendicular();
            for &(coord, _) in placements {
                let cross_coords = self.collect_maximal_run(coord, perp);
                if cross_coords.len() >= 2 {
                    let is_qwirkle = cross_coords.len() == 6;
                    let points = cross_coords.len() as u32 + if is_qwirkle { 6 } else { 0 };
                    lines.push(ScoredLine {
                        coords: cross_coords,
                        axis: perp,
                        points,
                        is_qwirkle,
                    });
                }
            }
        }
        lines
    }

    fn collect_maximal_run(&self, origin: Coord, axis: Axis) -> Vec<Coord> {
        let mut lo = 0i32;
        while self.tiles.contains_key(&origin.offset(axis, lo - 1)) {
            lo -= 1;
        }
        let mut hi = 0i32;
        while self.tiles.contains_key(&origin.offset(axis, hi + 1)) {
            hi += 1;
        }
        let mut coords = Vec::with_capacity((hi - lo + 1) as usize);
        for d in lo..=hi {
            coords.push(origin.offset(axis, d));
        }
        coords
    }

    /// Validates every maximal horizontal and vertical run on the board.
    pub fn validate_full_state(&self) -> Result<(), BoardError> {
        let mut run = Vec::with_capacity(7);
        for axis in Axis::ALL {
            for &coord in self.tiles.keys() {
                let prev = coord.offset(axis, -1);
                if self.tiles.contains_key(&prev) {
                    continue;
                }
                run.clear();
                let mut cur = coord;
                while let Some(&tile) = self.tiles.get(&cur) {
                    run.push(tile);
                    if run.len() > 6 {
                        return Err(BoardError::TooLong);
                    }
                    cur = cur.offset(axis, 1);
                }
                if run.len() >= 2 && allowed_tiles_for_line(&run).is_none() {
                    return Err(BoardError::InvalidLine);
                }
            }
        }
        Ok(())
    }

    /// Computes organic-structure metrics for the current board state.
    pub fn structural_metrics(&self) -> StepMetrics {
        let tile_count = self.tiles.len();
        if tile_count == 0 {
            return StepMetrics::default();
        }
        let mut qwirkle_count = 0usize;
        let mut perimeter = 0usize;
        for &coord in self.tiles.keys() {
            for nb in coord.neighbors4() {
                if !self.tiles.contains_key(&nb) {
                    perimeter += 1;
                }
            }
            for axis in Axis::ALL {
                if self.tiles.contains_key(&coord.offset(axis, -1)) {
                    continue;
                }
                let mut len = 0usize;
                let mut cur = coord;
                while self.tiles.contains_key(&cur) {
                    len += 1;
                    cur = cur.offset(axis, 1);
                }
                if len == 6 {
                    qwirkle_count += 1;
                }
            }
        }
        let bounding_area = self.bounds.map_or(0, Bounds::area);
        let occupied_ratio = if bounding_area > 0 {
            tile_count as f64 / bounding_area as f64
        } else {
            0.0
        };
        let compactness = if perimeter > 0 {
            (4 * tile_count) as f64 / perimeter as f64
        } else {
            0.0
        };
        StepMetrics {
            tile_count,
            qwirkle_count,
            perimeter,
            bounding_area,
            occupied_ratio,
            compactness,
        }
    }

    fn compute_axis_check(&self, coord: Coord, axis: Axis) -> (TileMask, u8) {
        let mut neighbors = Vec::with_capacity(6);
        let mut step = 1;
        while let Some(&t) = self.tiles.get(&coord.offset(axis, -step)) {
            neighbors.push(t);
            if neighbors.len() > 6 {
                return (TileMask::NONE, neighbors.len() as u8);
            }
            step += 1;
        }
        step = 1;
        while let Some(&t) = self.tiles.get(&coord.offset(axis, step)) {
            neighbors.push(t);
            if neighbors.len() > 6 {
                return (TileMask::NONE, neighbors.len() as u8);
            }
            step += 1;
        }
        let len = neighbors.len() as u8;
        if len >= 6 {
            return (TileMask::NONE, len);
        }
        let mask = allowed_tiles_for_line(&neighbors).unwrap_or(TileMask::NONE);
        (mask, len)
    }

    fn compute_cross_check(&self, coord: Coord) -> CrossCheck {
        let (vertical_allowed, vertical_len) = self.compute_axis_check(coord, Axis::Vertical);
        let (horizontal_allowed, horizontal_len) = self.compute_axis_check(coord, Axis::Horizontal);
        CrossCheck {
            vertical_allowed,
            vertical_len,
            horizontal_allowed,
            horizontal_len,
        }
    }

    fn recompute_all_anchors_and_checks(&mut self) {
        self.anchors.clear();
        self.cross_checks.clear();
        for &coord in self.tiles.keys() {
            for nb in coord.neighbors4() {
                if !self.tiles.contains_key(&nb) {
                    self.anchors.insert(nb);
                }
            }
        }
        let anchors: Vec<Coord> = self.anchors.iter().copied().collect();
        for anchor in anchors {
            let cc = self.compute_cross_check(anchor);
            self.cross_checks.insert(anchor, cc);
        }
    }

    #[cfg(test)]
    pub fn assert_cross_checks_consistent(&self) {
        let mut expected_anchors: FxHashSet<Coord> = FxHashSet::default();
        for &coord in self.tiles.keys() {
            for nb in coord.neighbors4() {
                if !self.tiles.contains_key(&nb) {
                    expected_anchors.insert(nb);
                }
            }
        }
        assert_eq!(self.anchors, expected_anchors, "anchor set mismatch");
        for &anchor in &expected_anchors {
            let actual = self.cross_check(anchor);
            let expected = self.compute_cross_check(anchor);
            assert_eq!(actual, expected, "cross-check mismatch at {anchor:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Color, Shape};

    #[test]
    fn validates_legality_and_scoring() {
        let mut board = Board::new();
        assert_eq!(
            board.validate_and_score_move(&[]),
            Err(BoardError::EmptyMove)
        );

        let r_c = Tile::new(Color::Red, Shape::Circle);
        let r_s = Tile::new(Color::Red, Shape::Square);
        let r_d = Tile::new(Color::Red, Shape::Diamond);
        let b_c = Tile::new(Color::Blue, Shape::Circle);

        // First move on empty board scores 1 for single tile.
        let s1 = board.apply_move(&[(Coord::new(0, 0), r_c)]).unwrap();
        assert_eq!(s1.points, 1);
        board.assert_cross_checks_consistent();

        // Unanchored move fails.
        assert_eq!(
            board.validate_and_score_move(&[(Coord::new(5, 5), r_s)]),
            Err(BoardError::NotAnchored)
        );
        // Non-collinear move fails.
        assert_eq!(
            board.validate_and_score_move(&[(Coord::new(1, 0), r_s), (Coord::new(0, 1), r_d)]),
            Err(BoardError::NotCollinear)
        );
        // Gap fails.
        assert_eq!(
            board.validate_and_score_move(&[(Coord::new(1, 0), r_s), (Coord::new(3, 0), r_d)]),
            Err(BoardError::NotContiguous)
        );

        // Bridging an existing tile is legal.
        let s2 = board
            .apply_move(&[(Coord::new(-1, 0), r_s), (Coord::new(1, 0), r_d)])
            .unwrap();
        assert_eq!(s2.points, 3);
        board.assert_cross_checks_consistent();

        // Duplicate tile in line fails.
        assert_eq!(
            board.validate_and_score_move(&[(Coord::new(2, 0), r_c)]),
            Err(BoardError::InvalidLine)
        );

        // Cross-check blocks mismatched tile.
        assert_eq!(
            board.validate_and_score_move(&[(
                Coord::new(0, 1),
                Tile::new(Color::Blue, Shape::Square)
            )]),
            Err(BoardError::InvalidLine)
        );
        // Valid perpendicular extension scores 2.
        let s3 = board.apply_move(&[(Coord::new(0, 1), b_c)]).unwrap();
        assert_eq!(s3.points, 2);
        board.assert_cross_checks_consistent();
    }

    #[test]
    fn scores_single_and_double_qwirkle() {
        // Place 5 red tiles horizontally at x=0..5, y=0.
        let mut board = Board::new();
        let five: Vec<(Coord, Tile)> = Shape::ALL[..5]
            .iter()
            .enumerate()
            .map(|(i, &s)| (Coord::new(i as i32, 0), Tile::new(Color::Red, s)))
            .collect();
        let s_five = board.apply_move(&five).unwrap();
        assert_eq!(s_five.points, 5);
        assert_eq!(s_five.five_lines_created, 1);

        // Completing the horizontal Qwirkle gives 6 + 6 = 12.
        let sixth = Tile::new(Color::Red, Shape::Clover);
        let s_q = board.apply_move(&[(Coord::new(5, 0), sixth)]).unwrap();
        assert_eq!(s_q.points, 12);
        assert_eq!(s_q.qwirkles, 1);
        assert_eq!(
            board.cross_check(Coord::new(6, 0)).horizontal_allowed,
            TileMask::NONE
        );
        board.assert_cross_checks_consistent();

        // Double Qwirkle setup: construct a board missing only (5, 5).
        let mut entries = Vec::new();
        for (i, &s) in Shape::ALL[..5].iter().enumerate() {
            entries.push((Coord::new(i as i32, 5), Tile::new(Color::Orange, s)));
        }
        let other_colors = [
            Color::Red,
            Color::Yellow,
            Color::Green,
            Color::Blue,
            Color::Purple,
        ];
        for (y, &c) in other_colors.iter().enumerate() {
            entries.push((Coord::new(5, y as i32), Tile::new(c, Shape::Clover)));
        }
        let mut dq = Board::from_tiles(entries);
        assert!(dq.validate_full_state().is_ok());
        let s_dq = dq
            .apply_move(&[(Coord::new(5, 5), Tile::new(Color::Orange, Shape::Clover))])
            .unwrap();
        assert_eq!(s_dq.points, 24);
        assert_eq!(s_dq.qwirkles, 2);
        dq.assert_cross_checks_consistent();
    }
}
