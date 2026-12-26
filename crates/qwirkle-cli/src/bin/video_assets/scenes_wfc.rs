//! Chapter 04: Floating Wave Function Collapse visuals & real `propagate()` walkthroughs.

use qwirkle_core::{
    Bounds, CellDomainDelta, Color, Coord, GenerationEvent, Shape, Tile, TileMask, WfcOutcome,
};
use qwirkle_render::RenderColorMode;
use qwirkle_wfc::{WfcConfig, WfcGenerator, WfcGrid, WfcSelectionMode, propagate};
use tiny_skia::{Pixmap, Rect, Transform};

use qwirkle_render::raster::fill_paint;

use crate::canvas::{
    Camera, PAL, draw_badge, draw_badge_centered, draw_cursor_frame, draw_outlined_text,
    draw_panel, draw_qwirkle_rail, draw_qwirkle_rail_line, draw_tile_anim, draw_wfc_cell,
    render_history_animated,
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
        let mut process_step = |ev: GenerationEvent, grid: &WfcGrid| {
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
                    // Immediately store post-contradiction keyframe so `state_at` never replays stale deltas.
                    let s_len = steps.len();
                    if let Some(last) = keyframes.last_mut()
                        && last.0 == s_len
                    {
                        last.1 = cur_masks.clone();
                        last.2 = cur_step_map.clone();
                    } else {
                        keyframes.push((s_len, cur_masks.clone(), cur_step_map.clone()));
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

/// Real `qwirkle_wfc::propagate()` sequence for the 8x3 walkthrough.
pub struct PropagateWalkthrough {
    pub stages: Vec<(WfcGrid, Option<Coord>, Vec<Coord>)>,
}

pub fn build_propagate_walkthrough() -> PropagateWalkthrough {
    let mut grid = WfcGrid::new(8, 3);
    let mut stages = vec![(grid.clone(), None, Vec::new())];
    let sequence = [
        (Coord::new(3, 1), Tile::new(Color::Red, Shape::Circle)),
        (Coord::new(4, 1), Tile::new(Color::Red, Shape::Square)),
        (Coord::new(2, 1), Tile::new(Color::Red, Shape::Diamond)),
        (
            Coord::new(5, 1),
            Tile::new(Color::Red, Shape::FourPointStar),
        ),
        (
            Coord::new(1, 1),
            Tile::new(Color::Red, Shape::EightPointStar),
        ),
        (Coord::new(6, 1), Tile::new(Color::Red, Shape::Clover)),
    ];
    for (coord, tile) in sequence {
        grid.set(coord, TileMask::from_tile(tile));
        let changed = propagate(&mut grid, &[coord]).expect("legal walkthrough propagation");
        let prop: Vec<Coord> = changed.into_iter().filter(|&c| c != coord).collect();
        stages.push((grid.clone(), Some(coord), prop));
    }
    PropagateWalkthrough { stages }
}

/// Real 5x5 `WfcGrid` entropy fixture where `(0, 1)` is the true minimum (`2` legal tiles).
pub fn build_entropy_fixture() -> (WfcGrid, WfcGrid, Coord) {
    let mut before = WfcGrid::new(5, 5);
    let preset = [
        (Coord::new(1, 1), Tile::new(Color::Red, Shape::Circle)),
        (Coord::new(2, 1), Tile::new(Color::Red, Shape::Square)),
        (Coord::new(3, 1), Tile::new(Color::Red, Shape::Diamond)),
        (
            Coord::new(4, 1),
            Tile::new(Color::Red, Shape::FourPointStar),
        ),
        (Coord::new(2, 2), Tile::new(Color::Blue, Shape::Square)),
    ];
    let mut coords = Vec::new();
    for (c, t) in preset {
        before.set(c, TileMask::from_tile(t));
        coords.push(c);
    }
    propagate(&mut before, &coords).expect("valid entropy fixture");

    let target = Coord::new(0, 1);
    let mut after = before.clone();
    after.set(
        target,
        TileMask::from_tile(Tile::new(Color::Red, Shape::Clover)),
    );
    propagate(&mut after, &[target]).expect("valid target collapse");
    (before, after, target)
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
    pub walkthrough: PropagateWalkthrough,
    pub entropy_before: WfcGrid,
    pub entropy_after: WfcGrid,
    pub entropy_target: Coord,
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
        let walkthrough = build_propagate_walkthrough();
        let (entropy_before, entropy_after, entropy_target) = build_entropy_fixture();
        Self {
            walkthrough,
            entropy_before,
            entropy_after,
            entropy_target,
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
                title: "WFC 37 States".into(),
                description: "Floating superposition cell (36 tiles + Empty) snapping to 1 tile."
                    .into(),
                detail_level: "medium".into(),
                script_beat: "Introduce WFC state space".into(),
                width: 1160,
                height: 660,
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
                title: "Collapse & Propagate (Real WFC)".into(),
                description:
                    "Real 8x3 WfcGrid propagate(): 10 legal -> axis lock 4 -> sealed Empty.".into(),
                detail_level: "detailed".into(),
                script_beat: "Constraint propagation walkthrough".into(),
                width: 1440,
                height: 620,
                fps: 60,
                duration_secs: 11.0,
                preview_t_frac: 0.44,
            },
            WfcScene::CollapsePropagateCloseup,
        ),
        (
            ClipSpec {
                id: "03_wfc_entropy_selection".into(),
                chapter: "04_wfc".into(),
                filename: "03_wfc_entropy_selection.webm".into(),
                title: "Min Entropy Selection (2)".into(),
                description: "Real 5x5 WfcGrid showing exact candidate counts; collapses 2 first."
                    .into(),
                detail_level: "medium".into(),
                script_beat: "Lowest-entropy heuristic".into(),
                width: 960,
                height: 760,
                fps: 60,
                duration_secs: 7.5,
                preview_t_frac: 0.50,
            },
            WfcScene::EntropySelection,
        ),
        (
            ClipSpec {
                id: "04_wfc_global_vs_frontier".into(),
                chapter: "04_wfc".into(),
                filename: "04_wfc_global_vs_frontier.webm".into(),
                title: "Global vs Frontier".into(),
                description: "Floating 16x16 WFC comparing Global vs Frontier collapse order."
                    .into(),
                detail_level: "medium".into(),
                script_beat: "WFC selection mode".into(),
                width: 1520,
                height: 700,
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
                title: "Uniform vs Affinity".into(),
                description: "Floating 16x16 WFC comparing flat odds vs line/Qwirkle bias.".into(),
                detail_level: "medium".into(),
                script_beat: "WFC probability bias".into(),
                width: 1520,
                height: 700,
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
                title: "Empty Weight (0.8 / 3.0 / 10.0)".into(),
                description: "Three floating 14x14 WFC grids across empty-weight density.".into(),
                detail_level: "medium".into(),
                script_beat: "WFC density knob".into(),
                width: 1680,
                height: 540,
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
                title: "Hero 24x24 WFC".into(),
                description: "Floating 24x24 Frontier Affinity WFC with crisp frontier symbols."
                    .into(),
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
                title: "Macro 48x48 WFC".into(),
                description: "Pure floating 48x48 organic WFC tapestry (zero text).".into(),
                detail_level: "minimal".into(),
                script_beat: "Big WFC result".into(),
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
                title: "Solver vs WFC".into(),
                description: "Floating side-by-side greedy solver vs WFC.".into(),
                detail_level: "medium".into(),
                script_beat: "Bridge Solver and WFC".into(),
                width: 1600,
                height: 760,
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
        WfcScene::CollapsePropagateCloseup => render_collapse_propagate(pm, fonts, assets, t),
        WfcScene::EntropySelection => render_entropy_selection(pm, fonts, assets, t),
        WfcScene::GlobalVsFrontier => render_two_wfc(
            pm,
            fonts,
            &assets.global16,
            &assets.frontier16,
            "GLOBAL",
            "FRONTIER",
            PAL.propagated,
            PAL.highlight,
            false,
            11.0,
            t,
        ),
        WfcScene::UniformVsAffinity => render_two_wfc(
            pm,
            fonts,
            &assets.frontier16,
            &assets.affinity16,
            "UNIFORM",
            "AFFINITY",
            PAL.anchor,
            PAL.colors[3],
            true,
            11.0,
            t,
        ),
        WfcScene::EmptyWeightSpectrum => render_empty_spectrum(pm, fonts, assets, t),
        WfcScene::Hero24x24 => render_hero_wfc(pm, fonts, &assets.hero24, false, t),
        WfcScene::Hero48x48 => render_hero_wfc(pm, fonts, &assets.hero48, true, t),
        WfcScene::SolverVsWfc => render_solver_vs_wfc(pm, fonts, assets, t),
    }
}

fn render_superposition_37(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    let cell_x = 120.0;
    let cell_y = 96.0;
    let cell_s = 468.0;

    let collapse_p = seg(t, 4.4, 5.1);
    if collapse_p <= 0.01 {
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
                let d = 0.2 + (r + c) as f32 * 0.05;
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
            352.0,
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

    let r_x = 678.0;
    let c1 = ease_out_cubic(seg(t, 0.45, 0.85));
    draw_panel(
        pm,
        r_x,
        126.0,
        360.0,
        120.0,
        PAL.tile_body,
        Some(PAL.highlight),
        c1,
    );
    draw_outlined_text(
        pm,
        fonts,
        FontKind::DisplayBlack,
        48.0,
        1.0,
        r_x + 30.0,
        204.0,
        TextAlign::Left,
        "36",
        PAL.highlight,
        c1,
    );
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        24.0,
        1.0,
        r_x + 128.0,
        198.0,
        TextAlign::Left,
        "TILES",
        PAL.text_primary,
        c1,
        None,
        None,
    );

    let c2 = ease_out_cubic(seg(t, 1.25, 1.65));
    draw_panel(
        pm,
        r_x,
        282.0,
        360.0,
        120.0,
        PAL.tile_body,
        Some(PAL.anchor),
        c2,
    );
    draw_wfc_cell(
        pm,
        r_x + 28.0,
        316.0,
        66.0,
        TileMask(TileMask::EMPTY_BIT),
        true,
        0,
        1.0,
        c2,
        true,
    );
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        24.0,
        1.0,
        r_x + 128.0,
        358.0,
        TextAlign::Left,
        "+1 EMPTY",
        PAL.text_primary,
        c2,
        None,
        None,
    );

    let bot_txt = if collapse_p > 0.05 {
        "1 TILE"
    } else {
        "37 STATES"
    };
    let bot_col = if collapse_p > 0.05 {
        PAL.colors[3]
    } else {
        PAL.propagated
    };
    draw_badge_centered(
        pm,
        fonts,
        r_x + 180.0,
        494.0,
        bot_txt,
        bot_col,
        PAL.ink,
        28.0,
        ease_out_cubic(seg(t, 2.0, 2.5)),
    );
}

fn render_collapse_propagate(pm: &mut Pixmap, fonts: &FontSet, assets: &WfcAssets, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    let cs = 158.0;
    let gx0 = (1440.0 - 8.0 * cs) * 0.5;
    let gy0 = 104.0;

    let stage_idx = if t < 1.5 {
        0
    } else if t < 3.8 {
        1
    } else if t < 6.4 {
        2
    } else if t < 7.0 {
        3
    } else if t < 7.6 {
        4
    } else if t < 8.2 {
        5
    } else {
        6
    };

    let (label, pill_col) = match stage_idx {
        0 => ("UNCONSTRAINED", PAL.tile_body),
        1 => ("PROPAGATE (10 LEGAL)", PAL.propagated),
        2 => ("AXIS LOCK (4 RED)", PAL.highlight),
        6 => ("LENGTH 6 -> SEAL ENDS", PAL.highlight),
        _ => ("EXTENDING LINE", PAL.colors[0]),
    };
    let fg = if stage_idx == 0 || matches!(stage_idx, 3..=5) {
        PAL.text_primary
    } else {
        PAL.ink
    };
    draw_badge_centered(pm, fonts, 720.0, 52.0, label, pill_col, fg, 22.0, p_in);

    let (grid, focus, prop) = &assets.walkthrough.stages[stage_idx];
    let stage_t = match stage_idx {
        0 => 1.0,
        1 => seg(t, 1.5, 1.95),
        2 => seg(t, 3.8, 4.25),
        3 => seg(t, 6.4, 6.75),
        4 => seg(t, 7.0, 7.35),
        5 => seg(t, 7.6, 7.95),
        _ => seg(t, 8.2, 8.55),
    };

    for y in 0..3i32 {
        for x in 0..8i32 {
            let c = Coord::new(x, y);
            let mask = grid.get(c);
            let collapsed = mask.is_collapsed();
            let sc = if Some(c) == *focus {
                spring_pop(stage_t)
            } else {
                1.0
            };
            draw_wfc_cell(
                pm,
                gx0 + x as f32 * cs,
                gy0 + y as f32 * cs,
                cs,
                mask,
                collapsed,
                stage_idx,
                sc,
                p_in,
                true,
            );
        }
    }

    for &pc in prop {
        let m = grid.get(pc);
        let col = if m.is_collapsed() && m.single_tile().is_none() {
            PAL.anchor
        } else {
            PAL.propagated
        };
        draw_cursor_frame(
            pm,
            gx0 + pc.x as f32 * cs + 2.0,
            gy0 + pc.y as f32 * cs + 2.0,
            cs - 4.0,
            cs - 4.0,
            col,
            5.0,
            p_in,
        );
    }
    if let Some(fc) = *focus {
        draw_cursor_frame(
            pm,
            gx0 + fc.x as f32 * cs + 2.0,
            gy0 + fc.y as f32 * cs + 2.0,
            cs - 4.0,
            cs - 4.0,
            PAL.highlight,
            5.5,
            p_in,
        );
    }
    if stage_idx == 6 {
        let qa = ease_out_cubic(seg(t, 8.35, 8.85));
        draw_qwirkle_rail(
            pm,
            gx0 + cs - 5.0,
            gy0 + cs - 5.0,
            6.0 * cs + 10.0,
            cs + 10.0,
            cs,
            qa,
        );
    }
}

fn render_entropy_selection(pm: &mut Pixmap, fonts: &FontSet, assets: &WfcAssets, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    let cs = 114.0;
    let gap = 12.0;
    let total = 5.0 * cs + 4.0 * gap;
    let gx0 = (960.0 - total) * 0.5;
    let gy0 = 104.0;

    let collapsed_at = seg(t, 4.1, 4.6);
    let grid = if collapsed_at > 0.05 {
        &assets.entropy_after
    } else {
        &assets.entropy_before
    };

    for y in 0..5i32 {
        for x in 0..5i32 {
            let c = Coord::new(x, y);
            let mask = grid.get(c);
            let px = gx0 + x as f32 * (cs + gap);
            let py = gy0 + y as f32 * (cs + gap);
            if let Some(tile) = mask.single_tile() {
                let sc = if c == assets.entropy_target {
                    spring_pop(collapsed_at)
                } else {
                    1.0
                };
                draw_tile_anim(
                    pm,
                    px + cs * 0.5,
                    py + cs * 0.5,
                    cs,
                    tile,
                    RenderColorMode::Qwirkle,
                    0,
                    None,
                    1.0,
                    sc,
                    0.0,
                    p_in,
                );
                if c == assets.entropy_target {
                    draw_cursor_frame(
                        pm,
                        px - 3.0,
                        py - 3.0,
                        cs + 6.0,
                        cs + 6.0,
                        PAL.highlight,
                        5.0,
                        1.0,
                    );
                }
                continue;
            }
            if mask.is_collapsed() {
                draw_wfc_cell(pm, px, py, cs, mask, true, 0, 1.0, p_in, true);
                continue;
            }
            let cnt = mask.count_tiles();
            let bg = match cnt {
                0..=2 => PAL.highlight,
                3..=5 => PAL.propagated,
                6..=12 => PAL.entropy_low,
                _ => PAL.entropy_high,
            };
            let fg = if cnt <= 5 { PAL.ink } else { PAL.text_primary };
            draw_panel(pm, px, py, cs, cs, bg, None, p_in);
            let bl = fonts.centered_baseline(FontKind::DisplayBlack, 40.0, py, cs);
            fonts.draw_text(
                pm,
                FontKind::DisplayBlack,
                40.0,
                0.0,
                px + cs * 0.5,
                bl,
                TextAlign::Center,
                &format!("{cnt}"),
                fg,
                p_in,
                None,
                None,
            );
            if c == assets.entropy_target && t > 1.2 && collapsed_at <= 0.05 {
                let pa = 0.65 + 0.35 * (t * 8.0).sin().abs();
                draw_cursor_frame(
                    pm,
                    px - 5.0,
                    py - 5.0,
                    cs + 10.0,
                    cs + 10.0,
                    PAL.highlight,
                    5.5,
                    pa,
                );
            }
        }
    }

    draw_badge_centered(
        pm,
        fonts,
        480.0,
        52.0,
        "MIN ENTROPY (2)",
        PAL.highlight,
        PAL.ink,
        22.0,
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
    r_title: &str,
    l_accent: qwirkle_render::Rgb,
    r_accent: qwirkle_render::Rgb,
    show_qwirkles: bool,
    dur: f32,
    t: f32,
) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    let progress = seg(t, 0.3, dur - 1.7);

    let panels = [
        (left, 64.0f32, l_title, l_accent),
        (right, 886.0f32, r_title, r_accent),
    ];
    let grid_s = 560.0;

    for (wfc, gx0, title, accent) in panels {
        draw_badge_centered(
            pm,
            fonts,
            gx0 + grid_s * 0.5,
            42.0,
            title,
            accent,
            PAL.ink,
            20.0,
            p_in,
        );

        let count = ((wfc.steps.len() as f32) * progress).round() as usize;
        let (masks, smap) = wfc.state_at(count);
        let cs = grid_s / wfc.width as f32;
        let gy0 = 78.0;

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
        let stat = if show_qwirkles {
            format!("QWIRKLES: {qw}")
        } else {
            format!("TILES: {tiles}")
        };
        draw_badge_centered(
            pm,
            fonts,
            gx0 + grid_s * 0.5,
            668.0,
            &stat,
            PAL.tile_body,
            PAL.text_primary,
            18.0,
            p_in,
        );
    }
}

fn render_empty_spectrum(pm: &mut Pixmap, fonts: &FontSet, assets: &WfcAssets, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    let progress = seg(t, 0.3, 7.2);

    let panels = [
        (&assets.w_dense, 64.0f32, "EMPTY 0.8", PAL.colors[0]),
        (&assets.w_organic, 624.0f32, "EMPTY 3.0", PAL.highlight),
        (&assets.w_sparse, 1184.0f32, "EMPTY 10.0", PAL.propagated),
    ];
    let grid_s = 432.0;
    let gy0 = 78.0;
    for (wfc, gx0, title, accent) in panels {
        draw_badge_centered(
            pm,
            fonts,
            gx0 + grid_s * 0.5,
            42.0,
            title,
            accent,
            PAL.ink,
            19.0,
            p_in,
        );

        let count = ((wfc.steps.len() as f32) * progress).round() as usize;
        let (masks, smap) = wfc.state_at(count);
        let cs = grid_s / wfc.width as f32;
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
    }
}

fn render_hero_wfc(pm: &mut Pixmap, fonts: &FontSet, wfc: &PrecomputedWfc, minimal: bool, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    let progress = seg(t, 0.25, 10.2);
    let count = ((wfc.steps.len() as f32) * progress).round() as usize;
    let (masks, smap) = wfc.state_at(count);

    let pad_top = if minimal { 42.0 } else { 88.0 };
    let grid_s = if minimal { 996.0 } else { 924.0 };
    let gx0 = (1080.0 - grid_s) * 0.5;
    let gy0 = pad_top;
    let cs = grid_s / wfc.width as f32;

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
        let qw = if count > 0 {
            wfc.steps[count.min(wfc.steps.len()) - 1].qwirkles_total
        } else {
            0
        };
        draw_badge(
            pm,
            fonts,
            78.0,
            30.0,
            "24x24 WFC",
            PAL.propagated,
            PAL.ink,
            18.0,
            p_in,
        );
        draw_badge(
            pm,
            fonts,
            816.0,
            30.0,
            &format!("QWIRKLES {qw}"),
            PAL.tile_body,
            PAL.text_primary,
            17.0,
            p_in,
        );
        let bw = 924.0;
        let by = 1034.0;
        draw_panel(pm, 78.0, by, bw, 12.0, PAL.bg_base, None, p_in);
        if let Some(r) = Rect::from_xywh(80.0, by + 2.0, ((bw - 4.0) * progress).max(1.0), 8.0) {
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

    draw_badge_centered(
        pm,
        fonts,
        400.0,
        48.0,
        "SOLVER",
        PAL.highlight,
        PAL.ink,
        24.0,
        p_in,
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
    let cam = Camera::fit_bounds(b, 1.0, 68.0, 96.0, 664.0, 620.0);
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
        1200.0,
        48.0,
        "WFC",
        PAL.propagated,
        PAL.ink,
        24.0,
        p_in,
    );
    let wfc = &assets.affinity16;
    let count = ((wfc.steps.len() as f32) * progress).round() as usize;
    let (masks, smap) = wfc.state_at(count);
    let grid_s = 612.0;
    let cs = grid_s / wfc.width as f32;
    let gx0 = 1200.0 - grid_s * 0.5;
    let gy0 = 96.0;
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
}
