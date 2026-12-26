//! Chapter 03: Floating color mode wipes, player count morphology, tie-break & compactness.

use qwirkle_core::{Board, Bounds, Color, Coord, PlacedTile, Shape, Tile};
use qwirkle_render::RenderColorMode;
use tiny_skia::{Pixmap, Rect, Transform};

use qwirkle_render::raster::fill_paint;

use crate::canvas::{
    Camera, PAL, draw_badge, draw_badge_centered, draw_check_icon, draw_cursor_frame,
    draw_outlined_text, draw_panel, draw_tile_anim, draw_warning_icon, render_history_animated,
};
use crate::easing::{ease_in_out_cubic, ease_out_cubic, lerp, seg, spring_pop};
use crate::encoder::ClipSpec;
use crate::font::{FontKind, FontSet, TextAlign};
use crate::scenes_solver::PrecomputedSim;

pub type TilePlacement = (Coord, Tile);
pub struct TieBreakFixture {
    pub base: Vec<TilePlacement>,
    pub left_move: TilePlacement,
    pub right_move: TilePlacement,
}

/// Engine-verified tie-break fixture: both moves score exact `+5`, left creates a 5-line, right does not.
pub fn tiebreak_fixture() -> TieBreakFixture {
    let base = vec![
        (Coord::new(0, 0), Tile::new(Color::Red, Shape::Circle)),
        (
            Coord::new(1, 0),
            Tile::new(Color::Red, Shape::FourPointStar),
        ),
        (Coord::new(2, 0), Tile::new(Color::Red, Shape::Diamond)),
        (Coord::new(3, 0), Tile::new(Color::Red, Shape::Square)),
        (Coord::new(0, 1), Tile::new(Color::Blue, Shape::Circle)),
        (
            Coord::new(1, 1),
            Tile::new(Color::Blue, Shape::FourPointStar),
        ),
        (Coord::new(0, 2), Tile::new(Color::Yellow, Shape::Circle)),
    ];
    let left_move = (Coord::new(4, 0), Tile::new(Color::Red, Shape::Clover));
    let right_move = (
        Coord::new(1, 2),
        Tile::new(Color::Yellow, Shape::FourPointStar),
    );
    TieBreakFixture {
        base,
        left_move,
        right_move,
    }
}

/// Engine-verified compactness fixtures (12 legal tiles each).
pub fn compactness_fixtures() -> (Vec<TilePlacement>, Vec<TilePlacement>) {
    let mut compact = Vec::with_capacity(12);
    for r in 0..3i32 {
        for c in 0..4i32 {
            compact.push((
                Coord::new(c, r),
                Tile::new(Color::ALL[c as usize], Shape::ALL[r as usize]),
            ));
        }
    }
    // 100% legal Qwirkle dendrite: Red row (0..=5, 0) + legal perpendicular branches.
    let dendrite = vec![
        (Coord::new(0, 0), Tile::new(Color::Red, Shape::Circle)),
        (Coord::new(1, 0), Tile::new(Color::Red, Shape::Square)),
        (Coord::new(2, 0), Tile::new(Color::Red, Shape::Diamond)),
        (
            Coord::new(3, 0),
            Tile::new(Color::Red, Shape::FourPointStar),
        ),
        (
            Coord::new(4, 0),
            Tile::new(Color::Red, Shape::EightPointStar),
        ),
        (Coord::new(5, 0), Tile::new(Color::Red, Shape::Clover)),
        (Coord::new(0, -1), Tile::new(Color::Blue, Shape::Circle)),
        (Coord::new(2, -1), Tile::new(Color::Blue, Shape::Diamond)),
        (Coord::new(2, 1), Tile::new(Color::Green, Shape::Diamond)),
        (Coord::new(2, 2), Tile::new(Color::Yellow, Shape::Diamond)),
        (
            Coord::new(4, -1),
            Tile::new(Color::Purple, Shape::EightPointStar),
        ),
        (
            Coord::new(4, -2),
            Tile::new(Color::Orange, Shape::EightPointStar),
        ),
    ];
    (compact, dendrite)
}

pub enum KnobScene {
    ColorModesWipe { minimal: bool },
    PlayersCompare1v4v12,
    TieBreakLexVsAvoid5,
    CompactnessMetric,
    DashboardSliders,
}

pub struct KnobAssets {
    pub wipe_pm: [Pixmap; 4],
    pub wipe_pm_min: [Pixmap; 4],
    pub sim1p: PrecomputedSim,
    pub sim4p: PrecomputedSim,
    pub sim12p: PrecomputedSim,
}

impl KnobAssets {
    pub fn build() -> Self {
        let wipe_sim = PrecomputedSim::generate(4, 42, 600);
        let b = final_bounds(&wipe_sim.history);
        let modes = [
            RenderColorMode::Qwirkle,
            RenderColorMode::AgeHeatmap,
            RenderColorMode::PlayerTerritory,
            RenderColorMode::OrganicBiome,
        ];
        let cam_std = Camera::fit_bounds(b, 1.0, 40.0, 100.0, 1200.0, 820.0);
        let cam_min = Camera::fit_bounds(b, 1.0, 30.0, 30.0, 1020.0, 1020.0);

        let render_board = |w: u32, h: u32, cam: &Camera, mode: RenderColorMode| {
            let mut pm = Pixmap::new(w, h).expect("wipe base pixmap");
            render_history_animated(
                &mut pm,
                &wipe_sim.history,
                wipe_sim.history.len(),
                1.0,
                wipe_sim.history.len(),
                cam,
                mode,
                wipe_sim.max_step,
                1.0,
            );
            pm
        };

        let wipe_pm = modes.map(|m| render_board(1280, 960, &cam_std, m));
        let wipe_pm_min = modes.map(|m| render_board(1080, 1080, &cam_min, m));

        let sim1p = PrecomputedSim::generate(1, 42, 800);
        let sim4p = PrecomputedSim::generate(4, 42, 800);
        let sim12p = PrecomputedSim::generate(12, 42, 800);

        Self {
            wipe_pm,
            wipe_pm_min,
            sim1p,
            sim4p,
            sim12p,
        }
    }
}

fn final_bounds(history: &[PlacedTile]) -> Bounds {
    let mut b = Bounds::single(history.first().map(|p| p.coord).unwrap_or(Coord::new(0, 0)));
    for p in history {
        b.min_x = b.min_x.min(p.coord.x);
        b.max_x = b.max_x.max(p.coord.x);
        b.min_y = b.min_y.min(p.coord.y);
        b.max_y = b.max_y.max(p.coord.y);
    }
    b
}

pub fn clips() -> Vec<(ClipSpec, KnobScene)> {
    vec![
        (
            ClipSpec {
                id: "01_color_modes_wipe_4way".into(),
                chapter: "03_knobs_and_morphology".into(),
                filename: "01_color_modes_wipe_4way.webm".into(),
                title: "4-Way Color Mode Wipe".into(),
                description: "Floating diagonal slash wiping all 4 visual modes.".into(),
                detail_level: "medium".into(),
                script_beat: "Same geometry, different mappings".into(),
                width: 1280,
                height: 960,
                fps: 60,
                duration_secs: 11.0,
                preview_t_frac: 0.42,
            },
            KnobScene::ColorModesWipe { minimal: false },
        ),
        (
            ClipSpec {
                id: "02_color_modes_wipe_minimal".into(),
                chapter: "03_knobs_and_morphology".into(),
                filename: "02_color_modes_wipe_minimal.webm".into(),
                title: "4-Way Color Wipe (Minimal)".into(),
                description: "Wordless floating diagonal wipe across 4 modes.".into(),
                detail_level: "minimal".into(),
                script_beat: "Clean visual transition".into(),
                width: 1080,
                height: 1080,
                fps: 60,
                duration_secs: 9.5,
                preview_t_frac: 0.65,
            },
            KnobScene::ColorModesWipe { minimal: true },
        ),
        (
            ClipSpec {
                id: "03_knob_players_1p_vs_4p_vs_12p".into(),
                chapter: "03_knobs_and_morphology".into(),
                filename: "03_knob_players_1p_vs_4p_vs_12p.webm".into(),
                title: "1P vs 4P vs 12P".into(),
                description: "Three floating 800-stone Age Heatmaps with live 4A/P.".into(),
                detail_level: "medium".into(),
                script_beat: "Player count knob".into(),
                width: 1680,
                height: 600,
                fps: 30,
                duration_secs: 11.0,
                preview_t_frac: 0.88,
            },
            KnobScene::PlayersCompare1v4v12,
        ),
        (
            ClipSpec {
                id: "04_knob_tiebreak_lex_vs_avoid5".into(),
                chapter: "03_knobs_and_morphology".into(),
                filename: "04_knob_tiebreak_lex_vs_avoid5.webm".into(),
                title: "Lexicographic vs Avoid 5-Line".into(),
                description: "Floating verified +5 tie comparing 5-line risk vs safe move.".into(),
                detail_level: "medium".into(),
                script_beat: "Tie-break knob".into(),
                width: 1440,
                height: 640,
                fps: 60,
                duration_secs: 8.0,
                preview_t_frac: 0.78,
            },
            KnobScene::TieBreakLexVsAvoid5,
        ),
        (
            ClipSpec {
                id: "05_knob_compactness_metric".into(),
                chapter: "03_knobs_and_morphology".into(),
                filename: "05_knob_compactness_metric.webm".into(),
                title: "Compactness (4A / P)".into(),
                description: "Legal 12-tile cluster (3.43) vs legal dendrite (1.85).".into(),
                detail_level: "medium".into(),
                script_beat: "Measure structure shape".into(),
                width: 1280,
                height: 560,
                fps: 60,
                duration_secs: 8.0,
                preview_t_frac: 0.78,
            },
            KnobScene::CompactnessMetric,
        ),
        (
            ClipSpec {
                id: "06_knob_dashboard_sliders".into(),
                chapter: "03_knobs_and_morphology".into(),
                filename: "06_knob_dashboard_sliders.webm".into(),
                title: "Generator Knobs Sliders".into(),
                description: "Floating animated sliders for Players, Stones, T, Tie-Break.".into(),
                detail_level: "minimal".into(),
                script_beat: "Overview of tunable knobs".into(),
                width: 680,
                height: 440,
                fps: 60,
                duration_secs: 6.5,
                preview_t_frac: 0.72,
            },
            KnobScene::DashboardSliders,
        ),
    ]
}

pub fn render(scene: &KnobScene, pm: &mut Pixmap, fonts: &FontSet, assets: &KnobAssets, t: f32) {
    match scene {
        KnobScene::ColorModesWipe { minimal } => {
            render_color_modes_wipe(pm, fonts, assets, *minimal, t)
        }
        KnobScene::PlayersCompare1v4v12 => render_players_compare(pm, fonts, assets, t),
        KnobScene::TieBreakLexVsAvoid5 => render_tiebreak(pm, fonts, t),
        KnobScene::CompactnessMetric => render_compactness(pm, fonts, t),
        KnobScene::DashboardSliders => render_dashboard_sliders(pm, fonts, t),
    }
}

fn render_color_modes_wipe(
    pm: &mut Pixmap,
    fonts: &FontSet,
    assets: &KnobAssets,
    minimal: bool,
    t: f32,
) {
    let imgs = if minimal {
        &assets.wipe_pm_min
    } else {
        &assets.wipe_pm
    };
    let labels = [
        ("QWIRKLE", PAL.highlight),
        ("AGE HEATMAP", PAL.colors[1]),
        ("PLAYERS", PAL.colors[4]),
        ("BIOME", PAL.colors[3]),
    ];

    let dur = if minimal { 9.5 } else { 11.0 };
    let seg_len = dur / 4.0;
    let hold_frac = 0.56;
    let phase = (t / seg_len).min(3.999);
    let idx = phase.floor() as usize;
    let local = phase - idx as f32;

    let w = pm.width();
    let h = pm.height();
    let dst = pm.data_mut();

    if idx < 3 && local > hold_frac {
        let wt = ease_in_out_cubic((local - hold_frac) / (1.0 - hold_frac));
        let a = imgs[idx].data();
        let b = imgs[idx + 1].data();
        let skew = w as f32 * 0.08;
        let sweep_base = -skew + wt * (w as f32 + skew * 2.0);
        let h_f = h.max(1) as f32;
        let stride = w as usize * 4;
        for y in 0..h {
            let yn = y as f32 / h_f;
            let split_x = (sweep_base + (0.5 - yn) * skew * 2.0).clamp(0.0, w as f32) as usize;
            let rs = y as usize * stride;
            let sb = rs + split_x * 4;
            let re = rs + stride;
            dst[rs..sb].copy_from_slice(&b[rs..sb]);
            dst[sb..re].copy_from_slice(&a[sb..re]);
        }
        let id = Transform::identity();
        let ink_p = fill_paint(PAL.ink, 1.0);
        let gold_p = fill_paint(PAL.highlight, 1.0);
        for y in (0..h).step_by(2) {
            let yn = y as f32 / h_f;
            let sx = sweep_base + (0.5 - yn) * skew * 2.0;
            if let Some(outer) = Rect::from_xywh(sx - 6.0, y as f32, 12.0, 2.5) {
                pm.fill_rect(outer, &ink_p, id, None);
            }
            if let Some(inner) = Rect::from_xywh(sx - 2.5, y as f32, 5.0, 2.5) {
                pm.fill_rect(inner, &gold_p, id, None);
            }
        }
    } else {
        dst.copy_from_slice(imgs[idx].data());
    }

    if !minimal {
        let enter_a = ease_out_cubic(seg(t, 0.0, 0.35));
        let active_idx = if idx < 3 && local > hold_frac + 0.18 {
            idx + 1
        } else {
            idx
        };
        let (lbl, col) = labels[active_idx];
        draw_badge(pm, fonts, 40.0, 30.0, lbl, col, PAL.ink, 20.0, enter_a);
    }
}

fn render_players_compare(pm: &mut Pixmap, fonts: &FontSet, assets: &KnobAssets, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    let progress = seg(t, 0.35, 9.2);

    let panels = [
        ("1 PLAYER", &assets.sim1p, 40.0f32, PAL.highlight),
        ("4 PLAYERS", &assets.sim4p, 580.0f32, PAL.propagated),
        ("12 PLAYERS", &assets.sim12p, 1120.0f32, PAL.colors[0]),
    ];

    let pw = 520.0;
    for (title, sim, px, accent) in panels {
        draw_badge_centered(
            pm,
            fonts,
            px + pw * 0.5,
            48.0,
            title,
            accent,
            PAL.ink,
            20.0,
            p_in,
        );

        let b = final_bounds(&sim.history);
        let cam = Camera::fit_bounds(b, 1.0, px + 14.0, 84.0, pw - 28.0, 444.0);
        let target_tiles = ((sim.history.len() as f32) * progress).round() as usize;
        let vis = target_tiles.max(1).min(sim.history.len());
        render_history_animated(
            pm,
            &sim.history,
            vis,
            1.0,
            sim.history.len(),
            &cam,
            RenderColorMode::AgeHeatmap,
            sim.max_step,
            p_in,
        );

        let mut board = Board::new();
        for pt in &sim.history[..vis] {
            let _ = board.apply_move(&[(pt.coord, pt.tile)]);
        }
        let comp = board.structural_metrics().compactness;
        draw_badge_centered(
            pm,
            fonts,
            px + pw * 0.5,
            558.0,
            &format!("4A/P: {comp:.2}"),
            PAL.tile_body,
            PAL.text_primary,
            17.0,
            p_in,
        );
    }
}

fn render_tiebreak(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    let TieBreakFixture {
        base,
        left_move,
        right_move,
    } = tiebreak_fixture();

    draw_badge_centered(
        pm,
        fonts,
        360.0,
        74.0,
        "LEXICOGRAPHIC (+5)",
        PAL.contradiction,
        PAL.text_primary,
        20.0,
        p_in,
    );
    draw_badge_centered(
        pm,
        fonts,
        1060.0,
        74.0,
        "AVOID 5-LINE (+5)",
        PAL.colors[3],
        PAL.ink,
        20.0,
        p_in,
    );

    let cs = 92.0;
    let gap = 9.0;
    let lx = 136.0;
    let ly = 236.0;
    let rx = 856.0;
    let ry = 236.0;

    for &(c, tile) in &base {
        draw_tile_anim(
            pm,
            lx + c.x as f32 * (cs + gap),
            ly + c.y as f32 * (cs + gap),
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
        draw_tile_anim(
            pm,
            rx + c.x as f32 * (cs + gap),
            ry + c.y as f32 * (cs + gap),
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

    let mp = seg(t, 1.5, 2.05);
    if mp > 0.0 {
        let sc = spring_pop(mp);
        draw_tile_anim(
            pm,
            lx + left_move.0.x as f32 * (cs + gap),
            ly + left_move.0.y as f32 * (cs + gap),
            cs,
            left_move.1,
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            sc,
            0.0,
            1.0,
        );
        draw_tile_anim(
            pm,
            rx + right_move.0.x as f32 * (cs + gap),
            ry + right_move.0.y as f32 * (cs + gap),
            cs,
            right_move.1,
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            sc,
            0.0,
            1.0,
        );
    }

    let wp = ease_out_cubic(seg(t, 2.5, 3.0));
    if wp > 0.01 {
        let tx = lx + 5.0 * (cs + gap);
        draw_cursor_frame(
            pm,
            tx - cs * 0.5,
            ly - cs * 0.5,
            cs,
            cs,
            PAL.contradiction,
            5.0,
            wp * (0.65 + 0.35 * (t * 6.0).sin().abs()),
        );
        draw_warning_icon(pm, 250.0, 562.0, 52.0, wp);
        draw_badge(
            pm,
            fonts,
            296.0,
            540.0,
            "+12 RISK",
            PAL.contradiction,
            PAL.text_primary,
            20.0,
            wp,
        );

        draw_check_icon(pm, 980.0, 562.0, 50.0, PAL.colors[3], wp);
        draw_badge(
            pm,
            fonts,
            1026.0,
            540.0,
            "SAFE",
            PAL.colors[3],
            PAL.ink,
            20.0,
            wp,
        );
    }
}

fn render_compactness(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    let (compact, dendrite) = compactness_fixtures();

    let mut b_comp = Board::new();
    for &(c, tile) in &compact {
        b_comp.apply_move(&[(c, tile)]).unwrap();
    }
    let m_comp = b_comp.structural_metrics();

    let mut b_dend = Board::new();
    for &(c, tile) in &dendrite {
        b_dend.apply_move(&[(c, tile)]).unwrap();
    }
    let m_dend = b_dend.structural_metrics();

    let cs = 72.0;
    let bx0 = 224.0;
    let by0 = 162.0;
    for (idx, &(c, tile)) in compact.iter().enumerate() {
        let tp = seg(t, 0.25 + idx as f32 * 0.06, 0.55 + idx as f32 * 0.06);
        draw_tile_anim(
            pm,
            bx0 + c.x as f32 * cs,
            by0 + c.y as f32 * cs,
            cs - 4.0,
            tile,
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            spring_pop(tp),
            0.0,
            1.0,
        );
    }

    let dx0 = 758.0;
    let dy0 = 246.0;
    for (idx, &(c, tile)) in dendrite.iter().enumerate() {
        let tp = seg(t, 0.25 + idx as f32 * 0.06, 0.55 + idx as f32 * 0.06);
        draw_tile_anim(
            pm,
            dx0 + c.x as f32 * cs,
            dy0 + c.y as f32 * cs,
            cs - 4.0,
            tile,
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            spring_pop(tp),
            0.0,
            1.0,
        );
    }

    let pp = ease_out_cubic(seg(t, 1.45, 2.25));
    if pp > 0.01 {
        draw_cursor_frame(
            pm,
            bx0 - cs * 0.5 - 4.0,
            by0 - cs * 0.5 - 4.0,
            4.0 * cs + 8.0,
            3.0 * cs + 8.0,
            PAL.colors[3],
            5.0,
            pp,
        );
        for &(c, _) in &dendrite {
            draw_cursor_frame(
                pm,
                dx0 + c.x as f32 * cs - cs * 0.5,
                dy0 + c.y as f32 * cs - cs * 0.5,
                cs,
                cs,
                PAL.colors[1],
                3.0,
                pp * 0.85,
            );
        }
    }

    let mp = ease_out_cubic(seg(t, 2.3, 2.8));
    if mp > 0.01 {
        draw_badge_centered(
            pm,
            fonts,
            332.0,
            446.0,
            &format!("A={}  P={}", m_comp.tile_count, m_comp.perimeter),
            PAL.tile_body,
            PAL.text_primary,
            17.0,
            mp,
        );
        draw_badge_centered(
            pm,
            fonts,
            332.0,
            502.0,
            &format!("4A/P = {:.2}", m_comp.compactness),
            PAL.colors[3],
            PAL.ink,
            22.0,
            mp,
        );

        draw_badge_centered(
            pm,
            fonts,
            938.0,
            446.0,
            &format!("A={}  P={}", m_dend.tile_count, m_dend.perimeter),
            PAL.tile_body,
            PAL.text_primary,
            17.0,
            mp,
        );
        draw_badge_centered(
            pm,
            fonts,
            938.0,
            502.0,
            &format!("4A/P = {:.2}", m_dend.compactness),
            PAL.colors[1],
            PAL.ink,
            22.0,
            mp,
        );
    }
    let _ = p_in;
}

fn render_dashboard_sliders(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));

    let s1 = ease_in_out_cubic(seg(t, 0.5, 1.8));
    let s2 = ease_in_out_cubic(seg(t, 1.6, 2.9));
    let s3 = ease_in_out_cubic(seg(t, 2.7, 3.9));
    let tb_flip = t > 4.1;

    let rows = [
        (
            "PLAYERS",
            format!("{:.0}", lerp(1.0, 12.0, s1)),
            s1,
            PAL.highlight,
        ),
        (
            "STONES",
            format!("{:.0}", lerp(108.0, 2048.0, s2)),
            s2,
            PAL.propagated,
        ),
        (
            "SWAP T",
            format!("T = {:.0}", lerp(0.0, 4.0, s3)),
            s3,
            PAL.colors[3],
        ),
    ];

    let x0 = 48.0;
    let track_w = 584.0;
    for (i, (label, val, frac, col)) in rows.iter().enumerate() {
        let ry = 66.0 + i as f32 * 102.0;
        draw_outlined_text(
            pm,
            fonts,
            FontKind::DisplayBlack,
            20.0,
            1.0,
            x0,
            ry,
            TextAlign::Left,
            label,
            PAL.text_primary,
            p_in,
        );
        draw_outlined_text(
            pm,
            fonts,
            FontKind::MonoBold,
            20.0,
            0.8,
            x0 + track_w,
            ry,
            TextAlign::Right,
            val,
            *col,
            p_in,
        );
        let track_y = ry + 18.0;
        draw_panel(pm, x0, track_y, track_w, 18.0, PAL.bg_base, None, p_in);
        if let Some(fill) = Rect::from_xywh(
            x0 + 2.0,
            track_y + 2.0,
            ((track_w - 4.0) * frac).max(1.0),
            14.0,
        ) {
            pm.fill_rect(fill, &fill_paint(*col, p_in), Transform::identity(), None);
        }
        let thumb_x = x0 + track_w * frac - 11.0;
        draw_panel(
            pm,
            thumb_x,
            track_y - 8.0,
            22.0,
            34.0,
            PAL.text_primary,
            None,
            p_in,
        );
    }

    draw_outlined_text(
        pm,
        fonts,
        FontKind::DisplayBlack,
        20.0,
        1.0,
        x0,
        396.0,
        TextAlign::Left,
        "TIE-BREAK",
        PAL.text_primary,
        p_in,
    );
    let lex_bg = if tb_flip {
        PAL.tile_body
    } else {
        PAL.highlight
    };
    let lex_fg = if tb_flip { PAL.text_muted } else { PAL.ink };
    let av_bg = if tb_flip {
        PAL.colors[3]
    } else {
        PAL.tile_body
    };
    let av_fg = if tb_flip { PAL.ink } else { PAL.text_muted };
    draw_badge(
        pm,
        fonts,
        240.0,
        370.0,
        "LEXICOGRAPHIC",
        lex_bg,
        lex_fg,
        16.0,
        p_in,
    );
    draw_badge(
        pm,
        fonts,
        466.0,
        370.0,
        "AVOID 5-LINE",
        av_bg,
        av_fg,
        16.0,
        p_in,
    );
}
