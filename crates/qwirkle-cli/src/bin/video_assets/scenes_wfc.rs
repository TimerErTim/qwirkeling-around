//! Chapter 04: Wave Function Collapse (WFC) concepts and comparisons (skipping backtrack deep-dive).

use qwirkle_core::{
    Bounds, CellDomainDelta, Color, Coord, GenerationEvent, Shape, Tile, TileMask, WfcOutcome,
};
use qwirkle_render::RenderColorMode;
use qwirkle_wfc::{WfcConfig, WfcGenerator, WfcSelectionMode};
use tiny_skia::{Pixmap, Rect, Transform};

use qwirkle_render::raster::fill_paint;

use crate::canvas::{
    Camera, PAL, draw_badge, draw_badge_centered, draw_cursor_frame, draw_panel,
    draw_qwirkle_rail_line, draw_tile_anim, draw_wfc_cell, render_history_animated,
};
use crate::easing::{clamp01, ease_out_cubic, seg, spring_pop};
use crate::encoder::ClipSpec;
use crate::font::{FontKind, FontSet, TextAlign};
use crate::scenes_solver::PrecomputedSim;

#[derive(Clone)]
struct WfcStepData {
    deltas: Vec<CellDomainDelta>,
    focus: Option<Coord>,
    propagated: Vec<Coord>,
    qwirkles: Vec<Vec<Coord>>,
    qwirkles_total: u32,
    tiles_placed: usize,
    step_index: usize,
}

pub struct PrecomputedWfc {
    width: usize,
    height: usize,
    initial: Vec<u64>,
    steps: Vec<WfcStepData>,
    keyframes: Vec<(usize, Vec<u64>, Vec<usize>)>,
}

const WF_STRIDE: usize = 24;

impl PrecomputedWfc {
    pub fn generate(
        width: usize,
        height: usize,
        seed: u64,
        mode: WfcSelectionMode,
        empty_weight: f64,
        line_bonus: Option<f64>,
    ) -> Self {
        let cfg = WfcConfig {
            width,
            height,
            seed,
            empty_weight,
            selection_mode: mode,
            max_backtracks: 64,
            max_restarts: 8,
            max_steps: None,
            stop_when_frontier_empty: false,
        };
        let initial_masks = vec![TileMask::ALL_STATES.0; width * height];
        let mut cur_masks = initial_masks.clone();
        let mut cur_step_map = vec![0usize; width * height];
        let mut steps = Vec::new();
        let mut keyframes = vec![(0usize, cur_masks.clone(), cur_step_map.clone())];
        let mut qwirkles_total = 0u32;

        let mut tiles_placed_running = 0usize;
        let mut process_step = |ev: GenerationEvent, grid: &qwirkle_wfc::WfcGrid| {
            if let GenerationEvent::WfcStep {
                step_index,
                coord,
                outcome,
                domain_deltas,
                completed_qwirkles,
                ..
            } = ev
            {
                if matches!(outcome, WfcOutcome::Contradiction { .. }) {
                    tiles_placed_running = 0;
                    for y in 0..height {
                        for x in 0..width {
                            let idx = y * width + x;
                            let m = grid.get(Coord::new(x as i32, y as i32));
                            cur_masks[idx] = m.0;
                            if m.single_tile().is_some() {
                                tiles_placed_running += 1;
                            }
                            cur_step_map[idx] = step_index;
                        }
                    }
                    return;
                }
                let mut propagated = Vec::new();
                for d in &domain_deltas {
                    let idx = d.coord.y as usize * width + d.coord.x as usize;
                    if idx < cur_masks.len() {
                        cur_masks[idx] = d.after_mask;
                        cur_step_map[idx] = step_index;
                    }
                    if d.coord != coord && d.before_mask != d.after_mask {
                        propagated.push(d.coord);
                    }
                }
                if matches!(outcome, WfcOutcome::CollapsedTile { .. }) {
                    tiles_placed_running += 1;
                }
                qwirkles_total += completed_qwirkles.len() as u32;
                let s_idx = steps.len();
                steps.push(WfcStepData {
                    deltas: domain_deltas,
                    focus: matches!(outcome, WfcOutcome::CollapsedTile { .. }).then_some(coord),
                    propagated,
                    qwirkles: completed_qwirkles,
                    qwirkles_total,
                    tiles_placed: tiles_placed_running,
                    step_index,
                });
                if (s_idx + 1).is_multiple_of(WF_STRIDE) {
                    keyframes.push((s_idx + 1, cur_masks.clone(), cur_step_map.clone()));
                }
            }
        };

        if let Some(lb) = line_bonus {
            let mut wfc_gen = WfcGenerator::affinity(cfg, lb);
            while let Some(ev) = wfc_gen.step() {
                process_step(ev, wfc_gen.grid());
            }
        } else {
            let mut wfc_gen = WfcGenerator::uniform(cfg);
            while let Some(ev) = wfc_gen.step() {
                process_step(ev, wfc_gen.grid());
            }
        }

        Self {
            width,
            height,
            initial: initial_masks,
            steps,
            keyframes,
        }
    }

    fn state_at(&self, count: usize) -> (Vec<u64>, Vec<usize>) {
        let count = count.min(self.steps.len());
        let mut best_kf = 0usize;
        for (i, (k_count, _, _)) in self.keyframes.iter().enumerate() {
            if *k_count <= count {
                best_kf = i;
            } else {
                break;
            }
        }
        let (start, mut masks, mut smap) = if best_kf < self.keyframes.len() {
            let k = &self.keyframes[best_kf];
            (k.0, k.1.clone(), k.2.clone())
        } else {
            (
                0,
                self.initial.clone(),
                vec![0usize; self.width * self.height],
            )
        };
        for st in &self.steps[start..count] {
            for d in &st.deltas {
                let idx = d.coord.y as usize * self.width + d.coord.x as usize;
                if idx < masks.len() {
                    masks[idx] = d.after_mask;
                    smap[idx] = st.step_index;
                }
            }
        }
        (masks, smap)
    }
}

pub enum WfcScene {
    Superposition37,
    CollapsePropagateCloseup,
    EntropySelection,
    GlobalVsFrontier,
    UniformVsAffinity,
    EmptyWeightSpectrum,
    Hero24x24,
    Hero48x48,
    SolverVsWfc,
}

pub struct WfcAssets {
    pub global16: PrecomputedWfc,
    pub frontier16: PrecomputedWfc,
    pub affinity16: PrecomputedWfc,
    pub w_dense: PrecomputedWfc,
    pub w_organic: PrecomputedWfc,
    pub w_sparse: PrecomputedWfc,
    pub hero24: PrecomputedWfc,
    pub hero48: PrecomputedWfc,
    pub showdown_sim: PrecomputedSim,
}

impl WfcAssets {
    pub fn build() -> Self {
        Self {
            global16: PrecomputedWfc::generate(
                16,
                16,
                42,
                WfcSelectionMode::GlobalMinEntropy,
                2.5,
                None,
            ),
            frontier16: PrecomputedWfc::generate(
                16,
                16,
                42,
                WfcSelectionMode::FrontierMinEntropy,
                2.5,
                None,
            ),
            affinity16: PrecomputedWfc::generate(
                16,
                16,
                42,
                WfcSelectionMode::FrontierMinEntropy,
                2.5,
                Some(2.5),
            ),
            w_dense: PrecomputedWfc::generate(
                14,
                14,
                42,
                WfcSelectionMode::FrontierMinEntropy,
                0.8,
                Some(2.5),
            ),
            w_organic: PrecomputedWfc::generate(
                14,
                14,
                42,
                WfcSelectionMode::FrontierMinEntropy,
                3.0,
                Some(2.5),
            ),
            w_sparse: PrecomputedWfc::generate(
                14,
                14,
                42,
                WfcSelectionMode::FrontierMinEntropy,
                10.0,
                Some(2.5),
            ),
            hero24: PrecomputedWfc::generate(
                24,
                24,
                42,
                WfcSelectionMode::FrontierMinEntropy,
                2.5,
                Some(2.5),
            ),
            hero48: PrecomputedWfc::generate(
                48,
                48,
                42,
                WfcSelectionMode::FrontierMinEntropy,
                2.5,
                Some(2.5),
            ),
            showdown_sim: PrecomputedSim::generate(4, 42, 320),
        }
    }
}

pub fn clips() -> Vec<(ClipSpec, WfcScene)> {
    vec![
        (
            ClipSpec {
                id: "01_wfc_superposition_37states".into(),
                chapter: "04_wfc".into(),
                filename: "01_wfc_superposition_37states.webm".into(),
                title: "WFC Superposition (37 States)".into(),
                description: "Magnified cell containing all 36 tiles + Empty (u64 bitmask) collapsing to one tile.".into(),
                detail_level: "detailed".into(),
                script_beat: "Introduce WFC state space".into(),
                width: 1280,
                height: 720,
                fps: 60,
                duration_secs: 8.0,
                preview_t_frac: 0.36,
            },
            WfcScene::Superposition37,
        ),
        (
            ClipSpec {
                id: "02_wfc_collapse_and_propagate_closeup".into(),
                chapter: "04_wfc".into(),
                filename: "02_wfc_collapse_and_propagate_closeup.webm".into(),
                title: "Collapse & Propagate Walkthrough".into(),
                description: "5x5 magnified grid showing Red Circle -> 10 symbols -> Red Square -> axis lock -> sealed Empty.".into(),
                detail_level: "detailed".into(),
                script_beat: "How constraint propagation works".into(),
                width: 1280,
                height: 780,
                fps: 60,
                duration_secs: 11.0,
                preview_t_frac: 0.56,
            },
            WfcScene::CollapsePropagateCloseup,
        ),
        (
            ClipSpec {
                id: "03_wfc_entropy_selection".into(),
                chapter: "04_wfc".into(),
                filename: "03_wfc_entropy_selection.webm".into(),
                title: "Lowest-Entropy Selection (H = 2)".into(),
                description: "5x4 grid showing candidate counts; gold scanner picks lowest entropy H=2 and collapses it.".into(),
                detail_level: "medium".into(),
                script_beat: "Why WFC picks the most constrained cell".into(),
                width: 1120,
                height: 720,
                fps: 60,
                duration_secs: 7.5,
                preview_t_frac: 0.52,
            },
            WfcScene::EntropySelection,
        ),
        (
            ClipSpec {
                id: "04_wfc_global_vs_frontier".into(),
                chapter: "04_wfc".into(),
                filename: "04_wfc_global_vs_frontier.webm".into(),
                title: "Global vs Frontier Selection".into(),
                description: "Side-by-side 16x16 WFC: scattered global nucleation vs connected frontier growth.".into(),
                detail_level: "detailed".into(),
                script_beat: "Compare WFC selection modes".into(),
                width: 1520,
                height: 760,
                fps: 30,
                duration_secs: 11.0,
                preview_t_frac: 0.65,
            },
            WfcScene::GlobalVsFrontier,
        ),
        (
            ClipSpec {
                id: "05_wfc_uniform_vs_affinity".into(),
                chapter: "04_wfc".into(),
                filename: "05_wfc_uniform_vs_affinity.webm".into(),
                title: "Uniform vs Affinity Guide".into(),
                description: "Side-by-side 16x16 Frontier WFC showing how line/Qwirkle bonuses boost structure.".into(),
                detail_level: "detailed".into(),
                script_beat: "Biasing WFC probability weights".into(),
                width: 1520,
                height: 760,
                fps: 30,
                duration_secs: 11.0,
                preview_t_frac: 0.85,
            },
            WfcScene::UniformVsAffinity,
        ),
        (
            ClipSpec {
                id: "06_wfc_empty_weight_spectrum".into(),
                chapter: "04_wfc".into(),
                filename: "06_wfc_empty_weight_spectrum.webm".into(),
                title: "Empty Weight Spectrum (0.8 / 3.0 / 10.0)".into(),
                description: "Three 14x14 Frontier Affinity WFC grids from dense walls to sparse islands.".into(),
                detail_level: "medium".into(),
                script_beat: "Density knob in WFC".into(),
                width: 1680,
                height: 580,
                fps: 30,
                duration_secs: 9.0,
                preview_t_frac: 0.88,
            },
            WfcScene::EmptyWeightSpectrum,
        ),
        (
            ClipSpec {
                id: "07_wfc_hero_24x24_closeup".into(),
                chapter: "04_wfc".into(),
                filename: "07_wfc_hero_24x24_closeup.webm".into(),
                title: "Hero 24x24 Frontier WFC".into(),
                description: "High-detail 24x24 Frontier Affinity WFC showing crisp miniature shape symbols along the frontier.".into(),
                detail_level: "detailed".into(),
                script_beat: "Hero WFC showcase".into(),
                width: 1080,
                height: 1080,
                fps: 30,
                duration_secs: 12.0,
                preview_t_frac: 0.58,
            },
            WfcScene::Hero24x24,
        ),
        (
            ClipSpec {
                id: "08_wfc_hero_48x48_macro".into(),
                chapter: "04_wfc".into(),
                filename: "08_wfc_hero_48x48_macro.webm".into(),
                title: "Macro 48x48 WFC Tapestry".into(),
                description: "Large-scale 48x48 organic Qwirkle tapestry expanding smoothly with minimal HUD.".into(),
                detail_level: "minimal".into(),
                script_beat: "Big WFC result shot".into(),
                width: 1080,
                height: 1080,
                fps: 30,
                duration_secs: 12.0,
                preview_t_frac: 0.90,
            },
            WfcScene::Hero48x48,
        ),
        (
            ClipSpec {
                id: "09_solver_vs_wfc_side_by_side".into(),
                chapter: "04_wfc".into(),
                filename: "09_solver_vs_wfc_side_by_side.webm".into(),
                title: "Greedy Solver vs WFC Showdown".into(),
                description: "Simultaneous side-by-side comparison of unbounded greedy solver vs constraint-based WFC.".into(),
                detail_level: "detailed".into(),
                script_beat: "Bridge between Solver and WFC".into(),
                width: 1600,
                height: 800,
                fps: 30,
                duration_secs: 11.0,
                preview_t_frac: 0.85,
            },
            WfcScene::SolverVsWfc,
        ),
    ]
}

pub fn render(scene: &WfcScene, pm: &mut Pixmap, fonts: &FontSet, assets: &WfcAssets, t: f32) {
    match scene {
        WfcScene::Superposition37 => render_superposition_37(pm, fonts, t),
        WfcScene::CollapsePropagateCloseup => render_collapse_propagate(pm, fonts, t),
        WfcScene::EntropySelection => render_entropy_selection(pm, fonts, t),
        WfcScene::GlobalVsFrontier => render_two_wfc(
            pm,
            fonts,
            &assets.global16,
            &assets.frontier16,
            "GLOBAL MIN-ENTROPY",
            "SCATTERED NUCLEATION",
            "FRONTIER MIN-ENTROPY",
            "CONNECTED CRYSTAL",
            PAL.propagated,
            PAL.highlight,
            11.0,
            t,
        ),
        WfcScene::UniformVsAffinity => render_two_wfc(
            pm,
            fonts,
            &assets.frontier16,
            &assets.affinity16,
            "UNIFORM GUIDE",
            "EQUAL TILE ODDS",
            "AFFINITY GUIDE",
            "LINE + QWIRKLE BONUS",
            PAL.anchor,
            PAL.colors[3],
            11.0,
            t,
        ),
        WfcScene::EmptyWeightSpectrum => render_empty_spectrum(pm, fonts, assets, t),
        WfcScene::Hero24x24 => render_hero_wfc(
            pm,
            fonts,
            &assets.hero24,
            "WFC // 24x24 FRONTIER AFFINITY",
            false,
            t,
        ),
        WfcScene::Hero48x48 => render_hero_wfc(pm, fonts, &assets.hero48, "48x48 WFC", true, t),
        WfcScene::SolverVsWfc => render_solver_vs_wfc(pm, fonts, assets, t),
    }
}

fn render_superposition_37(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    draw_panel(
        pm,
        80.0,
        46.0,
        1120.0,
        628.0,
        PAL.tile_body,
        Some(PAL.propagated),
        p_in,
    );

    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        30.0,
        1.2,
        120.0,
        102.0,
        TextAlign::Left,
        "ONE WFC CELL = 37 POSSIBLE STATES",
        PAL.text_primary,
        p_in,
        None,
        None,
    );

    let cell_x = 180.0;
    let cell_y = 148.0;
    let cell_s = 468.0;

    let collapse_p = seg(t, 4.4, 5.1);
    if collapse_p <= 0.01 {
        // Superposition cell showing all 36 colored shapes + blinking scan
        draw_panel(
            pm,
            cell_x,
            cell_y,
            cell_s,
            cell_s,
            PAL.entropy_high,
            None,
            p_in,
        );
        let cs = 62.0;
        let gap = 8.0;
        let gx0 = cell_x + (cell_s - (6.0 * cs + 5.0 * gap)) * 0.5;
        let gy0 = cell_y + (cell_s - (6.0 * cs + 5.0 * gap)) * 0.5;
        for (r, &color) in Color::ALL.iter().enumerate() {
            for (c, &shape) in Shape::ALL.iter().enumerate() {
                let d = 0.25 + (r + c) as f32 * 0.05;
                let tp = seg(t, d, d + 0.35);
                let shimmer = 0.72 + 0.28 * ((t * 4.0) + (r * 3 + c) as f32 * 0.45).sin();
                draw_tile_anim(
                    pm,
                    gx0 + c as f32 * (cs + gap) + cs * 0.5,
                    gy0 + r as f32 * (cs + gap) + cs * 0.5,
                    cs,
                    Tile::new(color, shape),
                    RenderColorMode::Qwirkle,
                    0,
                    None,
                    1.0,
                    spring_pop(tp),
                    0.0,
                    clamp01(tp * 2.5) * shimmer,
                );
            }
        }
    } else {
        // Snapped collapsed tile!
        let sc = spring_pop(collapse_p);
        let glow_a = 1.0 - seg(t, 5.2, 6.2) * 0.35;
        draw_cursor_frame(
            pm,
            cell_x - 8.0,
            cell_y - 8.0,
            cell_s + 16.0,
            cell_s + 16.0,
            PAL.highlight,
            6.0,
            glow_a,
        );
        draw_tile_anim(
            pm,
            cell_x + cell_s * 0.5,
            cell_y + cell_s * 0.5,
            340.0,
            Tile::new(Color::Green, Shape::EightPointStar),
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            sc,
            0.0,
            1.0,
        );
    }

    // Right column: breakdown cards
    let r_x = 716.0;
    draw_panel(
        pm,
        r_x,
        166.0,
        426.0,
        126.0,
        PAL.bg_base,
        Some(PAL.highlight),
        ease_out_cubic(seg(t, 0.5, 0.9)),
    );
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        42.0,
        1.0,
        r_x + 28.0,
        232.0,
        TextAlign::Left,
        "36",
        PAL.highlight,
        p_in,
        None,
        None,
    );
    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        18.0,
        0.8,
        r_x + 118.0,
        224.0,
        TextAlign::Left,
        "QWIRKLE TILES",
        PAL.text_primary,
        p_in,
        None,
        None,
    );
    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        14.0,
        0.6,
        r_x + 118.0,
        254.0,
        TextAlign::Left,
        "BITS 0..35 IN u64 MASK",
        PAL.text_muted,
        p_in,
        None,
        None,
    );

    draw_panel(
        pm,
        r_x,
        318.0,
        426.0,
        126.0,
        PAL.bg_base,
        Some(PAL.anchor),
        ease_out_cubic(seg(t, 1.3, 1.7)),
    );
    draw_wfc_cell(
        pm,
        r_x + 24.0,
        356.0,
        66.0,
        TileMask(TileMask::EMPTY_BIT),
        true,
        0,
        1.0,
        ease_out_cubic(seg(t, 1.4, 1.8)),
        true,
    );
    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        18.0,
        0.8,
        r_x + 118.0,
        376.0,
        TextAlign::Left,
        "+1 EMPTY STATE",
        PAL.text_primary,
        ease_out_cubic(seg(t, 1.4, 1.8)),
        None,
        None,
    );
    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        14.0,
        0.6,
        r_x + 118.0,
        406.0,
        TextAlign::Left,
        "BIT 36 (CELL CAN BE BLANK)",
        PAL.text_muted,
        ease_out_cubic(seg(t, 1.4, 1.8)),
        None,
        None,
    );

    let bot_txt = if collapse_p > 0.05 {
        "COLLAPSED -> 1 CHOSEN TILE"
    } else {
        "TOTAL = 37 BITS  (FITS IN u64)"
    };
    let bot_col = if collapse_p > 0.05 {
        PAL.colors[3]
    } else {
        PAL.propagated
    };
    draw_badge_centered(
        pm,
        fonts,
        r_x + 213.0,
        522.0,
        bot_txt,
        bot_col,
        PAL.ink,
        17.0,
        ease_out_cubic(seg(t, 2.2, 2.7)),
    );
}

fn render_collapse_propagate(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    draw_panel(
        pm,
        64.0,
        42.0,
        1152.0,
        696.0,
        PAL.tile_body,
        Some(PAL.propagated),
        p_in,
    );

    // 5x5 grid centered left-ish, narration panel on right
    let cs = 112.0;
    let gx0 = 108.0;
    let gy0 = 152.0;

    let phase = if t < 1.8 {
        0 // All unconstrained
    } else if t < 4.2 {
        1 // Center collapses Red Circle -> 4 neighbors constrained (10)
    } else if t < 6.8 {
        2 // Right neighbor collapses Red Square -> row locked to 4 Red shapes
    } else {
        3 // Sealed empty end-cap demonstration
    };

    let header = match phase {
        0 => "STEP 1: ALL CELLS UNCONSTRAINED (36/36)",
        1 => "STEP 2: COLLAPSE -> PROPAGATE (10 LEGAL)",
        2 => "STEP 3: 2ND TILE LOCKS AXIS (4 RED LEFT)",
        _ => "STEP 4: LENGTH 6 SEALS ENDS EMPTY",
    };
    draw_badge(
        pm,
        fonts,
        108.0,
        74.0,
        header,
        if phase == 0 {
            PAL.bg_base
        } else {
            PAL.highlight
        },
        if phase == 0 {
            PAL.text_primary
        } else {
            PAL.ink
        },
        17.0,
        p_in,
    );

    let red_circle = Tile::new(Color::Red, Shape::Circle);
    let red_square = Tile::new(Color::Red, Shape::Square);
    let ten_mask =
        TileMask((TileMask::SAME_COLOR[0].0 | TileMask::SAME_SHAPE[0].0) & !red_circle.bit());
    let four_red_mask = TileMask(TileMask::SAME_COLOR[0].0 & !red_circle.bit() & !red_square.bit());

    for r in 0..5i32 {
        for c in 0..5i32 {
            let x = gx0 + c as f32 * cs;
            let y = gy0 + r as f32 * cs;
            let mut mask = TileMask::ALL_STATES;
            let mut collapsed = false;
            let mut cursor = None;
            let mut sc = 1.0;

            if phase >= 1 && r == 2 && c == 2 {
                mask = TileMask::from_tile(red_circle);
                collapsed = true;
                sc = spring_pop(seg(t, 1.8, 2.25));
                if phase == 1 {
                    cursor = Some(PAL.highlight);
                }
            } else if phase == 1
                && ((r == 2 && (c == 1 || c == 3)) || (c == 2 && (r == 1 || r == 3)))
            {
                mask = ten_mask;
                cursor = Some(PAL.propagated);
            } else if phase >= 2 {
                if r == 2 && c == 3 {
                    mask = TileMask::from_tile(red_square);
                    collapsed = true;
                    sc = spring_pop(seg(t, 4.2, 4.65));
                    if phase == 2 {
                        cursor = Some(PAL.highlight);
                    }
                } else if r == 2 && (c == 0 || c == 1 || c == 4) {
                    mask = four_red_mask;
                    if phase == 2 {
                        cursor = Some(PAL.propagated);
                    }
                } else if c == 2 && (r == 1 || r == 3) {
                    mask = ten_mask;
                } else if c == 3 && (r == 1 || r == 3) {
                    mask = TileMask(
                        (TileMask::SAME_COLOR[0].0 | TileMask::SAME_SHAPE[3].0) & !red_square.bit(),
                    );
                }
                if phase == 3 && r == 2 && c == 0 {
                    mask = TileMask(TileMask::EMPTY_BIT);
                    collapsed = true;
                    cursor = Some(PAL.anchor);
                }
                if phase == 3 && r == 2 && c == 4 {
                    mask = TileMask(TileMask::EMPTY_BIT);
                    collapsed = true;
                    cursor = Some(PAL.anchor);
                }
            }

            draw_wfc_cell(pm, x, y, cs, mask, collapsed, 0, sc, p_in, true);
            if let Some(col) = cursor {
                draw_cursor_frame(pm, x + 2.0, y + 2.0, cs - 4.0, cs - 4.0, col, 4.0, p_in);
            }
        }
    }

    // Right-side concise narration stack
    let nx = 716.0;
    let cards = [
        (
            0.2,
            160.0,
            "GOLD CURSOR",
            "Cell collapsed this step",
            PAL.highlight,
        ),
        (
            1.8,
            286.0,
            "CYAN PROPAGATION",
            "Neighbors pruned to legal shapes",
            PAL.propagated,
        ),
        (
            4.2,
            412.0,
            "AXIS LOCK",
            "2 tiles lock color OR shape",
            PAL.colors[0],
        ),
        (
            6.8,
            538.0,
            "SEALED EMPTY (X)",
            "End-caps blocked from growing",
            PAL.anchor,
        ),
    ];
    for (ct, cy, title, desc, accent) in cards {
        let a = ease_out_cubic(seg(t, ct, ct + 0.4));
        let dim = if t >= ct { 1.0 } else { 0.25 };
        draw_panel(
            pm,
            nx,
            cy,
            452.0,
            102.0,
            PAL.bg_base,
            Some(accent),
            p_in * dim,
        );
        fonts.draw_text(
            pm,
            FontKind::DisplayBlack,
            20.0,
            0.8,
            nx + 24.0,
            cy + 44.0,
            TextAlign::Left,
            title,
            accent,
            p_in * a.max(0.25),
            None,
            None,
        );
        fonts.draw_text(
            pm,
            FontKind::MonoBold,
            15.0,
            0.5,
            nx + 24.0,
            cy + 78.0,
            TextAlign::Left,
            desc,
            PAL.text_primary,
            p_in * a.max(0.25),
            None,
            None,
        );
    }
}

fn render_entropy_selection(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    draw_panel(
        pm,
        64.0,
        42.0,
        992.0,
        636.0,
        PAL.tile_body,
        Some(PAL.highlight),
        p_in,
    );
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        28.0,
        1.2,
        104.0,
        98.0,
        TextAlign::Left,
        "PICK LOWEST ENTROPY FIRST",
        PAL.text_primary,
        p_in,
        None,
        None,
    );

    // 5x4 grid with explicit candidate numbers
    let cs = 112.0;
    let gap = 12.0;
    let gx0 = 256.0;
    let gy0 = 148.0;
    let counts = [
        [36, 10, 36, 10, 36],
        [10, 4, 10, 2, 10],
        [36, 10, 4, 10, 36],
        [36, 36, 10, 36, 36],
    ];
    let target = (3usize, 1usize); // H=2 cell!
    let collapsed_at = seg(t, 4.1, 4.6);

    for (r, row) in counts.iter().enumerate() {
        for (c, &cnt) in row.iter().enumerate() {
            let x = gx0 + c as f32 * (cs + gap);
            let y = gy0 + r as f32 * (cs + gap);
            let is_target = (c, r) == target;
            if is_target && collapsed_at > 0.01 {
                draw_tile_anim(
                    pm,
                    x + cs * 0.5,
                    y + cs * 0.5,
                    cs,
                    Tile::new(Color::Yellow, Shape::Clover),
                    RenderColorMode::Qwirkle,
                    0,
                    None,
                    1.0,
                    spring_pop(collapsed_at),
                    0.0,
                    1.0,
                );
                draw_cursor_frame(
                    pm,
                    x - 3.0,
                    y - 3.0,
                    cs + 6.0,
                    cs + 6.0,
                    PAL.highlight,
                    4.5,
                    1.0,
                );
                continue;
            }
            let bg = match cnt {
                2 => PAL.highlight,
                4 => PAL.propagated,
                10 => PAL.entropy_low,
                _ => PAL.entropy_high,
            };
            let fg = if cnt <= 4 { PAL.ink } else { PAL.text_primary };
            draw_panel(pm, x, y, cs, cs, bg, None, p_in);
            let bl = fonts.centered_baseline(FontKind::DisplayBlack, 38.0, y, cs);
            fonts.draw_text(
                pm,
                FontKind::DisplayBlack,
                38.0,
                0.0,
                x + cs * 0.5,
                bl,
                TextAlign::Center,
                &format!("{cnt}"),
                fg,
                p_in,
                None,
                None,
            );

            if is_target && t > 1.2 {
                let pa = 0.65 + 0.35 * (t * 8.0).sin().abs();
                draw_cursor_frame(
                    pm,
                    x - 5.0,
                    y - 5.0,
                    cs + 10.0,
                    cs + 10.0,
                    PAL.highlight,
                    5.0,
                    pa,
                );
            }
        }
    }

    let badge_txt = if collapsed_at > 0.05 {
        "COLLAPSED H=2 FIRST (LEAST GUESSING)"
    } else if t > 1.2 {
        "SCANNER LOCKED -> MIN ENTROPY: H = 2"
    } else {
        "EACH NUMBER = REMAINING LEGAL STATES"
    };
    draw_badge_centered(
        pm,
        fonts,
        560.0,
        646.0,
        badge_txt,
        if t > 1.2 { PAL.highlight } else { PAL.bg_base },
        if t > 1.2 { PAL.ink } else { PAL.text_primary },
        16.0,
        p_in,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_two_wfc(
    pm: &mut Pixmap,
    fonts: &FontSet,
    left: &PrecomputedWfc,
    right: &PrecomputedWfc,
    l_title: &str,
    l_sub: &str,
    r_title: &str,
    r_sub: &str,
    l_accent: qwirkle_render::Rgb,
    r_accent: qwirkle_render::Rgb,
    dur: f32,
    t: f32,
) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    let progress = seg(t, 0.3, dur - 1.7);

    let panels = [
        (left, 44.0f32, l_title, l_sub, l_accent),
        (right, 780.0f32, r_title, r_sub, r_accent),
    ];
    let pw = 696.0;
    let ph = 684.0;

    for (wfc, px, title, sub, accent) in panels {
        draw_panel(pm, px, 38.0, pw, ph, PAL.tile_body, Some(accent), p_in);
        fonts.draw_text(
            pm,
            FontKind::DisplayBlack,
            24.0,
            1.0,
            px + 24.0,
            84.0,
            TextAlign::Left,
            title,
            PAL.text_primary,
            p_in,
            None,
            None,
        );
        fonts.draw_text(
            pm,
            FontKind::MonoBold,
            13.0,
            0.8,
            px + 24.0,
            108.0,
            TextAlign::Left,
            sub,
            accent,
            p_in,
            None,
            None,
        );

        let count = ((wfc.steps.len() as f32) * progress).round() as usize;
        let (masks, smap) = wfc.state_at(count);
        let grid_s = 536.0;
        let cs = grid_s / wfc.width as f32;
        let gx0 = px + (pw - grid_s) * 0.5;
        let gy0 = 128.0;

        for y in 0..wfc.height {
            for x in 0..wfc.width {
                let idx = y * wfc.width + x;
                let mask = TileMask(masks[idx]);
                draw_wfc_cell(
                    pm,
                    gx0 + x as f32 * cs,
                    gy0 + y as f32 * cs,
                    cs,
                    mask,
                    mask.is_collapsed(),
                    smap[idx],
                    1.0,
                    p_in,
                    false,
                );
            }
        }

        if count > 0 && count < wfc.steps.len() {
            let st = &wfc.steps[count - 1];
            for &pc in &st.propagated {
                draw_cursor_frame(
                    pm,
                    gx0 + pc.x as f32 * cs,
                    gy0 + pc.y as f32 * cs,
                    cs,
                    cs,
                    PAL.propagated,
                    2.0,
                    0.85,
                );
            }
            if let Some(fc) = st.focus {
                draw_cursor_frame(
                    pm,
                    gx0 + fc.x as f32 * cs,
                    gy0 + fc.y as f32 * cs,
                    cs,
                    cs,
                    PAL.highlight,
                    3.0,
                    1.0,
                );
            }
        }

        let (tiles, qw) = if count > 0 {
            let st = &wfc.steps[count.min(wfc.steps.len()) - 1];
            (st.tiles_placed, st.qwirkles_total)
        } else {
            (0, 0)
        };
        draw_badge_centered(
            pm,
            fonts,
            px + pw * 0.5,
            694.0,
            &format!("TILES: {tiles}   QWIRKLES: {qw}"),
            PAL.bg_base,
            PAL.text_primary,
            15.0,
            p_in,
        );
    }
}

fn render_empty_spectrum(pm: &mut Pixmap, fonts: &FontSet, assets: &WfcAssets, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    let progress = seg(t, 0.3, 7.2);

    let panels = [
        (
            &assets.w_dense,
            40.0f32,
            "EMPTY WEIGHT = 0.8",
            "DENSE WALLS",
            PAL.colors[0],
        ),
        (
            &assets.w_organic,
            580.0f32,
            "EMPTY WEIGHT = 3.0",
            "BALANCED ORGANIC",
            PAL.highlight,
        ),
        (
            &assets.w_sparse,
            1120.0f32,
            "EMPTY WEIGHT = 10.0",
            "SPARSE ISLANDS",
            PAL.propagated,
        ),
    ];
    let pw = 520.0;
    let ph = 504.0;
    for (wfc, px, title, sub, accent) in panels {
        draw_panel(pm, px, 38.0, pw, ph, PAL.tile_body, Some(accent), p_in);
        fonts.draw_text(
            pm,
            FontKind::DisplayBlack,
            20.0,
            0.8,
            px + 24.0,
            82.0,
            TextAlign::Left,
            title,
            PAL.text_primary,
            p_in,
            None,
            None,
        );
        fonts.draw_text(
            pm,
            FontKind::MonoBold,
            13.0,
            0.7,
            px + 24.0,
            106.0,
            TextAlign::Left,
            sub,
            accent,
            p_in,
            None,
            None,
        );

        let count = ((wfc.steps.len() as f32) * progress).round() as usize;
        let (masks, smap) = wfc.state_at(count);
        let grid_s = 382.0;
        let cs = grid_s / wfc.width as f32;
        let gx0 = px + (pw - grid_s) * 0.5;
        let gy0 = 122.0;
        for y in 0..wfc.height {
            for x in 0..wfc.width {
                let idx = y * wfc.width + x;
                let mask = TileMask(masks[idx]);
                draw_wfc_cell(
                    pm,
                    gx0 + x as f32 * cs,
                    gy0 + y as f32 * cs,
                    cs,
                    mask,
                    mask.is_collapsed(),
                    smap[idx],
                    1.0,
                    p_in,
                    false,
                );
            }
        }
        let tiles = if count > 0 {
            wfc.steps[count.min(wfc.steps.len()) - 1].tiles_placed
        } else {
            0
        };
        draw_badge_centered(
            pm,
            fonts,
            px + pw * 0.5,
            520.0,
            &format!("TILES: {tiles} / {}", wfc.width * wfc.height),
            PAL.bg_base,
            PAL.text_primary,
            13.0,
            p_in,
        );
    }
}

fn render_hero_wfc(
    pm: &mut Pixmap,
    fonts: &FontSet,
    wfc: &PrecomputedWfc,
    title: &str,
    minimal: bool,
    t: f32,
) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    let progress = seg(t, 0.25, 10.2);
    let count = ((wfc.steps.len() as f32) * progress).round() as usize;
    let (masks, smap) = wfc.state_at(count);

    let pad_top = if minimal { 48.0 } else { 90.0 };
    let grid_s = if minimal { 984.0 } else { 920.0 };
    let gx0 = (1080.0 - grid_s) * 0.5;
    let gy0 = pad_top;
    let cs = grid_s / wfc.width as f32;

    draw_panel(
        pm,
        gx0 - 12.0,
        gy0 - 12.0,
        grid_s + 24.0,
        grid_s + 24.0,
        PAL.bg_base,
        None,
        p_in,
    );
    for y in 0..wfc.height {
        for x in 0..wfc.width {
            let idx = y * wfc.width + x;
            let mask = TileMask(masks[idx]);
            draw_wfc_cell(
                pm,
                gx0 + x as f32 * cs,
                gy0 + y as f32 * cs,
                cs,
                mask,
                mask.is_collapsed(),
                smap[idx],
                1.0,
                p_in,
                false,
            );
        }
    }

    if count > 0 && progress < 1.0 {
        let st = &wfc.steps[count - 1];
        for &pc in &st.propagated {
            draw_cursor_frame(
                pm,
                gx0 + pc.x as f32 * cs,
                gy0 + pc.y as f32 * cs,
                cs,
                cs,
                PAL.propagated,
                2.0,
                0.85,
            );
        }
        if let Some(fc) = st.focus {
            draw_cursor_frame(
                pm,
                gx0 + fc.x as f32 * cs,
                gy0 + fc.y as f32 * cs,
                cs,
                cs,
                PAL.highlight,
                3.0,
                1.0,
            );
        }
        let cam = Camera {
            cx: wfc.width as f32 * 0.5,
            cy: wfc.height as f32 * 0.5,
            cell_size: cs,
            vx: gx0,
            vy: gy0,
            vw: grid_s,
            vh: grid_s,
        };
        for q in &st.qwirkles {
            draw_qwirkle_rail_line(pm, q, &cam, 1.0);
        }
    }

    if !minimal {
        let (tiles, qw) = if count > 0 {
            let st = &wfc.steps[count.min(wfc.steps.len()) - 1];
            (st.tiles_placed, st.qwirkles_total)
        } else {
            (0, 0)
        };
        draw_badge(
            pm,
            fonts,
            68.0,
            30.0,
            title,
            PAL.propagated,
            PAL.ink,
            15.0,
            p_in,
        );
        draw_badge(
            pm,
            fonts,
            706.0,
            30.0,
            &format!("TILES {tiles}  QWIRKLES {qw}"),
            PAL.tile_body,
            PAL.text_primary,
            15.0,
            p_in,
        );
        let bw = 944.0;
        let by = 1034.0;
        draw_panel(pm, 68.0, by, bw, 12.0, PAL.bg_base, None, p_in);
        if let Some(r) = Rect::from_xywh(70.0, by + 2.0, ((bw - 4.0) * progress).max(1.0), 8.0) {
            pm.fill_rect(
                r,
                &fill_paint(PAL.propagated, p_in),
                Transform::identity(),
                None,
            );
        }
    }
}

fn render_solver_vs_wfc(pm: &mut Pixmap, fonts: &FontSet, assets: &WfcAssets, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    let progress = seg(t, 0.3, 9.2);

    // Left: Greedy Solver
    draw_panel(
        pm,
        44.0,
        42.0,
        736.0,
        716.0,
        PAL.tile_body,
        Some(PAL.highlight),
        p_in,
    );
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        26.0,
        1.0,
        72.0,
        92.0,
        TextAlign::Left,
        "GREEDY SOLVER",
        PAL.text_primary,
        p_in,
        None,
        None,
    );
    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        14.0,
        0.8,
        72.0,
        116.0,
        TextAlign::Left,
        "UNBOUNDED // SCORE-DRIVEN",
        PAL.highlight,
        p_in,
        None,
        None,
    );

    let sim = &assets.showdown_sim;
    let mut b = Bounds::single(
        sim.history
            .first()
            .map(|p| p.coord)
            .unwrap_or(Coord::new(0, 0)),
    );
    for p in &sim.history {
        b.min_x = b.min_x.min(p.coord.x);
        b.max_x = b.max_x.max(p.coord.x);
        b.min_y = b.min_y.min(p.coord.y);
        b.max_y = b.max_y.max(p.coord.y);
    }
    let cam = Camera::fit_bounds(b, 1.0, 76.0, 134.0, 672.0, 560.0);
    let vis = ((sim.history.len() as f32) * progress).round() as usize;
    render_history_animated(
        pm,
        &sim.history,
        vis.max(1),
        1.0,
        sim.history.len(),
        &cam,
        RenderColorMode::Qwirkle,
        sim.max_step,
        p_in,
    );
    draw_badge_centered(
        pm,
        fonts,
        412.0,
        726.0,
        &format!(
            "TILES: {} // MAX POINTS PER TURN",
            vis.min(sim.history.len())
        ),
        PAL.bg_base,
        PAL.text_primary,
        14.0,
        p_in,
    );

    // Right: WFC
    draw_panel(
        pm,
        820.0,
        42.0,
        736.0,
        716.0,
        PAL.tile_body,
        Some(PAL.propagated),
        p_in,
    );
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        26.0,
        1.0,
        848.0,
        92.0,
        TextAlign::Left,
        "WAVE FUNCTION COLLAPSE",
        PAL.text_primary,
        p_in,
        None,
        None,
    );
    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        14.0,
        0.8,
        848.0,
        116.0,
        TextAlign::Left,
        "FIXED GRID // CONSTRAINT-DRIVEN",
        PAL.propagated,
        p_in,
        None,
        None,
    );

    let wfc = &assets.affinity16;
    let count = ((wfc.steps.len() as f32) * progress).round() as usize;
    let (masks, smap) = wfc.state_at(count);
    let grid_s = 560.0;
    let cs = grid_s / wfc.width as f32;
    let gx0 = 820.0 + (736.0 - grid_s) * 0.5;
    let gy0 = 136.0;
    for y in 0..wfc.height {
        for x in 0..wfc.width {
            let idx = y * wfc.width + x;
            let mask = TileMask(masks[idx]);
            draw_wfc_cell(
                pm,
                gx0 + x as f32 * cs,
                gy0 + y as f32 * cs,
                cs,
                mask,
                mask.is_collapsed(),
                smap[idx],
                1.0,
                p_in,
                false,
            );
        }
    }
    let tiles = if count > 0 {
        wfc.steps[count.min(wfc.steps.len()) - 1].tiles_placed
    } else {
        0
    };
    draw_badge_centered(
        pm,
        fonts,
        1188.0,
        726.0,
        &format!("TILES: {tiles} // LOCAL RULES + WEIGHTS"),
        PAL.bg_base,
        PAL.text_primary,
        14.0,
        p_in,
    );
}
