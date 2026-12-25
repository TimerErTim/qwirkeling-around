# qwirkeling-around

Qwirkle simulation engine, Wave Function Collapse (WFC) generator, organic structure visualizer, and sandbox for future Neural-Guided WFC and classical RL experiments in Rust.

See [CONTEXT.md](CONTEXT.md) for architecture notes, observability design, video/blog-post ideas, and roadmap.

## Workspace Crates

- `crates/qwirkle-core`: Bit-packed tile model, 37-bit `TileMask`, unbounded board with incremental cross-checks, deterministic `TileBag`, parallel exhaustive `BestMoveSolver` (stack-allocated inner loop), pull/push `Observer` protocol (`RecordingObserver`, `JsonLinesObserver`, `MetricsCsvObserver`, `MultiObserver`, `FnObserver`), `QwirkleSim`, and JSON export.
- `crates/qwirkle-wfc`: Fixed-bounds `WfcGrid`, pluggable `CollapseGuide` trait (`UniformGuide` with O(1) entropy fast-path + heuristic `AffinityGuide`), sound committed-run/bridge line propagation, bounded `VecDeque` backtracking + restarts, and `WfcGenerator`.
- `crates/qwirkle-render`: Shared vector shape geometry, Dark/Light themes, 4 color modes (`qwirkle`, `age-heatmap`, `player-territory`, `organic-biome`), `max_dim` auto-scaling, `FitSnapshot` / `FixedBounds` camera modes, SVG and `tiny-skia` PNG renderers, WFC entropy/superposition overlay, `FrameExportObserver`, and parallel fixed-camera `render_trace_frames`.
- `crates/qwirkle-cli`: `qwirkle` CLI with `sim`, `wfc`, and `render` subcommands.

## Commands

```bash
# Build & verify
mise run build
mise run test
mise run fmt:rust
mise run clippy:rust

# Deterministic Qwirkle simulation (JSON + PNG + SVG)
mise run sim

# Wave Function Collapse run (JSON + PNG + SVG)
mise run wfc

# High-step stress tests (5,000-stone sims + 80x80 WFC + multi-mode renders + CSV metrics)
mise run stresstest

# Export steady-camera animation frames and encode with ffmpeg
cargo run --release -p qwirkle-cli -- sim --players 4 --seed 42 --total-stones 108 \
  --out-json out/sim.json --include-snapshots --out-metrics-csv out/sim.csv \
  --frames-dir out/sim_frames --show-anchors
ffmpeg -y -framerate 6 -i out/sim_frames/frame_%05d.png -pix_fmt yuv420p out/sim.mp4

# Re-render a saved trace offline with a different color mode, theme, or max dimension
cargo run --release -p qwirkle-cli -- render --trace out/sim.json \
  --color-mode age-heatmap --max-dim 2400 --no-highlights --out-png out/sim_age.png

# WFC with heuristic AffinityGuide favoring longer runs and Qwirkles
cargo run --release -p qwirkle-cli -- wfc --width 80 --height 80 --seed 42 \
  --mode frontier --guide affinity --empty-weight 2.5 --line-bonus 2.5 \
  --max-dim 2400 --no-highlights --out-metrics-csv out/wfc_aff.csv --out-png out/wfc_aff.png
```
