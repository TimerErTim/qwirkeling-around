//! Deterministic Qwirkle simulation loop with dual pull (`step`) and push (`Observer`) APIs.

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::bag::TileBag;
use crate::board::Board;
use crate::model::{Coord, PlacedTile, Tile};
use crate::observer::{
    BoardSnapshot, GenerationEvent, HighlightKind, Observer, RunStatus, TurnAction,
};
use crate::solver::{BestMoveSolver, MoveChoice, SolverConfig, TieBreak};

/// Configuration for [`QwirkleSim`].
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
pub struct SimConfig {
    pub players: usize,
    pub seed: u64,
    pub total_stones: usize,
    pub hand_size: usize,
    pub swap_threshold: u32,
    #[serde(default)]
    pub player_swap_thresholds: Vec<u32>,
    pub tie_break: TieBreak,
    pub max_turns: Option<usize>,
    pub max_consecutive_non_place_rounds: usize,
}

impl Default for SimConfig {
    fn default() -> Self {
        Self {
            players: 4,
            seed: 42,
            total_stones: 108,
            hand_size: 6,
            swap_threshold: 0,
            player_swap_thresholds: Vec::new(),
            tie_break: TieBreak::Lexicographic,
            max_turns: None,
            max_consecutive_non_place_rounds: 4,
        }
    }
}

/// Deterministic Qwirkle game simulator supporting pull and push observability.
pub struct QwirkleSim {
    config: SimConfig,
    board: Board,
    bag: TileBag,
    hands: Vec<Vec<Tile>>,
    scores: Vec<u32>,
    history: Vec<PlacedTile>,
    turn_index: usize,
    current_player: usize,
    consecutive_passes: usize,
    consecutive_non_place: usize,
    finished: bool,
    status: RunStatus,
    last_highlighted: Vec<Coord>,
    last_completed_qwirkles: Vec<Vec<Coord>>,
    end_bonus_awarded: bool,
}

impl QwirkleSim {
    pub fn new(mut config: SimConfig) -> Self {
        config.players = config.players.max(1);
        config.hand_size = config.hand_size.clamp(1, 6);
        config.max_consecutive_non_place_rounds = config.max_consecutive_non_place_rounds.max(1);

        let mut bag = TileBag::new(config.seed, config.total_stones);
        let mut hands = Vec::with_capacity(config.players);
        for _ in 0..config.players {
            let mut hand = Vec::with_capacity(config.hand_size);
            bag.draw_into(&mut hand, config.hand_size);
            hands.push(hand);
        }
        let scores = vec![0u32; config.players];

        Self {
            config,
            board: Board::new(),
            bag,
            hands,
            scores,
            history: Vec::new(),
            turn_index: 0,
            current_player: 0,
            consecutive_passes: 0,
            consecutive_non_place: 0,
            finished: false,
            status: RunStatus::Completed,
            last_highlighted: Vec::new(),
            last_completed_qwirkles: Vec::new(),
            end_bonus_awarded: false,
        }
    }

    pub fn config(&self) -> &SimConfig {
        &self.config
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    pub fn scores(&self) -> &[u32] {
        &self.scores
    }

    pub fn hands(&self) -> &[Vec<Tile>] {
        &self.hands
    }

    pub fn history(&self) -> &[PlacedTile] {
        &self.history
    }

    pub fn turn_index(&self) -> usize {
        self.turn_index
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn status(&self) -> &RunStatus {
        &self.status
    }

    /// Advances the simulation by one turn, returning the emitted event or `None` once finished.
    pub fn step(&mut self) -> Option<GenerationEvent> {
        if self.finished {
            return None;
        }
        if let Some(max) = self.config.max_turns
            && self.turn_index >= max
        {
            self.finished = true;
            self.status = RunStatus::MaxStepsReached;
            return None;
        }

        let player_id = self.current_player;
        let turn_index = self.turn_index;
        let swap_threshold = self
            .config
            .player_swap_thresholds
            .get(player_id)
            .copied()
            .unwrap_or(self.config.swap_threshold);
        let solver_cfg = SolverConfig {
            swap_threshold,
            tie_break: self.config.tie_break,
        };

        let choice = BestMoveSolver::find_best_move(
            &self.board,
            &self.hands[player_id],
            self.bag.remaining(),
            &solver_cfg,
        );

        let (action, score_gained, qwirkles_scored, scored_lines) = match choice {
            MoveChoice::Place {
                placements,
                axis,
                score,
            } => {
                let was_empty = self.board.is_empty();
                let applied = self
                    .board
                    .apply_move(&placements)
                    .expect("solver must only emit legal moves");
                debug_assert_eq!(applied, score);
                let scored_lines = self.board.collect_scored_lines(&placements, was_empty);
                self.last_completed_qwirkles = scored_lines
                    .iter()
                    .filter(|l| l.is_qwirkle)
                    .map(|l| l.coords.clone())
                    .collect();

                let mut placed_records = Vec::with_capacity(placements.len());
                self.last_highlighted.clear();
                for (coord, tile) in placements {
                    remove_one_tile(&mut self.hands[player_id], tile);
                    let pt = PlacedTile {
                        coord,
                        tile,
                        step_index: turn_index,
                        player_id: Some(player_id),
                    };
                    self.history.push(pt);
                    placed_records.push(pt);
                    self.last_highlighted.push(coord);
                }

                self.bag
                    .draw_into(&mut self.hands[player_id], self.config.hand_size);

                let mut total_points = score.points;
                if self.bag.is_empty()
                    && self.hands[player_id].is_empty()
                    && !self.end_bonus_awarded
                {
                    total_points += 6;
                    self.end_bonus_awarded = true;
                    self.finished = true;
                    self.status = RunStatus::Completed;
                }
                self.scores[player_id] += total_points;
                self.consecutive_passes = 0;
                self.consecutive_non_place = 0;

                (
                    TurnAction::Place {
                        placements: placed_records,
                        axis,
                    },
                    total_points,
                    score.qwirkles,
                    scored_lines,
                )
            }
            MoveChoice::Swap { indices } => {
                self.last_highlighted.clear();
                self.last_completed_qwirkles.clear();
                let count = self.bag.swap(&mut self.hands[player_id], &indices);
                if count == 0 {
                    self.consecutive_passes += 1;
                    self.consecutive_non_place += 1;
                    (TurnAction::Pass, 0, 0, Vec::new())
                } else {
                    self.consecutive_passes = 0;
                    self.consecutive_non_place += 1;
                    (TurnAction::Swap { count }, 0, 0, Vec::new())
                }
            }
            MoveChoice::Pass => {
                self.last_highlighted.clear();
                self.last_completed_qwirkles.clear();
                self.consecutive_passes += 1;
                self.consecutive_non_place += 1;
                (TurnAction::Pass, 0, 0, Vec::new())
            }
        };

        self.turn_index += 1;
        self.current_player = (self.current_player + 1) % self.config.players;

        if !self.finished {
            let max_non_place = self
                .config
                .players
                .saturating_mul(self.config.max_consecutive_non_place_rounds);
            if self.consecutive_passes >= self.config.players
                || self.consecutive_non_place >= max_non_place
            {
                self.finished = true;
                self.status = RunStatus::Completed;
            }
        }

        Some(GenerationEvent::QwirkleTurn {
            turn_index,
            player_id,
            action,
            score_gained,
            qwirkles_scored,
            scored_lines,
            player_scores: self.scores.clone(),
            bag_remaining: self.bag.remaining(),
            anchor_count: self.board.anchors().len(),
        })
    }

    /// Captures a deterministic, sorted snapshot of the current board state.
    pub fn snapshot(&self) -> BoardSnapshot {
        let mut tiles = self.history.clone();
        tiles.sort_by_key(|p| (p.coord.y, p.coord.x, p.step_index));
        let mut anchors: Vec<Coord> = self.board.anchors().iter().copied().collect();
        anchors.sort_unstable();
        BoardSnapshot {
            step_index: self.turn_index,
            bounds: self.board.bounds(),
            tiles,
            anchors,
            highlighted: self.last_highlighted.clone(),
            highlight_kind: HighlightKind::TilePlaced,
            propagated: Vec::new(),
            completed_qwirkles: self.last_completed_qwirkles.clone(),
            cell_domains: None,
            metrics: self.board.structural_metrics(),
        }
    }

    /// Runs the simulation to completion, emitting events and lazy snapshots to `observer`.
    pub fn run_with_observer<O: Observer + ?Sized>(&mut self, observer: &mut O) {
        let policy = observer.snapshot_policy();
        let start_event = GenerationEvent::RunStarted {
            generator: "qwirkle_sim".to_string(),
            seed: self.config.seed,
            metadata: json!({
                "players": self.config.players,
                "total_stones": self.config.total_stones,
                "hand_size": self.config.hand_size,
                "swap_threshold": self.config.swap_threshold,
                "tie_break": self.config.tie_break,
                "max_turns": self.config.max_turns,
            }),
        };
        observer.on_event(&start_event, None);

        while let Some(event) = self.step() {
            let snap = if policy.should_capture(self.turn_index, false) {
                Some(self.snapshot())
            } else {
                None
            };
            observer.on_event(&event, snap.as_ref());
        }

        let metrics = self.board.structural_metrics();
        let finish_event = GenerationEvent::RunFinished {
            total_steps: self.turn_index,
            total_tiles_placed: self.history.len(),
            status: self.status.clone(),
            summary: json!({
                "player_scores": self.scores,
                "bag_remaining": self.bag.remaining(),
                "qwirkle_count": metrics.qwirkle_count,
                "perimeter": metrics.perimeter,
                "bounding_area": metrics.bounding_area,
                "occupied_ratio": metrics.occupied_ratio,
                "compactness": metrics.compactness,
            }),
        };
        let final_snap = if policy.should_capture(self.turn_index, true) {
            Some(self.snapshot())
        } else {
            None
        };
        observer.on_event(&finish_event, final_snap.as_ref());
    }
}

fn remove_one_tile(hand: &mut Vec<Tile>, target: Tile) {
    if let Some(pos) = hand.iter().position(|&t| t == target) {
        hand.swap_remove(pos);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observer::{JsonLinesObserver, MultiObserver, RecordingObserver, SnapshotPolicy};

    #[test]
    fn full_four_player_game_stays_legal_and_roundtrips() {
        let mut sim = QwirkleSim::new(SimConfig {
            players: 4,
            seed: 42,
            total_stones: 108,
            ..SimConfig::default()
        });

        let mut jsonl_buf = Vec::<u8>::new();
        let mut recorder = RecordingObserver::new(SnapshotPolicy::EveryStep);
        sim.run_with_observer(&mut recorder);
        assert!(sim.board().validate_full_state().is_ok());
        assert!(sim.history().len() >= 90);

        let trace = recorder.into_trace();
        assert_eq!(trace.generator, "qwirkle_sim");
        assert!(matches!(
            trace.records.first().map(|r| &r.event),
            Some(GenerationEvent::RunStarted { .. })
        ));
        assert!(matches!(
            trace.records.last().map(|r| &r.event),
            Some(GenerationEvent::RunFinished { .. })
        ));
        assert!(trace.final_snapshot.is_some());

        let encoded = serde_json::to_string(&trace).unwrap();
        let decoded: crate::observer::SimulationTrace = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.records.len(), trace.records.len());

        // Check MultiObserver + JsonLinesObserver + cross-check consistency per step.
        let mut sim2 = QwirkleSim::new(SimConfig {
            players: 4,
            seed: 42,
            total_stones: 108,
            ..SimConfig::default()
        });
        let mut jsonl_obs = JsonLinesObserver::new(&mut jsonl_buf, SnapshotPolicy::FinalOnly);
        sim2.run_with_observer(&mut jsonl_obs);
        assert!(jsonl_obs.take_error().is_none());
        assert_eq!(sim2.scores(), sim.scores());
        let line_count = std::str::from_utf8(&jsonl_buf).unwrap().lines().count();
        assert_eq!(line_count, trace.records.len());

        let mut sim2b = QwirkleSim::new(SimConfig {
            players: 4,
            seed: 42,
            total_stones: 108,
            ..SimConfig::default()
        });
        let mut multi = MultiObserver::new();
        multi.push(RecordingObserver::new(SnapshotPolicy::Never));
        multi.push(RecordingObserver::new(SnapshotPolicy::FinalOnly));
        sim2b.run_with_observer(&mut multi);
        assert_eq!(sim2b.scores(), sim.scores());

        // Verify cross-checks remain exact after every turn.
        let mut sim3 = QwirkleSim::new(SimConfig {
            players: 1,
            seed: 99,
            total_stones: 300,
            ..SimConfig::default()
        });
        while sim3.step().is_some() {
            sim3.board().assert_cross_checks_consistent();
        }
        assert!(sim3.board().validate_full_state().is_ok());
    }

    #[test]
    fn per_player_swap_thresholds_override_global_default() {
        let mut sim = QwirkleSim::new(SimConfig {
            players: 2,
            seed: 42,
            total_stones: 108,
            swap_threshold: 0,
            player_swap_thresholds: vec![20, 0],
            ..SimConfig::default()
        });
        let e0 = sim.step().expect("turn 0");
        assert!(matches!(
            e0,
            GenerationEvent::QwirkleTurn {
                player_id: 0,
                action: TurnAction::Swap { .. },
                ..
            }
        ));
        let e1 = sim.step().expect("turn 1");
        assert!(matches!(
            e1,
            GenerationEvent::QwirkleTurn {
                player_id: 1,
                action: TurnAction::Place { .. },
                ..
            }
        ));

        // Empty per-player vector matches plain global swap_threshold.
        let mut sim_global = QwirkleSim::new(SimConfig {
            players: 2,
            seed: 42,
            total_stones: 108,
            swap_threshold: 3,
            player_swap_thresholds: Vec::new(),
            ..SimConfig::default()
        });
        let mut sim_explicit = QwirkleSim::new(SimConfig {
            players: 2,
            seed: 42,
            total_stones: 108,
            swap_threshold: 0,
            player_swap_thresholds: vec![3, 3],
            ..SimConfig::default()
        });
        while sim_global.step().is_some() {}
        while sim_explicit.step().is_some() {}
        assert_eq!(sim_global.scores(), sim_explicit.scores());
    }
}
