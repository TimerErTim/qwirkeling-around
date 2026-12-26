# Project Context & Endgoals

> Direction document, not a frozen spec. Repo conventions (`rust-toolchain.toml`, `.cargo/config.toml`, `mise.toml`, workspace layout) take precedence over earlier brainstorming notes.

## Endgoal: Video & Blog Post

The overarching goal of this project is to produce a **video and blog post** documenting:
- Qwirkle rule modeling and exhaustive parallel move generation,
- Organic structure generation emerging from deterministic play,
- Wave Function Collapse (WFC) with full line-constraint propagation,
- Neural-Guided WFC and classical RL extensions,
- Visual comparisons, step-by-step animations, and an interactive browser viewer.

### Visual Direction: Neobrutalist

All renderers (`qwirkle-render`), SVG charts, video transitions, and the WASM blog viewer (`web/`) share one cohesive **neobrutalist** style:
- Flat matte surfaces (`#141312` dark slate, `#F4EFE2` warm paper) — no blurry glassmorphism or soft gradients.
- Sharp square/tight-corner blocks, thick `#090807` ink borders, hard 100%-opaque offset drop shadows, crisp top/left bevels, crosshair gridlines.
- Semantic step cursors: Gold (`#FFD43B`) for placed tiles, Slate (`#ACA08A`) for sealed-empty cells, Red (`#F03E3E`) for backtracks/contradictions, Cyan (`#22D3EE`) strictly for cells pruned by propagation on the current step.
- WFC domain visibility: recessed `×` marks for cells collapsed to `Empty`, dimmed 36-pip unconstrained cells, full-bright constrained neighbor cells (`1..35` options) with neutral ink borders.
- 4 color modes: `Qwirkle` (dark stone tile + jewel colors), `AgeHeatmap` (ember ramp), `PlayerTerritory` (distinct player banner colors), `OrganicBiome` (tactical biome map).

### Observability & Motion Canvas v2 Trace Schema

- **Pull API**: every generator exposes `step() -> Option<GenerationEvent>` and `snapshot() -> BoardSnapshot`.
- **Push API**: every generator exposes `run_with_observer(&mut impl Observer)` with per-child `SnapshotPolicy` filtering so `MetricsCsvObserver` never bloats `RecordingObserver`'s JSON trace.
- **Motion-Canvas-ready `SimulationTrace` (`format_version = 2`)**:
  - Stores `final_bounds` upfront so animators know world extents on frame 0.
  - `QwirkleTurn` includes exact `scored_lines: Vec<ScoredLine>` (line coordinates, axis, points, `is_qwirkle`).
  - `WfcStep` includes lossless `domain_deltas: Vec<CellDomainDelta>` (`before_mask` → `after_mask` for the collapsed cell, every propagated cell, and backtrack recovery; `restarted: true` signals resetting all cells to `ALL_STATES`) plus `completed_qwirkles`.
  - `BoardSnapshot` includes `highlight_kind: HighlightKind` (`tile_placed`, `sealed_empty`, `contradiction`).
- **Offline rendering & storytelling tools**: `FixedBounds` & `SmoothFollow` video cameras, diagonal `wipe` transitions, hard-framed `compare` sheets, and stat-sheet SVG `chart` plots from `MetricsCsvObserver` CSVs.

## 1. Domain: Qwirkle

- 36 unique tiles: 6 colors × 6 shapes (standard set: 3 copies each = 108 stones).
- Lines have length 1–6 and share **either** exactly one color (all shapes distinct) **or** exactly one shape (all colors distinct).
- Completing a 6-tile line ("Qwirkle") awards +6 bonus points.

## 2. Active Workspace Crates

- **`crates/qwirkle-core`**: `model`, `board` (`collect_scored_lines`), `bag`, `solver` (stack-allocated inner loop, optional `parallel` feature), `observer` (`HighlightKind`, `ScoredLine`, `CellDomainDelta`, `MetricsCsvObserver`, v2 `SimulationTrace`, per-child `MultiObserver` dispatch), `sim`, `export`.
- **`crates/qwirkle-wfc`**: `grid`, `guide` (`CollapseGuide`, `UniformGuide` with O(1) entropy fast-path, `AffinityGuide`), `generator` (sound committed-run/bridge propagation, exact `domain_deltas`, Qwirkle detection, `VecDeque` backtracking + restarts), no `rayon` dependency.
- **`crates/qwirkle-render`**: Neobrutalist SVG (always available) & optional `raster` (`tiny-skia`) PNG backends (optional `parallel` feature), 4 color modes, `SmoothFollow` camera, `wipe`, `compare`, and `chart` SVG generators.
- **`crates/qwirkle-wasm`**: `cdylib` + `rlib` WebAssembly bindings (`WasmEngine`) compiled without `rayon`/`tiny-skia`, powering live browser Qwirkle/WFC playback, timeline scrubbing, SVG export, and Motion-Canvas v2 JSON export.
- **`crates/qwirkle-cli`**: `qwirkle` CLI with `sim`, `wfc`, `render`, `wipe`, `compare`, and `chart` subcommands, `swap_experiment` binary (`docs/experiments/swap_threshold/`), and `video_assets` transparent VP9-alpha `.webm` motion-graphics pack (`docs/video_assets.md`).
- **`web/`**: Zero-bundler standalone interactive blog viewer deployed to GitHub Pages (`.github/workflows/ci.yml` + `.github/workflows/main.yml`), supporting `?embed=1`, URL presets (`?mode=`, `?seed=`, `?color=`, `?players=`, `?stones=`, `?size=`, `?guide=`, `?autoplay=1`), up to `64×64` WFC grids and `2048` solver stones, `localStorage` persistence, system theme preference, keyframed precomputed runs, drag-and-drop v2 JSON trace replay, split-screen wipe slider, symbol-matrix hover inspector, mode-specific overlays/legends, live step feed, and sparklines.

## 3. Organic Structure Generation

- Anchors act as growth fronts (similar to Diffusion-Limited Aggregation).
- Local constraints prevent noise; greedy scoring forms dense clusters (Qwirkles) and long bridges.
- `color` → biome/material; `shape` → geometry/topology; `turn_index` → age/elevation.
- Fewer players / more stones → dense megaclusters; more players → fragmented dendrites.

## 4. Roadmap / Future Crates

- **`qwirkle-nn` (Neural-Guided WFC)**: local patch → ANN logits `z ∈ ℝ^37` plugged into `CollapseGuide` with hard WFC bitmasking; supervised training on Rust solver games.
- **`qwirkle-rl` (Classical RL, non-deep)**: linear `TD(λ)` / SARSA over compact features and MCTS (UCB1) guiding WFC collapse order.
