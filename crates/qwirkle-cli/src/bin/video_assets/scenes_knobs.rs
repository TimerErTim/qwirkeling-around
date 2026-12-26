//! Chapter 03: Color mode diagonal wipes, player count morphology, tie-break & compactness.

use qwirkle_core::{Bounds, Color, Coord, PlacedTile, Shape, Tile};
use qwirkle_render::RenderColorMode;
use tiny_skia::{Pixmap, Rect, Transform};

use qwirkle_render::raster::fill_paint;

use crate::canvas::{
    Camera, PAL, draw_badge, draw_badge_centered, draw_check_icon, draw_cursor_frame, draw_panel,
    draw_tile_anim, draw_warning_icon, render_history_animated,
};
use crate::easing::{ease_in_out_cubic, ease_out_cubic, lerp, seg, spring_pop};
use crate::encoder::ClipSpec;
use crate::font::{FontKind, FontSet, TextAlign};
use crate::scenes_solver::PrecomputedSim;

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
                description: "Diagonal ink+gold slash wiping Qwirkle -> Age Heatmap -> Player Territory -> Organic Biome.".into(),
                detail_level: "detailed".into(),
                script_beat: "Same geometry, different visual mappings".into(),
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
                title: "4-Way Color Mode Wipe (Minimal)".into(),
                description: "Pure diagonal wipe cycling all four visual modes with zero labels.".into(),
                detail_level: "minimal".into(),
                script_beat: "Clean visual transition / B-roll".into(),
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
                title: "Morphology: 1P vs 4P vs 12P".into(),
                description: "Synchronized 800-stone Age Heatmap comparison showing branching as player count increases.".into(),
                detail_level: "detailed".into(),
                script_beat: "Knob: player count changes shape".into(),
                width: 1680,
                height: 640,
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
                title: "Tie-Break: Lexicographic vs Avoid 5-Line".into(),
                description: "Equal +5 point choices: Lexicographic leaves a 5-line trap open, Avoid 5-Line stays safe.".into(),
                detail_level: "medium".into(),
                script_beat: "Knob: secondary tie-breaking heuristic".into(),
                width: 1440,
                height: 720,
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
                title: "Compactness Metric (4A / P)".into(),
                description: "12 tiles as tight 3x4 block vs branching dendrite with animated perimeter trace.".into(),
                detail_level: "medium".into(),
                script_beat: "How we measure structure shape".into(),
                width: 1280,
                height: 600,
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
                title: "Generator Knobs Control Card".into(),
                description: "Neobrutalist slider HUD card animating Players, Stones, Swap Threshold, and Tie-Break.".into(),
                detail_level: "minimal".into(),
                script_beat: "Overview of tunable parameters".into(),
                width: 760,
                height: 540,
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
        ("MODE 1/4: QWIRKLE", PAL.highlight),
        ("MODE 2/4: AGE HEATMAP", PAL.colors[1]),
        ("MODE 3/4: PLAYER TERRITORY", PAL.colors[4]),
        ("MODE 4/4: ORGANIC BIOME", PAL.colors[3]),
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
        // Ink + gold diagonal divider blade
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
        draw_badge(pm, fonts, 40.0, 30.0, lbl, col, PAL.ink, 18.0, enter_a);
        draw_badge(
            pm,
            fonts,
            948.0,
            30.0,
            "600 STONES // SAME BOARD",
            PAL.tile_body,
            PAL.text_primary,
            15.0,
            enter_a,
        );
    }
}

fn render_players_compare(pm: &mut Pixmap, fonts: &FontSet, assets: &KnobAssets, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    let progress = seg(t, 0.35, 9.2);

    let panels = [
        (
            "1 PLAYER",
            "SOLO GREEDY RUN",
            &assets.sim1p,
            40.0f32,
            PAL.highlight,
        ),
        (
            "4 PLAYERS",
            "4-SEAT CONTENTION",
            &assets.sim4p,
            580.0f32,
            PAL.propagated,
        ),
        (
            "12 PLAYERS",
            "12-SEAT CONTENTION",
            &assets.sim12p,
            1120.0f32,
            PAL.colors[0],
        ),
    ];

    let pw = 520.0;
    let ph = 556.0;
    for (title, sub, sim, px, accent) in panels {
        draw_panel(pm, px, 42.0, pw, ph, PAL.tile_body, Some(accent), p_in);
        fonts.draw_text(
            pm,
            FontKind::DisplayBlack,
            24.0,
            1.0,
            px + 24.0,
            88.0,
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
            112.0,
            TextAlign::Left,
            sub,
            accent,
            p_in,
            None,
            None,
        );

        let b = final_bounds(&sim.history);
        let cam = Camera::fit_bounds(b, 1.0, px + 18.0, 128.0, pw - 36.0, 400.0);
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

        let comp = sim
            .turns
            .iter()
            .find(|tf| tf.tiles_len >= vis)
            .or_else(|| sim.turns.last())
            .map(|tf| tf.compactness)
            .unwrap_or(0.0);
        draw_badge_centered(
            pm,
            fonts,
            px + pw * 0.5,
            564.0,
            &format!("COMPACTNESS (4A/P): {comp:.2}"),
            PAL.bg_base,
            PAL.text_primary,
            14.0,
            p_in,
        );
    }
}

fn render_tiebreak(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    // Left: Lexicographic (creates 5-line)
    draw_panel(
        pm,
        56.0,
        56.0,
        640.0,
        608.0,
        PAL.tile_body,
        Some(PAL.contradiction),
        p_in,
    );
    draw_panel(
        pm,
        744.0,
        56.0,
        640.0,
        608.0,
        PAL.tile_body,
        Some(PAL.colors[3]),
        p_in,
    );

    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        26.0,
        1.0,
        90.0,
        112.0,
        TextAlign::Left,
        "LEXICOGRAPHIC",
        PAL.text_primary,
        p_in,
        None,
        None,
    );
    draw_badge(
        pm,
        fonts,
        514.0,
        82.0,
        "TIE: +5 PTS",
        PAL.bg_base,
        PAL.highlight,
        14.0,
        p_in,
    );

    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        26.0,
        1.0,
        778.0,
        112.0,
        TextAlign::Left,
        "AVOID 5-LINE",
        PAL.text_primary,
        p_in,
        None,
        None,
    );
    draw_badge(
        pm,
        fonts,
        1202.0,
        82.0,
        "TIE: +5 PTS",
        PAL.bg_base,
        PAL.highlight,
        14.0,
        p_in,
    );

    let cs = 78.0;
    let gap = 7.0;
    let draw_base = |pm: &mut Pixmap, ox: f32, oy: f32| {
        let base_row = [
            Tile::new(Color::Red, Shape::Circle),
            Tile::new(Color::Red, Shape::FourPointStar),
            Tile::new(Color::Red, Shape::Diamond),
            Tile::new(Color::Red, Shape::Square),
        ];
        for (i, &tile) in base_row.iter().enumerate() {
            draw_tile_anim(
                pm,
                ox + i as f32 * (cs + gap),
                oy,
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
        draw_tile_anim(
            pm,
            ox + cs + gap,
            oy + cs + gap,
            cs,
            Tile::new(Color::Blue, Shape::FourPointStar),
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
            ox + cs + gap,
            oy + 2.0 * (cs + gap),
            cs,
            Tile::new(Color::Green, Shape::FourPointStar),
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            1.0,
            0.0,
            p_in,
        );
    };

    let lx = 152.0;
    let ly = 264.0;
    draw_base(pm, lx, ly);

    let rx = 840.0;
    let ry = 264.0;
    draw_base(pm, rx, ry);

    // Move placements at t=1.6
    let mp = seg(t, 1.6, 2.15);
    if mp > 0.0 {
        let sc = spring_pop(mp);
        // Left extends 4-line -> 5-line (danger!)
        draw_tile_anim(
            pm,
            lx + 4.0 * (cs + gap),
            ly,
            cs,
            Tile::new(Color::Red, Shape::Clover),
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            sc,
            0.0,
            1.0,
        );
        // Right plays safe perpendicular completion
        draw_tile_anim(
            pm,
            rx + cs + gap,
            ry + 3.0 * (cs + gap),
            cs,
            Tile::new(Color::Yellow, Shape::FourPointStar),
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            sc,
            0.0,
            1.0,
        );
    }

    let wp = ease_out_cubic(seg(t, 2.6, 3.1));
    if wp > 0.01 {
        // Left open 6th slot warning
        let tx = lx + 5.0 * (cs + gap);
        draw_cursor_frame(
            pm,
            tx - cs * 0.5,
            ly - cs * 0.5,
            cs,
            cs,
            PAL.contradiction,
            4.5,
            wp * (0.65 + 0.35 * (t * 6.0).sin().abs()),
        );
        draw_warning_icon(pm, 128.0, 588.0, 50.0, wp);
        draw_badge(
            pm,
            fonts,
            174.0,
            566.0,
            "GIVES OPPONENT +12 QWIRKLE",
            PAL.contradiction,
            PAL.text_primary,
            15.0,
            wp,
        );

        // Right safe badge
        draw_check_icon(pm, 816.0, 588.0, 48.0, PAL.colors[3], wp);
        draw_badge(
            pm,
            fonts,
            862.0,
            566.0,
            "SAFE: NO 5-LINE EXPOSED",
            PAL.colors[3],
            PAL.ink,
            15.0,
            wp,
        );
    }
}

fn render_compactness(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    draw_panel(
        pm,
        56.0,
        46.0,
        560.0,
        508.0,
        PAL.tile_body,
        Some(PAL.colors[3]),
        p_in,
    );
    draw_panel(
        pm,
        664.0,
        46.0,
        560.0,
        508.0,
        PAL.tile_body,
        Some(PAL.colors[1]),
        p_in,
    );

    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        24.0,
        1.0,
        88.0,
        96.0,
        TextAlign::Left,
        "COMPACT CLUSTER",
        PAL.text_primary,
        p_in,
        None,
        None,
    );
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        24.0,
        1.0,
        696.0,
        96.0,
        TextAlign::Left,
        "DENDRITIC BRANCH",
        PAL.text_primary,
        p_in,
        None,
        None,
    );

    // 12 tiles in 4x3 compact block (P=14, A=12 -> 4A/P = 3.43)
    let cs = 62.0;
    let bx0 = 244.0;
    let by0 = 212.0;
    for r in 0..3 {
        for c in 0..4 {
            let idx = r * 4 + c;
            let tp = seg(t, 0.3 + idx as f32 * 0.06, 0.6 + idx as f32 * 0.06);
            draw_tile_anim(
                pm,
                bx0 + c as f32 * cs,
                by0 + r as f32 * cs,
                cs - 4.0,
                Tile::new(Color::ALL[c % 6], Shape::ALL[r % 6]),
                RenderColorMode::Qwirkle,
                0,
                None,
                1.0,
                spring_pop(tp),
                0.0,
                1.0,
            );
        }
    }

    // 12 tiles in cross/branch shape (P=26, A=12 -> 4A/P = 1.85)
    let dendrite = [
        (0, 0),
        (1, 0),
        (2, 0),
        (3, 0),
        (4, 0),
        (5, 0),
        (2, -1),
        (2, 1),
        (2, 2),
        (4, -1),
        (4, -2),
        (1, -1),
    ];
    let dx0 = 788.0;
    let dy0 = 286.0;
    for (idx, &(cx, cy)) in dendrite.iter().enumerate() {
        let tp = seg(t, 0.3 + idx as f32 * 0.06, 0.6 + idx as f32 * 0.06);
        draw_tile_anim(
            pm,
            dx0 + cx as f32 * cs,
            dy0 + cy as f32 * cs,
            cs - 4.0,
            Tile::new(Color::ALL[idx % 6], Shape::ALL[(idx / 2) % 6]),
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            spring_pop(tp),
            0.0,
            1.0,
        );
    }

    // Animated gold perimeter outline traces
    let pp = ease_out_cubic(seg(t, 1.5, 2.3));
    if pp > 0.01 {
        draw_cursor_frame(
            pm,
            bx0 - cs * 0.5 - 4.0,
            by0 - cs * 0.5 - 4.0,
            4.0 * cs + 8.0,
            3.0 * cs + 8.0,
            PAL.colors[3],
            4.5,
            pp,
        );
        // Show perimeter count dots along dendrite edge cells
        for &(cx, cy) in &dendrite {
            draw_cursor_frame(
                pm,
                dx0 + cx as f32 * cs - cs * 0.5,
                dy0 + cy as f32 * cs - cs * 0.5,
                cs,
                cs,
                PAL.colors[1],
                2.5,
                pp * 0.75,
            );
        }
    }

    let mp = ease_out_cubic(seg(t, 2.4, 2.9));
    if mp > 0.01 {
        draw_badge_centered(
            pm,
            fonts,
            336.0,
            464.0,
            "AREA = 12   PERIM = 14",
            PAL.bg_base,
            PAL.text_muted,
            14.0,
            mp,
        );
        draw_badge_centered(
            pm,
            fonts,
            336.0,
            508.0,
            "4A / P = 3.43  (TIGHT)",
            PAL.colors[3],
            PAL.ink,
            17.0,
            mp,
        );

        draw_badge_centered(
            pm,
            fonts,
            944.0,
            464.0,
            "AREA = 12   PERIM = 24",
            PAL.bg_base,
            PAL.text_muted,
            14.0,
            mp,
        );
        draw_badge_centered(
            pm,
            fonts,
            944.0,
            508.0,
            "4A / P = 2.00  (BRANCHED)",
            PAL.colors[1],
            PAL.ink,
            17.0,
            mp,
        );
    }
}

fn render_dashboard_sliders(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    draw_panel(
        pm,
        44.0,
        36.0,
        672.0,
        468.0,
        PAL.tile_body,
        Some(PAL.highlight),
        p_in,
    );

    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        26.0,
        1.2,
        78.0,
        92.0,
        TextAlign::Left,
        "SOLVER KNOBS",
        PAL.text_primary,
        p_in,
        None,
        None,
    );

    let s1 = ease_in_out_cubic(seg(t, 0.6, 1.9));
    let s2 = ease_in_out_cubic(seg(t, 1.7, 3.0));
    let s3 = ease_in_out_cubic(seg(t, 2.8, 4.0));
    let tb_flip = t > 4.2;

    let rows = [
        (
            "PLAYERS",
            format!("{:.0}", lerp(1.0, 12.0, s1)),
            s1,
            PAL.highlight,
        ),
        (
            "TOTAL STONES",
            format!("{:.0}", lerp(108.0, 2048.0, s2)),
            s2,
            PAL.propagated,
        ),
        (
            "SWAP THRESHOLD",
            format!("T = {:.0}", lerp(0.0, 4.0, s3)),
            s3,
            PAL.colors[3],
        ),
    ];

    for (i, (label, val, frac, col)) in rows.iter().enumerate() {
        let ry = 136.0 + i as f32 * 96.0;
        fonts.draw_text(
            pm,
            FontKind::MonoBold,
            16.0,
            1.0,
            78.0,
            ry,
            TextAlign::Left,
            label,
            PAL.text_muted,
            p_in,
            None,
            None,
        );
        fonts.draw_text(
            pm,
            FontKind::MonoBold,
            18.0,
            0.8,
            680.0,
            ry,
            TextAlign::Right,
            val,
            *col,
            p_in,
            None,
            None,
        );
        let track_y = ry + 18.0;
        let track_w = 602.0;
        draw_panel(pm, 78.0, track_y, track_w, 16.0, PAL.bg_base, None, p_in);
        if let Some(fill) =
            Rect::from_xywh(80.0, track_y + 2.0, ((track_w - 4.0) * frac).max(1.0), 12.0)
        {
            pm.fill_rect(fill, &fill_paint(*col, p_in), Transform::identity(), None);
        }
        let thumb_x = 78.0 + track_w * frac - 10.0;
        draw_panel(
            pm,
            thumb_x,
            track_y - 8.0,
            20.0,
            32.0,
            PAL.text_primary,
            None,
            p_in,
        );
    }

    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        16.0,
        1.0,
        78.0,
        434.0,
        TextAlign::Left,
        "TIE-BREAK",
        PAL.text_muted,
        p_in,
        None,
        None,
    );
    let lex_bg = if tb_flip { PAL.bg_base } else { PAL.highlight };
    let lex_fg = if tb_flip { PAL.text_muted } else { PAL.ink };
    let av_bg = if tb_flip { PAL.colors[3] } else { PAL.bg_base };
    let av_fg = if tb_flip { PAL.ink } else { PAL.text_muted };
    draw_badge(
        pm,
        fonts,
        240.0,
        412.0,
        "LEXICOGRAPHIC",
        lex_bg,
        lex_fg,
        14.0,
        p_in,
    );
    draw_badge(
        pm,
        fonts,
        466.0,
        412.0,
        "AVOID 5-LINE",
        av_bg,
        av_fg,
        14.0,
        p_in,
    );
}
