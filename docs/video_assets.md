# Transparent Video Assets (`video_assets`)

Procedural motion-graphics generator producing **41 transparent VP9 `.webm` animations** (`yuva420p`, `alpha_mode=1`) in the project's neobrutalist visual language for editing directly in **Kdenlive**.

All clips reuse `qwirkle-core`, `qwirkle-wfc`, and `qwirkle-render` (`tiny-skia` + `ttf-parser`) and pipe straight (unpremultiplied) RGBA frames to `ffmpeg` `libvpx-vp9`. Outputs are written to gitignored `out/video_assets/`, along with checkerboard inspection previews in `out/video_assets/previews/`, `catalog.json`, and `CATALOG.md`.

## Generate & Re-render

Requires `ffmpeg` + `ffprobe` built with `libvpx-vp9`.

```bash
# Render all 41 clips into out/video_assets/ (default 3 concurrent ffmpeg jobs)
mise run video:assets

# List all clips, resolutions, frame rates, and durations
mise run video:assets -- --list

# Re-render specific clip(s) by id or chapter substring (merges into existing catalog.json)
mise run video:assets -- --only 04_chart_margin_ci95_animated

# Adjust concurrency or output directory
mise run video:assets -- --jobs 4 --out-dir out/video_assets

# Skip ffprobe alpha verification
mise run video:assets -- --no-verify
```

## Kdenlive Usage (VP9 Alpha)

- Drag any `.webm` from `out/video_assets/<chapter>/` directly onto an upper video track in Kdenlive.
- All clips use even dimensions, `libvpx-vp9`, `yuva420p`, `-auto-alt-ref 0`, and verified `alpha_mode=1` so transparency composites cleanly over camera footage or tavern backdrops.
- To verify decoded alpha manually with `ffmpeg`, always pass `-c:v libvpx-vp9` **before** `-i`:

```bash
ffmpeg -c:v libvpx-vp9 -ss 4 -i out/video_assets/01_rules/01_tile_matrix_36.webm \
  -frames:v 1 -f rawvideo -pix_fmt rgba pipe:1 | head -c 4 | od -An -tu1
```

## Clip Library (6 Chapters · 41 Clips)

### `01_rules/` (5 clips · 60 fps)
| File | Res | Dur | Detail | Purpose |
|---|---:|---:|---|---|
| `01_tile_matrix_36.webm` | 1280×720 | 6.5s | detailed | 6×6 wave pop-in (`36` unique, `×3 = 108` stones) |
| `02_rule_valid_vs_invalid.webm` | 1440×660 | 8.5s | detailed | Valid color row, valid shape row, invalid duplicate shake |
| `03_rule_max6_and_qwirkle.webm` | 1280×440 | 7.0s | medium | Tiles 1→6 + double gold Qwirkle rail (`12 PTS`) + 7th wall bounce |
| `04_rule_cross_scoring.webm` | 1080×840 | 7.5s | medium | Intersection scoring horizontal (`+4`) + vertical (`+3`) = `7 PTS` |
| `05_rule_minimal_icons_pop.webm` | 960×300 | 5.0s | minimal | Wordless floating 6-tile accent strip |

### `02_patterns_and_solver/` (8 clips · 30–60 fps)
| File | Res | Dur | Detail | Purpose |
|---|---:|---:|---|---|
| `01_standard_game_108_growth.webm` | 1080×1080 | 10.0s | detailed | Real 4P 108-stone growth with HUD (`TILES`, `QWIRKLES`, `4A/P`) |
| `02_standard_game_108_minimal.webm` | 1080×1080 | 9.0s | minimal | Pure tiles-only 108-stone growth (no HUD) |
| `03_solver_anchors_frontier.webm` | 1080×1080 | 7.5s | medium | Mid-game cluster lighting up orthogonal anchor diamonds |
| `04_solver_crosscheck_bitmask.webm` | 1440×760 | 9.0s | detailed | `H_MASK & V_MASK` O(1) intersection to 1 legal tile |
| `05_solver_greedy_evaluation.webm` | 1280×780 | 8.5s | detailed | Hand tray + anchor score scan locking `+12 QWIRKLE` |
| `06_bit_packing_u8_tile.webm` | 1280×480 | 7.5s | detailed | Single tile exploded into `u8` register (`00 | 100 | 010`) |
| `07_scale_up_2000_stones_timelapse.webm` | 1280×1080 | 13.0s | detailed | 4P 2,000-stone smooth-follow growth timelapse |
| `08_scale_up_2000_age_heatmap.webm` | 1280×1080 | 12.0s | medium | 2,000-stone smooth-follow `AgeHeatmap` + `EARLY → LATE` bar |

### `03_knobs_and_morphology/` (6 clips · 30–60 fps)
| File | Res | Dur | Detail | Purpose |
|---|---:|---:|---|---|
| `01_color_modes_wipe_4way.webm` | 1280×960 | 11.0s | detailed | Diagonal slash wipe across all 4 color modes (600 stones) |
| `02_color_modes_wipe_minimal.webm` | 1080×1080 | 9.5s | minimal | Wordless 4-way diagonal wipe |
| `03_knob_players_1p_vs_4p_vs_12p.webm` | 1680×640 | 11.0s | detailed | Synchronized 800-stone `AgeHeatmap`: 1P vs 4P vs 12P |
| `04_knob_tiebreak_lex_vs_avoid5.webm` | 1440×720 | 8.0s | medium | `Lexicographic` 5-line trap vs `AvoidFiveLine` safe move |
| `05_knob_compactness_metric.webm` | 1280×600 | 8.0s | medium | 12 tiles tight (`4A/P = 3.43`) vs branched (`4A/P = 2.00`) |
| `06_knob_dashboard_sliders.webm` | 760×540 | 6.5s | minimal | Animated generator knobs card (Players, Stones, `T`, Tie-Break) |

### `04_wfc/` (9 clips · 30–60 fps)
| File | Res | Dur | Detail | Purpose |
|---|---:|---:|---|---|
| `01_wfc_superposition_37states.webm` | 1280×720 | 8.0s | detailed | Magnified 37-state cell (`36` tiles + `Empty`) collapsing |
| `02_wfc_collapse_and_propagate_closeup.webm` | 1280×780 | 11.0s | detailed | 5×5 walkthrough: collapse → 10 symbols → axis lock → sealed `×` |
| `03_wfc_entropy_selection.webm` | 1120×720 | 7.5s | medium | Entropy grid scanning and collapsing `H = 2` first |
| `04_wfc_global_vs_frontier.webm` | 1520×760 | 11.0s | detailed | 16×16 `Global` nucleation vs `Frontier` connected crystal |
| `05_wfc_uniform_vs_affinity.webm` | 1520×760 | 11.0s | detailed | 16×16 `Uniform` vs `Affinity` guide Qwirkle count comparison |
| `06_wfc_empty_weight_spectrum.webm` | 1680×580 | 9.0s | medium | 14×14 density sweep (`empty_weight = 0.8 / 3.0 / 10.0`) |
| `07_wfc_hero_24x24_closeup.webm` | 1080×1080 | 12.0s | detailed | 24×24 Frontier Affinity WFC with crisp frontier symbols |
| `08_wfc_hero_48x48_macro.webm` | 1080×1080 | 12.0s | minimal | 48×48 macro WFC growth tapestry |
| `09_solver_vs_wfc_side_by_side.webm` | 1600×800 | 11.0s | detailed | Unbounded greedy solver vs constraint-driven WFC showdown |

### `05_swap_experiment/` (6 clips · 60 fps, driven by `results.json`)
| File | Res | Dur | Detail | Purpose |
|---|---:|---:|---|---|
| `01_swap_mechanic_synergy_keep.webm` | 1360×600 | 9.0s | detailed | `choose_swap_indices` keeping 3× Red synergy & swapping 3 dead tiles |
| `02_experiment_design_crn_seats.webm` | 1440×680 | 9.5s | medium | Common Random Numbers (same seed) + paired seat rotation |
| `03_chart_winrate_animated.webm` | 1440×820 | 10.0s | detailed | Animated 2P win rate (`T = 4` peak `53.0%`, cliff at `T ≥ 6`) |
| `04_chart_margin_ci95_animated.webm` | 1440×820 | 10.5s | detailed | 95% CI error bars (`T = 4: +2.77 ±2.37` clears zero; `T = 3` noise) |
| `05_swap_qwirkle_vs_tempo_trap.webm` | 1440×740 | 9.5s | medium | Qwirkles `+47%` vs win rate collapse `50.0% → 1.2%` |
| `06_swap_deadlock_cliff.webm` | 1360×720 | 8.5s | medium | 4P symmetric self-play early-stall cliff (`74% → 98%`) |

### `06_hud_and_outro/` (7 clips · 60 fps)
| File | Res | Dur | Detail | Purpose |
|---|---:|---:|---|---|
| `01_title_01_the_rules.webm` | 1280×260 | 4.0s | minimal | Chapter 01 lower-third banner (in + hold + out) |
| `02_title_02_the_solver.webm` | 1280×260 | 4.0s | minimal | Chapter 02 lower-third banner |
| `03_title_03_wfc.webm` | 1280×260 | 4.0s | minimal | Chapter 03 lower-third banner |
| `04_title_04_swap_math.webm` | 1280×260 | 4.0s | minimal | Chapter 04 lower-third banner |
| `05_outro_cta_card.webm` | 1600×520 | 7.5s | detailed | Outro card highlighting `qwirkle.timerertim.eu` |
| `06_takeaway_summary_card.webm` | 1440×680 | 9.0s | detailed | 4-row staggered recap (`Rules → Solver → WFC → T=3..4`) |
| `07_qwirkle_bonus_stinger.webm` | 760×260 | 3.0s | minimal | `QWIRKLE! +12 PTS` celebration stinger |

Source: [`crates/qwirkle-cli/src/bin/video_assets/`](../crates/qwirkle-cli/src/bin/video_assets/)
