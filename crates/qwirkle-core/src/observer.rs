//! Unified pull/push observability protocol for Qwirkle simulations, WFC, renderers, and GUIs.

use std::io::Write;

use serde::{Deserialize, Serialize};

use crate::model::{Axis, Bounds, Coord, PlacedTile, Tile};

/// Quantitative structural metrics captured at each snapshot.
#[derive(Copy, Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct StepMetrics {
    pub tile_count: usize,
    pub qwirkle_count: usize,
    pub perimeter: usize,
    pub bounding_area: u64,
    pub occupied_ratio: f64,
    pub compactness: f64,
}

/// Read-only view of a WFC cell's superposition domain for rendering or inspection.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
pub struct CellDomainView {
    pub coord: Coord,
    pub mask: u64,
    pub tile_candidates: u32,
    pub allows_empty: bool,
    pub collapsed: bool,
}

/// Self-contained point-in-time snapshot of a generator's board state.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct BoardSnapshot {
    pub step_index: usize,
    pub bounds: Option<Bounds>,
    pub tiles: Vec<PlacedTile>,
    pub anchors: Vec<Coord>,
    pub highlighted: Vec<Coord>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cell_domains: Option<Vec<CellDomainView>>,
    pub metrics: StepMetrics,
}

/// Player turn action recorded in `GenerationEvent::QwirkleTurn`.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TurnAction {
    Place {
        placements: Vec<PlacedTile>,
        axis: Axis,
    },
    Swap {
        count: usize,
    },
    Pass,
}

/// Outcome of a single WFC collapse step.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WfcOutcome {
    CollapsedTile {
        tile: Tile,
    },
    CollapsedEmpty,
    Contradiction {
        backtrack_count: usize,
        restarted: bool,
    },
}

/// Terminal status of a generator run.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RunStatus {
    Completed,
    StoppedEarly,
    MaxStepsReached,
    Failed { reason: String },
}

/// Tagged event stream emitted by all generators.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GenerationEvent {
    RunStarted {
        generator: String,
        seed: u64,
        metadata: serde_json::Value,
    },
    QwirkleTurn {
        turn_index: usize,
        player_id: usize,
        action: TurnAction,
        score_gained: u32,
        qwirkles_scored: u8,
        player_scores: Vec<u32>,
        bag_remaining: usize,
        anchor_count: usize,
    },
    WfcStep {
        step_index: usize,
        coord: Coord,
        outcome: WfcOutcome,
        entropy_before: f64,
        candidates_before: u32,
        propagated_cells: usize,
        collapsed_count: usize,
        total_cells: usize,
    },
    RunFinished {
        total_steps: usize,
        total_tiles_placed: usize,
        status: RunStatus,
        summary: serde_json::Value,
    },
}

/// Controls when an [`Observer`] requests full [`BoardSnapshot`] materialization.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotPolicy {
    #[default]
    Never,
    EveryStep,
    EveryN(usize),
    FinalOnly,
}

impl SnapshotPolicy {
    pub const fn should_capture(self, step_index: usize, is_final: bool) -> bool {
        match self {
            SnapshotPolicy::Never => false,
            SnapshotPolicy::EveryStep => true,
            SnapshotPolicy::EveryN(0) => is_final,
            SnapshotPolicy::EveryN(n) => is_final || step_index.is_multiple_of(n),
            SnapshotPolicy::FinalOnly => is_final,
        }
    }

    pub fn merge(self, other: Self) -> Self {
        use SnapshotPolicy::*;
        match (self, other) {
            (EveryStep, _) | (_, EveryStep) => EveryStep,
            (Never, x) | (x, Never) => x,
            (FinalOnly, x) | (x, FinalOnly) => x,
            (EveryN(a), EveryN(b)) => {
                if a == 0 {
                    EveryN(b)
                } else if b == 0 {
                    EveryN(a)
                } else {
                    EveryN(gcd(a, b))
                }
            }
        }
    }
}

fn gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        let t = b;
        b = a % b;
        a = t;
    }
    a
}

/// Sink receiving generator events and optional snapshots.
pub trait Observer {
    fn snapshot_policy(&self) -> SnapshotPolicy {
        SnapshotPolicy::Never
    }

    fn on_event(&mut self, event: &GenerationEvent, snapshot: Option<&BoardSnapshot>);
}

/// Observer that discards all events.
#[derive(Copy, Clone, Debug, Default)]
pub struct NoopObserver;

impl Observer for NoopObserver {
    fn on_event(&mut self, _event: &GenerationEvent, _snapshot: Option<&BoardSnapshot>) {}
}

/// Fan-out observer that computes snapshots at most once per step across all children.
#[derive(Default)]
pub struct MultiObserver {
    observers: Vec<Box<dyn Observer>>,
}

impl MultiObserver {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push<O: Observer + 'static>(&mut self, observer: O) {
        self.observers.push(Box::new(observer));
    }
}

impl Observer for MultiObserver {
    fn snapshot_policy(&self) -> SnapshotPolicy {
        self.observers
            .iter()
            .fold(SnapshotPolicy::Never, |acc, obs| {
                acc.merge(obs.snapshot_policy())
            })
    }

    fn on_event(&mut self, event: &GenerationEvent, snapshot: Option<&BoardSnapshot>) {
        for obs in &mut self.observers {
            obs.on_event(event, snapshot);
        }
    }
}

/// Single event + optional snapshot record stored in a [`SimulationTrace`].
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct TraceRecord {
    pub event: GenerationEvent,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<BoardSnapshot>,
}

/// Complete serialized trace of a generator run for replay, blog inspection, or video rendering.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct SimulationTrace {
    pub format_version: u32,
    pub generator: String,
    pub seed: u64,
    pub metadata: serde_json::Value,
    pub records: Vec<TraceRecord>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub final_snapshot: Option<BoardSnapshot>,
}

impl SimulationTrace {
    pub const FORMAT_VERSION: u32 = 1;

    /// Returns the union bounding box across the final snapshot and any recorded snapshots.
    pub fn final_bounds(&self) -> Option<Bounds> {
        let mut acc = self.final_snapshot.as_ref().and_then(|s| s.bounds);
        for rec in &self.records {
            if let Some(b) = rec.snapshot.as_ref().and_then(|s| s.bounds) {
                acc = Some(match acc {
                    Some(prev) => prev.union(b),
                    None => b,
                });
            }
        }
        acc
    }
}

/// In-memory observer that collects a full [`SimulationTrace`].
#[derive(Clone, Debug)]
pub struct RecordingObserver {
    policy: SnapshotPolicy,
    generator: String,
    seed: u64,
    metadata: serde_json::Value,
    records: Vec<TraceRecord>,
    final_snapshot: Option<BoardSnapshot>,
}

impl RecordingObserver {
    pub fn new(policy: SnapshotPolicy) -> Self {
        Self {
            policy,
            generator: String::new(),
            seed: 0,
            metadata: serde_json::Value::Null,
            records: Vec::new(),
            final_snapshot: None,
        }
    }

    pub fn into_trace(self) -> SimulationTrace {
        SimulationTrace {
            format_version: SimulationTrace::FORMAT_VERSION,
            generator: self.generator,
            seed: self.seed,
            metadata: self.metadata,
            records: self.records,
            final_snapshot: self.final_snapshot,
        }
    }
}

impl Observer for RecordingObserver {
    fn snapshot_policy(&self) -> SnapshotPolicy {
        self.policy
    }

    fn on_event(&mut self, event: &GenerationEvent, snapshot: Option<&BoardSnapshot>) {
        match event {
            GenerationEvent::RunStarted {
                generator,
                seed,
                metadata,
            } => {
                self.generator = generator.clone();
                self.seed = *seed;
                self.metadata = metadata.clone();
            }
            GenerationEvent::RunFinished { .. } => {
                if let Some(snap) = snapshot {
                    self.final_snapshot = Some(snap.clone());
                }
            }
            _ => {}
        }
        self.records.push(TraceRecord {
            event: event.clone(),
            snapshot: snapshot.cloned(),
        });
    }
}

/// Closure-backed observer for lightweight integration with channels, GUIs, or custom sinks.
pub struct FnObserver<F> {
    policy: SnapshotPolicy,
    callback: F,
}

impl<F> FnObserver<F>
where
    F: FnMut(&GenerationEvent, Option<&BoardSnapshot>),
{
    pub fn new(policy: SnapshotPolicy, callback: F) -> Self {
        Self { policy, callback }
    }
}

impl<F> Observer for FnObserver<F>
where
    F: FnMut(&GenerationEvent, Option<&BoardSnapshot>),
{
    fn snapshot_policy(&self) -> SnapshotPolicy {
        self.policy
    }

    fn on_event(&mut self, event: &GenerationEvent, snapshot: Option<&BoardSnapshot>) {
        (self.callback)(event, snapshot);
    }
}

/// Streams each event (and optional snapshot) as a single JSON line.
pub struct JsonLinesObserver<W: Write> {
    writer: W,
    policy: SnapshotPolicy,
    error: Option<String>,
}

impl<W: Write> JsonLinesObserver<W> {
    pub fn new(writer: W, policy: SnapshotPolicy) -> Self {
        Self {
            writer,
            policy,
            error: None,
        }
    }

    pub fn take_error(&mut self) -> Option<String> {
        self.error.take()
    }

    pub fn into_inner(self) -> W {
        self.writer
    }
}

impl<W: Write> Observer for JsonLinesObserver<W> {
    fn snapshot_policy(&self) -> SnapshotPolicy {
        self.policy
    }

    fn on_event(&mut self, event: &GenerationEvent, snapshot: Option<&BoardSnapshot>) {
        if self.error.is_some() {
            return;
        }
        let rec = TraceRecord {
            event: event.clone(),
            snapshot: snapshot.cloned(),
        };
        if let Err(err) = serde_json::to_writer(&mut self.writer, &rec)
            .map_err(|e| e.to_string())
            .and_then(|()| writeln!(self.writer).map_err(|e| e.to_string()))
        {
            self.error = Some(err);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_policy_capture_and_merge() {
        assert!(!SnapshotPolicy::Never.should_capture(0, true));
        assert!(SnapshotPolicy::EveryStep.should_capture(3, false));
        assert!(SnapshotPolicy::FinalOnly.should_capture(10, true));
        assert!(!SnapshotPolicy::FinalOnly.should_capture(10, false));
        assert!(SnapshotPolicy::EveryN(5).should_capture(10, false));
        assert!(!SnapshotPolicy::EveryN(5).should_capture(7, false));
        assert!(SnapshotPolicy::EveryN(5).should_capture(7, true));

        assert_eq!(
            SnapshotPolicy::EveryN(4).merge(SnapshotPolicy::EveryN(6)),
            SnapshotPolicy::EveryN(2)
        );
        assert_eq!(
            SnapshotPolicy::FinalOnly.merge(SnapshotPolicy::EveryStep),
            SnapshotPolicy::EveryStep
        );
    }
}
