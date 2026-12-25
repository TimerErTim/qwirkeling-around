//! Forged Neobrutalist palettes infused with raw fantasy / LOTR tactical-RPG cartography.

use qwirkle_core::Color;
use serde::{Deserialize, Serialize};

/// Simple 8-bit RGB triple.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let ch = |a: u8, b: u8| ((a as f32) + (b as f32 - a as f32) * t).round() as u8;
        Self {
            r: ch(self.r, other.r),
            g: ch(self.g, other.g),
            b: ch(self.b, other.b),
        }
    }

    /// Relative luminance in `0.0..=255.0`.
    pub fn luminance(self) -> f32 {
        0.299 * (self.r as f32) + 0.587 * (self.g as f32) + 0.114 * (self.b as f32)
    }

    /// Returns dark ink on light fills or parchment ivory on dark fills.
    pub fn contrasting_glyph(self) -> Self {
        if self.luminance() >= 150.0 {
            Self::new(9, 8, 7)
        } else {
            Self::new(244, 239, 226)
        }
    }

    /// Softly tinted glyph color + alpha that blends harmoniously with heatmap, biome,
    /// and banner territory fills without harsh sparkle on dense boards.
    pub fn harmonious_glyph(self, mode: RenderColorMode) -> (Self, f32) {
        let alpha = match mode {
            RenderColorMode::Qwirkle => 1.0,
            RenderColorMode::AgeHeatmap => 0.40,
            RenderColorMode::OrganicBiome => 0.50,
            RenderColorMode::PlayerTerritory => 0.65,
        };
        if self.luminance() >= 145.0 {
            (self.lerp(Self::new(9, 8, 7), 0.78), alpha)
        } else {
            (self.lerp(Self::new(244, 239, 226), 0.80), alpha)
        }
    }
}

/// Visual coloring strategy for rendered tiles.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderColorMode {
    /// Forged stone tile body with jewel Qwirkle rune shapes and hard dark relief.
    #[default]
    Qwirkle,
    /// Molten-to-obsidian forge heat ramp mapped to `step_index`.
    AgeHeatmap,
    /// Heraldic medieval faction banners mapped to `player_id`.
    PlayerTerritory,
    /// Middle-earth tactical cartography mapped to Qwirkle tile `Color`.
    OrganicBiome,
}

/// Visual theme preset for blog figures, zine prints, and video frames.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Moria Slate / Forged Iron matte obsidian theme.
    #[default]
    Dark,
    /// Gondor Parchment / Raw Print Zine warm light theme.
    Light,
}

/// Resolved RGB palette for a [`Theme`].
#[derive(Copy, Clone, Debug)]
pub struct Palette {
    pub bg_base: Rgb,
    pub grid_line: Rgb,
    pub grid_dot: Rgb,
    pub tile_body: Rgb,
    pub tile_bevel: Rgb,
    pub ink: Rgb,
    pub shadow: Rgb,
    pub highlight: Rgb,
    pub propagated: Rgb,
    pub qwirkle_rail: Rgb,
    pub qwirkle_rail_inner: Rgb,
    pub anchor: Rgb,
    pub entropy_low: Rgb,
    pub entropy_high: Rgb,
    pub age_early: Rgb,
    pub age_late: Rgb,
    pub text_primary: Rgb,
    pub text_muted: Rgb,
    pub colors: [Rgb; 6],
}

impl Palette {
    pub const DARK: Self = Self {
        bg_base: Rgb::new(20, 19, 18),               // #141312 Moria slate
        grid_line: Rgb::new(38, 35, 31),             // #26231F
        grid_dot: Rgb::new(74, 67, 58),              // #4A433A
        tile_body: Rgb::new(32, 30, 27),             // #201E1B forged stone
        tile_bevel: Rgb::new(58, 53, 46),            // #3A352E chiseled bevel
        ink: Rgb::new(9, 8, 7),                      // #090807 pitch ink
        shadow: Rgb::new(5, 5, 4),                   // #050504 hard shadow
        highlight: Rgb::new(255, 212, 59),           // #FFD43B Ring Gold
        propagated: Rgb::new(34, 211, 238),          // #22D3EE Mithril Cyan
        qwirkle_rail: Rgb::new(255, 212, 59),        // #FFD43B
        qwirkle_rail_inner: Rgb::new(255, 243, 191), // #FFF3BF
        anchor: Rgb::new(214, 199, 169),             // #D6C7A9 parchment bone
        entropy_low: Rgb::new(22, 78, 99),           // #164E63
        entropy_high: Rgb::new(35, 32, 28),          // #23201C
        age_early: Rgb::new(255, 212, 59),           // #FFD43B
        age_late: Rgb::new(240, 62, 62),             // #F03E3E
        text_primary: Rgb::new(244, 239, 226),       // #F4EFE2
        text_muted: Rgb::new(166, 156, 136),         // #A69C88
        colors: [
            Rgb::new(240, 62, 62),  // Red #F03E3E Mordor Ember
            Rgb::new(255, 122, 24), // Orange #FF7A18 Forge Amber
            Rgb::new(255, 212, 59), // Yellow #FFD43B Ring Gold
            Rgb::new(55, 178, 77),  // Green #37B24D Fangorn Emerald
            Rgb::new(51, 154, 240), // Blue #339AF0 Mithril Rune
            Rgb::new(174, 62, 201), // Purple #AE3EC9 Arcane Amethyst
        ],
    };

    pub const LIGHT: Self = Self {
        bg_base: Rgb::new(244, 239, 226),     // #F4EFE2 Gondor parchment
        grid_line: Rgb::new(213, 204, 184),   // #D5CCB8
        grid_dot: Rgb::new(138, 126, 102),    // #8A7E66
        tile_body: Rgb::new(30, 27, 24),      // #1E1B18 inked dark stone
        tile_bevel: Rgb::new(61, 55, 48),     // #3D3730
        ink: Rgb::new(9, 8, 7),               // #090807 pitch ink
        shadow: Rgb::new(9, 8, 7),            // #090807 hard pure-ink shadow
        highlight: Rgb::new(255, 212, 59),    // #FFD43B Ring Gold
        propagated: Rgb::new(8, 145, 178),    // #0891B2
        qwirkle_rail: Rgb::new(255, 212, 59), // #FFD43B
        qwirkle_rail_inner: Rgb::new(255, 243, 191), // #FFF3BF
        anchor: Rgb::new(138, 126, 102),      // #8A7E66
        entropy_low: Rgb::new(165, 243, 252), // #A5F3FC
        entropy_high: Rgb::new(229, 221, 203), // #E5DDCB
        age_early: Rgb::new(247, 103, 7),     // #F76707
        age_late: Rgb::new(166, 30, 77),      // #A61E4D
        text_primary: Rgb::new(13, 12, 11),   // #0D0C0B
        text_muted: Rgb::new(92, 84, 71),     // #5C5447
        colors: [
            Rgb::new(240, 62, 62),  // Red #F03E3E
            Rgb::new(255, 122, 24), // Orange #FF7A18
            Rgb::new(255, 212, 59), // Yellow #FFD43B
            Rgb::new(55, 178, 77),  // Green #37B24D
            Rgb::new(51, 154, 240), // Blue #339AF0
            Rgb::new(174, 62, 201), // Purple #AE3EC9
        ],
    };

    pub const fn for_theme(theme: Theme) -> Self {
        match theme {
            Theme::Dark => Self::DARK,
            Theme::Light => Self::LIGHT,
        }
    }

    pub const fn tile_color(self, color: Color) -> Rgb {
        self.colors[color.as_u8() as usize]
    }

    /// 5-stop forge-heat / ember-strata ramp (`t = 0.0` molten core → `t = 1.0` obsidian edge).
    pub fn age_heatmap_color(t: f32) -> Rgb {
        const STOPS: [Rgb; 5] = [
            Rgb::new(255, 243, 191), // #FFF3BF white-gold spark
            Rgb::new(255, 212, 59),  // #FFD43B ring gold
            Rgb::new(247, 103, 7),   // #F76707 forge ember
            Rgb::new(166, 30, 77),   // #A61E4D crimson slag
            Rgb::new(43, 27, 61),    // #2B1B3D obsidian ash
        ];
        let scaled = t.clamp(0.0, 1.0) * (STOPS.len() - 1) as f32;
        let idx = (scaled.floor() as usize).min(STOPS.len() - 2);
        let frac = scaled - idx as f32;
        STOPS[idx].lerp(STOPS[idx + 1], frac)
    }

    /// 12 bold heraldic faction banner colors indexed by `player_id`.
    pub const fn player_color(player_id: Option<usize>) -> Rgb {
        const PLAYERS: [Rgb; 12] = [
            Rgb::new(240, 62, 62),  // Mordor Crimson
            Rgb::new(51, 154, 240), // Gondor Banner Blue
            Rgb::new(55, 178, 77),  // Fangorn Green
            Rgb::new(255, 212, 59), // Rohan Gold
            Rgb::new(174, 62, 201), // Barad-dur Violet
            Rgb::new(255, 122, 24), // Forge Orange
            Rgb::new(34, 184, 207), // Mithril Teal
            Rgb::new(230, 73, 128), // Ruby Banner
            Rgb::new(148, 216, 45), // Shire Lime
            Rgb::new(92, 124, 250), // Elven Indigo
            Rgb::new(232, 89, 12),  // Burnt Copper
            Rgb::new(18, 184, 134), // Sea Jade
        ];
        match player_id {
            Some(id) => PLAYERS[id % PLAYERS.len()],
            None => Rgb::new(112, 104, 92),
        }
    }

    /// Middle-earth tactical cartography fills mapped to Qwirkle `Color`.
    pub const fn biome_color(color: Color) -> Rgb {
        match color {
            Color::Red => Rgb::new(184, 74, 57),     // #B84A39 volcanic crag
            Color::Orange => Rgb::new(217, 145, 59), // #D9913B Rohan steppe
            Color::Yellow => Rgb::new(199, 182, 76), // #C7B64C Shire meadow
            Color::Green => Rgb::new(43, 107, 70),   // #2B6B46 Fangorn deepwood
            Color::Blue => Rgb::new(31, 100, 138),   // #1F648A Great Sea
            Color::Purple => Rgb::new(108, 86, 130), // #6C5682 Misty Mountains
        }
    }

    /// Resolves `(tile_fill, shape_fill, shape_alpha)` for a given [`RenderColorMode`].
    pub fn resolve_tile_colors(
        self,
        mode: RenderColorMode,
        tile_color: Color,
        step_index: usize,
        player_id: Option<usize>,
        max_step: f32,
    ) -> (Rgb, Rgb, f32) {
        match mode {
            RenderColorMode::Qwirkle => (self.tile_body, self.tile_color(tile_color), 1.0),
            RenderColorMode::AgeHeatmap => {
                let bg = Self::age_heatmap_color(step_index as f32 / max_step.max(1.0));
                let (glyph, alpha) = bg.harmonious_glyph(mode);
                (bg, glyph, alpha)
            }
            RenderColorMode::PlayerTerritory => {
                let bg = Self::player_color(player_id);
                let (glyph, alpha) = bg.harmonious_glyph(mode);
                (bg, glyph, alpha)
            }
            RenderColorMode::OrganicBiome => {
                let bg = Self::biome_color(tile_color);
                let (glyph, alpha) = bg.harmonious_glyph(mode);
                (bg, glyph, alpha)
            }
        }
    }
}
