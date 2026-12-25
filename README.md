# qwirkeling-around

Qwirkle simulation engine, Wave Function Collapse (WFC) generator, neobrutalist renderer, telemetry charts, video wipe/camera tools, and interactive WASM blog viewer.

See [CONTEXT.md](CONTEXT.md) for visual direction, Motion-Canvas v2 trace schema, and roadmap.

## Workspace Crates

- `crates/qwirkle-core`: Bit-packed tile model, 37-bit `TileMask`, unbounded board (`collect_scored_lines`), deterministic `TileBag`, stack-allocated parallel `BestMoveSolver` (`parallel` feature), pull/push `Observer` protocol (`HighlightKind`), `MetricsCsvObserver`, v2 `SimulationTrace`, `QwirkleSim`, JSON export.
- `crates/qwirkle-wfc`: Fixed-bounds `WfcGrid`, `CollapseGuide` (`UniformGuide` + heuristic `AffinityGuide`), sound committed-run/bridge propagation, exact lossless `domain_deltas`, Qwirkle completion detection, `VecDeque` backtracking + restarts.
- `crates/qwirkle-render`: Neobrutalist SVG & optional `raster` (`tiny-skia`) PNG backends, 4 color modes (`qwirkle`, `age-heatmap`, `player-territory`, `organic-biome`), `FixedBounds` & `SmoothFollow` cameras, `wipe`, `compare`, and stat-sheet SVG `chart` tools.
- `crates/qwirkle-wasm`: Lightweight WebAssembly bindings (`WasmEngine`, no `rayon`/`tiny-skia`) powering the interactive blog viewer.
- `crates/qwirkle-cli`: `qwirkle` CLI with `sim`, `wfc`, `render`, `wipe`, `compare`, and `chart` subcommands.
- `web/`: Standalone zero-bundler interactive blog viewer deployed via `.github/workflows/pages.yml` (`?embed=1&mode=wfc&seed=42&color=organic-biome`).

## Commands

```bash
# Build, test, lint
mise run build
mise run test
mise run fmt:rust
mise run clippy:rust

# Build & serve the interactive WASM blog viewer
mise run web:build
mise run web:serve   # open http://localhost:8080 (or ?embed=1)

# High-step stress tests + comparison sheets + SVG telemetry charts
mise run stresstest

# Sample smooth-follow timelapse & 4-mode wipe MP4s (requires ffmpeg)
mise run video:demo

# Single runs
mise run sim
mise run wfc
```
