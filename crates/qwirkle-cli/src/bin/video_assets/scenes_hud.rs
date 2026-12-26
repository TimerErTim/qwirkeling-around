//! Chapter 06: Minimal floating section titles, summary card, legal Qwirkle stinger, and outro CTA.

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

/// 100% legal 7-tile mini cluster for the outro card.
pub fn outro_cluster_tiles() -> Vec<(qwirkle_core::Coord, Tile)> {
    use qwirkle_core::Coord;
    vec![
        (Coord::new(0, 0), Tile::new(Color::Red, Shape::Circle)),
        (Coord::new(1, 0), Tile::new(Color::Red, Shape::Square)),
        (Coord::new(2, 0), Tile::new(Color::Red, Shape::Diamond)),
        (Coord::new(1, 1), Tile::new(Color::Blue, Shape::Square)),
        (Coord::new(1, 2), Tile::new(Color::Green, Shape::Square)),
        (Coord::new(0, 2), Tile::new(Color::Yellow, Shape::Square)),
        (Coord::new(2, 2), Tile::new(Color::Purple, Shape::Square)),
    ]
}

/// 100% legal 6-tile Qwirkle line (same shape, 6 distinct colors) for the bonus stinger.
pub fn stinger_qwirkle_tiles() -> [Tile; 6] {
    [
        Tile::new(Color::Red, Shape::FourPointStar),
        Tile::new(Color::Orange, Shape::FourPointStar),
        Tile::new(Color::Yellow, Shape::FourPointStar),
        Tile::new(Color::Green, Shape::FourPointStar),
        Tile::new(Color::Blue, Shape::FourPointStar),
        Tile::new(Color::Purple, Shape::FourPointStar),
    ]
}

pub enum HudScene {
    TitleCard {
        num: &'static str,
        title: &'static str,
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
                title: "Title: 01 The Game".into(),
                description: "Minimal floating section lower-third (no subtitle).".into(),
                detail_level: "minimal".into(),
                script_beat: "Chapter 1 transition".into(),
                width: 1080,
                height: 180,
                fps: 60,
                duration_secs: 4.0,
                preview_t_frac: 0.48,
            },
            HudScene::TitleCard {
                num: "01",
                title: "THE GAME",
                accent: PAL.highlight,
            },
        ),
        (
            ClipSpec {
                id: "02_title_02_the_solver".into(),
                chapter: "06_hud_and_outro".into(),
                filename: "02_title_02_the_solver.webm".into(),
                title: "Title: 02 The Solver".into(),
                description: "Minimal floating section lower-third (no subtitle).".into(),
                detail_level: "minimal".into(),
                script_beat: "Chapter 2 transition".into(),
                width: 1080,
                height: 180,
                fps: 60,
                duration_secs: 4.0,
                preview_t_frac: 0.48,
            },
            HudScene::TitleCard {
                num: "02",
                title: "THE SOLVER",
                accent: PAL.colors[1],
            },
        ),
        (
            ClipSpec {
                id: "03_title_03_wfc".into(),
                chapter: "06_hud_and_outro".into(),
                filename: "03_title_03_wfc.webm".into(),
                title: "Title: 03 WFC".into(),
                description: "Minimal floating section lower-third (no subtitle).".into(),
                detail_level: "minimal".into(),
                script_beat: "Chapter 3 transition".into(),
                width: 1080,
                height: 180,
                fps: 60,
                duration_secs: 4.0,
                preview_t_frac: 0.48,
            },
            HudScene::TitleCard {
                num: "03",
                title: "WAVE FUNCTION COLLAPSE",
                accent: PAL.propagated,
            },
        ),
        (
            ClipSpec {
                id: "04_title_04_swap_math".into(),
                chapter: "06_hud_and_outro".into(),
                filename: "04_title_04_swap_math.webm".into(),
                title: "Title: 04 Swap Strategy".into(),
                description: "Minimal floating section lower-third (no subtitle).".into(),
                detail_level: "minimal".into(),
                script_beat: "Chapter 4 transition".into(),
                width: 1080,
                height: 180,
                fps: 60,
                duration_secs: 4.0,
                preview_t_frac: 0.48,
            },
            HudScene::TitleCard {
                num: "04",
                title: "SWAP STRATEGY",
                accent: PAL.colors[3],
            },
        ),
        (
            ClipSpec {
                id: "05_outro_cta_card".into(),
                chapter: "06_hud_and_outro".into(),
                filename: "05_outro_cta_card.webm".into(),
                title: "Outro: qwirkle.timerertim.eu".into(),
                description: "Floating 7-tile cluster + bold URL block (no wrapper/subtitles)."
                    .into(),
                detail_level: "minimal".into(),
                script_beat: "Outro CTA".into(),
                width: 1440,
                height: 380,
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
                title: "4-Point Summary Strips".into(),
                description: "4 floating number+title strips with zero subtitles.".into(),
                detail_level: "minimal".into(),
                script_beat: "Closing recap".into(),
                width: 1080,
                height: 480,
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
                title: "Qwirkle! +12 Stinger".into(),
                description: "Floating legal 6-star Qwirkle line + badge.".into(),
                detail_level: "minimal".into(),
                script_beat: "Punctuate Qwirkle moment".into(),
                width: 720,
                height: 240,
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
        HudScene::TitleCard { num, title, accent } => {
            render_title_card(pm, fonts, num, title, *accent, t)
        }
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
    accent: qwirkle_render::Rgb,
    t: f32,
) {
    let enter = ease_out_cubic(seg(t, 0.0, 0.42));
    let exit = ease_in_out_cubic(seg(t, 3.45, 3.95));
    let a = enter * (1.0 - exit);
    if a <= 0.005 {
        return;
    }
    let tw = fonts.measure(FontKind::DisplayBlack, 48.0, 1.5, title);
    let card_w = (164.0 + tw + 56.0).min(1000.0);
    let dx = lerp(-64.0, 0.0, enter) + exit * -48.0;
    let x = 36.0 + dx;
    let y = 26.0;
    draw_panel(pm, x, y, card_w, 124.0, PAL.tile_body, Some(accent), a);

    draw_panel(pm, x + 18.0, y + 20.0, 88.0, 88.0, accent, None, a);
    let nbl = fonts.centered_baseline(FontKind::DisplayBlack, 44.0, y + 20.0, 88.0);
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        44.0,
        0.0,
        x + 62.0,
        nbl,
        TextAlign::Center,
        num,
        PAL.ink,
        a,
        None,
        None,
    );

    let tbl = fonts.centered_baseline(FontKind::DisplayBlack, 48.0, y + 8.0, 114.0);
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        48.0,
        1.5,
        x + 132.0,
        tbl,
        TextAlign::Left,
        title,
        PAL.text_primary,
        a,
        None,
        Some((PAL.ink, 3.0, 3.0)),
    );
    let _ = (
        Rect::from_xywh(0.0, 0.0, 1.0, 1.0),
        Transform::identity(),
        fill_paint(accent, 1.0),
    );
}

fn render_outro_cta(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let mini = outro_cluster_tiles();
    let cs = 90.0;
    let gap = 9.0;
    for (i, &(c, tile)) in mini.iter().enumerate() {
        let tp = seg(t, 0.15 + i as f32 * 0.08, 0.5 + i as f32 * 0.08);
        draw_tile_anim(
            pm,
            106.0 + c.x as f32 * (cs + gap),
            92.0 + c.y as f32 * (cs + gap),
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

    draw_badge(
        pm,
        fonts,
        406.0,
        78.0,
        "TRY IT LIVE",
        PAL.propagated,
        PAL.ink,
        18.0,
        ease_out_cubic(seg(t, 0.3, 0.7)),
    );
    let url_p = ease_out_cubic(seg(t, 0.55, 1.05));
    draw_panel(pm, 406.0, 138.0, 976.0, 146.0, PAL.highlight, None, url_p);
    let bl = fonts.centered_baseline(FontKind::DisplayBlack, 64.0, 138.0, 146.0);
    fonts.draw_text(
        pm,
        FontKind::DisplayBlack,
        64.0,
        1.0,
        894.0,
        bl,
        TextAlign::Center,
        "qwirkle.timerertim.eu",
        PAL.ink,
        url_p,
        None,
        None,
    );
}

fn render_takeaway(pm: &mut Pixmap, fonts: &FontSet, t: f32) {
    let rows = [
        (
            0.25,
            "01",
            "SIMPLE RULES -> ORGANIC PATTERNS",
            PAL.highlight,
        ),
        (1.45, "02", "GREEDY SOLVER -> 2,000+ STONES", PAL.colors[1]),
        (2.65, "03", "WFC -> LOCAL CONSTRAINTS", PAL.propagated),
        (3.85, "04", "OPTIMAL SWAP -> T = 3..4", PAL.colors[3]),
    ];

    for (i, &(st, num, title, accent)) in rows.iter().enumerate() {
        let rp = ease_out_cubic(seg(t, st, st + 0.42));
        if rp <= 0.005 {
            continue;
        }
        let ox = (1.0 - rp) * -44.0;
        let ry = 36.0 + i as f32 * 108.0;
        draw_panel(
            pm,
            48.0 + ox,
            ry,
            984.0,
            84.0,
            PAL.tile_body,
            Some(accent),
            rp,
        );
        draw_panel(pm, 66.0 + ox, ry + 15.0, 56.0, 56.0, accent, None, rp);
        let nbl = fonts.centered_baseline(FontKind::DisplayBlack, 28.0, ry + 15.0, 56.0);
        fonts.draw_text(
            pm,
            FontKind::DisplayBlack,
            28.0,
            0.0,
            94.0 + ox,
            nbl,
            TextAlign::Center,
            num,
            PAL.ink,
            rp,
            None,
            None,
        );

        let tbl = fonts.centered_baseline(FontKind::DisplayBlack, 34.0, ry + 6.0, 76.0);
        fonts.draw_text(
            pm,
            FontKind::DisplayBlack,
            34.0,
            1.1,
            148.0 + ox,
            tbl,
            TextAlign::Left,
            title,
            PAL.text_primary,
            rp,
            None,
            Some((PAL.ink, 2.5, 2.5)),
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
    let y_off = (1.0 - pop) * 34.0 + out * -28.0;

    let tiles = stinger_qwirkle_tiles();
    let cs = 92.0;
    let gap = 10.0;
    let total_w = 6.0 * cs + 5.0 * gap;
    let x0 = (720.0 - total_w) * 0.5;
    let ty = 152.0 + y_off;
    for (i, &tile) in tiles.iter().enumerate() {
        let tp = seg(t, 0.06 + i as f32 * 0.045, 0.32 + i as f32 * 0.045);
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
        x0 - 6.0,
        ty - cs * 0.5 - 6.0,
        total_w + 12.0,
        cs + 12.0,
        cs,
        a * ease_out_cubic(seg(t, 0.3, 0.58)),
    );

    draw_badge_centered(
        pm,
        fonts,
        360.0,
        54.0 + y_off,
        "QWIRKLE! +12",
        PAL.highlight,
        PAL.ink,
        28.0,
        a,
    );
}
