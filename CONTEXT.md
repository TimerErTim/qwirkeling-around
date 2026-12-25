# Project Context & Endgoals

> Direction document, not a frozen spec. Repo conventions (`rust-toolchain.toml`, `.cargo/config.toml`, `mise.toml`, workspace layout) take precedence over earlier brainstorming notes.

## Endgoal: Video & Blog Post

The overarching goal of this project is to produce a **video and blog post** documenting:
- Qwirkle rule modeling and exhaustive parallel move generation,
- Organic structure generation emerging from deterministic play,
- Wave Function Collapse (WFC) with full line-constraint propagation,
- Neural-Guided WFC and classical RL extensions,
- Visual comparisons, step-by-step animations, and an interactive browser viewer.

### Visual Direction: Forged Neobrutalism

All renderers (`qwirkle-render`), SVG charts, video transitions, and the WASM blog viewer (`web/`) share one cohesive **Forged Neobrutalist** style infused with raw LOTR / tactical-RPG cartography:
- Flat matte stone/parchment surfaces (`#141312` Moria Slate dark, `#F4EFE2` Gondor Parchment light) — no blurry glassmorphism or SaaS gradients.
- Sharp square/tight-corner blocks, thick `#090807` pitch-ink borders, hard 100%-opaque offset drop shadows, chiseled top/left bevels, crosshair tactical gridlines.
- Ring-Gold (`#FFD43B`) active cursors and triple-outlined Qwirkle celebration frames; Mithril Cyan (`#22D3EE`) WFC propagation rings; square `6×6` superposition micro-pips.
- 4 color modes: `Qwirkle` (forged stone + jewel runes), `AgeHeatmap` (ember strata), `PlayerTerritory` (heraldic faction banners), `OrganicBiome` (Middle-earth tactical map).

### Observability & Motion Canvas v2 Trace Schema

- **Pull API**: every generator exposes `step() -> Option<GenerationEvent>` and `snapshot() -> BoardSnapshot`.
- **Push API**: every generator exposes `run_with_observer(&mut impl Observer)` with per-child `SnapshotPolicy` filtering so `MetricsCsvObserver` never bloats `RecordingObserver`'s JSON trace.
- **Motion-Canvas-ready `SimulationTrace` (`format_version = 2`)**:
  - Stores `final_bounds` upfront so animators know world extents on frame 0.
  - `QwirkleTurn` includes exact `scored_lines: Vec<ScoredLine>` (line coordinates, axis, points, `is_qwirkle`).
  - `WfcStep` includes lossless `domain_deltas: Vec<CellDomainDelta>` (`before_mask` → `after_mask` for the collapsed cell, every propagated cell, and backtrack recovery; `restarted: true` signals resetting all cells to `ALL_STATES`) plus `completed_qwirkles`.
  - Losslessly replayable in Motion Canvas, JavaScript (`web/app.js`), or custom tools without storing giant per-step full snapshots.
- **Offline rendering & storytelling tools**: `FixedBounds` & `SmoothFollow` video cameras, brutalist diagonal `wipe` transitions, hard-framed `compare` sheets, and stat-sheet SVG `chart` plots from `MetricsCsvObserver` CSVs.

## 1. Domain: Qwirkle

- 36 unique tiles: 6 colors × 6 shapes (standard set: 3 copies each = 108 stones).
- Lines have length 1–6 and share **either** exactly one color (all shapes distinct) **or** exactly one shape (all colors distinct).
- Completing a 6-tile line ("Qwirkle") awards +6 bonus points.

## 2. Active Workspace Crates

- **`crates/qwirkle-core`**: `model`, `board` (`collect_scored_lines`), `bag`, `solver` (stack-allocated inner loop, optional `parallel` feature), `observer` (`ScoredLine`, `CellDomainDelta`, `MetricsCsvObserver`, v2 `SimulationTrace`, per-child `MultiObserver` dispatch), `sim`, `export`.
- **`crates/qwirkle-wfc`**: `grid`, `guide` (`CollapseGuide`, `UniformGuide` with O(1) entropy fast-path, `AffinityGuide`), `generator` (sound committed-run/bridge propagation, exact `domain_deltas`, Qwirkle detection, `VecDeque` backtracking + restarts).
- **`crates/qwirkle-render`**: Forged Neobrutalist SVG & `tiny-skia` PNG backends (optional `parallel` feature), 4 color modes, `SmoothFollow` camera, `wipe`, `compare`, and `chart` SVG generators.
- **`crates/qwirkle-wasm`**: `cdylib` + `rlib` WebAssembly bindings (`WasmEngine`) powering live browser Qwirkle/WFC playback, timeline scrubbing, SVG export, and Motion-Canvas v2 JSON export.
- **`crates/qwirkle-cli`**: `qwirkle` CLI with `sim`, `wfc`, `render`, `wipe`, `compare`, and `chart` subcommands.
- **`web/`**: Zero-bundler standalone interactive Forged Neobrutalist blog viewer (`?embed=1` iframe support, drag-and-drop v2 JSON trace replay, split-screen wipe slider, hover rune inspector, live sparklines).

## 3. Organic Structure Generation

- Anchors act as growth fronts (similar to Diffusion-Limited Aggregation).
- Local constraints prevent noise; greedy scoring forms dense clusters (Qwirkles) and long bridges.
- `color` → biome/material; `shape` → geometry/topology; `turn_index` → age/elevation.
- Fewer players / more stones → dense megaclusters; more players → fragmented dendrites.

## 4. Roadmap / Future Crates

- **`qwirkle-nn` (Neural-Guided WFC)**: local patch → ANN logits `z ∈ ℝ^37` plugged into `CollapseGuide` with hard WFC bitmasking; supervised training on Rust solver games.
- **`qwirkle-rl` (Classical RL, non-deep)**: linear `TD(λ)` / SARSA over compact features and MCTS (UCB1) guiding WFC collapse order.
