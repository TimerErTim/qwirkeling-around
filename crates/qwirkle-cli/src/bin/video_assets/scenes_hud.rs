//! Chapter 06: Section title cards, summary card, Qwirkle stinger, and outro CTA.

use qwirkle_core::{Color, Shape, Tile};
use qwirkle_render::RenderColorMode;
use tiny_skia::{Pixmap, Rect, Transform};

use qwirkle_render::raster::fill_paint;

use crate::canvas::{
    PAL, draw_badge, draw_badge_centered, draw_panel, draw_qwirkle_rail, draw_tile_anim,
};
use crate::easing::{
    clamp01, ease_in_out_cubic, ease_out_back, ease_out_cubic, lerp, seg, spring_pop,
};
use crate::encoder::ClipSpec;
use crate::font::{FontKind, FontSet, TextAlign};

pub enum HudScene {
    TitleCard {
        num: &'static str,
        title: &'static str,
        sub: &'static str,
        accent: qwirkle_render::Rgb,
    },
    OutroCta,
    TakeawaySummary,
    QwirkleStinger,
}

pub fn clips() -> Vec<(ClipSpec, HudScene)> {
    vec![
        (
            ClipSpec {
                id: "01_title_01_the_rules".into(),
                chapter: "06_hud_and_outro".into(),
                filename: "01_title_01_the_rules.webm".into(),
                title: "Section Title: 01 Rules & Pattern".into(),
                description: "Animated section lower-third banner sliding in and cleanly out."
                    .into(),
                detail_level: "minimal".into(),
                script_beat: "Chapter 1 transition".into(),
                width: 1280,
                height: 260,
                fps: 60,
                duration_secs: 4.0,
                preview_t_frac: 0.48,
            },
            HudScene::TitleCard {
                num: "01",
                title: "THE GAME & THE PATTERN",
                sub: "36 UNIQUE TILES  //  6x6 RULES  //  EMERGENT GROWTH",
                accent: PAL.highlight,
            },
        ),
        (
            ClipSpec {
                id: "02_title_02_the_solver".into(),
                chapter: "06_hud_and_outro".into(),
                filename: "02_title_02_the_solver.webm".into(),
                title: "Section Title: 02 The Solver".into(),
                description: "Animated section lower-third banner for the scaled greedy solver."
                    .into(),
                detail_level: "minimal".into(),
                script_beat: "Chapter 2 transition".into(),
                width: 1280,
                height: 260,
                fps: 60,
                duration_secs: 4.0,
                preview_t_frac: 0.48,
            },
            HudScene::TitleCard {
                num: "02",
                title: "SCALING UP: THE SOLVER",
                sub: "ANCHORS  //  BITMASKS  //  2,000+ STONES",
                accent: PAL.colors[1],
            },
        ),
        (
            ClipSpec {
                id: "03_title_03_wfc".into(),
                chapter: "06_hud_and_outro".into(),
                filename: "03_title_03_wfc.webm".into(),
                title: "Section Title: 03 WFC".into(),
                description: "Animated section lower-third banner for Wave Function Collapse."
                    .into(),
                detail_level: "minimal".into(),
                script_beat: "Chapter 3 transition".into(),
                width: 1280,
                height: 260,
                fps: 60,
                duration_secs: 4.0,
                preview_t_frac: 0.48,
            },
            HudScene::TitleCard {
                num: "03",
                title: "WAVE FUNCTION COLLAPSE",
                sub: "37 STATES  //  ENTROPY  //  LOCAL CONSTRAINTS",
                accent: PAL.propagated,
            },
        ),
        (
            ClipSpec {
                id: "04_title_04_swap_math".into(),
                chapter: "06_hud_and_outro".into(),
                filename: "04_title_04_swap_math.webm".into(),
                title: "Section Title: 04 Swap Experiment".into(),
                description: "Animated section lower-third banner for the swap threshold study."
                    .into(),
                detail_level: "minimal".into(),
                script_beat: "Chapter 4 transition".into(),
                width: 1280,
                height: 260,
                fps: 60,
                duration_secs: 4.0,
                preview_t_frac: 0.48,
            },
            HudScene::TitleCard {
                num: "04",
                title: "THE SWAP EXPERIMENT",
                sub: "WHEN SHOULD YOU REDRAW?  //  CRN & 95% CI",
                accent: PAL.colors[3],
            },
        ),
        (
            ClipSpec {
                id: "05_outro_cta_card".into(),
                chapter: "06_hud_and_outro".into(),
                filename: "05_outro_cta_card.webm".into(),
                title: "Outro CTA: qwirkle.timerertim.eu".into(),
                description: "End-screen CTA card with live mini tile cluster and URL banner."
                    .into(),
                detail_level: "detailed".into(),
                script_beat: "Outro play-it-yourself call to action".into(),
                width: 1600,
                height: 520,
                fps: 60,
                duration_secs: 7.5,
                preview_t_frac: 0.72,
            },
            HudScene::OutroCta,
        ),
        (
            ClipSpec {
                id: "06_takeaway_summary_card".into(),
                chapter: "06_hud_and_outro".into(),
                filename: "06_takeaway_summary_card.webm".into(),
                title: "4-Point Summary Card".into(),
                description:
                    "Staggered recap rows covering Rules -> Solver -> WFC -> Swap Threshold.".into(),
                detail_level: "detailed".into(),
                script_beat: "Closing recap before URL".into(),
                width: 1440,
                height: 680,
                fps: 60,
                duration_secs: 9.0,
                preview_t_frac: 0.80,
            },
            HudScene::TakeawaySummary,
        ),
        (
            ClipSpec {
                id: "07_qwirkle_bonus_stinger".into(),
                chapter: "06_hud_and_outro".into(),
                filename: "07_qwirkle_bonus_stinger.webm".into(),
                title: "Qwirkle! +12 PTS Stinger".into(),
                description:
                    "Punchy celebration badge stinger with 6 mini tiles animating in and out."
                        .into(),
                detail_level: "minimal".into(),
                script_beat: "Punctuate any Qwirkle moment".into(),
                width: 760,
                height: 260,
                fps: 60,
                duration_secs: 3.0,
                preview_t_frac: 0.45,
            },
            HudScene::QwirkleStinger,
        ),
    ]
}

pub fn render(scene: &HudScene, pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    match scene {
        HudScene::TitleCard {
            num,
            title,
            sub,
            accent,
        } => render_title_card(pm, fonts, num, title, sub, *accent, t),
        HudScene::OutroCta => render_outro_cta(pm, fonts, t),
        HudScene::TakeawaySummary => render_takeaway(pm, fonts, t),
        HudScene::QwirkleStinger => render_stinger(pm, fonts, t),
    }
}

fn render_title_card(
    pm: &mut Pixmap,
    fonts: &FontSet,
    num: &str,
    title: &str,
    sub: &str,
    accent: qwirkle_render::Rgb,
    t: f32,
) {
    let enter = ease_out_cubic(seg(t, 0.0, 0.45));
    let exit = ease_in_out_cubic(seg(t, 3.45, 3.95));
    let a = enter * (1.0 - exit);
    if a <= 0.005 {
        return;
    }
    let dx = lerp(-80.0, 0.0, enter) + exit * -60.0;
    let x = 44.0 + dx;
    let y = 34.0;
    draw_panel(pm, x, y, 1188.0, 188.0, PAL.tile_body, Some(accent), a);

    // Chapter number block
    draw_panel(pm, x + 28.0, y + 36.0, 118.0, 118.0, accent, None, a);
    let nbl = fonts.centered_baseline(FontKind::DisplayBlack, 58.0, y + 36.0, 118.0);
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        58.0,
        0.0,
        x + 87.0,
        nbl,
        TextAlign::Center,
        num,
        PAL.ink,
        a,
        None,
        None,
    );

    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        50.0,
        1.8,
        x + 178.0,
        y + 102.0,
        TextAlign::Left,
        title,
        PAL.text_primary,
        a,
        None,
        Some((PAL.ink, 3.0, 3.0)),
    );
    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        19.0,
        1.0,
        x + 180.0,
        y + 144.0,
        TextAlign::Left,
        sub,
        accent,
        a,
        None,
        None,
    );

    if let Some(bar) = Rect::from_xywh(
        x + 178.0,
        y + 114.0,
        (960.0 * ease_out_cubic(seg(t, 0.25, 0.85))).max(1.0),
        4.0,
    ) {
        pm.fill_rect(bar, &fill_paint(accent, a), Transform::identity(), None);
    }
}

fn render_outro_cta(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.45));
    draw_panel(
        pm,
        64.0,
        44.0,
        1472.0,
        432.0,
        PAL.tile_body,
        Some(PAL.highlight),
        p_in,
    );

    // Left mini decorative 7-tile valid Qwirkle cluster
    let mini = [
        (0, 0, Tile::new(Color::Red, Shape::Circle)),
        (1, 0, Tile::new(Color::Red, Shape::Square)),
        (2, 0, Tile::new(Color::Red, Shape::Diamond)),
        (1, 1, Tile::new(Color::Blue, Shape::Square)),
        (1, 2, Tile::new(Color::Green, Shape::Square)),
        (0, 2, Tile::new(Color::Yellow, Shape::Square)),
        (2, 2, Tile::new(Color::Purple, Shape::Square)),
    ];
    let cs = 84.0;
    let gap = 8.0;
    for (i, &(gx, gy, tile)) in mini.iter().enumerate() {
        let tp = seg(t, 0.2 + i as f32 * 0.08, 0.55 + i as f32 * 0.08);
        draw_tile_anim(
            pm,
            174.0 + gx as f32 * (cs + gap),
            168.0 + gy as f32 * (cs + gap),
            cs,
            tile,
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            spring_pop(tp),
            0.0,
            clamp01(tp * 2.5),
        );
    }

    // Right CTA text
    draw_badge(
        pm,
        fonts,
        456.0,
        102.0,
        "TRY IT IN YOUR BROWSER",
        PAL.propagated,
        PAL.ink,
        16.0,
        ease_out_cubic(seg(t, 0.35, 0.75)),
    );
    let url_p = ease_out_cubic(seg(t, 0.65, 1.15));
    draw_panel(pm, 456.0, 164.0, 1018.0, 140.0, PAL.highlight, None, url_p);
    let bl = fonts.centered_baseline(FontKind::DisplayBlack, 62.0, 164.0, 140.0);
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        62.0,
        1.0,
        965.0,
        bl,
        TextAlign::Center,
        "qwirkle.timerertim.eu",
        PAL.ink,
        url_p,
        None,
        None,
    );

    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        22.0,
        0.9,
        456.0,
        366.0,
        TextAlign::Left,
        "SOLVER  +  WFC  +  TRACE INSPECTOR  +  EXPORT SVG/PNG",
        PAL.text_primary,
        ease_out_cubic(seg(t, 1.25, 1.75)),
        None,
        None,
    );
    fonts.draw_text(
        pm,
        FontKind::MonoBold,
        17.0,
        0.7,
        456.0,
        408.0,
        TextAlign::Left,
        "RUST -> WEBASSEMBLY  //  100% LOCAL IN BROWSER",
        PAL.text_muted,
        ease_out_cubic(seg(t, 1.55, 2.05)),
        None,
        None,
    );
}

fn render_takeaway(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let p_in = ease_out_cubic(seg(t, 0.0, 0.4));
    draw_panel(
        pm,
        64.0,
        42.0,
        1312.0,
        596.0,
        PAL.tile_body,
        Some(PAL.highlight),
        p_in,
    );
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        32.0,
        1.4,
        104.0,
        104.0,
        TextAlign::Left,
        "WHAT WE LEARNED",
        PAL.text_primary,
        p_in,
        None,
        None,
    );

    let rows = [
        (
            0.5,
            "01",
            "SIMPLE RULES -> ORGANIC PATTERNS",
            "6x6 matching + max 6 lines naturally grow dense clusters & bridges.",
            PAL.highlight,
        ),
        (
            1.8,
            "02",
            "GREEDY SOLVER SCALES FAST",
            "u8 bit-packing + O(1) cross-checks let us simulate 2,000+ stones.",
            PAL.colors[1],
        ),
        (
            3.1,
            "03",
            "WFC DOES IT WITHOUT SCORING",
            "37-state constraint propagation matches organic feel via local rules.",
            PAL.propagated,
        ),
        (
            4.4,
            "04",
            "SWAP AT T = 3..4 (NOT HIGHER)",
            "T=4 wins +2.77 +/- 2.37 pts in 2P; T>=6 chases Qwirkles & dies.",
            PAL.colors[3],
        ),
    ];

    for (i, &(st, num, title, desc, accent)) in rows.iter().enumerate() {
        let rp = ease_out_cubic(seg(t, st, st + 0.45));
        let ox = (1.0 - rp) * -40.0;
        let ry = 138.0 + i as f32 * 116.0;
        draw_panel(
            pm,
            104.0 + ox,
            ry,
            1232.0,
            96.0,
            PAL.bg_base,
            Some(accent),
            rp,
        );
        draw_panel(pm, 124.0 + ox, ry + 20.0, 62.0, 62.0, accent, None, rp);
        let nbl = fonts.centered_baseline(FontKind::DisplayBlack, 28.0, ry + 20.0, 62.0);
        fonts.draw_text(
            pm,
            FontKind::DisplayBlack,
            28.0,
            0.0,
            155.0 + ox,
            nbl,
            TextAlign::Center,
            num,
            PAL.ink,
            rp,
            None,
            None,
        );

        fonts.draw_text(
            pm,
            FontKind::DisplayBlack,
            24.0,
            0.9,
            212.0 + ox,
            ry + 48.0,
            TextAlign::Left,
            title,
            PAL.text_primary,
            rp,
            None,
            None,
        );
        fonts.draw_text(
            pm,
            FontKind::MonoBold,
            16.0,
            0.5,
            212.0 + ox,
            ry + 78.0,
            TextAlign::Left,
            desc,
            PAL.text_muted,
            rp,
            None,
            None,
        );
    }
}

fn render_stinger(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let pop = ease_out_back(seg(t, 0.0, 0.35), 1.6);
    let out = ease_in_out_cubic(seg(t, 2.45, 2.95));
    let a = clamp01(seg(t, 0.0, 0.2)) * (1.0 - out);
    if a <= 0.005 {
        return;
    }
    let y_off = (1.0 - pop) * 40.0 + out * -30.0;
    let bx = 42.0;
    let by = 28.0 + y_off;
    draw_panel(
        pm,
        bx,
        by,
        676.0,
        200.0,
        PAL.tile_body,
        Some(PAL.highlight),
        a,
    );

    // 6 mini tiles
    let tiles = [
        Tile::new(Color::Red, Shape::Circle),
        Tile::new(Color::Orange, Shape::FourPointStar),
        Tile::new(Color::Yellow, Shape::Diamond),
        Tile::new(Color::Green, Shape::Square),
        Tile::new(Color::Blue, Shape::EightPointStar),
        Tile::new(Color::Purple, Shape::Clover),
    ];
    let cs = 68.0;
    let gap = 8.0;
    let x0 = bx + (676.0 - (6.0 * cs + 5.0 * gap)) * 0.5;
    let ty = by + 132.0;
    for (i, &tile) in tiles.iter().enumerate() {
        let tp = seg(t, 0.08 + i as f32 * 0.05, 0.34 + i as f32 * 0.05);
        draw_tile_anim(
            pm,
            x0 + i as f32 * (cs + gap) + cs * 0.5,
            ty,
            cs,
            tile,
            RenderColorMode::Qwirkle,
            0,
            None,
            1.0,
            spring_pop(tp),
            0.0,
            a,
        );
    }
    draw_qwirkle_rail(
        pm,
        x0 - 5.0,
        ty - cs * 0.5 - 5.0,
        6.0 * cs + 5.0 * gap + 10.0,
        cs + 10.0,
        cs,
        a * ease_out_cubic(seg(t, 0.32, 0.6)),
    );

    draw_badge_centered(
        pm,
        fonts,
        bx + 338.0,
        by + 56.0,
        "QWIRKLE!   +12 PTS",
        PAL.highlight,
        PAL.ink,
        24.0,
        a,
    );
}
