# Swap Threshold Strategy Experiment

Empirical study of when the exhaustive greedy Qwirkle solver should redraw tiles from the bag instead of playing its highest-scoring placement.

Reproduce:

```bash
mise run exp:swap
# or customize:
cargo run --release -p qwirkle-cli --bin swap_experiment -- --seeds 200 --max-threshold 10 --stones 108
```

Source: [`crates/qwirkle-cli/src/bin/swap_experiment.rs`](../../../crates/qwirkle-cli/src/bin/swap_experiment.rs) · Raw data: [`results.json`](results.json) · CSV: [`summary.csv`](summary.csv) · Runtime: `29.64s` (16 cores).

## Hypothesis

Swapping forfeits a turn's immediate score and tempo, but replaces low-synergy tiles while keeping the strongest color or shape run (`choose_swap_indices`). A modest threshold `T` (`3`–`5`) should beat pure greedy play (`T = 0`) by trading weak 2–4 point turns for stronger future hands and Qwirkles, while high thresholds (`T ≥ 6`) should collapse due to lost tempo and deadlocks.

## Experimental Design

All three experiments use **Common Random Numbers (CRN)** (identical bag seed per comparison) and **paired seat rotation** (each focal threshold plays every seat `0..P`) to cancel initial-hand luck and first-mover advantage.

- **Experiment A (Competitive vs Greedy `T_opp = 0`)**: Sweep `T ∈ 0..=10` in 2P (`200 seeds × 2 seats = 400 games/T`) and 4P (`200 seeds × 4 seats = 800 games/T`) under both `Lexicographic` and `AvoidFiveLine` tie-breaks (`108` stones). Win rate gives fractional credit for ties; margin is `focal - mean(opponents)` with 95% CI (`±1.96 × SE`).
- **Experiment B (2P Round-Robin Matrix, `T ∈ 0..=8`)**: Every unordered pair `(T_a, T_b)` plays `100` paired seeds × 2 seat swaps (`200` games/pair) under `Lexicographic`. Measures average win rate across the field and checks for a Condorcet winner.
- **Experiment C (4P Symmetric Self-Play, `108` vs `216` stones)**: All four players share threshold `T ∈ 0..=10` across `100` seeds. Measures total table score, tiles placed, Qwirkles, compactness (`4A / P`), turns, and early-stall rate (`tiles_placed < 90%` of bag).

## Charts

![Win Rate vs Swap Threshold](chart_winrate.svg)

![Mean Score Margin vs Swap Threshold](chart_margin.svg)

## Results

### Experiment A: Competitive vs Greedy (`T = 0`, 108 stones)

| P | Tie-Break | T | Win% | Margin ±95% CI | Swaps | Qwirkles |
|---:|---|---:|---:|---:|---:|---:|
| 2 | lexicographic | 0 | 50.0% | +0.00 ±2.32 | 0.14 | 4.31 |
| 2 | lexicographic | 1 | 50.0% | +0.00 ±2.32 | 0.14 | 4.31 |
| 2 | lexicographic | 2 | 49.8% | -0.12 ±2.33 | 0.14 | 4.30 |
| 2 | lexicographic | 3 | 50.2% | +0.20 ±2.30 | 0.46 | 4.31 |
| 2 | lexicographic | **4** | **51.7%** | **+2.29 ±2.30** | 0.73 | 4.42 |
| 2 | lexicographic | 5 | 50.2% | +0.20 ±2.55 | 1.39 | 4.50 |
| 2 | lexicographic | 6 | 43.5% | -4.07 ±2.64 | 3.01 | 4.71 |
| 2 | lexicographic | 7 | 28.9% | -16.71 ±2.96 | 6.89 | 5.28 |
| 2 | lexicographic | 8 | 7.4% | -51.50 ±3.61 | 13.08 | 5.78 |
| 2 | lexicographic | 9 | 3.0% | -85.99 ±4.38 | 18.26 | 6.04 |
| 2 | lexicographic | 10 | 1.1% | -120.71 ±5.00 | 23.25 | 6.32 |
| 2 | avoid_five_line | 0 | 50.0% | +0.00 ±2.41 | 0.14 | 4.26 |
| 2 | avoid_five_line | 3 | 52.4% | +1.57 ±2.34 | 0.46 | 4.35 |
| 2 | avoid_five_line | **4** | **53.0%** | **+2.77 ±2.37** | 0.73 | 4.46 |
| 2 | avoid_five_line | 5 | 51.0% | +1.33 ±2.48 | 1.40 | 4.53 |
| 2 | avoid_five_line | 6 | 45.1% | -3.22 ±2.58 | 3.00 | 4.77 |
| 2 | avoid_five_line | 7 | 29.0% | -16.88 ±3.04 | 6.89 | 5.28 |
| 2 | avoid_five_line | 10 | 1.3% | -120.05 ±5.10 | 23.09 | 6.26 |
| 4 | lexicographic | 0 | 25.0% | +0.00 ±1.01 | 0.04 | 2.27 |
| 4 | lexicographic | 2 | 25.1% | +0.02 ±1.01 | 0.04 | 2.27 |
| 4 | lexicographic | 3 | 24.6% | -0.09 ±1.03 | 0.20 | 2.30 |
| 4 | lexicographic | 4 | 24.6% | -0.06 ±1.02 | 0.33 | 2.31 |
| 4 | lexicographic | 5 | 24.8% | -0.33 ±1.05 | 0.54 | 2.37 |
| 4 | lexicographic | 6 | 22.4% | -1.76 ±1.11 | 1.25 | 2.50 |
| 4 | lexicographic | 10 | 3.0% | -38.04 ±1.61 | 7.51 | 3.10 |
| 4 | avoid_five_line | 0 | 25.0% | +0.00 ±1.01 | 0.04 | 2.27 |
| 4 | avoid_five_line | **3** | **26.5%** | +0.12 ±1.02 | 0.20 | 2.31 |
| 4 | avoid_five_line | **4** | **26.2%** | **+0.21 ±1.01** | 0.33 | 2.32 |
| 4 | avoid_five_line | 5 | 25.8% | -0.25 ±1.00 | 0.54 | 2.35 |
| 4 | avoid_five_line | 6 | 21.0% | -2.24 ±1.05 | 1.25 | 2.45 |
| 4 | avoid_five_line | 10 | 3.9% | -37.80 ±1.67 | 7.46 | 3.06 |

*(In `summary.csv` and `results.json`, `stall_rate` counts games with `tiles_placed < 108`. That reads `100.0%` in standard Qwirkle simply because ~5 unplaceable tiles normally remain in players' hands after the bag drains — see Experiment C's `early_stall_rate` for genuine deadlocks.)*

### Experiment B: 2P Round-Robin (`T ∈ 0..=8`, 100 paired seeds × 2 seats)

Average win rate against the other 8 thresholds (no Condorcet winner):

- `T = 2`: **59.8%**
- `T = 0` / `T = 1`: **59.4%**
- `T = 3`: **58.3%**
- `T = 4`: **54.0%**
- `T = 5`: **52.3%**
- `T = 6`: **47.1%**
- `T = 7`: **33.6%**
- `T = 8`: **26.3%**

`T = 0..5` sit in a tight, noisy band (`46%`–`54%` pairwise); `T = 2` leads the field average because low-threshold players punish `T = 7`/`8` hardest (`81%`–`92%` win rates).

### Experiment C: 4P Symmetric Self-Play (`108` vs `216` stones)

| Stones | T | Table Score | Tiles | Qwirkles | Compactness | Turns | Early Stall% |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 108 | 0–2 | 409.0 | 102.9 | 8.88 | 2.661 | 50.0 | 1.0% |
| 108 | **3** | **418.2** | 102.7 | **9.94** | **2.699** | 50.7 | 2.0% |
| 108 | 4 | 388.9 | 96.6 | 9.40 | 2.539 | 53.0 | 6.0% |
| 108 | 5 | 105.9 | 26.8 | 2.51 | 0.700 | 27.1 | **74.0%** |
| 108 | 6–10 | 7.9–10.0 | 2.0–2.1 | 0.19–0.37 | 0.054–0.067 | 16.9–17.8 | **98.0%** |
| 216 | 0–2 | 881.3 | 210.8 | 20.50 | 2.792 | 102.3 | 0.0% |
| 216 | **3** | **881.9** | **210.8** | **20.97** | 2.785 | 103.1 | **0.0%** |
| 216 | 4 | 748.5 | 181.4 | 17.45 | 2.395 | 94.1 | 14.0% |
| 216 | 5 | 252.4 | 61.2 | 5.92 | 0.809 | 42.9 | **71.0%** |
| 216 | 6–10 | 0.0 | 0.0 | 0.00 | 0.000 | 16.0 | **100.0%** |

## Key Takeaways & Caveats

1. **Recommended threshold**: **`T = 3`** for general/multiplayer play (and structure generation), **`T = 4`** specifically in 2P competitive play vs greedy `T = 0` opponents.
2. **Synergy with `AvoidFiveLine`**: In 2P `AvoidFiveLine`, `T = 4` achieves a statistically significant **`+2.77 ±2.37`** score margin (`53.0%` win rate) over `T = 0` using only `0.73` swaps/game.
3. **The Qwirkle-vs-Tempo Trap**: Higher thresholds (`T = 6..10`) actually produce *more* Qwirkles per player (`4.71 → 6.32` in 2P) because players wait for explosive hands, yet lose catastrophically (`43.5% → 1.1%`) because skipping turns surrenders the bag and board tempo.
4. **Opening-swap deadlock caveat**: Because `BestMoveSolver` applies `swap_threshold` identically on an empty board, symmetric `T ≥ 5` tables stall immediately after `max_consecutive_non_place_rounds = 4` (16 consecutive swaps at `T ≥ 6` unless someone opens with a 6-tile Qwirkle). Dynamic thresholds (e.g., `T = 0` on turn 0 or scaled by `bag_remaining`) are a natural next experiment.
5. **Heuristic dependency**: Results reflect this engine's `choose_swap_indices` heuristic (keeps the largest unique color or shape group of size ≥ 2 and swaps the rest).
