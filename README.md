# qwirkeling-around

**Exhaustive Qwirkle solver, Wave Function Collapse (WFC) generator, neobrutalist renderer, and interactive WebAssembly viewer.**

[**Launch Interactive Viewer →**](https://timerertim.github.io/qwirkeling-around/)

![Solver vs WFC Comparison](docs/assets/hero_compare.png)

*Left: 4-player deterministic Qwirkle solver (`144` stones, seed `42`). Right: `12×12` Frontier WFC with `Affinity` guidance mid-collapse.*

---

## Four Visual Lenses

Every simulation and WFC run can be rendered through four visual modes in PNG, SVG, video wipes, or the browser viewer:

![Four Color Modes](docs/assets/color_modes.png)

| Mode | What it reveals |
|---|---|
| **Qwirkle** | Dark slate tiles with high-contrast color + shape symbols |
| **Age Heatmap** | Turn order from bright core (early) to deep plum periphery (late) |
| **Player Territory** | Spatial regions claimed by each player |
| **Organic Biome** | Color mapped to matte terrain/material biomes |

---

## WFC Superposition & Core Concepts

![WFC Superposition Grid](docs/assets/wfc_symbols.png)

Qwirkle becomes a Wave Function Collapse constraint problem with a **37-bit domain** per cell (`36` unique tiles + `Empty`):

- **Entropy**: How uncertain a cell still is (Shannon entropy over remaining allowed states). Each step collapses the lowest-entropy uncollapsed cell.
- **Frontier**: Uncollapsed cells orthogonally touching at least one placed tile.
- **Guidance**: Probability weights over legal states — **`Uniform`** (flat weights) vs **`Affinity`** (boosts tiles along active runs to encourage dense lines and Qwirkles).
- **Global vs Frontier Selection**: **`Global`** collapses the lowest-entropy cell anywhere on the grid (spawning disconnected islands). **`Frontier`** grows one connected structure outward from the center seed.

| Visual Cue | Meaning |
|---|---|
| **Gold frame** | Tile placed on the current step |
| **Cyan frame** | Cells whose legal domain was pruned on this step |
| **Slate recessed `×`** | Collapsed `Empty` (line terminator) |
| **Teal cell with shapes** | Constrained neighbor (`1`–`35` legal tiles) |
| **Dimmed 6×6 pips** | Unconstrained cell (all `36` tiles still legal) |
| **Red frame** | Contradiction / backtrack recovery |
| **Double gold rail** | Completed 6-tile **Qwirkle** |

---

## Swap Threshold Experiment

When should the greedy solver redraw from the bag instead of playing a low-scoring move? Using Common Random Numbers (CRN) and paired seat rotation (`200` seeds × all seats per threshold), [`swap_experiment`](crates/qwirkle-cli/src/bin/swap_experiment.rs) measures competitive win rate, 2P round-robin, and 4P symmetric self-play:

![Win Rate vs Swap Threshold](docs/experiments/swap_threshold/chart_winrate.svg)

- **2P vs Greedy (`T = 0`)**: **`T = 4`** peaks at **53.0%** win rate (`+2.77 ±2.37` margin) under `AvoidFiveLine` and **51.7%** (`+2.29 ±2.30`) under `Lexicographic`.
- **4P Symmetric Self-Play**: **`T = 3`** peaks in table score (`418.2` vs `409.0`), Qwirkles (`9.94` vs `8.88`), and compactness (`2.699` vs `2.661`).
- **Cliff at `T ≥ 6`**: Chasing big hands stalls tempo and collapses win rate to `1.1%`–`3.9%`.

See full tables, caveats, and reproduction command in [`docs/experiments/swap_threshold/RESULTS.md`](docs/experiments/swap_threshold/RESULTS.md).

---

## Quick Start

```bash
# Run full CI gate (fmt, clippy -D warnings, features, web JS checks, wasm-bindgen, build, tests)
mise run ci

# Interactive WASM viewer locally (up to 64x64 WFC & 2048 solver stones)
mise run web:serve   # http://localhost:8080 (supports ?embed=1&mode=wfc&seed=42)

# Single CLI runs (JSON + PNG + SVG)
mise run sim
mise run wfc

# Reproduce the swap-threshold strategy experiment
mise run exp:swap

# High-step stress tests, comparison sheets, and telemetry charts
mise run stresstest

# Sample smooth-follow timelapse & 4-mode wipe MP4s (requires ffmpeg)
mise run video:demo

# Render 41 transparent VP9-alpha (.webm) video assets for Kdenlive (see docs/video_assets.md)
mise run video:assets
```

---

## Workspace Crates

| Crate / Dir | Role |
|---|---|
| `crates/qwirkle-core` | Bit-packed tiles, 37-bit `TileMask`, unbounded board, bag, parallel `BestMoveSolver`, per-player `swap_threshold`, pull/push `Observer`, v2 `SimulationTrace` |
| `crates/qwirkle-wfc` | Fixed-bounds `WfcGrid`, `UniformGuide`/`AffinityGuide`, sound line/bridge propagation, lossless `domain_deltas`, backtracking |
| `crates/qwirkle-render` | Neobrutalist SVG & optional `tiny-skia` PNG backends, shared shape/symbol layout, 4 color modes, cameras, `wipe`, `compare`, `chart` |
| `crates/qwirkle-wasm` | Zero-`rayon` WASM bindings with stride-32 keyframed WFC replay for browser scrubbing & SVG/JSON export |
| `crates/qwirkle-cli` | `qwirkle` CLI (`sim`, `wfc`, `render`, `wipe`, `compare`, `chart`), `swap_experiment`, and `video_assets` transparent WebM generator ([`docs/video_assets.md`](docs/video_assets.md)) |
| `web/` | Zero-bundler ES module interactive viewer deployed via `.github/workflows/main.yml` |

See [`CONTEXT.md`](CONTEXT.md) for visual direction, Motion Canvas v2 trace schema, and the roadmap (`qwirkle-nn`, `qwirkle-rl`).
