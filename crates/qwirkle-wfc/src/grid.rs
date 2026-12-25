//! Fixed-bounds WFC superposition grid storing a 37-bit `TileMask` per cell.

use qwirkle_core::{Board, Bounds, CellDomainView, Coord, StepMetrics, TileMask};

/// Fixed-size 2D grid of WFC cell domains (`TileMask`).
#[derive(Clone, Debug)]
pub struct WfcGrid {
    width: usize,
    height: usize,
    cells: Vec<TileMask>,
}

impl WfcGrid {
    pub fn new(width: usize, height: usize) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        Self {
            width,
            height,
            cells: vec![TileMask::ALL_STATES; width * height],
        }
    }

    pub const fn width(&self) -> usize {
        self.width
    }

    pub const fn height(&self) -> usize {
        self.height
    }

    pub const fn total_cells(&self) -> usize {
        self.width * self.height
    }

    pub const fn bounds(&self) -> Bounds {
        Bounds {
            min_x: 0,
            max_x: self.width as i32 - 1,
            min_y: 0,
            max_y: self.height as i32 - 1,
        }
    }

    pub const fn in_bounds(&self, coord: Coord) -> bool {
        coord.x >= 0
            && coord.y >= 0
            && (coord.x as usize) < self.width
            && (coord.y as usize) < self.height
    }

    pub const fn index_of(&self, coord: Coord) -> usize {
        (coord.y as usize) * self.width + (coord.x as usize)
    }

    pub const fn coord_of(&self, idx: usize) -> Coord {
        Coord::new((idx % self.width) as i32, (idx / self.width) as i32)
    }

    pub fn get(&self, coord: Coord) -> TileMask {
        self.cells[self.index_of(coord)]
    }

    pub fn set(&mut self, coord: Coord, mask: TileMask) {
        let idx = self.index_of(coord);
        self.cells[idx] = mask;
    }

    pub fn cells(&self) -> &[TileMask] {
        &self.cells
    }

    pub fn cells_mut(&mut self) -> &mut Vec<TileMask> {
        &mut self.cells
    }

    pub fn collapsed_count(&self) -> usize {
        self.cells.iter().filter(|m| m.is_collapsed()).count()
    }

    pub fn collapsed_tile_count(&self) -> usize {
        self.cells
            .iter()
            .filter(|m| m.single_tile().is_some())
            .count()
    }

    /// Computes structural metrics directly over the WFC grid without allocating a sparse `Board`.
    pub fn structural_metrics(&self) -> StepMetrics {
        let mut tile_count = 0usize;
        let mut qwirkle_count = 0usize;
        let mut perimeter = 0usize;
        let mut min_x = i32::MAX;
        let mut max_x = i32::MIN;
        let mut min_y = i32::MAX;
        let mut max_y = i32::MIN;

        for (idx, &mask) in self.cells.iter().enumerate() {
            if mask.single_tile().is_none() {
                continue;
            }
            let coord = self.coord_of(idx);
            tile_count += 1;
            min_x = min_x.min(coord.x);
            max_x = max_x.max(coord.x);
            min_y = min_y.min(coord.y);
            max_y = max_y.max(coord.y);

            for nb in coord.neighbors4() {
                if !self.in_bounds(nb) || self.get(nb).single_tile().is_none() {
                    perimeter += 1;
                }
            }
            for axis in qwirkle_core::Axis::ALL {
                let prev = coord.offset(axis, -1);
                if self.in_bounds(prev) && self.get(prev).single_tile().is_some() {
                    continue;
                }
                let mut len = 0usize;
                let mut cur = coord;
                while self.in_bounds(cur) && self.get(cur).single_tile().is_some() {
                    len += 1;
                    cur = cur.offset(axis, 1);
                }
                if len == 6 {
                    qwirkle_count += 1;
                }
            }
        }

        if tile_count == 0 {
            return StepMetrics::default();
        }
        let bounding_area = Bounds {
            min_x,
            max_x,
            min_y,
            max_y,
        }
        .area();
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

    /// Exports all collapsed tile cells into a sparse `qwirkle_core::Board`.
    pub fn to_board(&self) -> Board {
        let mut board = Board::new();
        for (idx, &mask) in self.cells.iter().enumerate() {
            if let Some(tile) = mask.single_tile() {
                board.insert_unchecked(self.coord_of(idx), tile);
            }
        }
        board
    }

    /// Produces serializable domain views for all cells (used in WFC snapshots/renderers).
    pub fn domain_views(&self) -> Vec<CellDomainView> {
        self.cells
            .iter()
            .enumerate()
            .map(|(idx, &mask)| CellDomainView {
                coord: self.coord_of(idx),
                mask: mask.0,
                tile_candidates: mask.count_tiles(),
                allows_empty: mask.allows_empty(),
                collapsed: mask.is_collapsed(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qwirkle_core::{Color, Shape, Tile};

    #[test]
    fn grid_structural_metrics_match_board_metrics() {
        let empty = WfcGrid::new(6, 6);
        assert_eq!(
            empty.structural_metrics(),
            empty.to_board().structural_metrics()
        );

        let mut sparse = WfcGrid::new(8, 8);
        sparse.set(
            Coord::new(1, 1),
            TileMask::from_tile(Tile::new(Color::Red, Shape::Circle)),
        );
        sparse.set(
            Coord::new(2, 1),
            TileMask::from_tile(Tile::new(Color::Red, Shape::Square)),
        );
        sparse.set(
            Coord::new(5, 6),
            TileMask::from_tile(Tile::new(Color::Blue, Shape::Diamond)),
        );
        assert_eq!(
            sparse.structural_metrics(),
            sparse.to_board().structural_metrics()
        );

        let mut qwirkle = WfcGrid::new(8, 4);
        for (i, &shape) in Shape::ALL.iter().enumerate() {
            qwirkle.set(
                Coord::new(i as i32 + 1, 2),
                TileMask::from_tile(Tile::new(Color::Green, shape)),
            );
        }
        qwirkle.set(
            Coord::new(3, 1),
            TileMask::from_tile(Tile::new(Color::Yellow, Shape::Diamond)),
        );
        let m = qwirkle.structural_metrics();
        assert_eq!(m.qwirkle_count, 1);
        assert_eq!(m, qwirkle.to_board().structural_metrics());
    }
}
