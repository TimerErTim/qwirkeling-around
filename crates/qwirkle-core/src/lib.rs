//! Core Qwirkle engine: tile model, unbounded board, bag, exhaustive solver,
//! observability protocol, simulation loop, and JSON export.

pub mod bag;
pub mod board;
pub mod export;
pub mod model;
pub mod observer;
pub mod sim;
pub mod solver;

pub use bag::TileBag;
pub use board::{Board, BoardError, CrossCheck, PlacementScore, ScoredLine};
pub use export::{ensure_parent_dir, read_trace_json, write_snapshot_json, write_trace_json};
pub use model::{
    Axis, Bounds, Color, Coord, PlacedTile, Shape, Tile, TileMask, allowed_tiles_for_line,
};
pub use observer::{
    BoardSnapshot, CellDomainDelta, CellDomainView, FnObserver, GenerationEvent, HighlightKind,
    JsonLinesObserver, MetricsCsvObserver, MultiObserver, NoopObserver, Observer,
    RecordingObserver, RunStatus, SimulationTrace, SnapshotPolicy, StepMetrics, TraceRecord,
    TurnAction, WfcOutcome, event_step_info,
};
pub use sim::{QwirkleSim, SimConfig};
pub use solver::{BestMoveSolver, MoveChoice, SolverConfig, TieBreak};
