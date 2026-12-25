//! Exhaustive parallel move generator with cross-check pruning and deterministic tie-breaking.

use std::cmp::Ordering;

#[cfg(feature = "parallel")]
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::board::{Board, CrossCheck, PlacementScore};
use crate::model::{Axis, Coord, Tile, TileMask, allowed_tiles_for_line};

/// Secondary tie-breaking policy when candidate moves share the same score.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TieBreak {
    /// Choose the lexicographically smallest sorted `(Coord, Tile)` placement list.
    #[default]
    Lexicographic,
    /// Prefer moves that create fewer 5-tile lines, then fall back to lexicographic order.
    AvoidFiveLine,
}

/// Configuration for [`BestMoveSolver`].
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct SolverConfig {
    /// If the best placement scores strictly below this value and the bag is non-empty, swap.
    pub swap_threshold: u32,
    pub tie_break: TieBreak,
}

/// Move chosen by [`BestMoveSolver`].
#[derive(Clone, Eq, PartialEq, Debug)]
pub enum MoveChoice {
    Place {
        placements: Vec<(Coord, Tile)>,
        axis: Axis,
        score: PlacementScore,
    },
    Swap {
        indices: Vec<usize>,
    },
    Pass,
}

#[derive(Clone, Debug)]
struct HandSubset {
    tiles: Vec<Tile>,
    mask: TileMask,
    color_mask: u8,
    shape_mask: u8,
}

#[derive(Clone, Debug)]
struct Candidate {
    placements: Vec<(Coord, Tile)>,
    axis: Axis,
    score: PlacementScore,
}

/// Exhaustive move solver parallelized across board anchors using `rayon`.
pub struct BestMoveSolver;

impl BestMoveSolver {
    /// Finds the deterministically best move for `hand` on `board`.
    pub fn find_best_move(
        board: &Board,
        hand: &[Tile],
        bag_remaining: usize,
        cfg: &SolverConfig,
    ) -> MoveChoice {
        if hand.is_empty() {
            return MoveChoice::Pass;
        }

        let subsets_by_len = build_hand_subsets(hand);
        let best_place = if board.is_empty() {
            best_opening_move(&subsets_by_len)
        } else {
            best_anchored_move(board, &subsets_by_len, cfg.tie_break)
        };

        match best_place {
            Some(cand) if cand.score.points >= cfg.swap_threshold || bag_remaining == 0 => {
                MoveChoice::Place {
                    placements: cand.placements,
                    axis: cand.axis,
                    score: cand.score,
                }
            }
            _ if bag_remaining > 0 => MoveChoice::Swap {
                indices: choose_swap_indices(hand, bag_remaining),
            },
            _ => MoveChoice::Pass,
        }
    }
}

fn build_hand_subsets(hand: &[Tile]) -> [Vec<HandSubset>; 7] {
    let mut unique: Vec<Tile> = hand.to_vec();
    unique.sort_unstable();
    unique.dedup();
    let u = unique.len().min(6);
    unique.truncate(u);

    let mut by_len: [Vec<HandSubset>; 7] = Default::default();
    let total_masks = 1usize << u;
    let mut scratch = Vec::with_capacity(u);
    for bits in 1..total_masks {
        scratch.clear();
        let mut mask = TileMask::NONE;
        let mut color_mask = 0u8;
        let mut shape_mask = 0u8;
        for (i, &tile) in unique.iter().enumerate() {
            if (bits & (1 << i)) != 0 {
                scratch.push(tile);
                mask.insert_tile(tile);
                color_mask |= tile.color_bit();
                shape_mask |= tile.shape_bit();
            }
        }
        if allowed_tiles_for_line(&scratch).is_some() {
            let len = scratch.len();
            by_len[len].push(HandSubset {
                tiles: scratch.clone(),
                mask,
                color_mask,
                shape_mask,
            });
        }
    }
    by_len
}

fn best_opening_move(subsets_by_len: &[Vec<HandSubset>; 7]) -> Option<Candidate> {
    for len in (1..=6).rev() {
        if let Some(best_subset) = subsets_by_len[len]
            .iter()
            .min_by(|a, b| a.tiles.cmp(&b.tiles))
        {
            let placements: Vec<(Coord, Tile)> = best_subset
                .tiles
                .iter()
                .enumerate()
                .map(|(i, &t)| (Coord::new(i as i32, 0), t))
                .collect();
            let points = len as u32 + if len == 6 { 6 } else { 0 };
            let score = PlacementScore {
                points,
                qwirkles: u8::from(len == 6),
                five_lines_created: u8::from(len == 5),
            };
            return Some(Candidate {
                placements,
                axis: Axis::Horizontal,
                score,
            });
        }
    }
    None
}

fn best_anchored_move(
    board: &Board,
    subsets_by_len: &[Vec<HandSubset>; 7],
    tie_break: TieBreak,
) -> Option<Candidate> {
    let max_subset_len = (1..=6).rev().find(|&l| !subsets_by_len[l].is_empty())?;
    let anchors: Vec<Coord> = board.anchors().iter().copied().collect();

    #[cfg(feature = "parallel")]
    if anchors.len() >= 32 {
        return anchors
            .par_iter()
            .filter_map(|&anchor| {
                search_anchor(board, anchor, subsets_by_len, max_subset_len, tie_break)
            })
            .reduce_with(|a, b| pick_better(a, b, tie_break));
    }

    anchors
        .iter()
        .filter_map(|&anchor| {
            search_anchor(board, anchor, subsets_by_len, max_subset_len, tie_break)
        })
        .reduce(|a, b| pick_better(a, b, tie_break))
}

fn search_anchor(
    board: &Board,
    anchor: Coord,
    subsets_by_len: &[Vec<HandSubset>; 7],
    max_subset_len: usize,
    tie_break: TieBreak,
) -> Option<Candidate> {
    let mut best: Option<Candidate> = None;

    for axis in Axis::ALL {
        for lo_delta in -5i32..=0 {
            if board.get(anchor.offset(axis, lo_delta)).is_some() {
                continue;
            }
            for hi_delta in 0i32..=5 {
                if hi_delta - lo_delta + 1 > 6 {
                    break;
                }
                if lo_delta == 0 && hi_delta == 0 && axis == Axis::Vertical {
                    // Single-tile placement is already evaluated under Axis::Horizontal.
                    continue;
                }
                if board.get(anchor.offset(axis, hi_delta)).is_some() {
                    continue;
                }

                // Extend interval across contiguous existing tiles on both ends.
                let mut full_lo = lo_delta;
                while board.get(anchor.offset(axis, full_lo - 1)).is_some() {
                    full_lo -= 1;
                }
                let mut full_hi = hi_delta;
                while board.get(anchor.offset(axis, full_hi + 1)).is_some() {
                    full_hi += 1;
                }
                let full_len = (full_hi - full_lo + 1) as usize;
                if full_len > 6 {
                    continue;
                }

                let mut empty_slots = [Coord::new(0, 0); 6];
                let mut k = 0usize;
                let mut existing_tiles = [Tile(0); 6];
                let mut existing_len = 0usize;
                for delta in full_lo..=full_hi {
                    let c = anchor.offset(axis, delta);
                    if let Some(tile) = board.get(c) {
                        existing_tiles[existing_len] = tile;
                        existing_len += 1;
                    } else {
                        empty_slots[k] = c;
                        k += 1;
                    }
                }
                if k == 0 || k > max_subset_len || subsets_by_len[k].is_empty() {
                    continue;
                }

                let existing_slice = &existing_tiles[..existing_len];
                let Some(main_allowed) = allowed_tiles_for_line(existing_slice) else {
                    continue;
                };
                let (existing_color_mask, existing_shape_mask) = attribute_masks(existing_slice);

                let mut slot_checks = [CrossCheck::default(); 6];
                for i in 0..k {
                    slot_checks[i] = board.cross_check(empty_slots[i]);
                }
                let slot_checks_slice = &slot_checks[..k];
                let score = compute_geometry_score(full_len, axis, slot_checks_slice);

                // Early upper-bound prune against local best.
                if let Some(cur) = &best {
                    match score.points.cmp(&cur.score.points) {
                        Ordering::Less => continue,
                        Ordering::Equal
                            if tie_break == TieBreak::AvoidFiveLine
                                && score.five_lines_created > cur.score.five_lines_created =>
                        {
                            continue;
                        }
                        _ => {}
                    }
                }

                let mut assigned = [Tile(0); 6];
                let mut used = [false; 6];
                for subset in &subsets_by_len[k] {
                    if (subset.mask.0 & main_allowed.0) != subset.mask.0 {
                        continue;
                    }
                    let combined_colors = existing_color_mask | subset.color_mask;
                    let combined_shapes = existing_shape_mask | subset.shape_mask;
                    if combined_colors.count_ones() != 1 && combined_shapes.count_ones() != 1 {
                        continue;
                    }
                    if !slot_checks_slice
                        .iter()
                        .all(|cc| (cc.allowed_for_move_axis(axis).0 & subset.mask.0) != 0)
                    {
                        continue;
                    }

                    used.fill(false);
                    if find_first_valid_assignment(
                        0,
                        &subset.tiles,
                        slot_checks_slice,
                        axis,
                        &mut used,
                        &mut assigned[..k],
                    ) {
                        let placements: Vec<(Coord, Tile)> = empty_slots[..k]
                            .iter()
                            .copied()
                            .zip(assigned[..k].iter().copied())
                            .collect();
                        let cand = Candidate {
                            placements,
                            axis,
                            score,
                        };
                        best = Some(match best {
                            Some(cur) => pick_better(cur, cand, tie_break),
                            None => cand,
                        });
                    }
                }
            }
        }
    }

    best
}

fn attribute_masks(tiles: &[Tile]) -> (u8, u8) {
    let mut color_mask = 0u8;
    let mut shape_mask = 0u8;
    for &t in tiles {
        color_mask |= t.color_bit();
        shape_mask |= t.shape_bit();
    }
    (color_mask, shape_mask)
}

fn compute_geometry_score(
    full_len: usize,
    axis: Axis,
    slot_checks: &[CrossCheck],
) -> PlacementScore {
    let mut score = PlacementScore::default();
    if full_len >= 2 {
        score.points += full_len as u32;
        if full_len == 6 {
            score.points += 6;
            score.qwirkles += 1;
        } else if full_len == 5 {
            score.five_lines_created += 1;
        }
    }
    for cc in slot_checks {
        let existing_cross = cc.cross_len_for_move_axis(axis) as usize;
        if existing_cross >= 1 {
            let cross_len = existing_cross + 1;
            score.points += cross_len as u32;
            if cross_len == 6 {
                score.points += 6;
                score.qwirkles += 1;
            } else if cross_len == 5 {
                score.five_lines_created += 1;
            }
        }
    }
    score
}

/// Finds the lexicographically smallest valid assignment of sorted `tiles` into `slot_checks`.
fn find_first_valid_assignment(
    slot_idx: usize,
    tiles: &[Tile],
    slot_checks: &[CrossCheck],
    axis: Axis,
    used: &mut [bool; 6],
    assigned: &mut [Tile],
) -> bool {
    if slot_idx == slot_checks.len() {
        return true;
    }
    let allowed = slot_checks[slot_idx].allowed_for_move_axis(axis);
    for (i, &tile) in tiles.iter().enumerate() {
        if used[i] || !allowed.contains_tile(tile) {
            continue;
        }
        used[i] = true;
        assigned[slot_idx] = tile;
        if find_first_valid_assignment(slot_idx + 1, tiles, slot_checks, axis, used, assigned) {
            return true;
        }
        used[i] = false;
    }
    false
}

fn compare_candidates(a: &Candidate, b: &Candidate, tie_break: TieBreak) -> Ordering {
    match a.score.points.cmp(&b.score.points) {
        Ordering::Greater => return Ordering::Greater,
        Ordering::Less => return Ordering::Less,
        Ordering::Equal => {}
    }
    if tie_break == TieBreak::AvoidFiveLine {
        match b.score.five_lines_created.cmp(&a.score.five_lines_created) {
            Ordering::Greater => return Ordering::Greater,
            Ordering::Less => return Ordering::Less,
            Ordering::Equal => {}
        }
    }
    // Lexicographically smaller placement list wins.
    match b.placements.cmp(&a.placements) {
        Ordering::Equal => match (a.axis, b.axis) {
            (Axis::Horizontal, Axis::Vertical) => Ordering::Greater,
            (Axis::Vertical, Axis::Horizontal) => Ordering::Less,
            _ => Ordering::Equal,
        },
        ord => ord,
    }
}

fn pick_better(a: Candidate, b: Candidate, tie_break: TieBreak) -> Candidate {
    if compare_candidates(&b, &a, tie_break) == Ordering::Greater {
        b
    } else {
        a
    }
}

/// Chooses up to `min(hand.len(), bag_remaining)` tiles to swap, keeping the strongest
/// unique color or shape synergy group when one has size ≥ 2.
fn choose_swap_indices(hand: &[Tile], bag_remaining: usize) -> Vec<usize> {
    let max_swap = hand.len().min(bag_remaining);
    if max_swap == 0 {
        return Vec::new();
    }

    let mut best_keep_count = 0usize;
    let mut best_keep: Vec<bool> = vec![false; hand.len()];

    for c in 0..6u8 {
        let mut seen = 0u8;
        let mut keep = vec![false; hand.len()];
        let mut count = 0usize;
        for (i, &tile) in hand.iter().enumerate() {
            if tile.color_u8() == c && (seen & tile.shape_bit()) == 0 {
                seen |= tile.shape_bit();
                keep[i] = true;
                count += 1;
            }
        }
        if count > best_keep_count {
            best_keep_count = count;
            best_keep = keep;
        }
    }

    for s in 0..6u8 {
        let mut seen = 0u8;
        let mut keep = vec![false; hand.len()];
        let mut count = 0usize;
        for (i, &tile) in hand.iter().enumerate() {
            if tile.shape_u8() == s && (seen & tile.color_bit()) == 0 {
                seen |= tile.color_bit();
                keep[i] = true;
                count += 1;
            }
        }
        if count > best_keep_count {
            best_keep_count = count;
            best_keep = keep;
        }
    }

    let mut indices: Vec<usize> = if best_keep_count >= 2 && best_keep_count < hand.len() {
        (0..hand.len()).filter(|&i| !best_keep[i]).collect()
    } else {
        (0..hand.len()).collect()
    };
    indices.truncate(max_swap);
    indices
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Color, Shape};

    #[test]
    fn solver_is_deterministic_and_matches_brute_force_score() {
        let mut board = Board::new();
        board
            .apply_move(&[
                (Coord::new(0, 0), Tile::new(Color::Red, Shape::Circle)),
                (Coord::new(1, 0), Tile::new(Color::Red, Shape::Square)),
                (Coord::new(2, 0), Tile::new(Color::Red, Shape::Diamond)),
            ])
            .unwrap();
        board
            .apply_move(&[
                (Coord::new(1, 1), Tile::new(Color::Blue, Shape::Square)),
                (Coord::new(1, 2), Tile::new(Color::Green, Shape::Square)),
            ])
            .unwrap();

        let hand = vec![
            Tile::new(Color::Red, Shape::Clover),
            Tile::new(Color::Red, Shape::FourPointStar),
            Tile::new(Color::Yellow, Shape::Square),
            Tile::new(Color::Yellow, Shape::Clover),
            Tile::new(Color::Blue, Shape::Clover),
        ];
        let cfg = SolverConfig::default();

        let first = BestMoveSolver::find_best_move(&board, &hand, 50, &cfg);
        let second = BestMoveSolver::find_best_move(&board, &hand, 50, &cfg);
        assert_eq!(first, second);

        let MoveChoice::Place {
            placements, score, ..
        } = first
        else {
            panic!("expected placement");
        };
        assert_eq!(board.validate_and_score_move(&placements), Ok(score));

        // Brute-force check over all anchors, axes, and single-tile placements (sanity bound)
        // plus multi-tile subsets along board bounds.
        let best_bf = brute_force_best_score(&board, &hand);
        assert_eq!(
            score.points, best_bf,
            "solver missed higher-scoring move (got {}, brute-force {})",
            score.points, best_bf
        );
    }

    fn brute_force_best_score(board: &Board, hand: &[Tile]) -> u32 {
        let b = board.bounds().unwrap().padded(2);
        let mut best = 0u32;
        let mut unique = hand.to_vec();
        unique.sort_unstable();
        unique.dedup();
        let u = unique.len();

        for mask in 1usize..(1 << u) {
            let subset: Vec<Tile> = unique
                .iter()
                .enumerate()
                .filter(|&(i, _)| (mask & (1 << i)) != 0)
                .map(|(_, &t)| t)
                .collect();
            if allowed_tiles_for_line(&subset).is_none() {
                continue;
            }
            for axis in Axis::ALL {
                for y in b.min_y..=b.max_y {
                    for x in b.min_x..=b.max_x {
                        let start = Coord::new(x, y);
                        if board.get(start).is_some() {
                            continue;
                        }
                        let mut slots = Vec::with_capacity(subset.len());
                        let mut cur = start;
                        while slots.len() < subset.len() {
                            if board.get(cur).is_none() {
                                slots.push(cur);
                            }
                            cur = cur.offset(axis, 1);
                            if (cur.x - start.x).abs() + (cur.y - start.y).abs() > 6 {
                                break;
                            }
                        }
                        if slots.len() != subset.len() {
                            continue;
                        }
                        let mut used = vec![false; subset.len()];
                        let mut cur_p = Vec::with_capacity(subset.len());
                        permute_bf(board, &slots, &subset, &mut used, &mut cur_p, &mut best);
                    }
                }
            }
        }
        best
    }

    fn permute_bf(
        board: &Board,
        slots: &[Coord],
        tiles: &[Tile],
        used: &mut [bool],
        acc: &mut Vec<(Coord, Tile)>,
        best: &mut u32,
    ) {
        if acc.len() == slots.len() {
            if let Ok(s) = board.validate_and_score_move(acc) {
                *best = (*best).max(s.points);
            }
            return;
        }
        let slot = slots[acc.len()];
        for (i, &t) in tiles.iter().enumerate() {
            if used[i] {
                continue;
            }
            used[i] = true;
            acc.push((slot, t));
            permute_bf(board, slots, tiles, used, acc, best);
            acc.pop();
            used[i] = false;
        }
    }

    #[test]
    fn avoid_five_line_tie_break_and_swap_fallback() {
        let mut board = Board::new();
        // Two separate 4-tile red lines or a single 4-tile red line + perpendicular branch.
        board
            .apply_move(&[
                (Coord::new(0, 0), Tile::new(Color::Red, Shape::Circle)),
                (Coord::new(1, 0), Tile::new(Color::Red, Shape::Square)),
                (Coord::new(2, 0), Tile::new(Color::Red, Shape::Diamond)),
                (
                    Coord::new(3, 0),
                    Tile::new(Color::Red, Shape::FourPointStar),
                ),
            ])
            .unwrap();
        // Hand has one tile that extends the 4-line into a 5-line (scores 5) and one that
        // extends downward? Give two moves of equal score 2: one turns a 1-tile cross into 2,
        // wait: extending a 4-line gives 5. Create a second 3-tile line so a 2-tile move gives 5.
        board
            .apply_move(&[
                (Coord::new(1, 1), Tile::new(Color::Blue, Shape::Square)),
                (Coord::new(1, 2), Tile::new(Color::Green, Shape::Square)),
            ])
            .unwrap();
        // Extend (3,0)->(4,0) red clover gives 5 (creates 1 five-line).
        // Play at (1,-1) yellow square gives 4 (not tied). Instead compare AvoidFiveLine directly
        // via compare_candidates.
        let c_five = Candidate {
            placements: vec![(Coord::new(0, 0), Tile::new(Color::Red, Shape::Circle))],
            axis: Axis::Horizontal,
            score: PlacementScore {
                points: 5,
                qwirkles: 0,
                five_lines_created: 1,
            },
        };
        let c_safe = Candidate {
            placements: vec![(Coord::new(9, 9), Tile::new(Color::Blue, Shape::Square))],
            axis: Axis::Horizontal,
            score: PlacementScore {
                points: 5,
                qwirkles: 0,
                five_lines_created: 0,
            },
        };
        assert_eq!(
            compare_candidates(&c_safe, &c_five, TieBreak::AvoidFiveLine),
            Ordering::Greater
        );
        assert_eq!(
            compare_candidates(&c_five, &c_safe, TieBreak::Lexicographic),
            Ordering::Greater
        );

        // Swap threshold forces swap when bag is non-empty.
        let hand = vec![Tile::new(Color::Purple, Shape::Clover)];
        let choice = BestMoveSolver::find_best_move(
            &board,
            &hand,
            10,
            &SolverConfig {
                swap_threshold: 10,
                tie_break: TieBreak::Lexicographic,
            },
        );
        assert!(matches!(choice, MoveChoice::Swap { .. }));

        // Empty bag overrides swap threshold and plays best move (or passes if none).
        let hand_playable = vec![Tile::new(Color::Red, Shape::Clover)];
        let choice_empty_bag = BestMoveSolver::find_best_move(
            &board,
            &hand_playable,
            0,
            &SolverConfig {
                swap_threshold: 10,
                tie_break: TieBreak::Lexicographic,
            },
        );
        assert!(matches!(choice_empty_bag, MoveChoice::Place { .. }));
    }
}
