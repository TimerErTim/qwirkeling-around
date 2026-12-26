//! Chapter 05: Swap threshold strategy experiment & statistical significance charts.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use qwirkle_core::{Color, Shape, Tile};
use qwirkle_render::RenderColorMode;
use serde::Deserialize;
use tiny_skia::{LineCap, PathBuilder, Pixmap, Rect, Stroke, Transform};

use qwirkle_render::raster::fill_paint;

use crate::canvas::{
    PAL, draw_arrow, draw_badge, draw_badge_centered, draw_check_icon, draw_cursor_frame,
    draw_panel, draw_tile_anim, draw_warning_icon,
};
use crate::easing::{clamp01, ease_in_out_cubic, ease_out_cubic, lerp, seg, spring_pop};
use crate::encoder::ClipSpec;
use crate::font::{FontKind, FontSet, TextAlign};

#[derive(Clone, Debug, Deserialize)]
pub struct ExperimentData {
    pub competitive: Vec<CompRow>,
    pub self_play_4p: Vec<SelfPlayRow>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CompRow {
    pub players: usize,
    pub tie_break: String,
    pub threshold: u32,
    pub win_rate: f64,
    pub mean_margin: f64,
    pub margin_ci95: f64,
    pub mean_focal_qwirkles: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SelfPlayRow {
    pub stones: usize,
    pub threshold: u32,
    pub early_stall_rate: f64,
}

impl ExperimentData {
    pub fn load(path: &Path) -> Result<Self> {
        let raw = fs::read_to_string(path)
            .with_context(|| format!("failed reading experiment data {}", path.display()))?;
        serde_json::from_str(&raw).context("failed parsing results.json")
    }

    fn comp_series(&self, players: usize, tie_break: &str) -> Vec<&CompRow> {
        let mut rows: Vec<&CompRow> = self
            .competitive
            .iter()
            .filter(|r| r.players == players && r.tie_break == tie_break)
            .collect();
        rows.sort_by_key(|r| r.threshold);
        rows
    }

    fn self_play_series(&self, stones: usize) -> Vec<&SelfPlayRow> {
        let mut rows: Vec<&SelfPlayRow> = self
            .self_play_4p
            .iter()
            .filter(|r| r.stones == stones)
            .collect();
        rows.sort_by_key(|r| r.threshold);
        rows
    }
}

pub enum ExpScene {
    SwapMechanicSynergy,
    ExperimentDesignCrn,
    ChartWinRate,
    ChartMarginCi95,
    QwirkleVsTempoTrap,
    DeadlockCliff,
}

pub fn clips() -> Vec<(ClipSpec, ExpScene)> {
    vec![
        (
            ClipSpec {
                id: "01_swap_mechanic_synergy_keep".into(),
                chapter: "05_swap_experiment".into(),
                filename: "01_swap_mechanic_synergy_keep.webm".into(),
                title: "How Swapping Chooses Tiles".into(),
                description: "Engine keeps largest unique color/shape synergy group (>=2) and swaps only the remaining dead tiles.".into(),
                detail_level: "detailed".into(),
                script_beat: "Answer how swapped tiles are picked".into(),
                width: 1360,
                height: 600,
                fps: 60,
                duration_secs: 9.0,
                preview_t_frac: 0.72,
            },
            ExpScene::SwapMechanicSynergy,
        ),
        (
            ClipSpec {
                id: "02_experiment_design_crn_seats".into(),
                chapter: "05_swap_experiment".into(),
                filename: "02_experiment_design_crn_seats.webm".into(),
                title: "Fair Experiment Setup (CRN + Seat Swap)".into(),
                description: "Visualizing Common Random Numbers (same bag seed) and paired seat rotation to cancel luck.".into(),
                detail_level: "medium".into(),
                script_beat: "Explain experiment setup simply".into(),
                width: 1440,
                height: 680,
                fps: 60,
                duration_secs: 9.5,
                preview_t_frac: 0.80,
            },
            ExpScene::ExperimentDesignCrn,
        ),
        (
            ClipSpec {
                id: "03_chart_winrate_animated".into(),
                chapter: "05_swap_experiment".into(),
                filename: "03_chart_winrate_animated.webm".into(),
                title: "2P Win Rate vs Swap Threshold".into(),
                description: "Animated line chart of real 2P results peaking at T=4 (53.0%) then collapsing after T=5.".into(),
                detail_level: "detailed".into(),
                script_beat: "Show the best swap threshold".into(),
                width: 1440,
                height: 820,
                fps: 60,
                duration_secs: 10.0,
                preview_t_frac: 0.85,
            },
            ExpScene::ChartWinRate,
        ),
        (
            ClipSpec {
                id: "04_chart_margin_ci95_animated".into(),
                chapter: "05_swap_experiment".into(),
                filename: "04_chart_margin_ci95_animated.webm".into(),
                title: "Score Margin & 95% CI Significance".into(),
                description: "Error bars showing T=4 (+2.77 +/- 2.37) clears zero (significant) while T=3 crosses zero (noise).".into(),
                detail_level: "detailed".into(),
                script_beat: "Explain statistical significance high-level".into(),
                width: 1440,
                height: 820,
                fps: 60,
                duration_secs: 10.5,
                preview_t_frac: 0.85,
            },
            ExpScene::ChartMarginCi95,
        ),
        (
            ClipSpec {
                id: "05_swap_qwirkle_vs_tempo_trap".into(),
                chapter: "05_swap_experiment".into(),
                filename: "05_swap_qwirkle_vs_tempo_trap.webm".into(),
                title: "The Qwirkle-vs-Tempo Trap".into(),
                description: "Higher swap thresholds score more Qwirkles (+47%) yet win rate crashes from 50% to 1.3%.".into(),
                detail_level: "medium".into(),
                script_beat: "Fun counter-intuitive finding".into(),
                width: 1440,
                height: 740,
                fps: 60,
                duration_secs: 9.5,
                preview_t_frac: 0.85,
            },
            ExpScene::QwirkleVsTempoTrap,
        ),
        (
            ClipSpec {
                id: "06_swap_deadlock_cliff".into(),
                chapter: "05_swap_experiment".into(),
                filename: "06_swap_deadlock_cliff.webm".into(),
                title: "4P Opening-Swap Deadlock Cliff".into(),
                description: "At T >= 5 symmetric tables stall 74% -> 100% of the time on empty opening boards.".into(),
                detail_level: "medium".into(),
                script_beat: "Caveat about opening deadlock".into(),
                width: 1360,
                height: 720,
                fps: 60,
                duration_secs: 8.5,
                preview_t_frac: 0.85,
            },
            ExpScene::DeadlockCliff,
        ),
    ]
}

pub fn render(scene: &ExpScene, pm: &mut Pixmap, fonts: &FontSet, data: &ExperimentData, t: f32) {
    match scene {
        ExpScene::SwapMechanicSynergy => render_swap_synergy(pm, fonts, t),
        ExpScene::ExperimentDesignCrn => render_exp_design(pm, fonts, t),
        ExpScene::ChartWinRate => render_winrate_chart(pm, fonts, data, t),
        ExpScene::ChartMarginCi95 => render_margin_ci_chart(pm, fonts, data, t),
        ExpScene::QwirkleVsTempoTrap => render_qwirkle_trap(pm, fonts, data, t),
        ExpScene::DeadlockCliff => render_deadlock_cliff(pm, fonts, data, t),
    }
}

fn render_swap_synergy(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    draw_panel(
        pm,
        56.0,
        44.0,
        1248.0,
        512.0,
        PAL.tile_body,
        Some(PAL.highlight),
        p_in,
    );
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        28.0,
        1.0,
        94.0,
        98.0,
        TextAlign::Left,
        "WHICH TILES GET SWAPPED?",
        PAL.text_primary,
        p_in,
        None,
        None,
    );
    draw_badge(
        pm,
        fonts,
        888.0,
        68.0,
        "BEST MOVE +2  <  T = 4",
        PAL.contradiction,
        PAL.text_primary,
        15.0,
        ease_out_cubic(seg(t, 0.5, 0.9)),
    );

    let start_hand = [
        Tile::new(Color::Red, Shape::Circle),
        Tile::new(Color::Red, Shape::Square),
        Tile::new(Color::Red, Shape::Diamond),
        Tile::new(Color::Blue, Shape::Clover),
        Tile::new(Color::Green, Shape::FourPointStar),
        Tile::new(Color::Purple, Shape::EightPointStar),
    ];
    let replacement = [
        Tile::new(Color::Red, Shape::Clover),
        Tile::new(Color::Red, Shape::FourPointStar),
        Tile::new(Color::Yellow, Shape::Circle),
    ];

    let cs = 114.0;
    let gap = 22.0;
    let x0 = 283.0;
    let cy = 278.0;

    let keep_p = ease_out_cubic(seg(t, 1.3, 1.9));
    let out_p = ease_in_out_cubic(seg(t, 2.8, 3.8));
    let in_p = ease_out_cubic(seg(t, 4.4, 5.2));

    // Group labels
    if keep_p > 0.01 {
        let kw = 3.0 * cs + 2.0 * gap + 18.0;
        draw_cursor_frame(
            pm,
            x0 - 9.0,
            cy - cs * 0.5 - 9.0,
            kw,
            cs + 18.0,
            PAL.highlight,
            4.5,
            keep_p,
        );
        draw_badge_centered(
            pm,
            fonts,
            x0 + kw * 0.5 - 9.0,
            178.0,
            "KEEP SYNERGY (3x RED)",
            PAL.highlight,
            PAL.ink,
            14.0,
            keep_p,
        );

        let sx = x0 + 3.0 * (cs + gap);
        let sw = 3.0 * cs + 2.0 * gap + 18.0;
        if out_p < 0.95 {
            draw_cursor_frame(
                pm,
                sx - 9.0,
                cy - cs * 0.5 - 9.0,
                sw,
                cs + 18.0,
                PAL.contradiction,
                4.0,
                keep_p * (1.0 - out_p),
            );
            draw_badge_centered(
                pm,
                fonts,
                sx + sw * 0.5 - 9.0,
                178.0,
                "SWAP DEAD TILES",
                PAL.contradiction,
                PAL.text_primary,
                14.0,
                keep_p * (1.0 - out_p),
            );
        }
    }

    for (i, &tile) in start_hand.iter().enumerate() {
        let cx = x0 + i as f32 * (cs + gap) + cs * 0.5;
        if i < 3 {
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
                spring_pop(seg(t, 0.2 + i as f32 * 0.08, 0.55 + i as f32 * 0.08)),
                0.0,
                1.0,
            );
        } else {
            // Outgoing dead tile moves down & fades
            let dy = out_p * 110.0;
            let a = 1.0 - out_p;
            if a > 0.02 {
                draw_tile_anim(
                    pm,
                    cx,
                    cy + dy,
                    cs,
                    tile,
                    RenderColorMode::Qwirkle,
                    0,
                    None,
                    1.0,
                    1.0,
                    0.0,
                    a,
                );
            }
            // Fresh replacement tile drops in from top
            if in_p > 0.01 {
                let ry = lerp(-120.0, 0.0, in_p);
                draw_tile_anim(
                    pm,
                    cx,
                    cy + ry,
                    cs,
                    replacement[i - 3],
                    RenderColorMode::Qwirkle,
                    0,
                    None,
                    1.0,
                    spring_pop(in_p),
                    0.0,
                    clamp01(in_p * 2.5),
                );
            }
        }
    }

    // Bag pill at bottom right
    draw_badge_centered(
        pm,
        fonts,
        x0 + 4.5 * (cs + gap) - gap * 0.5,
        434.0,
        "BAG REDRAW (EXACT COUNT = 3)",
        PAL.bg_base,
        PAL.propagated,
        14.0,
        ease_out_cubic(seg(t, 2.5, 3.0)),
    );
    draw_badge_centered(
        pm,
        fonts,
        680.0,
        502.0,
        "SOLVER KEEPS LARGEST COLOR/SHAPE GROUP (>= 2), SWAPS THE REST",
        PAL.bg_base,
        PAL.text_primary,
        15.0,
        ease_out_cubic(seg(t, 5.2, 5.7)),
    );
}

fn render_exp_design(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    draw_panel(
        pm,
        56.0,
        44.0,
        1328.0,
        592.0,
        PAL.tile_body,
        Some(PAL.propagated),
        p_in,
    );
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        28.0,
        1.0,
        96.0,
        102.0,
        TextAlign::Left,
        "HOW WE CANCEL OUT LUCK",
        PAL.text_primary,
        p_in,
        None,
        None,
    );

    // Card 1: Same Seed
    let c1 = ease_out_cubic(seg(t, 0.4, 0.9));
    draw_panel(
        pm,
        96.0,
        148.0,
        588.0,
        340.0,
        PAL.bg_base,
        Some(PAL.highlight),
        c1,
    );
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        22.0,
        0.8,
        128.0,
        200.0,
        TextAlign::Left,
        "1. COMMON RANDOM NUMBERS",
        PAL.highlight,
        c1,
        None,
        None,
    );
    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        16.0,
        0.5,
        128.0,
        236.0,
        TextAlign::Left,
        "Exact same shuffled tile bag for both runs:",
        PAL.text_muted,
        c1,
        None,
        None,
    );
    draw_badge(
        pm,
        fonts,
        128.0,
        274.0,
        "SEED #42: BAG ORDER",
        PAL.tile_body,
        PAL.text_primary,
        15.0,
        c1,
    );
    let mini = [
        Tile::new(Color::Red, Shape::Circle),
        Tile::new(Color::Blue, Shape::Square),
        Tile::new(Color::Green, Shape::Diamond),
        Tile::new(Color::Yellow, Shape::Clover),
    ];
    for (i, &tile) in mini.iter().enumerate() {
        draw_tile_anim(
            pm,
            168.0 + i as f32 * 82.0,
            376.0,
            66.0,
            tile,
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            spring_pop(seg(t, 0.9 + i as f32 * 0.1, 1.25 + i as f32 * 0.1)),
            0.0,
            c1,
        );
    }
    draw_badge(
        pm,
        fonts,
        128.0,
        428.0,
        "NO LUCKY DRAW BIAS",
        PAL.colors[3],
        PAL.ink,
        14.0,
        ease_out_cubic(seg(t, 1.5, 2.0)),
    );

    // Card 2: Paired Seat Rotation
    let c2 = ease_out_cubic(seg(t, 2.2, 2.7));
    draw_panel(
        pm,
        756.0,
        148.0,
        588.0,
        340.0,
        PAL.bg_base,
        Some(PAL.propagated),
        c2,
    );
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        22.0,
        0.8,
        788.0,
        200.0,
        TextAlign::Left,
        "2. PAIRED SEAT ROTATION",
        PAL.propagated,
        c2,
        None,
        None,
    );
    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        16.0,
        0.5,
        788.0,
        236.0,
        TextAlign::Left,
        "Every threshold plays first AND second:",
        PAL.text_muted,
        c2,
        None,
        None,
    );

    draw_badge(
        pm,
        fonts,
        788.0,
        286.0,
        "SEAT 1: T = 4",
        PAL.highlight,
        PAL.ink,
        16.0,
        c2,
    );
    draw_badge(
        pm,
        fonts,
        1084.0,
        286.0,
        "SEAT 2: T = 0",
        PAL.tile_body,
        PAL.text_primary,
        16.0,
        c2,
    );
    draw_arrow(
        pm,
        980.0,
        304.0,
        1074.0,
        304.0,
        PAL.propagated,
        4.0,
        12.0,
        ease_out_cubic(seg(t, 2.8, 3.2)),
        c2,
    );

    draw_badge(
        pm,
        fonts,
        788.0,
        366.0,
        "SEAT 1: T = 0",
        PAL.tile_body,
        PAL.text_primary,
        16.0,
        ease_out_cubic(seg(t, 3.2, 3.7)),
    );
    draw_badge(
        pm,
        fonts,
        1084.0,
        366.0,
        "SEAT 2: T = 4",
        PAL.highlight,
        PAL.ink,
        16.0,
        ease_out_cubic(seg(t, 3.2, 3.7)),
    );
    draw_arrow(
        pm,
        1074.0,
        384.0,
        980.0,
        384.0,
        PAL.highlight,
        4.0,
        12.0,
        ease_out_cubic(seg(t, 3.6, 4.0)),
        c2,
    );
    draw_badge(
        pm,
        fonts,
        788.0,
        428.0,
        "NO FIRST-MOVER ADVANTAGE",
        PAL.colors[3],
        PAL.ink,
        14.0,
        ease_out_cubic(seg(t, 4.0, 4.5)),
    );

    // Bottom totals strip
    let c3 = ease_out_cubic(seg(t, 4.8, 5.4));
    draw_panel(pm, 96.0, 520.0, 1248.0, 82.0, PAL.bg_base, None, c3);
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        24.0,
        1.2,
        720.0,
        570.0,
        TextAlign::Center,
        "200 SEEDS  x  SEATS  =  400 GAMES/T (2P)   |   800 GAMES/T (4P)",
        PAL.highlight,
        c3,
        None,
        None,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_chart_axes(
    pm: &mut Pixmap,
    fonts: &FontSet,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    y_min: f64,
    y_max: f64,
    y_ticks: usize,
    y_fmt: fn(f64) -> String,
    x_ticks: &[u32],
    zero_line: Option<f64>,
    alpha: f32,
) {
    let id = Transform::identity();
    for i in 0..=y_ticks {
        let f = i as f64 / y_ticks as f64;
        let val = y_min + f * (y_max - y_min);
        let py = y + h - (f as f32) * h;
        if let Some(line) = Rect::from_xywh(x, py, w, 1.5) {
            pm.fill_rect(line, &fill_paint(PAL.grid_line, alpha), id, None);
        }
        fonts.draw_text(
            pm,
            FontKind::MonoBold,
            14.0,
            0.5,
            x - 14.0,
            py + 5.0,
            TextAlign::Right,
            &y_fmt(val),
            PAL.text_muted,
            alpha,
            None,
            None,
        );
    }

    if let Some(zv) = zero_line
        && zv >= y_min
        && zv <= y_max
    {
        let frac = ((zv - y_min) / (y_max - y_min)) as f32;
        let py = y + h - frac * h;
        let mut cx = x;
        while cx < x + w {
            let sw = 12.0f32.min(x + w - cx);
            if let Some(r) = Rect::from_xywh(cx, py - 1.5, sw, 3.0) {
                pm.fill_rect(r, &fill_paint(PAL.text_primary, alpha * 0.85), id, None);
            }
            cx += 20.0;
        }
    }

    let mut pb = PathBuilder::new();
    pb.move_to(x, y);
    pb.line_to(x, y + h);
    pb.line_to(x + w, y + h);
    if let Some(ax) = pb.finish() {
        let st = Stroke {
            width: 3.0,
            line_cap: LineCap::Square,
            ..Stroke::default()
        };
        pm.stroke_path(&ax, &fill_paint(PAL.ink, alpha), &st, id, None);
    }

    let x_min = *x_ticks.first().unwrap_or(&0) as f32;
    let x_max = *x_ticks.last().unwrap_or(&1) as f32;
    for &xt in x_ticks {
        let fx = (xt as f32 - x_min) / (x_max - x_min).max(1.0);
        let px = x + fx * w;
        fonts.draw_text(
            pm,
            FontKind::MonoBold,
            14.0,
            0.4,
            px,
            y + h + 28.0,
            TextAlign::Center,
            &format!("T={xt}"),
            PAL.text_muted,
            alpha,
            None,
            None,
        );
    }
}

fn draw_polyline_animated(
    pm: &mut Pixmap,
    pts: &[(f32, f32)],
    color: qwirkle_render::Rgb,
    progress: f32,
    alpha: f32,
) {
    if pts.len() < 2 || progress <= 0.001 {
        return;
    }
    let f_len = progress.clamp(0.0, 1.0) * (pts.len() - 1) as f32;
    let whole = f_len.floor() as usize;
    let frac = f_len - whole as f32;
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].0, pts[0].1);
    for &(px, py) in &pts[1..=whole.min(pts.len() - 1)] {
        pb.line_to(px, py);
    }
    let tip = if whole + 1 < pts.len() {
        let a = pts[whole];
        let b = pts[whole + 1];
        let tx = lerp(a.0, b.0, frac);
        let ty = lerp(a.1, b.1, frac);
        pb.line_to(tx, ty);
        (tx, ty)
    } else {
        pts[pts.len() - 1]
    };

    if let Some(path) = pb.finish() {
        let id = Transform::identity();
        let st_ink = Stroke {
            width: 7.5,
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        let st_col = Stroke {
            width: 4.2,
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        pm.stroke_path(&path, &fill_paint(PAL.ink, alpha), &st_ink, id, None);
        pm.stroke_path(&path, &fill_paint(color, alpha), &st_col, id, None);
    }
    draw_panel(pm, tip.0 - 6.0, tip.1 - 6.0, 12.0, 12.0, color, None, alpha);
}

fn render_winrate_chart(pm: &mut Pixmap, fonts: &FontSet, data: &ExperimentData, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    draw_panel(
        pm,
        56.0,
        42.0,
        1328.0,
        736.0,
        PAL.tile_body,
        Some(PAL.highlight),
        p_in,
    );
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        28.0,
        1.0,
        98.0,
        98.0,
        TextAlign::Left,
        "2P WIN RATE VS GREEDY (T = 0)",
        PAL.text_primary,
        p_in,
        None,
        None,
    );

    draw_badge(
        pm,
        fonts,
        98.0,
        114.0,
        "AVOID 5-LINE",
        PAL.highlight,
        PAL.ink,
        14.0,
        p_in,
    );
    draw_badge(
        pm,
        fonts,
        268.0,
        114.0,
        "LEXICOGRAPHIC",
        PAL.propagated,
        PAL.ink,
        14.0,
        p_in,
    );
    draw_badge(
        pm,
        fonts,
        1084.0,
        72.0,
        "400 GAMES PER T",
        PAL.bg_base,
        PAL.text_muted,
        14.0,
        p_in,
    );

    let px = 148.0;
    let py = 186.0;
    let pw = 1170.0;
    let ph = 500.0;
    let ticks: Vec<u32> = (0..=10).collect();
    draw_chart_axes(
        pm,
        fonts,
        px,
        py,
        pw,
        ph,
        0.0,
        60.0,
        6,
        |v| format!("{v:.0}%"),
        &ticks,
        Some(50.0),
        p_in,
    );

    let av_rows = data.comp_series(2, "avoid_five_line");
    let lx_rows = data.comp_series(2, "lexicographic");
    let to_pt = |r: &CompRow| {
        (
            px + (r.threshold as f32 / 10.0) * pw,
            py + ph - ((r.win_rate * 100.0 / 60.0) as f32) * ph,
        )
    };
    let av_pts: Vec<(f32, f32)> = av_rows.iter().map(|r| to_pt(r)).collect();
    let lx_pts: Vec<(f32, f32)> = lx_rows.iter().map(|r| to_pt(r)).collect();

    let draw_p = ease_in_out_cubic(seg(t, 0.5, 4.2));
    draw_polyline_animated(pm, &lx_pts, PAL.propagated, draw_p, p_in);
    draw_polyline_animated(pm, &av_pts, PAL.highlight, draw_p, p_in);

    // Peak callout at T=4
    let pk = ease_out_cubic(seg(t, 4.4, 5.0));
    if pk > 0.01 && av_pts.len() > 4 {
        let (x4, y4) = av_pts[4];
        draw_cursor_frame(pm, x4 - 12.0, y4 - 12.0, 24.0, 24.0, PAL.highlight, 4.0, pk);
        draw_badge_centered(
            pm,
            fonts,
            x4,
            y4 - 44.0,
            "PEAK: T=4 (53.0%)",
            PAL.highlight,
            PAL.ink,
            15.0,
            pk,
        );
    }

    // Cliff callout at T=7..10
    let cl = ease_out_cubic(seg(t, 5.4, 6.0));
    if cl > 0.01 && av_pts.len() > 8 {
        let (x8, y8) = av_pts[8];
        draw_badge_centered(
            pm,
            fonts,
            x8 - 20.0,
            y8 - 54.0,
            "TEMPO COLLAPSE",
            PAL.contradiction,
            PAL.text_primary,
            15.0,
            cl,
        );
        draw_warning_icon(pm, x8 - 126.0, y8 - 54.0, 34.0, cl);
    }

    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        14.0,
        0.8,
        720.0,
        754.0,
        TextAlign::Center,
        "SWAP THRESHOLD (REDRAW IF BEST MOVE < T POINTS)",
        PAL.text_muted,
        p_in,
        None,
        None,
    );
}

fn render_margin_ci_chart(pm: &mut Pixmap, fonts: &FontSet, data: &ExperimentData, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    draw_panel(
        pm,
        56.0,
        42.0,
        1328.0,
        736.0,
        PAL.tile_body,
        Some(PAL.colors[3]),
        p_in,
    );
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        28.0,
        1.0,
        98.0,
        98.0,
        TextAlign::Left,
        "SCORE MARGIN & 95% CONFIDENCE INTERVAL",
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
        98.0,
        128.0,
        TextAlign::Left,
        "IF THE FULL ERROR BAR STAYS ABOVE ZERO -> STATISTICALLY SIGNIFICANT",
        PAL.colors[3],
        p_in,
        None,
        None,
    );

    let rows: Vec<&CompRow> = data
        .comp_series(2, "avoid_five_line")
        .into_iter()
        .filter(|r| r.threshold <= 7)
        .collect();
    let px = 148.0;
    let py = 186.0;
    let pw = 1170.0;
    let ph = 490.0;
    let y_min = -22.0f64;
    let y_max = 10.0f64;
    let ticks: Vec<u32> = (0..=7).collect();
    draw_chart_axes(
        pm,
        fonts,
        px,
        py,
        pw,
        ph,
        y_min,
        y_max,
        8,
        |v| format!("{v:+.0}"),
        &ticks,
        Some(0.0),
        p_in,
    );

    let map_y = |v: f64| py + ph - (((v - y_min) / (y_max - y_min)) as f32) * ph;
    for (i, r) in rows.iter().enumerate() {
        let ep = ease_out_cubic(seg(t, 0.55 + i as f32 * 0.35, 1.0 + i as f32 * 0.35));
        if ep <= 0.01 {
            continue;
        }
        let cx = px + (r.threshold as f32 / 7.0) * pw;
        let cy = map_y(r.mean_margin);
        let y_hi = map_y(r.mean_margin + r.margin_ci95);
        let y_lo = map_y(r.mean_margin - r.margin_ci95);
        let significant_pos = r.mean_margin - r.margin_ci95 > 0.0;
        let significant_neg = r.mean_margin + r.margin_ci95 < 0.0;
        let col = if significant_pos {
            PAL.colors[3]
        } else if significant_neg {
            PAL.contradiction
        } else {
            PAL.anchor
        };

        // Animated error bar
        let cur_hi = lerp(cy, y_hi, ep);
        let cur_lo = lerp(cy, y_lo, ep);
        if let Some(bar) = Rect::from_xywh(cx - 2.5, cur_hi, 5.0, (cur_lo - cur_hi).max(2.0)) {
            pm.fill_rect(bar, &fill_paint(col, ep), Transform::identity(), None);
        }
        for cap_y in [cur_hi, cur_lo] {
            if let Some(cap) = Rect::from_xywh(cx - 14.0, cap_y - 2.0, 28.0, 4.0) {
                pm.fill_rect(cap, &fill_paint(col, ep), Transform::identity(), None);
            }
        }
        draw_panel(pm, cx - 8.0, cy - 8.0, 16.0, 16.0, col, None, ep);
    }

    // Highlight callouts for T=3 (noise) and T=4 (significant!)
    let c3 = ease_out_cubic(seg(t, 4.0, 4.6));
    if c3 > 0.01 && rows.len() > 3 {
        let cx3 = px + (3.0 / 7.0) * pw;
        draw_badge_centered(
            pm,
            fonts,
            cx3,
            map_y(-5.2),
            "T=3: CROSSES 0 (NOISE)",
            PAL.bg_base,
            PAL.text_muted,
            13.0,
            c3,
        );
    }
    let c4 = ease_out_cubic(seg(t, 4.8, 5.4));
    if c4 > 0.01 && rows.len() > 4 {
        let cx4 = px + (4.0 / 7.0) * pw;
        draw_cursor_frame(
            pm,
            cx4 - 24.0,
            map_y(5.8) - 6.0,
            48.0,
            map_y(-0.2) - map_y(5.8) + 12.0,
            PAL.colors[3],
            3.5,
            c4,
        );
        draw_check_icon(pm, cx4 - 166.0, 214.0, 30.0, PAL.colors[3], c4);
        draw_badge_centered(
            pm,
            fonts,
            cx4 + 18.0,
            214.0,
            "T=4: +2.77 +/- 2.37 (SIGNIFICANT)",
            PAL.colors[3],
            PAL.ink,
            14.0,
            c4,
        );
    }

    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        14.0,
        0.8,
        720.0,
        754.0,
        TextAlign::Center,
        "2P AVOID 5-LINE  |  POINTS VS GREEDY (T=0)",
        PAL.text_muted,
        p_in,
        None,
        None,
    );
}

fn render_qwirkle_trap(pm: &mut Pixmap, fonts: &FontSet, data: &ExperimentData, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    draw_panel(
        pm,
        56.0,
        42.0,
        1328.0,
        656.0,
        PAL.tile_body,
        Some(PAL.colors[1]),
        p_in,
    );
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        28.0,
        1.0,
        98.0,
        98.0,
        TextAlign::Left,
        "THE QWIRKLE-VS-TEMPO TRAP",
        PAL.text_primary,
        p_in,
        None,
        None,
    );
    draw_badge(
        pm,
        fonts,
        98.0,
        114.0,
        "QWIRKLES / GAME",
        PAL.highlight,
        PAL.ink,
        14.0,
        p_in,
    );
    draw_badge(
        pm,
        fonts,
        316.0,
        114.0,
        "WIN RATE %",
        PAL.contradiction,
        PAL.text_primary,
        14.0,
        p_in,
    );

    let sel = [0u32, 4, 6, 8, 10];
    let rows = data.comp_series(2, "avoid_five_line");
    let base_y = 556.0;
    let max_bar_h = 330.0;

    for (i, &thr) in sel.iter().enumerate() {
        let Some(r) = rows.iter().find(|x| x.threshold == thr) else {
            continue;
        };
        let bp = ease_out_cubic(seg(t, 0.5 + i as f32 * 0.45, 1.2 + i as f32 * 0.45));
        let gx = 160.0 + i as f32 * 238.0;
        let q_h = ((r.mean_focal_qwirkles / 7.0) as f32) * max_bar_h * bp;
        let w_h = ((r.win_rate * 100.0 / 60.0) as f32) * max_bar_h * bp;

        // Qwirkles bar
        draw_panel(
            pm,
            gx,
            base_y - q_h,
            74.0,
            q_h.max(2.0),
            PAL.highlight,
            None,
            p_in,
        );
        fonts.draw_text(
            pm,
            FontKind::MonoBold,
            16.0,
            0.4,
            gx + 37.0,
            base_y - q_h - 12.0,
            TextAlign::Center,
            &format!("{:.2}", r.mean_focal_qwirkles),
            PAL.highlight,
            bp,
            None,
            None,
        );

        // Win rate bar
        draw_panel(
            pm,
            gx + 86.0,
            base_y - w_h,
            74.0,
            w_h.max(2.0),
            PAL.contradiction,
            None,
            p_in,
        );
        fonts.draw_text(
            pm,
            FontKind::MonoBold,
            16.0,
            0.4,
            gx + 123.0,
            base_y - w_h - 12.0,
            TextAlign::Center,
            &format!("{:.1}%", r.win_rate * 100.0),
            PAL.text_primary,
            bp,
            None,
            None,
        );

        fonts.draw_text(
            pm,
            FontKind::DisplayBlack,
            20.0,
            0.6,
            gx + 80.0,
            base_y + 34.0,
            TextAlign::Center,
            &format!("T = {thr}"),
            PAL.text_primary,
            p_in,
            None,
            None,
        );
    }

    if let Some(axis) = Rect::from_xywh(110.0, base_y, 1220.0, 4.0) {
        pm.fill_rect(
            axis,
            &fill_paint(PAL.ink, p_in),
            Transform::identity(),
            None,
        );
    }

    let punch = ease_out_cubic(seg(t, 3.8, 4.4));
    draw_badge_centered(
        pm,
        fonts,
        720.0,
        648.0,
        "HIGHER T = +47% MORE QWIRKLES  ...  YET 97% FEWER WINS",
        PAL.highlight,
        PAL.ink,
        17.0,
        punch,
    );
}

fn render_deadlock_cliff(pm: &mut Pixmap, fonts: &FontSet, data: &ExperimentData, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    draw_panel(
        pm,
        56.0,
        42.0,
        1248.0,
        636.0,
        PAL.tile_body,
        Some(PAL.contradiction),
        p_in,
    );
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        28.0,
        1.0,
        96.0,
        98.0,
        TextAlign::Left,
        "4P SYMMETRIC SELF-PLAY: EARLY STALL %",
        PAL.text_primary,
        p_in,
        None,
        None,
    );

    let rows = data.self_play_series(108);
    let base_y = 532.0;
    let max_h = 340.0;

    for (i, r) in rows.iter().enumerate() {
        let bp = ease_out_cubic(seg(t, 0.4 + i as f32 * 0.22, 0.95 + i as f32 * 0.22));
        let x = 112.0 + i as f32 * 106.0;
        let pct = r.early_stall_rate * 100.0;
        let h = ((pct / 100.0) as f32) * max_h * bp;
        let col = if pct >= 50.0 {
            PAL.contradiction
        } else if pct >= 5.0 {
            PAL.highlight
        } else {
            PAL.colors[3]
        };
        draw_panel(pm, x, base_y - h, 76.0, h.max(4.0), col, None, p_in);
        fonts.draw_text(
            pm,
            FontKind::MonoBold,
            14.0,
            0.2,
            x + 38.0,
            base_y - h - 10.0,
            TextAlign::Center,
            &format!("{pct:.0}%"),
            PAL.text_primary,
            bp,
            None,
            None,
        );
        fonts.draw_text(
            pm,
            FontKind::MonoBold,
            16.0,
            0.4,
            x + 38.0,
            base_y + 28.0,
            TextAlign::Center,
            &format!("T={}", r.threshold),
            PAL.text_muted,
            p_in,
            None,
            None,
        );
    }

    if let Some(axis) = Rect::from_xywh(92.0, base_y, 1178.0, 4.0) {
        pm.fill_rect(
            axis,
            &fill_paint(PAL.ink, p_in),
            Transform::identity(),
            None,
        );
    }

    let c_p = ease_out_cubic(seg(t, 3.6, 4.2));
    draw_warning_icon(pm, 195.0, 260.0, 46.0, c_p);
    draw_badge(
        pm,
        fonts,
        238.0,
        238.0,
        "T >= 5: OPENING BOARD DEADLOCK",
        PAL.contradiction,
        PAL.text_primary,
        16.0,
        c_p,
    );
    draw_badge_centered(
        pm,
        fonts,
        680.0,
        624.0,
        "16 CONSECUTIVE OPENING SWAPS END THE GAME (4 ROUNDS x 4 PLAYERS)",
        PAL.bg_base,
        PAL.text_primary,
        14.0,
        c_p,
    );
}
