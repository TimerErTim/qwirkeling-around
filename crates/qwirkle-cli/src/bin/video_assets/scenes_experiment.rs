//! Chapter 05: Floating swap threshold experiment & statistical significance charts.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use qwirkle_core::{BestMoveSolver, Board, Color, MoveChoice, Shape, SolverConfig, Tile};
use qwirkle_render::RenderColorMode;
use serde::Deserialize;
use tiny_skia::{LineCap, PathBuilder, Pixmap, Rect, Stroke, Transform};

use qwirkle_render::raster::fill_paint;

use crate::canvas::{
    PAL, draw_arrow, draw_badge, draw_badge_centered, draw_check_icon, draw_cursor_frame,
    draw_outlined_line, draw_outlined_rect_bar, draw_outlined_text, draw_panel, draw_tile_anim,
    draw_warning_icon,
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

/// Engine-verified swap fixture: max synergy group is **2x Red**, best move scores **2** (`< T=4`).
pub fn swap_synergy_fixture() -> (Vec<Tile>, Vec<usize>, Vec<Tile>) {
    let hand = vec![
        Tile::new(Color::Red, Shape::Circle),
        Tile::new(Color::Red, Shape::Square),
        Tile::new(Color::Blue, Shape::Clover),
        Tile::new(Color::Green, Shape::FourPointStar),
        Tile::new(Color::Purple, Shape::EightPointStar),
        Tile::new(Color::Yellow, Shape::Diamond),
    ];
    let replacement = vec![
        Tile::new(Color::Red, Shape::Diamond),
        Tile::new(Color::Red, Shape::Clover),
        Tile::new(Color::Orange, Shape::Circle),
        Tile::new(Color::Blue, Shape::Square),
    ];
    let board = Board::new();
    let cfg = SolverConfig {
        swap_threshold: 4,
        ..SolverConfig::default()
    };
    let indices = match BestMoveSolver::find_best_move(&board, &hand, 20, &cfg) {
        MoveChoice::Swap { indices } => indices,
        other => panic!("expected Swap choice at T=4, got {other:?}"),
    };
    (hand, indices, replacement)
}

fn fmt_pct_half_up(frac: f64) -> String {
    let tenths = (frac * 1000.0 + 0.5).floor() / 10.0;
    format!("{tenths:.1}%")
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
                title: "Swap Synergy Keep (2x Red)".into(),
                description: "Real BestMoveSolver keeps 2x Red synergy, swaps 4 dead tiles.".into(),
                detail_level: "medium".into(),
                script_beat: "How swapped tiles are chosen".into(),
                width: 1280,
                height: 480,
                fps: 60,
                duration_secs: 9.0,
                preview_t_frac: 0.30,
            },
            ExpScene::SwapMechanicSynergy,
        ),
        (
            ClipSpec {
                id: "02_experiment_design_crn_seats".into(),
                chapter: "05_swap_experiment".into(),
                filename: "02_experiment_design_crn_seats.webm".into(),
                title: "CRN & Seat Swap".into(),
                description: "Floating same-seed bag + seat swap diagram.".into(),
                detail_level: "minimal".into(),
                script_beat: "Fair experiment setup".into(),
                width: 1360,
                height: 520,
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
                title: "2P Win Rate vs T".into(),
                description: "Floating animated win-rate curve peaking at T=4 (53.0%).".into(),
                detail_level: "detailed".into(),
                script_beat: "Optimal swap threshold".into(),
                width: 1360,
                height: 720,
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
                title: "Margin & 95% CI".into(),
                description: "Floating error bars: T=4 clears zero, T=3 crosses zero.".into(),
                detail_level: "detailed".into(),
                script_beat: "Statistical significance".into(),
                width: 1360,
                height: 720,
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
                title: "Qwirkle vs Tempo Trap".into(),
                description: "Floating dual bars: Qwirkles rise +47% while wins crash -97%.".into(),
                detail_level: "medium".into(),
                script_beat: "Counter-intuitive trap".into(),
                width: 1360,
                height: 640,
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
                title: "4P Deadlock Cliff".into(),
                description: "Floating early-stall bars jumping 74% -> 98% at T >= 5.".into(),
                detail_level: "medium".into(),
                script_beat: "Opening deadlock caveat".into(),
                width: 1280,
                height: 620,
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
    let (start_hand, swap_indices, replacement) = swap_synergy_fixture();

    draw_badge_centered(
        pm,
        fonts,
        640.0,
        58.0,
        "BEST MOVE +2  <  T = 4",
        PAL.contradiction,
        PAL.text_primary,
        22.0,
        p_in,
    );

    let cs = 122.0;
    let gap = 24.0;
    let total_w = 6.0 * cs + 5.0 * gap;
    let x0 = (1280.0 - total_w) * 0.5;
    let cy = 278.0;

    let keep_p = ease_out_cubic(seg(t, 1.1, 1.7));
    let out_p = ease_in_out_cubic(seg(t, 3.0, 4.0));
    let in_p = ease_out_cubic(seg(t, 4.5, 5.3));

    if keep_p > 0.01 {
        let kw = 2.0 * cs + gap + 18.0;
        draw_cursor_frame(
            pm,
            x0 - 9.0,
            cy - cs * 0.5 - 9.0,
            kw,
            cs + 18.0,
            PAL.highlight,
            5.0,
            keep_p,
        );
        draw_badge_centered(
            pm,
            fonts,
            x0 + kw * 0.5 - 9.0,
            166.0,
            "KEEP (2x RED)",
            PAL.highlight,
            PAL.ink,
            17.0,
            keep_p,
        );

        let sx = x0 + 2.0 * (cs + gap);
        let sw = 4.0 * cs + 3.0 * gap + 18.0;
        if out_p < 0.95 {
            draw_cursor_frame(
                pm,
                sx - 9.0,
                cy - cs * 0.5 - 9.0,
                sw,
                cs + 18.0,
                PAL.contradiction,
                4.5,
                keep_p * (1.0 - out_p),
            );
            draw_badge_centered(
                pm,
                fonts,
                sx + sw * 0.5 - 9.0,
                166.0,
                &format!("SWAP ({})", swap_indices.len()),
                PAL.contradiction,
                PAL.text_primary,
                17.0,
                keep_p * (1.0 - out_p),
            );
        }
    }

    for (i, &tile) in start_hand.iter().enumerate() {
        let cx = x0 + i as f32 * (cs + gap) + cs * 0.5;
        if !swap_indices.contains(&i) {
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
                spring_pop(seg(t, 0.15 + i as f32 * 0.08, 0.5 + i as f32 * 0.08)),
                0.0,
                1.0,
            );
        } else {
            let dy = out_p * 120.0;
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
            if in_p > 0.01 {
                let rep_pos = swap_indices.iter().position(|&idx| idx == i).unwrap_or(0);
                let ry = lerp(-120.0, 0.0, in_p);
                draw_tile_anim(
                    pm,
                    cx,
                    cy + ry,
                    cs,
                    replacement[rep_pos],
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
}

fn render_exp_design(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let c1 = ease_out_cubic(seg(t, 0.2, 0.7));
    draw_badge_centered(
        pm,
        fonts,
        352.0,
        118.0,
        "SAME SEED",
        PAL.highlight,
        PAL.ink,
        24.0,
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
            190.0 + i as f32 * 108.0,
            258.0,
            92.0,
            tile,
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            spring_pop(seg(t, 0.55 + i as f32 * 0.1, 0.9 + i as f32 * 0.1)),
            0.0,
            c1,
        );
    }

    let c2 = ease_out_cubic(seg(t, 1.8, 2.3));
    draw_badge_centered(
        pm,
        fonts,
        1004.0,
        118.0,
        "SEAT SWAP",
        PAL.propagated,
        PAL.ink,
        24.0,
        c2,
    );

    draw_badge_centered(
        pm,
        fonts,
        856.0,
        224.0,
        "T = 4",
        PAL.highlight,
        PAL.ink,
        22.0,
        c2,
    );
    draw_badge_centered(
        pm,
        fonts,
        1152.0,
        224.0,
        "T = 0",
        PAL.tile_body,
        PAL.text_primary,
        22.0,
        c2,
    );
    draw_arrow(
        pm,
        934.0,
        224.0,
        1072.0,
        224.0,
        PAL.propagated,
        5.0,
        15.0,
        ease_out_cubic(seg(t, 2.3, 2.75)),
        c2,
    );

    let c2b = ease_out_cubic(seg(t, 2.8, 3.3));
    draw_badge_centered(
        pm,
        fonts,
        856.0,
        316.0,
        "T = 0",
        PAL.tile_body,
        PAL.text_primary,
        22.0,
        c2b,
    );
    draw_badge_centered(
        pm,
        fonts,
        1152.0,
        316.0,
        "T = 4",
        PAL.highlight,
        PAL.ink,
        22.0,
        c2b,
    );
    draw_arrow(
        pm,
        1072.0,
        316.0,
        934.0,
        316.0,
        PAL.highlight,
        5.0,
        15.0,
        ease_out_cubic(seg(t, 3.2, 3.65)),
        c2b,
    );

    let c3 = ease_out_cubic(seg(t, 4.1, 4.6));
    draw_badge_centered(
        pm,
        fonts,
        680.0,
        444.0,
        "400 - 800 GAMES / T",
        PAL.colors[3],
        PAL.ink,
        24.0,
        c3,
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
    for i in 0..=y_ticks {
        let f = i as f64 / y_ticks as f64;
        let val = y_min + f * (y_max - y_min);
        let py = y + h - (f as f32) * h;
        draw_outlined_line(pm, x, py, x + w, py, PAL.grid_dot, 1.0, alpha * 0.55);
        draw_outlined_text(
            pm,
            fonts,
            FontKind::MonoBold,
            16.0,
            0.5,
            x - 16.0,
            py + 6.0,
            TextAlign::Right,
            &y_fmt(val),
            PAL.text_primary,
            alpha,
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
            let sw = 14.0f32.min(x + w - cx);
            draw_outlined_line(pm, cx, py, cx + sw, py, PAL.text_primary, 2.5, alpha * 0.9);
            cx += 24.0;
        }
    }

    draw_outlined_line(pm, x, y, x, y + h, PAL.text_primary, 3.0, alpha);
    draw_outlined_line(pm, x, y + h, x + w, y + h, PAL.text_primary, 3.0, alpha);

    let x_min = *x_ticks.first().unwrap_or(&0) as f32;
    let x_max = *x_ticks.last().unwrap_or(&1) as f32;
    for &xt in x_ticks {
        let fx = (xt as f32 - x_min) / (x_max - x_min).max(1.0);
        let px = x + fx * w;
        draw_outlined_text(
            pm,
            fonts,
            FontKind::MonoBold,
            16.0,
            0.4,
            px,
            y + h + 32.0,
            TextAlign::Center,
            &format!("T={xt}"),
            PAL.text_primary,
            alpha,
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
            width: 9.0,
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        let st_col = Stroke {
            width: 4.8,
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        pm.stroke_path(&path, &fill_paint(PAL.ink, alpha), &st_ink, id, None);
        pm.stroke_path(&path, &fill_paint(color, alpha), &st_col, id, None);
    }
    draw_panel(pm, tip.0 - 7.0, tip.1 - 7.0, 14.0, 14.0, color, None, alpha);
}

fn render_winrate_chart(pm: &mut Pixmap, fonts: &FontSet, data: &ExperimentData, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    draw_badge(
        pm,
        fonts,
        114.0,
        34.0,
        "2P WIN RATE",
        PAL.highlight,
        PAL.ink,
        20.0,
        p_in,
    );
    draw_badge(
        pm,
        fonts,
        940.0,
        34.0,
        "AVOID 5-LINE",
        PAL.highlight,
        PAL.ink,
        15.0,
        p_in,
    );
    draw_badge(
        pm,
        fonts,
        1126.0,
        34.0,
        "LEX",
        PAL.propagated,
        PAL.ink,
        15.0,
        p_in,
    );

    let px = 114.0;
    let py = 114.0;
    let pw = 1164.0;
    let ph = 528.0;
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

    let draw_p = ease_in_out_cubic(seg(t, 0.45, 4.1));
    draw_polyline_animated(pm, &lx_pts, PAL.propagated, draw_p, p_in);
    draw_polyline_animated(pm, &av_pts, PAL.highlight, draw_p, p_in);

    let pk = ease_out_cubic(seg(t, 4.3, 4.9));
    if pk > 0.01 && av_pts.len() > 4 {
        let (x4, y4) = av_pts[4];
        draw_cursor_frame(pm, x4 - 13.0, y4 - 13.0, 26.0, 26.0, PAL.highlight, 4.5, pk);
        draw_badge_centered(
            pm,
            fonts,
            x4,
            y4 - 46.0,
            &format!("T=4  {}", fmt_pct_half_up(av_rows[4].win_rate)),
            PAL.highlight,
            PAL.ink,
            18.0,
            pk,
        );
    }

    let cl = ease_out_cubic(seg(t, 5.2, 5.8));
    if cl > 0.01 && av_pts.len() > 8 {
        let (x8, y8) = av_pts[8];
        draw_badge_centered(
            pm,
            fonts,
            x8 - 32.0,
            y8 - 54.0,
            "TEMPO COLLAPSE",
            PAL.contradiction,
            PAL.text_primary,
            16.0,
            cl,
        );
        draw_warning_icon(pm, x8 - 148.0, y8 - 54.0, 36.0, cl);
    }
}

fn render_margin_ci_chart(pm: &mut Pixmap, fonts: &FontSet, data: &ExperimentData, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    draw_badge(
        pm,
        fonts,
        114.0,
        34.0,
        "SCORE MARGIN (95% CI)",
        PAL.colors[3],
        PAL.ink,
        20.0,
        p_in,
    );

    let rows: Vec<&CompRow> = data
        .comp_series(2, "avoid_five_line")
        .into_iter()
        .filter(|r| r.threshold <= 7)
        .collect();
    let px = 114.0;
    let py = 116.0;
    let pw = 1164.0;
    let ph = 524.0;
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
        let ep = ease_out_cubic(seg(t, 0.45 + i as f32 * 0.34, 0.9 + i as f32 * 0.34));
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

        let cur_hi = lerp(cy, y_hi, ep);
        let cur_lo = lerp(cy, y_lo, ep);
        draw_outlined_rect_bar(
            pm,
            cx - 4.0,
            cur_hi,
            8.0,
            (cur_lo - cur_hi).max(2.0),
            col,
            2.0,
            ep,
        );
        for cap_y in [cur_hi, cur_lo] {
            draw_outlined_rect_bar(pm, cx - 16.0, cap_y - 3.5, 32.0, 7.0, col, 2.0, ep);
        }
        draw_panel(pm, cx - 9.0, cy - 9.0, 18.0, 18.0, col, None, ep);
    }

    let c3 = ease_out_cubic(seg(t, 3.9, 4.5));
    if c3 > 0.01 && rows.len() > 3 {
        let cx3 = px + (3.0 / 7.0) * pw;
        draw_badge_centered(
            pm,
            fonts,
            cx3,
            map_y(-5.2),
            "T=3: NOISE",
            PAL.tile_body,
            PAL.text_muted,
            16.0,
            c3,
        );
    }
    let c4 = ease_out_cubic(seg(t, 4.7, 5.3));
    if c4 > 0.01 && rows.len() > 4 {
        let cx4 = px + (4.0 / 7.0) * pw;
        draw_cursor_frame(
            pm,
            cx4 - 26.0,
            map_y(5.8) - 6.0,
            52.0,
            map_y(-0.2) - map_y(5.8) + 12.0,
            PAL.colors[3],
            4.0,
            c4,
        );
        draw_check_icon(pm, cx4 - 162.0, 152.0, 34.0, PAL.colors[3], c4);
        draw_badge_centered(
            pm,
            fonts,
            cx4 + 14.0,
            152.0,
            &format!(
                "T=4: +{:.2} +/- {:.2}",
                rows[4].mean_margin, rows[4].margin_ci95
            ),
            PAL.colors[3],
            PAL.ink,
            17.0,
            c4,
        );
    }
}

fn render_qwirkle_trap(pm: &mut Pixmap, fonts: &FontSet, data: &ExperimentData, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    draw_badge(
        pm,
        fonts,
        114.0,
        34.0,
        "QWIRKLES",
        PAL.highlight,
        PAL.ink,
        17.0,
        p_in,
    );
    draw_badge(
        pm,
        fonts,
        274.0,
        34.0,
        "WIN %",
        PAL.contradiction,
        PAL.text_primary,
        17.0,
        p_in,
    );

    let sel = [0u32, 4, 6, 8, 10];
    let rows = data.comp_series(2, "avoid_five_line");
    let base_y = 496.0;
    let max_bar_h = 330.0;

    for (i, &thr) in sel.iter().enumerate() {
        let Some(r) = rows.iter().find(|x| x.threshold == thr) else {
            continue;
        };
        let bp = ease_out_cubic(seg(t, 0.45 + i as f32 * 0.42, 1.15 + i as f32 * 0.42));
        let gx = 128.0 + i as f32 * 238.0;
        let q_h = ((r.mean_focal_qwirkles / 7.0) as f32) * max_bar_h * bp;
        let w_h = ((r.win_rate * 100.0 / 60.0) as f32) * max_bar_h * bp;

        draw_panel(
            pm,
            gx,
            base_y - q_h,
            76.0,
            q_h.max(3.0),
            PAL.highlight,
            None,
            p_in,
        );
        draw_outlined_text(
            pm,
            fonts,
            FontKind::MonoBold,
            18.0,
            0.4,
            gx + 38.0,
            base_y - q_h - 14.0,
            TextAlign::Center,
            &format!("{:.2}", r.mean_focal_qwirkles),
            PAL.highlight,
            bp,
        );

        draw_panel(
            pm,
            gx + 88.0,
            base_y - w_h,
            76.0,
            w_h.max(3.0),
            PAL.contradiction,
            None,
            p_in,
        );
        draw_outlined_text(
            pm,
            fonts,
            FontKind::MonoBold,
            18.0,
            0.4,
            gx + 126.0,
            base_y - w_h - 14.0,
            TextAlign::Center,
            &fmt_pct_half_up(r.win_rate),
            PAL.text_primary,
            bp,
        );

        draw_outlined_text(
            pm,
            fonts,
            FontKind::DisplayBlack,
            22.0,
            0.6,
            gx + 82.0,
            base_y + 38.0,
            TextAlign::Center,
            &format!("T={thr}"),
            PAL.text_primary,
            p_in,
        );
    }

    draw_outlined_line(
        pm,
        96.0,
        base_y,
        1264.0,
        base_y,
        PAL.text_primary,
        3.0,
        p_in,
    );

    let punch = ease_out_cubic(seg(t, 3.7, 4.3));
    draw_badge_centered(
        pm,
        fonts,
        680.0,
        594.0,
        "+47% QWIRKLES   /   -97% WINS",
        PAL.highlight,
        PAL.ink,
        21.0,
        punch,
    );
}

fn render_deadlock_cliff(pm: &mut Pixmap, fonts: &FontSet, data: &ExperimentData, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    draw_badge(
        pm,
        fonts,
        88.0,
        34.0,
        "4P EARLY STALL %",
        PAL.contradiction,
        PAL.text_primary,
        20.0,
        p_in,
    );

    let rows = data.self_play_series(108);
    let base_y = 516.0;
    let max_h = 360.0;

    for (i, r) in rows.iter().enumerate() {
        let bp = ease_out_cubic(seg(t, 0.4 + i as f32 * 0.2, 0.9 + i as f32 * 0.2));
        let x = 88.0 + i as f32 * 102.0;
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
        draw_outlined_text(
            pm,
            fonts,
            FontKind::MonoBold,
            16.0,
            0.2,
            x + 38.0,
            base_y - h - 12.0,
            TextAlign::Center,
            &format!("{pct:.0}%"),
            PAL.text_primary,
            bp,
        );
        draw_outlined_text(
            pm,
            fonts,
            FontKind::MonoBold,
            17.0,
            0.4,
            x + 38.0,
            base_y + 32.0,
            TextAlign::Center,
            &format!("T={}", r.threshold),
            PAL.text_primary,
            p_in,
        );
    }

    draw_outlined_line(
        pm,
        68.0,
        base_y,
        1212.0,
        base_y,
        PAL.text_primary,
        3.0,
        p_in,
    );

    let c_p = ease_out_cubic(seg(t, 3.4, 4.0));
    draw_warning_icon(pm, 198.0, 224.0, 48.0, c_p);
    draw_badge(
        pm,
        fonts,
        242.0,
        202.0,
        "T >= 5 DEADLOCK",
        PAL.contradiction,
        PAL.text_primary,
        19.0,
        c_p,
    );
    let _ = Rect::from_xywh(0.0, 0.0, 1.0, 1.0);
}
