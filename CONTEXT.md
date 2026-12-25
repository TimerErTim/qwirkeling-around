# Project Context & Endgoals

> Direction document, not a frozen spec. Repo conventions (`rust-toolchain.toml`, `.cargo/config.toml`, `mise.toml`, workspace layout) take precedence over earlier brainstorming notes.

## Endgoal: Video & Blog Post

The overarching goal of this project is to produce a **video and blog post** documenting:
- Qwirkle rule modeling and exhaustive parallel move generation,
- Organic structure generation emerging from deterministic play,
- Wave Function Collapse (WFC) with full line-constraint propagation,
- Neural-Guided WFC and classical RL extensions,
- Visual comparisons and step-by-step growth animations.

### Observability & Rendering Requirements

To support video production, blog figures, live inspection, and future experiments without coupling generators to output formats:
- **Pull API**: every generator exposes `step() -> Option<GenerationEvent>` and `snapshot() -> BoardSnapshot`.
- **Push API**: every generator exposes `run_with_observer(&mut impl Observer)` emitting typed `GenerationEvent`s plus lazy `BoardSnapshot`s governed by `SnapshotPolicy` (`Never`, `EveryStep`, `EveryN`, `FinalOnly`).
- **Pluggable sinks**: the same event/snapshot stream feeds JSON traces (`SimulationTrace`), streaming JSONL, crisp SVG figures, steady-camera PNG frame sequences (for `ffmpeg`), future GUIs, or custom sinks via `Observer` / `MultiObserver` / `FnObserver`.
- **Offline re-rendering**: saved `SimulationTrace` JSON files can be re-rendered at any cell size, theme, color mode, or overlay configuration—locking the camera to final board bounds for steady-camera video animations without re-simulating.
- **CSV telemetry**: `MetricsCsvObserver` streams per-step counts and periodic structural metrics (`compactness`, `occupied_ratio`, `qwirkles`, `perimeter`) for blog/video charts.

### Video & Blog Post Production Ideas

- **Narrative arc**: Qwirkle rules → fast parallel solver → emergent crystal/dendrite morphology across player counts (1p vs 4p vs 12p) → WFC global vs frontier vs heuristic `AffinityGuide` → Neural-Guided WFC → classical RL.
- **Visual polish**:
  - Synchronized 4-mode wipes on the same board: `Qwirkle` → `AgeHeatmap` → `PlayerTerritory` → `OrganicBiome`.
  - Dynamic zoom-out camera keyframes for large multi-thousand-stone runs alongside fixed-bounds clips.
  - Side-by-side WFC superposition propagation freeze-frames showing live cross-shaped constraint pruning.
  - Animated charts driven by `--out-metrics-csv` (compactness, Qwirkle rate, frontier size, backtracks).
  - Future interactive WebAssembly/`egui` viewer embedded directly in the blog post.

## 1. Domain: Qwirkle

- 36 unique tiles: 6 colors × 6 shapes (standard set: 3 copies each = 108 stones).
- Lines have length 1–6 and share **either** exactly one color (all shapes distinct) **or** exactly one shape (all colors distinct).
- Completing a 6-tile line ("Qwirkle") awards +6 bonus points.

## 2. Active Workspace Crates

- **`crates/qwirkle-core`**:
  - `model`: zero-allocation `Tile(u8)` bit-packed as 3 bits color (`0..6`) + 3 bits shape (`0..6`), dense `0..36` index, `TileMask(u64)` (36 tile bits + bit 36 `EMPTY_BIT`), shared `allowed_tiles_for_line`, `Coord`, `Bounds`, `Axis`, `PlacedTile`.
  - `board`: sparse unbounded `FxHashMap<Coord, Tile>`, orthogonal anchor frontier (`FxHashSet<Coord>`), incremental endpoint `CrossCheck` bitmasks, single-source-of-truth validation/scoring, standalone `validate_full_state`, structural metrics.
  - `bag`: deterministic `ChaCha8Rng::seed_from_u64(seed)` scaled to arbitrary `total_stones` (full 36-tile sets plus deterministic remainder draw, shuffled together), official swap semantics.
  - `solver`: hand subset prefiltering, parallel anchor search via `rayon` with strict total-order reduction (thread-count-independent determinism), O(1) cross-check pruning, exact scoring, configurable tie-breaking (`Lexicographic` / `AvoidFiveLine`) and swap threshold.
  - `observer`: `GenerationEvent`, `BoardSnapshot`, `CellDomainView`, `StepMetrics`, `SnapshotPolicy`, `Observer` trait, `NoopObserver`, `MultiObserver`, `RecordingObserver`, `FnObserver`, `JsonLinesObserver`, `SimulationTrace`.
  - `sim`: `QwirkleSim` implementing both pull (`step`/`snapshot`) and push (`run_with_observer`).
  - `export`: pretty JSON read/write for `SimulationTrace` and `BoardSnapshot`.
- **`crates/qwirkle-wfc`**:
  - `grid`: fixed-bounds `WfcGrid` storing `TileMask(u64)` per cell.
  - `guide`: `CollapseGuide` trait (future hook for Neural-Guided WFC and MCTS) with `UniformGuide` default.
  - `generator`: `WfcGenerator<G>` with `GlobalMinEntropy` and `FrontierMinEntropy` selection modes, sound committed-run + bridge line propagation, bounded backtracking + deterministic restarts, and identical pull/push observability (including live `cell_domains` snapshots).
- **`crates/qwirkle-render`**:
  - Shared normalized geometry for all 6 Qwirkle shapes so SVG and PNG outputs match.
  - Dark/Light palettes, configurable overlays (grid, anchors, highlights, age border, WFC entropy tint + `6×6` superposition mini-dots), `FitSnapshot` and `FixedBounds` camera modes.
  - `FrameExportObserver` for streaming frames and `render_trace_frames` for parallel fixed-camera video rendering via `rayon`.
- **`crates/qwirkle-cli`**:
  - `clap` binary (`qwirkle`) with `sim`, `wfc`, and `render` subcommands.

## 3. Organic Structure Generation

Qwirkle games naturally produce biological/crystalline growth:
- Anchors act as growth fronts (similar to Diffusion-Limited Aggregation).
- Local constraints prevent noise; greedy scoring forms dense clusters (Qwirkles) and long bridges.
- **Attribute mapping**:
  - `color` → material / biome / room function
  - `shape` → geometry / topology / mesh
  - `turn_index` → age / elevation (core vs periphery)
- **Morphology controls**:
  - Fewer players, more stones → dense megaclusters and long corridors.
  - More players → fragmented, dendritic branching.

## 4. Roadmap / Future Crates

- **`qwirkle-nn` (Neural-Guided WFC)**:
  - Input: local patch around target cell (e.g. `7×7`, one-hot or color/shape/empty embeddings).
  - Output: logits `z ∈ ℝ^37` plugged into `CollapseGuide`.
  - Apply hard WFC bitmask `M ∈ {0, 1}^37` before sampling (illegal tiles get probability 0).
  - Supervised training on simulated Rust solver games: 100% legal via WFC, organic style learned from simulations.
- **`qwirkle-rl` (Classical RL, non-deep)**:
  - **Linear `TD(λ)` / SARSA**: evaluate moves as `V(s, a) = wᵀ φ(s, a)` over compact features (immediate score, newly created 5-tile lines, board perimeter/area ratio, post-move hand synergy).
  - **MCTS with UCB1**: guide WFC cell/tile collapse choices to reduce contradictions and optimize structural fitness (cluster size, symmetry, Qwirkle count).
- **`qwirkle-gui` (optional)**:
  - Live interactive viewer consuming the same `step()` / `snapshot()` / `Observer` contract.
