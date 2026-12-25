# qwirkeling-around

Qwirkle simulation engine, Wave Function Collapse (WFC) generator, organic structure visualizer, and sandbox for future Neural-Guided WFC and classical RL experiments in Rust.

See [CONTEXT.md](CONTEXT.md) for architecture notes, observability design, and the video/blog-post endgoal.

## Workspace Crates

- `crates/qwirkle-core`: Bit-packed tile model, 37-bit `TileMask`, unbounded board with incremental cross-checks, deterministic `TileBag`, parallel exhaustive `BestMoveSolver`, pull/push `Observer` protocol, `QwirkleSim`, and JSON export.
- `crates/qwirkle-wfc`: Fixed-bounds `WfcGrid`, pluggable `CollapseGuide` trait, sound committed-run/bridge line propagation, bounded backtracking + restarts, and `WfcGenerator`.
- `crates/qwirkle-render`: Shared vector shape geometry, Dark/Light palettes, SVG and `tiny-skia` PNG renderers, WFC entropy/superposition overlay, `FrameExportObserver`, and parallel fixed-camera `render_trace_frames`.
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

# Export steady-camera animation frames and encode with ffmpeg
cargo run --release -p qwirkle-cli -- sim --players 4 --seed 42 --total-stones 108 \
  --out-json out/sim.json --include-snapshots --frames-dir out/sim_frames --show-anchors
ffmpeg -y -framerate 6 -i out/sim_frames/frame_%05d.png -pix_fmt yuv420p out/sim.mp4

# Re-render a saved trace offline with a different theme or cell size
cargo run --release -p qwirkle-cli -- render --trace out/sim.json \
  --theme light --cell-size 64 --out-svg out/sim_light.svg --out-png out/sim_light.png
```
