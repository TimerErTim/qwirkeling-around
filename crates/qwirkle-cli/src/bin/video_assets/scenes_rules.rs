//! Chapter 01: Minimal, floating Qwirkle rules illustrations (pure alpha background).

use qwirkle_core::{Color, Shape, Tile};
use qwirkle_render::RenderColorMode;
use tiny_skia::{Pixmap, Rect, Transform};

use qwirkle_render::raster::fill_paint;

use crate::canvas::{
    PAL, draw_badge_centered, draw_check_icon, draw_cross_icon, draw_cursor_frame,
    draw_outlined_text, draw_panel, draw_qwirkle_rail, draw_tile_anim,
};
use crate::easing::{clamp01, ease_out_back, ease_out_cubic, lerp, seg, spring_pop};
use crate::encoder::ClipSpec;
use crate::font::{FontKind, FontSet, TextAlign};

pub enum RuleScene {
    TileMatrix36,
    ValidVsInvalid,
    Max6AndQwirkle,
    CrossScoring,
    MinimalIconsPop,
}

pub fn clips() -> Vec<(ClipSpec, RuleScene)> {
    vec![
        (
            ClipSpec {
                id: "01_tile_matrix_36".into(),
                chapter: "01_rules".into(),
                filename: "01_tile_matrix_36.webm".into(),
                title: "6x6 Tile Matrix (36 / 108)".into(),
                description: "Floating 6x6 matrix of unique tiles with compact 36 / 108 counters."
                    .into(),
                detail_level: "medium".into(),
                script_beat: "Intro game pieces".into(),
                width: 1280,
                height: 720,
                fps: 60,
                duration_secs: 6.5,
                preview_t_frac: 0.78,
            },
            RuleScene::TileMatrix36,
        ),
        (
            ClipSpec {
                id: "02_rule_valid_vs_invalid".into(),
                chapter: "01_rules".into(),
                filename: "02_rule_valid_vs_invalid.webm".into(),
                title: "Valid vs Duplicate Lines".into(),
                description: "Floating same-color, same-shape, and duplicate-tile rows.".into(),
                detail_level: "medium".into(),
                script_beat: "Explain matching rule".into(),
                width: 1280,
                height: 620,
                fps: 60,
                duration_secs: 8.5,
                preview_t_frac: 0.80,
            },
            RuleScene::ValidVsInvalid,
        ),
        (
            ClipSpec {
                id: "03_rule_max6_and_qwirkle".into(),
                chapter: "01_rules".into(),
                filename: "03_rule_max6_and_qwirkle.webm".into(),
                title: "Max 6 & Qwirkle (+12)".into(),
                description: "Floating 1->6 line triggering Qwirkle rail (+12), 7th bounces off."
                    .into(),
                detail_level: "medium".into(),
                script_beat: "Explain 6-tile limit and Qwirkle bonus".into(),
                width: 1280,
                height: 380,
                fps: 60,
                duration_secs: 7.0,
                preview_t_frac: 0.75,
            },
            RuleScene::Max6AndQwirkle,
        ),
        (
            ClipSpec {
                id: "04_rule_cross_scoring".into(),
                chapter: "01_rules".into(),
                filename: "04_rule_cross_scoring.webm".into(),
                title: "Cross Scoring (4 + 3 = 7)".into(),
                description: "Floating intersection tile scoring both axes at once.".into(),
                detail_level: "minimal".into(),
                script_beat: "Explain intersection scoring".into(),
                width: 960,
                height: 760,
                fps: 60,
                duration_secs: 7.5,
                preview_t_frac: 0.78,
            },
            RuleScene::CrossScoring,
        ),
        (
            ClipSpec {
                id: "05_rule_minimal_icons_pop".into(),
                chapter: "01_rules".into(),
                filename: "05_rule_minimal_icons_pop.webm".into(),
                title: "Minimal 6-Tile Accent".into(),
                description: "Wordless floating 6 colors & 6 shapes strip (no Qwirkle rail)."
                    .into(),
                detail_level: "minimal".into(),
                script_beat: "Ambient B-roll accent".into(),
                width: 960,
                height: 260,
                fps: 60,
                duration_secs: 5.0,
                preview_t_frac: 0.65,
            },
            RuleScene::MinimalIconsPop,
        ),
    ]
}

pub fn render(scene: &RuleScene, pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    match scene {
        RuleScene::TileMatrix36 => render_tile_matrix_36(pm, fonts, t),
        RuleScene::ValidVsInvalid => render_valid_vs_invalid(pm, fonts, t),
        RuleScene::Max6AndQwirkle => render_max6_and_qwirkle(pm, fonts, t),
        RuleScene::CrossScoring => render_cross_scoring(pm, fonts, t),
        RuleScene::MinimalIconsPop => render_minimal_icons_pop(pm, fonts, t),
    }
}

fn render_tile_matrix_36(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let cs = 92.0;
    let gap = 12.0;
    let grid_w = 6.0 * cs + 5.0 * gap;
    let grid_h = 6.0 * cs + 5.0 * gap;
    let gx0 = 136.0;
    let gy0 = (720.0 - grid_h) * 0.5;

    for (r, &color) in Color::ALL.iter().enumerate() {
        for (c, &shape) in Shape::ALL.iter().enumerate() {
            let delay = 0.15 + (r + c) as f32 * 0.085;
            let tp = seg(t, delay, delay + 0.34);
            let sc = spring_pop(tp);
            let a = clamp01(tp * 2.5);
            let cx = gx0 + c as f32 * (cs + gap) + cs * 0.5;
            let cy = gy0 + r as f32 * (cs + gap) + cs * 0.5;
            draw_tile_anim(
                pm,
                cx,
                cy,
                cs,
                Tile::new(color, shape),
                RenderColorMode::Qwirkle,
                0,
                None,
                1.0,
                sc,
                (1.0 - ease_out_cubic(tp)) * 18.0,
                a,
            );
        }
    }

    // Two compact floating counters on right
    let c1 = ease_out_cubic(seg(t, 1.8, 2.25));
    let x1_off = (1.0 - c1) * 32.0;
    draw_panel(
        pm,
        828.0 + x1_off,
        158.0,
        304.0,
        166.0,
        PAL.tile_body,
        Some(PAL.propagated),
        c1,
    );
    let n36 = (ease_out_cubic(seg(t, 1.9, 2.7)) * 36.0).round() as u32;
    draw_outlined_text(
        pm,
        fonts,
        FontKind::DisplayBlack,
        74.0,
        1.0,
        980.0 + x1_off,
        256.0,
        TextAlign::Center,
        &format!("{n36}"),
        PAL.propagated,
        c1,
    );
    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        17.0,
        1.2,
        980.0 + x1_off,
        296.0,
        TextAlign::Center,
        "UNIQUE",
        PAL.text_primary,
        c1,
        None,
        None,
    );

    let c2 = ease_out_cubic(seg(t, 2.9, 3.35));
    let x2_off = (1.0 - c2) * 32.0;
    draw_panel(
        pm,
        828.0 + x2_off,
        396.0,
        304.0,
        166.0,
        PAL.tile_body,
        Some(PAL.highlight),
        c2,
    );
    let n108 = (ease_out_cubic(seg(t, 3.05, 4.0)) * 108.0).round() as u32;
    draw_outlined_text(
        pm,
        fonts,
        FontKind::DisplayBlack,
        74.0,
        1.0,
        980.0 + x2_off,
        494.0,
        TextAlign::Center,
        &format!("{n108}"),
        PAL.highlight,
        c2,
    );
    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        17.0,
        1.2,
        980.0 + x2_off,
        534.0,
        TextAlign::Center,
        "x3 IN BAG",
        PAL.text_primary,
        c2,
        None,
        None,
    );

    // Subtle row / column sweep
    let r_p = seg(t, 4.3, 5.2);
    if r_p > 0.0 && r_p < 1.0 {
        let a = (r_p * std::f32::consts::PI).sin();
        draw_cursor_frame(
            pm,
            gx0 - 6.0,
            gy0 - 6.0,
            grid_w + 12.0,
            cs + 12.0,
            PAL.highlight,
            5.0,
            a,
        );
    }
    let col_p = seg(t, 5.0, 5.9);
    if col_p > 0.0 && col_p < 1.0 {
        let a = (col_p * std::f32::consts::PI).sin();
        draw_cursor_frame(
            pm,
            gx0 - 6.0,
            gy0 - 6.0,
            cs + 12.0,
            grid_h + 12.0,
            PAL.propagated,
            5.0,
            a,
        );
    }
}

fn render_valid_vs_invalid(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let rows = [
        (
            0.15f32,
            132.0f32,
            "SAME COLOR",
            true,
            vec![
                Tile::new(Color::Blue, Shape::Circle),
                Tile::new(Color::Blue, Shape::Square),
                Tile::new(Color::Blue, Shape::Diamond),
                Tile::new(Color::Blue, Shape::Clover),
            ],
            PAL.colors[3],
        ),
        (
            2.0f32,
            312.0f32,
            "SAME SHAPE",
            true,
            vec![
                Tile::new(Color::Red, Shape::FourPointStar),
                Tile::new(Color::Yellow, Shape::FourPointStar),
                Tile::new(Color::Green, Shape::FourPointStar),
                Tile::new(Color::Purple, Shape::FourPointStar),
            ],
            PAL.colors[3],
        ),
        (
            3.9f32,
            492.0f32,
            "DUPLICATE",
            false,
            vec![
                Tile::new(Color::Red, Shape::Square),
                Tile::new(Color::Blue, Shape::Square),
                Tile::new(Color::Red, Shape::Square),
                Tile::new(Color::Green, Shape::Square),
            ],
            PAL.contradiction,
        ),
    ];

    let cs = 116.0;
    let gap = 18.0;
    let tiles_x0 = 192.0;

    for (start_t, cy, tag, valid, tiles, accent) in rows {
        let row_p = ease_out_cubic(seg(t, start_t, start_t + 0.35));
        if row_p <= 0.005 {
            continue;
        }
        let shake = if !valid {
            let sp = seg(t, start_t + 1.0, start_t + 1.65);
            if sp > 0.0 && sp < 1.0 {
                (sp * std::f32::consts::PI * 6.0).sin() * (1.0 - sp) * 14.0
            } else {
                0.0
            }
        } else {
            0.0
        };

        for (i, &tile) in tiles.iter().enumerate() {
            let tp = seg(
                t,
                start_t + 0.1 + i as f32 * 0.13,
                start_t + 0.42 + i as f32 * 0.13,
            );
            let cx = tiles_x0 + i as f32 * (cs + gap) + shake;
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
                spring_pop(tp),
                0.0,
                clamp01(tp * 3.0),
            );
            if !valid && (i == 0 || i == 2) {
                let err_a = ease_out_cubic(seg(t, start_t + 0.9, start_t + 1.2));
                draw_cursor_frame(
                    pm,
                    cx - cs * 0.5 - 3.0,
                    cy - cs * 0.5 - 3.0,
                    cs + 6.0,
                    cs + 6.0,
                    PAL.contradiction,
                    5.0,
                    err_a,
                );
            }
        }

        if !valid {
            let err_a = ease_out_cubic(seg(t, start_t + 0.95, start_t + 1.25));
            let c0x = tiles_x0 + shake;
            let c2x = tiles_x0 + 2.0 * (cs + gap) + shake;
            if err_a > 0.01
                && let Some(r) = Rect::from_xywh(c0x, cy - cs * 0.5 - 16.0, c2x - c0x, 5.0)
            {
                pm.fill_rect(
                    r,
                    &fill_paint(PAL.contradiction, err_a),
                    Transform::identity(),
                    None,
                );
            }
        }

        let icon_p = seg(t, start_t + 0.9, start_t + 1.25);
        let icon_sc = ease_out_back(icon_p, 1.5);
        if icon_p > 0.01 {
            draw_badge_centered(
                pm,
                fonts,
                848.0,
                cy,
                tag,
                accent,
                if valid { PAL.ink } else { PAL.text_primary },
                22.0,
                clamp01(icon_p * 2.0),
            );
            if valid {
                draw_check_icon(
                    pm,
                    1086.0,
                    cy,
                    70.0 * icon_sc.max(0.2),
                    accent,
                    clamp01(icon_p * 2.0),
                );
            } else {
                draw_cross_icon(
                    pm,
                    1086.0,
                    cy,
                    70.0 * icon_sc.max(0.2),
                    accent,
                    clamp01(icon_p * 2.0),
                );
            }
        }
    }
}

fn render_max6_and_qwirkle(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let line_tiles = [
        Tile::new(Color::Orange, Shape::Circle),
        Tile::new(Color::Orange, Shape::FourPointStar),
        Tile::new(Color::Orange, Shape::Diamond),
        Tile::new(Color::Orange, Shape::Square),
        Tile::new(Color::Orange, Shape::EightPointStar),
        Tile::new(Color::Orange, Shape::Clover),
    ];

    let cs = 122.0;
    let gap = 14.0;
    let x0 = 124.0;
    let cy = 166.0;

    // Subtle floating slot outlines before tiles slam in
    let p_in = ease_out_cubic(seg(t, 0.0, 0.3));
    for i in 0..6 {
        let sx = x0 + i as f32 * (cs + gap);
        draw_cursor_frame(
            pm,
            sx + 4.0,
            cy - cs * 0.5 + 4.0,
            cs - 8.0,
            cs - 8.0,
            PAL.grid_dot,
            2.0,
            p_in * 0.55,
        );
    }

    let mut placed = 0usize;
    for (i, &tile) in line_tiles.iter().enumerate() {
        let st = 0.35 + i as f32 * 0.42;
        let tp = seg(t, st, st + 0.32);
        if tp > 0.0 {
            placed += 1;
        }
        let sc = spring_pop(tp);
        let y_drop = (1.0 - ease_out_cubic(tp)) * -38.0;
        draw_tile_anim(
            pm,
            x0 + i as f32 * (cs + gap) + cs * 0.5,
            cy,
            cs,
            tile,
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            sc,
            y_drop,
            clamp01(tp * 3.0),
        );
    }

    let q_p = ease_out_cubic(seg(t, 2.68, 3.15));
    let rail_w = 6.0 * cs + 5.0 * gap + 14.0;
    if q_p > 0.01 {
        let pulse_alpha = 0.88 + 0.12 * ((t - 3.0) * 6.0).sin().max(0.0);
        draw_qwirkle_rail(
            pm,
            x0 - 7.0,
            cy - cs * 0.5 - 7.0,
            rail_w,
            cs + 14.0,
            cs,
            q_p * pulse_alpha,
        );
        draw_badge_centered(
            pm,
            fonts,
            x0 + (rail_w - 14.0) * 0.5,
            cy + cs * 0.5 + 58.0,
            "+12 QWIRKLE",
            PAL.highlight,
            PAL.ink,
            24.0,
            q_p,
        );
    } else if placed > 0 {
        draw_badge_centered(
            pm,
            fonts,
            x0 + (rail_w - 14.0) * 0.5,
            cy + cs * 0.5 + 58.0,
            &format!("{placed} / 6"),
            PAL.tile_body,
            PAL.text_primary,
            22.0,
            p_in,
        );
    }

    // Red barrier bar + 7th tile bounce
    let wall_p = ease_out_cubic(seg(t, 3.65, 4.0));
    let wall_x = x0 + 6.0 * (cs + gap) + 8.0;
    if wall_p > 0.01
        && let Some(wall) = Rect::from_xywh(wall_x, cy - cs * 0.68, 12.0, cs * 1.36)
    {
        pm.fill_rect(
            wall,
            &fill_paint(PAL.contradiction, wall_p),
            Transform::identity(),
            None,
        );
    }

    let try7_in = seg(t, 4.05, 4.65);
    let try7_bounce = seg(t, 4.65, 5.35);
    if try7_in > 0.0 {
        let tx = if try7_bounce <= 0.0 {
            lerp(1230.0, wall_x + 82.0, ease_out_cubic(try7_in))
        } else {
            lerp(wall_x + 82.0, 1084.0, ease_out_cubic(try7_bounce))
        };
        draw_tile_anim(
            pm,
            tx,
            cy,
            cs,
            Tile::new(Color::Orange, Shape::Circle),
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            0.94,
            0.0,
            1.0,
        );
        if try7_bounce > 0.0 {
            let bp = ease_out_cubic(seg(t, 4.65, 4.95));
            draw_cross_icon(pm, tx, cy - 86.0, 48.0, PAL.contradiction, bp);
            draw_badge_centered(
                pm,
                fonts,
                tx,
                cy + cs * 0.5 + 58.0,
                "MAX 6",
                PAL.contradiction,
                PAL.text_primary,
                20.0,
                bp,
            );
        }
    }
}

fn render_cross_scoring(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let cs = 126.0;
    let gap = 12.0;
    let inter_x = 590.0;
    let inter_y = 434.0;

    let h_tiles = [
        (-3, Tile::new(Color::Green, Shape::Circle)),
        (-2, Tile::new(Color::Green, Shape::Diamond)),
        (-1, Tile::new(Color::Green, Shape::Clover)),
    ];
    for (i, &(dx, tile)) in h_tiles.iter().enumerate() {
        let tp = seg(t, 0.25 + i as f32 * 0.14, 0.62 + i as f32 * 0.14);
        draw_tile_anim(
            pm,
            inter_x + dx as f32 * (cs + gap),
            inter_y,
            cs,
            tile,
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            spring_pop(tp),
            0.0,
            clamp01(tp * 3.0),
        );
    }

    let v_tiles = [
        (-2, Tile::new(Color::Red, Shape::Square)),
        (-1, Tile::new(Color::Blue, Shape::Square)),
    ];
    for (i, &(dy, tile)) in v_tiles.iter().enumerate() {
        let tp = seg(t, 0.8 + i as f32 * 0.16, 1.16 + i as f32 * 0.16);
        draw_tile_anim(
            pm,
            inter_x,
            inter_y + dy as f32 * (cs + gap),
            cs,
            tile,
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            spring_pop(tp),
            0.0,
            clamp01(tp * 3.0),
        );
    }

    if t < 2.1 {
        let pulse_a = (0.45 + 0.55 * (t * 6.0).sin().abs()) * ease_out_cubic(seg(t, 1.1, 1.5));
        draw_cursor_frame(
            pm,
            inter_x - cs * 0.5,
            inter_y - cs * 0.5,
            cs,
            cs,
            PAL.highlight,
            5.0,
            pulse_a,
        );
    }

    let drop_p = seg(t, 1.9, 2.45);
    if drop_p > 0.0 {
        let y_off = (1.0 - ease_out_back(drop_p, 1.0)) * -120.0;
        draw_tile_anim(
            pm,
            inter_x,
            inter_y,
            cs,
            Tile::new(Color::Green, Shape::Square),
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            lerp(1.2, 1.0, ease_out_cubic(drop_p)),
            y_off,
            clamp01(drop_p * 3.0),
        );
    }

    let hp = ease_out_cubic(seg(t, 2.65, 3.15));
    if hp > 0.01 {
        let hx = inter_x - 3.0 * (cs + gap) - cs * 0.5 - 8.0;
        let hw = 4.0 * cs + 3.0 * gap + 16.0;
        draw_cursor_frame(
            pm,
            hx,
            inter_y - cs * 0.5 - 8.0,
            hw,
            cs + 16.0,
            PAL.colors[3],
            5.5,
            hp,
        );
        draw_badge_centered(
            pm,
            fonts,
            hx + hw * 0.5,
            inter_y + cs * 0.5 + 48.0,
            "+4",
            PAL.colors[3],
            PAL.ink,
            26.0,
            hp,
        );
    }

    let vp = ease_out_cubic(seg(t, 3.55, 4.05));
    if vp > 0.01 {
        let vy = inter_y - 2.0 * (cs + gap) - cs * 0.5 - 8.0;
        let vh = 3.0 * cs + 2.0 * gap + 16.0;
        draw_cursor_frame(
            pm,
            inter_x - cs * 0.5 - 8.0,
            vy,
            cs + 16.0,
            vh,
            PAL.propagated,
            5.5,
            vp,
        );
        draw_badge_centered(
            pm,
            fonts,
            inter_x + cs * 0.5 + 68.0,
            vy + vh * 0.5 - 12.0,
            "+3",
            PAL.propagated,
            PAL.ink,
            26.0,
            vp,
        );
    }

    let tp = ease_out_cubic(seg(t, 4.55, 5.1));
    if tp > 0.01 {
        draw_badge_centered(
            pm,
            fonts,
            480.0,
            664.0,
            "4 + 3 = 7",
            PAL.highlight,
            PAL.ink,
            42.0,
            tp,
        );
    }
}

fn render_minimal_icons_pop(pm: &mut Pixmap, _fonts: &FontSet, t: f32) {
    // Wordless floating showcase of all 6 colors & 6 shapes (no illegal Qwirkle rail!).
    let tiles = [
        Tile::new(Color::Red, Shape::Circle),
        Tile::new(Color::Orange, Shape::FourPointStar),
        Tile::new(Color::Yellow, Shape::Diamond),
        Tile::new(Color::Green, Shape::Square),
        Tile::new(Color::Blue, Shape::EightPointStar),
        Tile::new(Color::Purple, Shape::Clover),
    ];
    let cs = 128.0;
    let gap = 16.0;
    let total_w = 6.0 * cs + 5.0 * gap;
    let x0 = (960.0 - total_w) * 0.5;
    let cy = 130.0;

    for (i, &tile) in tiles.iter().enumerate() {
        let delay = 0.1 + i as f32 * 0.14;
        let tp = seg(t, delay, delay + 0.4);
        let sc = spring_pop(tp) * (1.0 + 0.03 * ((t * 2.5) + i as f32 * 0.7).sin());
        let bob = ((t * 2.2) + i as f32 * 0.65).sin() * 7.0 * ease_out_cubic(tp);
        draw_tile_anim(
            pm,
            x0 + i as f32 * (cs + gap) + cs * 0.5,
            cy + bob,
            cs,
            tile,
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            sc,
            0.0,
            clamp01(tp * 2.5),
        );
    }
}
