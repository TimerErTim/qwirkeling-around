# Project Context & Endgoals

> Direction document, not a frozen spec. Repo conventions (`rust-toolchain.toml`, `.cargo/config.toml`, `mise.toml`, workspace layout) take precedence over earlier brainstorming notes.

## 1. Domain: Qwirkle

- 36 unique tiles: 6 colors × 6 shapes (standard set: 3 copies each = 108 stones).
- Lines have length 1–6 and share **either** exactly one color (all shapes distinct) **or** exactly one shape (all colors distinct).
- Completing a 6-tile line ("Qwirkle") awards +6 bonus points.

## 2. Core Engine Architecture (`crates/qwirkle-core`, `crates/qwirkle-cli`)

- **`model`**: Zero-allocation `Tile(u8)` bit-packed as 3 bits color (`0..6`) + 3 bits shape (`0..6`). Provide a dense `0..36` index (`color * 6 + shape`) for direct indexing into WFC `u64` bitmasks. `Coord { x: i32, y: i32 }`.
- **`board`**: Sparse unbounded grid (`FxHashMap<Coord, Tile>`), orthogonal anchor frontier (`FxHashSet<Coord>`), and precomputed horizontal/vertical cross-check bitmasks for O(1) placement validation.
- **`bag`**: Deterministic PRNG (`ChaCha8Rng::seed_from_u64(seed)`) supporting arbitrary `total_stones` (full 36-tile sets plus deterministic remainder draw, shuffled together).
- **`solver`**:
  - Hand subset prefiltering: generate deduplicated valid candidate subsets (size 1–6) that share one color or one shape.
  - Line projection (horizontal & vertical, parallelized across anchors via `rayon`): enumerate start offsets (bridging existing tiles allowed), validate every placement against precomputed cross-check bitmasks, and test only cross-check-valid permutations.
  - Scoring: main line + all newly formed orthogonal lines (length ≥ 2), +6 per 6-tile line.
  - Deterministic tie-breaking (e.g. lexicographic coordinate or secondary heuristic such as avoiding 5-tile lines).
  - Configurable swap fallback when no move exists or best score falls below a threshold.
- **`export`**: Serialize board state and move history to JSON (and SVG), storing `(x, y, color, shape, turn_index, player_id)`.
- **`qwirkle-cli`**: CLI runner via `clap` (`--players`, `--seed`, `--total-stones`, `--out`).

### Planned Dependencies

- `clap` (derive)
- `rand` (`0.10`) + `rand_chacha`
- `rustc-hash` (`2`)
- `rayon`
- `serde` + `serde_json`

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

Split into additional workspace crates as each area matures (e.g. `qwirkle-wfc`, `qwirkle-nn`, `qwirkle-rl`):

### A. Wave Function Collapse (WFC)
- Each cell holds a `u64` 37-bit mask (36 tiles + `Empty`).
- Collapse the lowest-entropy cell next.
- Propagate along both orthogonal lines up to the nearest `Empty`:
  - Remove collapsed tile `T` from peers (uniqueness).
  - Restrict peers to same color **or** same shape; lock axis once two tiles exist.
  - When a line reaches length 6, force both end neighbors to `Empty`.

### B. Neural-Guided WFC
- Input: local patch around target cell (e.g. `7×7`, one-hot or color/shape/empty embeddings).
- Output: logits `z ∈ ℝ^37`.
- Apply hard WFC bitmask `M ∈ {0, 1}^37` before sampling (illegal tiles get probability 0).
- Supervised training on simulated Rust solver games (no RL required): 100% legal via WFC, organic style learned from simulations.

### C. Classical Reinforcement Learning (non-deep)
- **Linear `TD(λ)` / SARSA**: evaluate moves as `V(s, a) = wᵀ φ(s, a)` over compact features (immediate score, newly created 5-tile lines, board perimeter/area ratio, post-move hand synergy).
- **MCTS with UCB1**: guide WFC cell/tile collapse choices to reduce contradictions and optimize structural fitness (cluster size, symmetry, Qwirkle count).
