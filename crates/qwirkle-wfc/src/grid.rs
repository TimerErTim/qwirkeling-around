//! Fixed-bounds WFC superposition grid storing a 37-bit `TileMask` per cell.

use qwirkle_core::{Board, Bounds, CellDomainView, Coord, TileMask};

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
