//! Chapter 02: Pattern emergence, bit-packing, anchors, cross-checks, and scaled solver runs.
//! All elements float directly on pure transparent alpha with minimal crisp labels.

use qwirkle_core::{
    Board, Bounds, Color, Coord, GenerationEvent, PlacedTile, QwirkleSim, Shape, SimConfig, Tile,
    TileMask, TurnAction,
};
use qwirkle_render::RenderColorMode;
use tiny_skia::{Pixmap, Rect, Transform};

use qwirkle_render::raster::fill_paint;

use crate::canvas::{
    Camera, PAL, draw_arrow, draw_badge, draw_badge_centered, draw_cursor_frame,
    draw_diamond_anchor, draw_heatmap_colorbar, draw_outlined_text, draw_panel, draw_qwirkle_rail,
    draw_qwirkle_rail_line, draw_tile_anim, render_history_animated,
};
use crate::easing::{clamp01, ease_in_out_cubic, ease_out_cubic, lerp, seg, spring_pop};
use crate::encoder::ClipSpec;
use crate::font::{FontKind, FontSet, TextAlign};

#[derive(Clone)]
pub struct SimTurnFrame {
    pub tiles_len: usize,
    placed_start: usize,
    qwirkles_total: u32,
    qwirkle_lines: Vec<Vec<Coord>>,
    placed_coords: Vec<Coord>,
    bounds: Bounds,
}

pub struct PrecomputedSim {
    pub history: Vec<PlacedTile>,
    pub turns: Vec<SimTurnFrame>,
    pub max_step: f32,
}

impl PrecomputedSim {
    pub fn generate(players: usize, seed: u64, total_stones: usize) -> Self {
        let mut sim = QwirkleSim::new(SimConfig {
            players,
            seed,
            total_stones,
            ..SimConfig::default()
        });
        let mut turns = Vec::new();
        let mut qwirkles_total = 0u32;
        while let Some(ev) = sim.step() {
            if let GenerationEvent::QwirkleTurn {
                action,
                qwirkles_scored,
                scored_lines,
                ..
            } = ev
                && let TurnAction::Place { placements, .. } = action
            {
                let placed_len = placements.len();
                let tiles_len = sim.history().len();
                qwirkles_total += qwirkles_scored as u32;
                let qwirkle_lines: Vec<Vec<Coord>> = scored_lines
                    .into_iter()
                    .filter(|l| l.is_qwirkle)
                    .map(|l| l.coords)
                    .collect();
                let placed_coords = placements.iter().map(|p| p.coord).collect();
                let bounds = sim
                    .board()
                    .bounds()
                    .unwrap_or(Bounds::single(Coord::new(0, 0)));
                turns.push(SimTurnFrame {
                    tiles_len,
                    placed_start: tiles_len.saturating_sub(placed_len),
                    qwirkles_total,
                    qwirkle_lines,
                    placed_coords,
                    bounds,
                });
            }
        }
        let history = sim.history().to_vec();
        let max_step = history
            .iter()
            .map(|p| p.step_index)
            .max()
            .unwrap_or(1)
            .max(1) as f32;
        Self {
            history,
            turns,
            max_step,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn smooth_cameras(
        &self,
        min_span: f32,
        smoothing: f32,
        vx: f32,
        vy: f32,
        vw: f32,
        vh: f32,
        pad: f32,
    ) -> Vec<Camera> {
        let mut cams = Vec::with_capacity(self.turns.len());
        let first_b = self
            .turns
            .first()
            .map(|t| t.bounds)
            .unwrap_or(Bounds::single(Coord::new(0, 0)));
        let mut cx = (first_b.min_x + first_b.max_x + 1) as f32 * 0.5;
        let mut cy = (first_b.min_y + first_b.max_y + 1) as f32 * 0.5;
        let mut span = (first_b.width().max(first_b.height()) as f32 + pad * 2.0).max(min_span);
        for tf in &self.turns {
            let b = tf.bounds;
            let tcx = (b.min_x + b.max_x + 1) as f32 * 0.5;
            let tcy = (b.min_y + b.max_y + 1) as f32 * 0.5;
            let tspan = ((b.width() as f32 / (vw / vh.max(1.0))).max(b.height() as f32)
                + pad * 2.0)
                .max(min_span);
            cx += (tcx - cx) * smoothing;
            cy += (tcy - cy) * smoothing;
            span += (tspan - span) * smoothing;
            let cs = vh / span;
            cams.push(Camera {
                cx,
                cy,
                cell_size: cs,
                vx,
                vy,
                vw,
                vh,
            });
        }
        cams
    }
}

pub struct GreedyEvalFixture {
    pub board_tiles: Vec<(Coord, Tile)>,
    pub hand: Vec<Tile>,
    pub candidates: Vec<(Coord, Tile, u32)>,
}

/// Engine-verified greedy evaluation board & hand (`+2`, `+3`, `+4`, `+12`).
pub fn greedy_eval_fixture() -> GreedyEvalFixture {
    let board_tiles = vec![
        (Coord::new(0, 0), Tile::new(Color::Red, Shape::Circle)),
        (
            Coord::new(1, 0),
            Tile::new(Color::Red, Shape::FourPointStar),
        ),
        (Coord::new(2, 0), Tile::new(Color::Red, Shape::Diamond)),
        (Coord::new(3, 0), Tile::new(Color::Red, Shape::Square)),
        (
            Coord::new(4, 0),
            Tile::new(Color::Red, Shape::EightPointStar),
        ),
        (
            Coord::new(1, 1),
            Tile::new(Color::Blue, Shape::FourPointStar),
        ),
        (
            Coord::new(1, 2),
            Tile::new(Color::Green, Shape::FourPointStar),
        ),
        (Coord::new(3, 1), Tile::new(Color::Yellow, Shape::Square)),
    ];
    let hand = vec![
        Tile::new(Color::Orange, Shape::Circle),
        Tile::new(Color::Blue, Shape::Square),
        Tile::new(Color::Yellow, Shape::FourPointStar),
        Tile::new(Color::Red, Shape::Clover),
        Tile::new(Color::Green, Shape::Square),
        Tile::new(Color::Purple, Shape::Diamond),
    ];
    let mut b = Board::new();
    for &(c, t) in &board_tiles {
        b.apply_move(&[(c, t)]).expect("valid fixture tile");
    }
    let candidate_specs = [
        (Coord::new(0, -1), hand[0]),
        (Coord::new(3, 2), hand[1]),
        (Coord::new(1, 3), hand[2]),
        (Coord::new(5, 0), hand[3]),
    ];
    let candidates = candidate_specs
        .into_iter()
        .map(|(c, t)| {
            let score = b
                .validate_and_score_move(&[(c, t)])
                .expect("valid candidate move");
            (c, t, score.points)
        })
        .collect();
    GreedyEvalFixture {
        board_tiles,
        hand,
        candidates,
    }
}

pub enum SolverScene {
    Standard108Growth { minimal: bool },
    AnchorsFrontier,
    CrossCheckBitmask,
    GreedyEvaluation,
    BitPackingU8,
    ScaleUp2000 { age_heatmap: bool },
}

pub struct SolverAssets {
    pub sim108: PrecomputedSim,
    pub cams108: Vec<Camera>,
    pub sim2000: PrecomputedSim,
    pub cams2000: Vec<Camera>,
    pub anchor_mid: Vec<PlacedTile>,
    pub anchor_coords: Vec<Coord>,
    pub anchor_bounds: Bounds,
}

impl SolverAssets {
    pub fn build() -> Self {
        let sim108 = PrecomputedSim::generate(4, 42, 108);
        let cams108 = sim108.smooth_cameras(10.0, 0.22, 60.0, 106.0, 960.0, 920.0, 1.5);

        let sim2000 = PrecomputedSim::generate(4, 42, 2000);
        let cams2000 = sim2000.smooth_cameras(14.0, 0.14, 60.0, 106.0, 1040.0, 920.0, 2.0);

        let mut mid = QwirkleSim::new(SimConfig {
            players: 4,
            seed: 42,
            total_stones: 108,
            max_turns: Some(14),
            ..SimConfig::default()
        });
        while mid.step().is_some() {}
        let anchor_mid = mid.history().to_vec();
        let mut anchor_coords: Vec<Coord> = mid.board().anchors().iter().copied().collect();
        anchor_coords.sort_unstable();
        let anchor_bounds = mid
            .board()
            .bounds()
            .unwrap_or(Bounds::single(Coord::new(0, 0)))
            .padded(1);

        Self {
            sim108,
            cams108,
            sim2000,
            cams2000,
            anchor_mid,
            anchor_coords,
            anchor_bounds,
        }
    }
}

pub fn clips() -> Vec<(ClipSpec, SolverScene)> {
    vec![
        (
            ClipSpec {
                id: "01_standard_game_108_growth".into(),
                chapter: "02_patterns_and_solver".into(),
                filename: "01_standard_game_108_growth.webm".into(),
                title: "Standard 108-Stone Growth".into(),
                description: "Real 4P 108-stone game floating on alpha with compact pills.".into(),
                detail_level: "medium".into(),
                script_beat: "Notice the pattern it forms?".into(),
                width: 1080,
                height: 1080,
                fps: 30,
                duration_secs: 10.0,
                preview_t_frac: 0.85,
            },
            SolverScene::Standard108Growth { minimal: false },
        ),
        (
            ClipSpec {
                id: "02_standard_game_108_minimal".into(),
                chapter: "02_patterns_and_solver".into(),
                filename: "02_standard_game_108_minimal.webm".into(),
                title: "Standard 108-Stone (Minimal)".into(),
                description: "Pure tiles-only growth of the 108-stone game, zero text.".into(),
                detail_level: "minimal".into(),
                script_beat: "Clean tabletop overlay".into(),
                width: 1080,
                height: 1080,
                fps: 30,
                duration_secs: 9.0,
                preview_t_frac: 0.88,
            },
            SolverScene::Standard108Growth { minimal: true },
        ),
        (
            ClipSpec {
                id: "03_solver_anchors_frontier".into(),
                chapter: "02_patterns_and_solver".into(),
                filename: "03_solver_anchors_frontier.webm".into(),
                title: "Anchor Cells Frontier".into(),
                description: "Mid-game cluster lighting up orthogonal anchor diamonds.".into(),
                detail_level: "medium".into(),
                script_beat: "Where moves can start".into(),
                width: 1080,
                height: 1080,
                fps: 60,
                duration_secs: 7.5,
                preview_t_frac: 0.72,
            },
            SolverScene::AnchorsFrontier,
        ),
        (
            ClipSpec {
                id: "04_solver_crosscheck_bitmask".into(),
                chapter: "02_patterns_and_solver".into(),
                filename: "04_solver_crosscheck_bitmask.webm".into(),
                title: "Cross-Check Bitmask AND".into(),
                description: "Floating L-intersection intersected via O(1) bitwise AND.".into(),
                detail_level: "detailed".into(),
                script_beat: "Fast solver pruning".into(),
                width: 1440,
                height: 700,
                fps: 60,
                duration_secs: 9.0,
                preview_t_frac: 0.80,
            },
            SolverScene::CrossCheckBitmask,
        ),
        (
            ClipSpec {
                id: "05_solver_greedy_evaluation".into(),
                chapter: "02_patterns_and_solver".into(),
                filename: "05_solver_greedy_evaluation.webm".into(),
                title: "Greedy Move Search (+12)".into(),
                description: "Verified candidate scores (+2, +3, +4, +12) locking Qwirkle.".into(),
                detail_level: "detailed".into(),
                script_beat: "How greedy solver chooses".into(),
                width: 1280,
                height: 760,
                fps: 60,
                duration_secs: 8.5,
                preview_t_frac: 0.78,
            },
            SolverScene::GreedyEvaluation,
        ),
        (
            ClipSpec {
                id: "06_bit_packing_u8_tile".into(),
                chapter: "02_patterns_and_solver".into(),
                filename: "06_bit_packing_u8_tile.webm".into(),
                title: "1 Tile = 1 Byte (u8)".into(),
                description: "Floating tile exploding into 8 crisp bit blocks.".into(),
                detail_level: "medium".into(),
                script_beat: "Compact memory layout".into(),
                width: 1280,
                height: 420,
                fps: 60,
                duration_secs: 7.5,
                preview_t_frac: 0.76,
            },
            SolverScene::BitPackingU8,
        ),
        (
            ClipSpec {
                id: "07_scale_up_2000_stones_timelapse".into(),
                chapter: "02_patterns_and_solver".into(),
                filename: "07_scale_up_2000_stones_timelapse.webm".into(),
                title: "2,000-Stone Timelapse".into(),
                description: "Real 4P 2,000-stone smooth-follow growth floating on alpha.".into(),
                detail_level: "detailed".into(),
                script_beat: "Scale up to thousands of stones".into(),
                width: 1280,
                height: 1080,
                fps: 30,
                duration_secs: 13.0,
                preview_t_frac: 0.88,
            },
            SolverScene::ScaleUp2000 { age_heatmap: false },
        ),
        (
            ClipSpec {
                id: "08_scale_up_2000_age_heatmap".into(),
                chapter: "02_patterns_and_solver".into(),
                filename: "08_scale_up_2000_age_heatmap.webm".into(),
                title: "2,000-Stone Age Heatmap".into(),
                description: "2,000-stone smooth-follow Age Heatmap with floating colorbar.".into(),
                detail_level: "medium".into(),
                script_beat: "Growth front over time".into(),
                width: 1280,
                height: 1080,
                fps: 30,
                duration_secs: 12.0,
                preview_t_frac: 0.90,
            },
            SolverScene::ScaleUp2000 { age_heatmap: true },
        ),
    ]
}

pub fn render(
    scene: &SolverScene,
    pm: &mut Pixmap,
    fonts: &FontSet,
    assets: &SolverAssets,
    t: f32,
) {
    match scene {
        SolverScene::Standard108Growth { minimal } => render_sim_growth(
            pm,
            fonts,
            &assets.sim108,
            &assets.cams108,
            if *minimal { 9.0 } else { 10.0 },
            *minimal,
            RenderColorMode::Qwirkle,
            t,
        ),
        SolverScene::AnchorsFrontier => render_anchors_frontier(pm, fonts, assets, t),
        SolverScene::CrossCheckBitmask => render_crosscheck_bitmask(pm, fonts, t),
        SolverScene::GreedyEvaluation => render_greedy_evaluation(pm, fonts, t),
        SolverScene::BitPackingU8 => render_bit_packing_u8(pm, fonts, t),
        SolverScene::ScaleUp2000 { age_heatmap } => render_sim_growth(
            pm,
            fonts,
            &assets.sim2000,
            &assets.cams2000,
            if *age_heatmap { 12.0 } else { 13.0 },
            false,
            if *age_heatmap {
                RenderColorMode::AgeHeatmap
            } else {
                RenderColorMode::Qwirkle
            },
            t,
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn render_sim_growth(
    pm: &mut Pixmap,
    fonts: &FontSet,
    sim: &PrecomputedSim,
    cams: &[Camera],
    dur: f32,
    minimal: bool,
    mode: RenderColorMode,
    t: f32,
) {
    if sim.turns.is_empty() {
        return;
    }
    let hold_start = dur - 1.8;
    let progress = seg(t, 0.25, hold_start);
    let f_idx = progress * (sim.turns.len() - 1) as f32;
    let idx = (f_idx.floor() as usize).min(sim.turns.len() - 1);
    let frac = f_idx - idx as f32;
    let tf = &sim.turns[idx];
    let cam = cams[idx];

    let enter_a = ease_out_cubic(seg(t, 0.0, 0.4));
    render_history_animated(
        pm,
        &sim.history,
        tf.tiles_len,
        if progress >= 1.0 {
            1.0
        } else {
            (frac * 1.4).max(0.35)
        },
        tf.placed_start,
        &cam,
        mode,
        sim.max_step,
        enter_a,
    );

    if progress < 1.0 && cam.cell_size >= 8.0 {
        let cs = cam.cell_size;
        let sw = (cs * 0.09).clamp(1.8, 4.0);
        for &c in &tf.placed_coords {
            let (ox, oy) = cam.cell_origin(c);
            draw_cursor_frame(
                pm,
                ox,
                oy,
                cs,
                cs,
                PAL.highlight,
                sw,
                0.9 * (1.0 - frac * 0.6),
            );
        }
        for line in &tf.qwirkle_lines {
            draw_qwirkle_rail_line(pm, line, &cam, 1.0);
        }
    }

    if !minimal {
        let hud_y = 28.0;
        let title = if mode == RenderColorMode::AgeHeatmap {
            "AGE HEATMAP"
        } else if sim.history.len() > 200 {
            "2,000 STONES"
        } else {
            "108 STONES"
        };
        draw_badge(
            pm,
            fonts,
            40.0,
            hud_y,
            title,
            PAL.highlight,
            PAL.ink,
            17.0,
            enter_a,
        );

        let stats = format!(
            "TILES {:>4}   QWIRKLES {:>3}",
            tf.tiles_len, tf.qwirkles_total
        );
        let sw = fonts.measure(FontKind::MonoBold, 16.0, 0.9, &stats) + 32.0;
        let sx = pm.width() as f32 - sw - 40.0;
        draw_panel(pm, sx, hud_y, sw, 34.0, PAL.tile_body, None, enter_a);
        let bl = fonts.centered_baseline(FontKind::MonoBold, 16.0, hud_y, 34.0);
        fonts.draw_text(
            pm,
            FontKind::MonoBold,
            16.0,
            0.9,
            sx + 16.0,
            bl,
            TextAlign::Left,
            &stats,
            PAL.text_primary,
            enter_a,
            None,
            None,
        );

        let bw = pm.width() as f32 - 80.0;
        let by = pm.height() as f32 - 34.0;
        draw_panel(pm, 40.0, by, bw, 12.0, PAL.bg_base, None, enter_a * 0.95);
        if let Some(fill_r) = Rect::from_xywh(42.0, by + 2.0, ((bw - 4.0) * progress).max(1.0), 8.0)
        {
            pm.fill_rect(
                fill_r,
                &fill_paint(PAL.highlight, enter_a),
                Transform::identity(),
                None,
            );
        }

        if mode == RenderColorMode::AgeHeatmap {
            draw_heatmap_colorbar(
                pm,
                fonts,
                pm.width() as f32 - 114.0,
                180.0,
                32.0,
                680.0,
                enter_a,
            );
        }
    }
}

fn render_anchors_frontier(pm: &mut Pixmap, fonts: &FontSet, assets: &SolverAssets, t: f32) {
    let cam = Camera::fit_bounds(assets.anchor_bounds, 0.8, 56.0, 108.0, 968.0, 900.0);
    let enter_a = ease_out_cubic(seg(t, 0.0, 0.45));
    render_history_animated(
        pm,
        &assets.anchor_mid,
        assets.anchor_mid.len(),
        1.0,
        assets.anchor_mid.len(),
        &cam,
        RenderColorMode::Qwirkle,
        14.0,
        enter_a,
    );

    let mut visible_anchors = 0usize;
    let r = (cam.cell_size * 0.24).clamp(6.0, 18.0);
    for &c in &assets.anchor_coords {
        let dist = ((c.x * c.x + c.y * c.y) as f32).sqrt();
        let delay = 0.5 + dist * 0.17;
        let ap = seg(t, delay, delay + 0.35);
        if ap > 0.0 {
            visible_anchors += 1;
            let (cx, cy) = cam.cell_center(c);
            let pulse = 1.0 + 0.16 * ((t * 4.5) + dist * 0.7).sin();
            draw_diamond_anchor(
                pm,
                cx,
                cy,
                r * spring_pop(ap) * pulse,
                PAL.highlight,
                clamp01(ap * 2.0),
            );
        }
    }

    draw_badge(
        pm,
        fonts,
        44.0,
        34.0,
        "ANCHORS",
        PAL.highlight,
        PAL.ink,
        18.0,
        enter_a,
    );
    draw_badge(
        pm,
        fonts,
        856.0,
        34.0,
        &format!("{visible_anchors} SLOTS"),
        PAL.tile_body,
        PAL.text_primary,
        17.0,
        ease_out_cubic(seg(t, 0.45, 0.85)),
    );
}

fn render_crosscheck_bitmask(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    let cs = 116.0;
    let gap = 12.0;
    let ix = 420.0;
    let iy = 424.0;

    let h_tiles = [
        Tile::new(Color::Red, Shape::Circle),
        Tile::new(Color::Red, Shape::Square),
    ];
    for (i, &tile) in h_tiles.iter().enumerate() {
        let cx = ix + (i as f32 - 2.0) * (cs + gap);
        draw_tile_anim(
            pm,
            cx,
            iy,
            cs,
            tile,
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            spring_pop(seg(t, 0.2 + i as f32 * 0.12, 0.55 + i as f32 * 0.12)),
            0.0,
            1.0,
        );
    }

    let v_tiles = [
        Tile::new(Color::Blue, Shape::Diamond),
        Tile::new(Color::Green, Shape::Diamond),
    ];
    for (i, &tile) in v_tiles.iter().enumerate() {
        let cy = iy + (i as f32 - 2.0) * (cs + gap);
        draw_tile_anim(
            pm,
            ix,
            cy,
            cs,
            tile,
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            spring_pop(seg(t, 0.5 + i as f32 * 0.12, 0.85 + i as f32 * 0.12)),
            0.0,
            1.0,
        );
    }

    draw_cursor_frame(
        pm,
        ix - cs * 0.5 - 4.0,
        iy - cs * 0.5 - 4.0,
        cs + 8.0,
        cs + 8.0,
        PAL.highlight,
        5.0,
        p_in,
    );
    let win_p = seg(t, 5.2, 5.7);
    if win_p > 0.0 {
        draw_tile_anim(
            pm,
            ix,
            iy,
            cs,
            Tile::new(Color::Red, Shape::Diamond),
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            spring_pop(win_p),
            0.0,
            clamp01(win_p * 3.0),
        );
    } else {
        draw_diamond_anchor(pm, ix, iy, 18.0, PAL.highlight, p_in);
    }

    // Center floating arrow + `&`
    draw_arrow(
        pm,
        544.0,
        356.0,
        696.0,
        356.0,
        PAL.highlight,
        7.0,
        20.0,
        ease_out_cubic(seg(t, 0.9, 1.4)),
        p_in,
    );
    draw_outlined_text(
        pm,
        fonts,
        FontKind::DisplayBlack,
        36.0,
        0.0,
        620.0,
        326.0,
        TextAlign::Center,
        "&",
        PAL.highlight,
        ease_out_cubic(seg(t, 1.0, 1.5)),
    );

    let show_h = ease_out_cubic(seg(t, 1.2, 1.8));
    let show_v = ease_out_cubic(seg(t, 2.5, 3.1));
    let show_and = ease_out_cubic(seg(t, 3.9, 4.6));

    draw_badge_centered(
        pm,
        fonts,
        880.0,
        88.0,
        "RED",
        PAL.colors[0],
        PAL.text_primary,
        18.0,
        show_h,
    );
    draw_badge_centered(
        pm,
        fonts,
        1068.0,
        88.0,
        "DIAMOND",
        PAL.colors[4],
        PAL.text_primary,
        18.0,
        show_v,
    );

    let ms = 76.0;
    let mg = 8.0;
    let mx0 = 748.0;
    let my0 = 132.0;

    // Cross-check verified directly with `qwirkle-core::allowed_tiles_for_line`
    let h_mask = qwirkle_core::allowed_tiles_for_line(&[
        Tile::new(Color::Red, Shape::Circle),
        Tile::new(Color::Red, Shape::Square),
    ])
    .expect("valid horizontal run");
    let v_mask = qwirkle_core::allowed_tiles_for_line(&[
        Tile::new(Color::Blue, Shape::Diamond),
        Tile::new(Color::Green, Shape::Diamond),
    ])
    .expect("valid vertical run");
    let both_mask = TileMask(h_mask.0 & v_mask.0);

    for (r, &color) in Color::ALL.iter().enumerate() {
        for (c, &shape) in Shape::ALL.iter().enumerate() {
            let tile = Tile::new(color, shape);
            let x = mx0 + c as f32 * (ms + mg);
            let y = my0 + r as f32 * (ms + mg);
            let in_h = h_mask.contains_tile(tile);
            let in_v = v_mask.contains_tile(tile);
            let in_both = both_mask.contains_tile(tile);

            let (fill, alpha) = if show_and > 0.05 {
                if in_both {
                    (PAL.highlight, 1.0)
                } else {
                    (PAL.sealed_bg, lerp(0.85, 0.32, show_and))
                }
            } else {
                (PAL.bg_base, 0.88)
            };

            if let Some(rect) = Rect::from_xywh(x, y, ms, ms) {
                pm.fill_rect(rect, &fill_paint(fill, alpha), Transform::identity(), None);
            }
            if show_h > 0.05 && in_h && show_and < 0.9 {
                draw_cursor_frame(
                    pm,
                    x + 2.0,
                    y + 2.0,
                    ms - 4.0,
                    ms - 4.0,
                    PAL.colors[0],
                    3.0,
                    show_h * (1.0 - show_and * 0.8),
                );
            }
            if show_v > 0.05 && in_v && show_and < 0.9 {
                draw_cursor_frame(
                    pm,
                    x + 6.0,
                    y + 6.0,
                    ms - 12.0,
                    ms - 12.0,
                    PAL.colors[4],
                    3.0,
                    show_v * (1.0 - show_and * 0.8),
                );
            }
            let tile_a = if show_and > 0.05 {
                if in_both { 1.0 } else { 0.14 }
            } else if (show_h > 0.05 && in_h) || (show_v > 0.05 && in_v) {
                1.0
            } else {
                0.28
            };
            draw_tile_anim(
                pm,
                x + ms * 0.5,
                y + ms * 0.5,
                ms * 0.88,
                tile,
                RenderColorMode::Qwirkle,
                0,
                None,
                1.0,
                1.0,
                0.0,
                tile_a,
            );
        }
    }

    if show_and > 0.05 {
        draw_badge_centered(
            pm,
            fonts,
            mx0 + (6.0 * ms + 5.0 * mg) * 0.5,
            664.0,
            "1 LEGAL",
            PAL.highlight,
            PAL.ink,
            20.0,
            show_and,
        );
    }
}

fn render_greedy_evaluation(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    let GreedyEvalFixture {
        board_tiles,
        hand,
        candidates,
    } = greedy_eval_fixture();

    let cs = 92.0;
    let gap = 10.0;
    let bx0 = 385.0;
    let by0 = 236.0;

    for &(c, tile) in &board_tiles {
        let cx = bx0 + c.x as f32 * (cs + gap);
        let cy = by0 + c.y as f32 * (cs + gap);
        draw_tile_anim(
            pm,
            cx,
            cy,
            cs,
            tile,
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            1.0,
            0.0,
            p_in,
        );
    }

    let timings = [
        (0.75f32, PAL.anchor),
        (1.65f32, PAL.anchor),
        (2.55f32, PAL.propagated),
        (3.45f32, PAL.highlight),
    ];

    for ((c, _tile, pts), (st, col)) in candidates.iter().zip(timings.iter()) {
        let ap = seg(t, *st, *st + 0.5);
        if ap <= 0.01 {
            continue;
        }
        let cx = bx0 + c.x as f32 * (cs + gap);
        let cy = by0 + c.y as f32 * (cs + gap);
        let is_winner = *pts == 12;
        let alpha = if is_winner {
            ease_out_cubic(ap)
        } else {
            ease_out_cubic(ap) * lerp(1.0, 0.45, seg(t, 4.3, 4.8))
        };
        draw_cursor_frame(pm, cx - cs * 0.5, cy - cs * 0.5, cs, cs, *col, 4.5, alpha);
        let label = if is_winner {
            "+12 QWIRKLE".to_string()
        } else {
            format!("+{pts}")
        };
        let badge_y = if is_winner { cy - cs * 0.5 - 26.0 } else { cy };
        draw_badge_centered(
            pm,
            fonts,
            cx,
            badge_y,
            &label,
            *col,
            PAL.ink,
            if is_winner { 16.0 } else { 20.0 },
            alpha,
        );
    }

    // Compact floating hand tray
    let tray_w = 680.0;
    let tray_x = (1280.0 - tray_w) * 0.5;
    let tray_y = 612.0;
    draw_panel(pm, tray_x, tray_y, tray_w, 108.0, PAL.tile_body, None, p_in);

    let fly_p = ease_in_out_cubic(seg(t, 4.5, 5.15));
    let win_c = candidates[3].0;
    let win_x = bx0 + win_c.x as f32 * (cs + gap);
    let win_y = by0 + win_c.y as f32 * (cs + gap);

    for (i, &tile) in hand.iter().enumerate() {
        let hx = tray_x + 76.0 + i as f32 * 106.0;
        let hy = tray_y + 54.0;
        if i == 3 && fly_p > 0.0 {
            let x = lerp(hx, win_x, fly_p);
            let y = lerp(hy, win_y, fly_p);
            draw_tile_anim(
                pm,
                x,
                y,
                cs * lerp(0.84, 1.0, fly_p),
                tile,
                RenderColorMode::Qwirkle,
                0,
                None,
                1.0,
                1.0,
                0.0,
                1.0,
            );
        } else {
            draw_tile_anim(
                pm,
                hx,
                hy,
                78.0,
                tile,
                RenderColorMode::Qwirkle,
                0,
                None,
                1.0,
                1.0,
                0.0,
                p_in,
            );
        }
    }

    let rail_a = ease_out_cubic(seg(t, 5.15, 5.65));
    if rail_a > 0.01 {
        let rx = bx0 - cs * 0.5 - 6.0;
        let rw = 6.0 * cs + 5.0 * gap + 12.0;
        draw_qwirkle_rail(pm, rx, by0 - cs * 0.5 - 6.0, rw, cs + 12.0, cs, rail_a);
        draw_badge_centered(
            pm,
            fonts,
            640.0,
            78.0,
            "BEST: +12",
            PAL.highlight,
            PAL.ink,
            24.0,
            rail_a,
        );
    }
}

fn render_bit_packing_u8(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));

    draw_tile_anim(
        pm,
        196.0,
        192.0,
        168.0,
        Tile::new(Color::Blue, Shape::Diamond),
        RenderColorMode::Qwirkle,
        0,
        None,
        1.0,
        spring_pop(seg(t, 0.15, 0.6)),
        0.0,
        1.0,
    );

    draw_arrow(
        pm,
        304.0,
        192.0,
        400.0,
        192.0,
        PAL.highlight,
        7.0,
        20.0,
        ease_out_cubic(seg(t, 0.7, 1.25)),
        p_in,
    );

    // 8 floating bit blocks: 00 | 100 | 010
    let bits = [
        ("0", PAL.tile_body, PAL.text_muted),
        ("0", PAL.tile_body, PAL.text_muted),
        ("1", PAL.colors[4], PAL.ink),
        ("0", PAL.colors[4], PAL.ink),
        ("0", PAL.colors[4], PAL.ink),
        ("0", PAL.highlight, PAL.ink),
        ("1", PAL.highlight, PAL.ink),
        ("0", PAL.highlight, PAL.ink),
    ];
    let bw = 82.0;
    let bgap = 12.0;
    let bx0 = 428.0;
    let by = 142.0;

    for (i, &(b, bg, fg)) in bits.iter().enumerate() {
        let tp = seg(t, 1.05 + i as f32 * 0.09, 1.4 + i as f32 * 0.09);
        let x = bx0 + i as f32 * (bw + bgap);
        let sc_y = spring_pop(tp);
        if tp > 0.01 {
            let h = 100.0 * sc_y.clamp(0.1, 1.1);
            draw_panel(
                pm,
                x,
                by + (100.0 - h) * 0.5,
                bw,
                h,
                bg,
                None,
                clamp01(tp * 2.5),
            );
            let bl = fonts.centered_baseline(FontKind::DisplayBlack, 48.0, by, 100.0);
            fonts.draw_text(
                pm,
                FontKind::DisplayBlack,
                48.0,
                0.0,
                x + bw * 0.5,
                bl,
                TextAlign::Center,
                b,
                fg,
                clamp01(tp * 2.5),
                None,
                None,
            );
        }
    }

    let gp = ease_out_cubic(seg(t, 2.15, 2.65));
    if gp > 0.01 {
        let col_cx = bx0 + 2.0 * (bw + bgap) + (3.0 * bw + 2.0 * bgap) * 0.5;
        draw_badge_centered(
            pm,
            fonts,
            col_cx,
            294.0,
            "COLOR = 4",
            PAL.colors[4],
            PAL.ink,
            16.0,
            gp,
        );
        let sh_cx = bx0 + 5.0 * (bw + bgap) + (3.0 * bw + 2.0 * bgap) * 0.5;
        draw_badge_centered(
            pm,
            fonts,
            sh_cx,
            294.0,
            "SHAPE = 2",
            PAL.highlight,
            PAL.ink,
            16.0,
            gp,
        );
        draw_badge_centered(
            pm,
            fonts,
            798.0,
            364.0,
            "1 BYTE (u8)",
            PAL.tile_body,
            PAL.text_primary,
            20.0,
            ease_out_cubic(seg(t, 2.8, 3.3)),
        );
    }
}
