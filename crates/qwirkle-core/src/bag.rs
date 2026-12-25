//! Deterministic tile bag using `ChaCha8Rng`, scalable to arbitrary stone counts.

use rand::SeedableRng;
use rand::seq::SliceRandom;
use rand_chacha::ChaCha8Rng;

use crate::model::Tile;

/// Deterministic shuffled bag of Qwirkle tiles.
#[derive(Clone, Debug)]
pub struct TileBag {
    tiles: Vec<Tile>,
    rng: ChaCha8Rng,
}

impl TileBag {
    /// Creates a shuffled bag containing `total_stones` tiles.
    ///
    /// Full 36-tile sets are added `total_stones / 36` times; the remainder is drawn
    /// deterministically from a shuffled 36-tile set, then everything is shuffled together.
    pub fn new(seed: u64, total_stones: usize) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let full_sets = total_stones / Tile::ALL.len();
        let remainder = total_stones % Tile::ALL.len();

        let mut tiles = Vec::with_capacity(total_stones);
        for _ in 0..full_sets {
            tiles.extend_from_slice(&Tile::ALL);
        }
        if remainder > 0 {
            let mut extra = Tile::ALL;
            extra.shuffle(&mut rng);
            tiles.extend_from_slice(&extra[..remainder]);
        }
        tiles.shuffle(&mut rng);

        Self { tiles, rng }
    }

    pub fn remaining(&self) -> usize {
        self.tiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }

    /// Draws up to `count` tiles from the bag.
    pub fn draw(&mut self, count: usize) -> Vec<Tile> {
        let n = count.min(self.tiles.len());
        let split = self.tiles.len() - n;
        self.tiles.split_off(split)
    }

    /// Draws tiles into `hand` until `hand.len() == target_size` or the bag is empty.
    pub fn draw_into(&mut self, hand: &mut Vec<Tile>, target_size: usize) {
        while hand.len() < target_size {
            if let Some(tile) = self.tiles.pop() {
                hand.push(tile);
            } else {
                break;
            }
        }
    }

    /// Executes an official Qwirkle tile swap: removes up to `min(indices.len(), remaining)`
    /// tiles from `hand`, draws replacements first, then returns the swapped tiles and reshuffles.
    ///
    /// Duplicate or out-of-range indices are ignored. Returns the number of tiles swapped.
    pub fn swap(&mut self, hand: &mut Vec<Tile>, indices_to_swap: &[usize]) -> usize {
        if self.tiles.is_empty() || indices_to_swap.is_empty() {
            return 0;
        }
        let mut unique: Vec<usize> = indices_to_swap
            .iter()
            .copied()
            .filter(|&idx| idx < hand.len())
            .collect();
        unique.sort_unstable();
        unique.dedup();
        let swap_count = unique.len().min(self.tiles.len());
        if swap_count == 0 {
            return 0;
        }
        unique.truncate(swap_count);

        // Remove in reverse index order so earlier indices stay valid.
        let mut returned = Vec::with_capacity(swap_count);
        for &idx in unique.iter().rev() {
            returned.push(hand.swap_remove(idx));
        }

        // Draw replacements before returning the swapped tiles to the bag.
        let replacements = self.draw(swap_count);
        hand.extend(replacements);

        self.tiles.extend(returned);
        self.tiles.shuffle(&mut self.rng);
        swap_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bag_is_deterministic_and_scales() {
        for total in [36usize, 50, 108, 250] {
            let mut a = TileBag::new(12345, total);
            let mut b = TileBag::new(12345, total);
            assert_eq!(a.remaining(), total);
            let draw_a = a.draw(total);
            let draw_b = b.draw(total);
            assert_eq!(draw_a.len(), total);
            assert_eq!(draw_a, draw_b);
            assert!(a.is_empty());
        }
    }

    #[test]
    fn swap_preserves_total_tile_count() {
        let mut bag = TileBag::new(7, 10);
        let mut hand = Vec::new();
        bag.draw_into(&mut hand, 6);
        assert_eq!(bag.remaining(), 4);

        let swapped = bag.swap(&mut hand, &[0, 2, 4, 5, 1]);
        assert_eq!(swapped, 4);
        assert_eq!(hand.len(), 6);
        assert_eq!(bag.remaining(), 4);

        let mut empty_bag = TileBag::new(7, 6);
        let mut full_hand = empty_bag.draw(6);
        assert_eq!(empty_bag.swap(&mut full_hand, &[0, 1]), 0);
        assert_eq!(full_hand.len(), 6);
    }
}
