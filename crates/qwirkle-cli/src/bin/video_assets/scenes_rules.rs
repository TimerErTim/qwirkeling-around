//! Chapter 01: Core Qwirkle rules illustrations (transparent alpha).

use qwirkle_core::{Color, Shape, Tile};
use qwirkle_render::RenderColorMode;
use tiny_skia::{Pixmap, Rect, Transform};

use qwirkle_render::raster::fill_paint;

use crate::canvas::{
    PAL, draw_badge, draw_badge_centered, draw_check_icon, draw_cross_icon, draw_cursor_frame,
    draw_panel, draw_qwirkle_rail, draw_tile_anim,
};
use crate::easing::{
    clamp01, ease_in_out_cubic, ease_out_back, ease_out_cubic, lerp, seg, spring_pop,
};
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
                title: "6x6 Tile Matrix (108 Stones)".into(),
                description: "Wave pop-in of all 36 unique tiles (6 colors x 6 shapes) with x3 = 108 stones count.".into(),
                detail_level: "detailed".into(),
                script_beat: "Intro game pieces on tabletop".into(),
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
                title: "Valid vs Invalid Lines".into(),
                description: "Same color (valid), same shape (valid), and duplicate/mixed line (invalid shake).".into(),
                detail_level: "detailed".into(),
                script_beat: "Explain matching rule".into(),
                width: 1440,
                height: 660,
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
                title: "Max 6 & Qwirkle Bonus (+12)".into(),
                description: "Tiles slam 1..6 triggering double gold Qwirkle rail (+6 bonus = 12), 7th bounces off MAX 6 wall.".into(),
                detail_level: "medium".into(),
                script_beat: "Explain 6-tile limit and Qwirkle bonus".into(),
                width: 1280,
                height: 440,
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
                title: "Cross-Line Scoring (+4 & +3 = 7)".into(),
                description: "Single intersection tile scores both horizontal (4) and vertical (3) lines simultaneously.".into(),
                detail_level: "medium".into(),
                script_beat: "Explain scoring intersections".into(),
                width: 1080,
                height: 840,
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
                title: "Minimal 6-Tile Strip".into(),
                description: "Wordless floating 6-tile accent strip popping in and gently breathing.".into(),
                detail_level: "minimal".into(),
                script_beat: "Ambient B-roll / lower visual anchor".into(),
                width: 960,
                height: 300,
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
    let p_in = ease_out_cubic(seg(t, 0.0, 0.45));
    draw_panel(
        pm,
        110.0,
        38.0,
        1060.0,
        644.0,
        PAL.tile_body,
        Some(PAL.highlight),
        p_in,
    );

    // Header
    let h_a = ease_out_cubic(seg(t, 0.15, 0.55));
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        34.0,
        1.5,
        152.0,
        98.0,
        TextAlign::Left,
        "THE QWIRKLE SET",
        PAL.text_primary,
        h_a,
        None,
        Some((PAL.ink, 3.0, 3.0)),
    );
    draw_badge(
        pm,
        fonts,
        858.0,
        66.0,
        "6 COLORS x 6 SHAPES",
        PAL.highlight,
        PAL.ink,
        16.0,
        h_a,
    );

    // 6x6 tile grid
    let cs = 78.0;
    let gap = 10.0;
    let grid_w = 6.0 * cs + 5.0 * gap;
    let gx0 = 200.0;
    let gy0 = 136.0;

    for (r, &color) in Color::ALL.iter().enumerate() {
        for (c, &shape) in Shape::ALL.iter().enumerate() {
            let delay = 0.25 + (r + c) as f32 * 0.09;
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

    // Right-side summary math cards
    let c1 = ease_out_cubic(seg(t, 2.0, 2.45));
    let x1_off = (1.0 - c1) * 32.0;
    draw_panel(
        pm,
        822.0 + x1_off,
        166.0,
        304.0,
        146.0,
        PAL.bg_base,
        Some(PAL.propagated),
        c1,
    );
    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        15.0,
        1.0,
        848.0 + x1_off,
        214.0,
        TextAlign::Left,
        "UNIQUE TILES",
        PAL.text_muted,
        c1,
        None,
        None,
    );
    let n36 = (ease_out_cubic(seg(t, 2.1, 2.9)) * 36.0).round() as u32;
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        64.0,
        1.0,
        848.0 + x1_off,
        286.0,
        TextAlign::Left,
        &format!("{n36}"),
        PAL.propagated,
        c1,
        None,
        Some((PAL.ink, 3.0, 3.0)),
    );

    let c2 = ease_out_cubic(seg(t, 3.0, 3.45));
    let x2_off = (1.0 - c2) * 32.0;
    draw_panel(
        pm,
        822.0 + x2_off,
        356.0,
        304.0,
        174.0,
        PAL.bg_base,
        Some(PAL.highlight),
        c2,
    );
    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        15.0,
        1.0,
        848.0 + x2_off,
        404.0,
        TextAlign::Left,
        "STANDARD BAG (x3)",
        PAL.text_muted,
        c2,
        None,
        None,
    );
    let n108 = (ease_out_cubic(seg(t, 3.15, 4.1)) * 108.0).round() as u32;
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        64.0,
        1.0,
        848.0 + x2_off,
        476.0,
        TextAlign::Left,
        &format!("{n108}"),
        PAL.highlight,
        c2,
        None,
        Some((PAL.ink, 3.0, 3.0)),
    );
    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        14.0,
        0.8,
        848.0 + x2_off,
        508.0,
        TextAlign::Left,
        "36 x 3 = 108 STONES",
        PAL.text_primary,
        c2,
        None,
        None,
    );

    // Subtle scan highlight sweeping once over row 0 (same color) and col 0 (same shape)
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
            4.5,
            a,
        );
    }
    let col_p = seg(t, 5.0, 5.9);
    if col_p > 0.0 && col_p < 1.0 {
        let a = (col_p * std::f32::consts::PI).sin();
        let grid_h = 6.0 * cs + 5.0 * gap;
        draw_cursor_frame(
            pm,
            gx0 - 6.0,
            gy0 - 6.0,
            cs + 12.0,
            grid_h + 12.0,
            PAL.propagated,
            4.5,
            a,
        );
    }
}

fn render_valid_vs_invalid(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let rows = [
        (
            0.2f32,
            60.0f32,
            "SAME COLOR / ALL DIFFERENT SHAPES",
            true,
            vec![
                Tile::new(Color::Blue, Shape::Circle),
                Tile::new(Color::Blue, Shape::Square),
                Tile::new(Color::Blue, Shape::Diamond),
                Tile::new(Color::Blue, Shape::Clover),
            ],
            "VALID LINE",
            PAL.colors[3],
        ),
        (
            2.1f32,
            258.0f32,
            "SAME SHAPE / ALL DIFFERENT COLORS",
            true,
            vec![
                Tile::new(Color::Red, Shape::FourPointStar),
                Tile::new(Color::Yellow, Shape::FourPointStar),
                Tile::new(Color::Green, Shape::FourPointStar),
                Tile::new(Color::Purple, Shape::FourPointStar),
            ],
            "VALID LINE",
            PAL.colors[3],
        ),
        (
            4.1f32,
            456.0f32,
            "DUPLICATE TILE OR MIXED TRAITS",
            false,
            vec![
                Tile::new(Color::Red, Shape::Square),
                Tile::new(Color::Blue, Shape::Square),
                Tile::new(Color::Red, Shape::Square),
                Tile::new(Color::Blue, Shape::Circle),
            ],
            "INVALID",
            PAL.contradiction,
        ),
    ];

    for (start_t, y, title, valid, tiles, status_txt, accent) in rows {
        let panel_p = ease_out_cubic(seg(t, start_t, start_t + 0.4));
        if panel_p <= 0.005 {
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
        let px = 110.0 + (1.0 - panel_p) * -36.0 + shake;
        draw_panel(
            pm,
            px,
            y,
            1220.0,
            166.0,
            PAL.tile_body,
            Some(accent),
            panel_p,
        );

        fonts.draw_text(
            pm,
            FontKind::MonoBold,
            20.0,
            1.2,
            px + 32.0,
            y + 44.0,
            TextAlign::Left,
            title,
            PAL.text_primary,
            panel_p,
            None,
            None,
        );

        let cs = 84.0;
        let gap = 14.0;
        for (i, &tile) in tiles.iter().enumerate() {
            let tp = seg(
                t,
                start_t + 0.25 + i as f32 * 0.14,
                start_t + 0.58 + i as f32 * 0.14,
            );
            let sc = spring_pop(tp);
            let cx = px + 88.0 + i as f32 * (cs + gap);
            let cy = y + 109.0;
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
                sc,
                0.0,
                clamp01(tp * 3.0),
            );
            if !valid && (i == 0 || i == 2 || i == 3) {
                let err_a = ease_out_cubic(seg(t, start_t + 0.95, start_t + 1.25));
                draw_cursor_frame(
                    pm,
                    cx - cs * 0.5,
                    cy - cs * 0.5,
                    cs,
                    cs,
                    PAL.contradiction,
                    4.0,
                    err_a,
                );
            }
        }

        // Duplicate / conflict connector line on invalid row
        if !valid {
            let err_a = ease_out_cubic(seg(t, start_t + 1.0, start_t + 1.3));
            let c0x = px + 88.0;
            let c2x = px + 88.0 + 2.0 * (cs + gap);
            if err_a > 0.01 {
                if let Some(r) = Rect::from_xywh(c0x, y + 60.0, c2x - c0x, 4.0) {
                    pm.fill_rect(
                        r,
                        &fill_paint(PAL.contradiction, err_a),
                        Transform::identity(),
                        None,
                    );
                }
                draw_badge_centered(
                    pm,
                    fonts,
                    (c0x + c2x) * 0.5,
                    y + 62.0,
                    "DUPLICATE",
                    PAL.contradiction,
                    PAL.text_primary,
                    12.0,
                    err_a,
                );
            }
        }

        let icon_p = seg(t, start_t + 0.95, start_t + 1.3);
        let icon_sc = ease_out_back(icon_p, 1.5);
        if icon_p > 0.01 {
            let ix = px + 1140.0;
            let iy = y + 102.0;
            if valid {
                draw_check_icon(
                    pm,
                    ix,
                    iy,
                    62.0 * icon_sc.max(0.2),
                    accent,
                    clamp01(icon_p * 2.0),
                );
            } else {
                draw_cross_icon(
                    pm,
                    ix,
                    iy,
                    62.0 * icon_sc.max(0.2),
                    accent,
                    clamp01(icon_p * 2.0),
                );
            }
            draw_badge_centered(
                pm,
                fonts,
                px + 972.0,
                y + 102.0,
                status_txt,
                accent,
                if valid { PAL.ink } else { PAL.text_primary },
                18.0,
                clamp01(icon_p * 2.0),
            );
        }
    }
}

fn render_max6_and_qwirkle(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.35));
    draw_panel(
        pm,
        66.0,
        44.0,
        1148.0,
        352.0,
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
        100.0,
        TextAlign::Left,
        "MAX LINE LENGTH: 6",
        PAL.text_primary,
        p_in,
        None,
        Some((PAL.ink, 2.5, 2.5)),
    );

    let line_tiles = [
        Tile::new(Color::Orange, Shape::Circle),
        Tile::new(Color::Orange, Shape::FourPointStar),
        Tile::new(Color::Orange, Shape::Diamond),
        Tile::new(Color::Orange, Shape::Square),
        Tile::new(Color::Orange, Shape::EightPointStar),
        Tile::new(Color::Orange, Shape::Clover),
    ];

    let cs = 112.0;
    let gap = 12.0;
    let x0 = 114.0;
    let cy = 224.0;

    // 6-tile slot guides
    for i in 0..6 {
        let sx = x0 + i as f32 * (cs + gap);
        if let Some(rect) = Rect::from_xywh(sx + 6.0, cy - cs * 0.5 + 6.0, cs - 12.0, cs - 12.0) {
            pm.fill_rect(
                rect,
                &fill_paint(PAL.bg_base, p_in * 0.9),
                Transform::identity(),
                None,
            );
        }
    }

    let mut placed = 0usize;
    for (i, &tile) in line_tiles.iter().enumerate() {
        let st = 0.45 + i as f32 * 0.42;
        let tp = seg(t, st, st + 0.32);
        if tp > 0.0 {
            placed += 1;
        }
        let sc = spring_pop(tp);
        let y_drop = (1.0 - ease_out_cubic(tp)) * -36.0;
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

    // Double gold Qwirkle rail when 6th hits
    let q_p = ease_out_cubic(seg(t, 2.78, 3.25));
    let rail_w = 6.0 * cs + 5.0 * gap + 12.0;
    if q_p > 0.01 {
        let pulse_alpha = 0.85 + 0.15 * ((t - 3.0) * 6.0).sin().max(0.0);
        draw_qwirkle_rail(
            pm,
            x0 - 6.0,
            cy - cs * 0.5 - 6.0,
            rail_w,
            cs + 12.0,
            cs,
            q_p * pulse_alpha,
        );
        draw_badge_centered(
            pm,
            fonts,
            x0 + (rail_w - 12.0) * 0.5,
            cy + cs * 0.5 + 48.0,
            "QWIRKLE!  6 + 6 BONUS = 12 PTS",
            PAL.highlight,
            PAL.ink,
            20.0,
            q_p,
        );
    } else if placed > 0 {
        draw_badge_centered(
            pm,
            fonts,
            x0 + (rail_w - 12.0) * 0.5,
            cy + cs * 0.5 + 48.0,
            &format!("LINE: {placed} / 6   +{placed} PTS"),
            PAL.bg_base,
            PAL.text_primary,
            18.0,
            p_in,
        );
    }

    // Red wall + 7th tile bounce
    let wall_p = ease_out_cubic(seg(t, 3.75, 4.1));
    let wall_x = x0 + 6.0 * (cs + gap) + 4.0;
    if wall_p > 0.01 {
        if let Some(wall) = Rect::from_xywh(wall_x, cy - cs * 0.65, 10.0, cs * 1.3) {
            pm.fill_rect(
                wall,
                &fill_paint(PAL.contradiction, wall_p),
                Transform::identity(),
                None,
            );
        }
        draw_badge_centered(
            pm,
            fonts,
            wall_x + 5.0,
            cy - cs * 0.65 - 24.0,
            "WALL",
            PAL.contradiction,
            PAL.text_primary,
            14.0,
            wall_p,
        );
    }

    let try7_in = seg(t, 4.15, 4.75);
    let try7_bounce = seg(t, 4.75, 5.45);
    if try7_in > 0.0 {
        let tx = if try7_bounce <= 0.0 {
            lerp(1190.0, wall_x + 76.0, ease_out_cubic(try7_in))
        } else {
            lerp(wall_x + 76.0, 1054.0, ease_out_cubic(try7_bounce))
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
            1.0 - ease_in_out_cubic(seg(t, 6.2, 6.8)) * 0.0,
        );
        if try7_bounce > 0.0 {
            draw_cross_icon(
                pm,
                tx,
                cy - 82.0,
                44.0,
                PAL.contradiction,
                ease_out_cubic(seg(t, 4.75, 5.05)),
            );
            draw_badge_centered(
                pm,
                fonts,
                tx,
                cy + cs * 0.5 + 48.0,
                "MAX 6",
                PAL.contradiction,
                PAL.text_primary,
                16.0,
                ease_out_cubic(seg(t, 4.8, 5.15)),
            );
        }
    }
}

fn render_cross_scoring(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    draw_panel(
        pm,
        90.0,
        50.0,
        900.0,
        740.0,
        PAL.tile_body,
        Some(PAL.highlight),
        p_in,
    );

    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        32.0,
        1.2,
        134.0,
        112.0,
        TextAlign::Left,
        "CROSS-LINE SCORING",
        PAL.text_primary,
        p_in,
        None,
        Some((PAL.ink, 3.0, 3.0)),
    );

    let cs = 108.0;
    let gap = 10.0;
    let inter_x = 600.0;
    let inter_y = 468.0;

    // Horizontal existing tiles (3 green shapes)
    let h_tiles = [
        (-3, Tile::new(Color::Green, Shape::Circle)),
        (-2, Tile::new(Color::Green, Shape::Diamond)),
        (-1, Tile::new(Color::Green, Shape::Clover)),
    ];
    for (i, &(dx, tile)) in h_tiles.iter().enumerate() {
        let tp = seg(t, 0.35 + i as f32 * 0.14, 0.72 + i as f32 * 0.14);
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

    // Vertical existing tiles (2 squares)
    let v_tiles = [
        (-2, Tile::new(Color::Red, Shape::Square)),
        (-1, Tile::new(Color::Blue, Shape::Square)),
    ];
    for (i, &(dy, tile)) in v_tiles.iter().enumerate() {
        let tp = seg(t, 0.9 + i as f32 * 0.16, 1.26 + i as f32 * 0.16);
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

    // Empty target slot pulsing before placement
    if t < 2.2 {
        let pulse_a = (0.45 + 0.55 * (t * 6.0).sin().abs()) * ease_out_cubic(seg(t, 1.2, 1.6));
        draw_cursor_frame(
            pm,
            inter_x - cs * 0.5,
            inter_y - cs * 0.5,
            cs,
            cs,
            PAL.highlight,
            4.5,
            pulse_a,
        );
    }

    // Intersection placement: Green Square
    let drop_p = seg(t, 2.0, 2.55);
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
            lerp(1.22, 1.0, ease_out_cubic(drop_p)),
            y_off,
            clamp01(drop_p * 3.0),
        );
    }

    // Horizontal score frame (+4)
    let hp = ease_out_cubic(seg(t, 2.75, 3.25));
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
            5.0,
            hp,
        );
        draw_badge_centered(
            pm,
            fonts,
            hx + hw * 0.5,
            inter_y + cs * 0.5 + 44.0,
            "HORIZONTAL: +4 PTS",
            PAL.colors[3],
            PAL.ink,
            18.0,
            hp,
        );
    }

    // Vertical score frame (+3)
    let vp = ease_out_cubic(seg(t, 3.65, 4.15));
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
            5.0,
            vp,
        );
        draw_badge(
            pm,
            fonts,
            inter_x + cs * 0.5 + 24.0,
            inter_y - cs - 26.0,
            "VERTICAL: +3 PTS",
            PAL.propagated,
            PAL.ink,
            18.0,
            vp,
        );
    }

    // Final total card
    let tp = ease_out_cubic(seg(t, 4.65, 5.2));
    if tp > 0.01 {
        draw_panel(
            pm,
            250.0,
            622.0,
            580.0,
            118.0,
            PAL.bg_base,
            Some(PAL.highlight),
            tp,
        );
        fonts.draw_text(
            pm,
            FontKind::DisplayBlack,
            42.0,
            1.5,
            540.0,
            702.0,
            TextAlign::Center,
            "4 + 3 = 7 POINTS",
            PAL.highlight,
            tp,
            None,
            Some((PAL.ink, 3.0, 3.0)),
        );
    }
}

fn render_minimal_icons_pop(pm: &mut Pixmap, _fonts: &FontSet, t: f32) {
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
    let cy = 150.0;

    for (i, &tile) in tiles.iter().enumerate() {
        let delay = 0.12 + i as f32 * 0.14;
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

    let rail_p = ease_out_cubic(seg(t, 1.35, 1.9));
    if rail_p > 0.01 {
        draw_qwirkle_rail(
            pm,
            x0 - 8.0,
            cy - cs * 0.5 - 14.0,
            total_w + 16.0,
            cs + 28.0,
            cs,
            rail_p * 0.9,
        );
    }
}
