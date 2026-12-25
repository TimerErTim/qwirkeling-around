//! Color themes and palettes for Qwirkle tiles, overlays, and WFC entropy views.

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

    /// Returns dark ink on light fills or crisp ivory on dark fills.
    pub fn contrasting_glyph(self) -> Self {
        let lum = 0.299 * (self.r as f32) + 0.587 * (self.g as f32) + 0.114 * (self.b as f32);
        if lum >= 150.0 {
            Self::new(15, 23, 42)
        } else {
            Self::new(248, 250, 252)
        }
    }
}

/// Visual coloring strategy for rendered tiles.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderColorMode {
    /// Classic dark tile body with vivid Qwirkle shape colors.
    #[default]
    Qwirkle,
    /// Perceptual 5-stop plasma heatmap mapped to `step_index` (warm core → cool periphery).
    AgeHeatmap,
    /// High-contrast territory coloring mapped to `player_id`.
    PlayerTerritory,
    /// Natural biome palette mapped to Qwirkle tile `Color`.
    OrganicBiome,
}

/// Visual theme preset for blog figures and video frames.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

/// Resolved RGB palette for a [`Theme`].
#[derive(Copy, Clone, Debug)]
pub struct Palette {
    pub background: Rgb,
    pub grid_line: Rgb,
    pub empty_cell: Rgb,
    pub tile_body: Rgb,
    pub tile_border: Rgb,
    pub highlight: Rgb,
    pub anchor: Rgb,
    pub entropy_low: Rgb,
    pub entropy_high: Rgb,
    pub age_early: Rgb,
    pub age_late: Rgb,
    pub colors: [Rgb; 6],
}

impl Palette {
    pub const DARK: Self = Self {
        background: Rgb::new(15, 23, 42),   // #0F172A
        grid_line: Rgb::new(30, 41, 59),    // #1E293B
        empty_cell: Rgb::new(20, 30, 50),   // #141E32
        tile_body: Rgb::new(24, 24, 27),    // #18181B
        tile_border: Rgb::new(63, 63, 70),  // #3F3F46
        highlight: Rgb::new(253, 224, 71),  // #FDE047
        anchor: Rgb::new(148, 163, 184),    // #94A3B8
        entropy_low: Rgb::new(30, 58, 138), // #1E3A8A
        entropy_high: Rgb::new(51, 65, 85), // #334155
        age_early: Rgb::new(56, 189, 248),  // #38BDF8
        age_late: Rgb::new(244, 114, 182),  // #F472B6
        colors: [
            Rgb::new(239, 68, 68),   // Red #EF4444
            Rgb::new(249, 115, 22),  // Orange #F97316
            Rgb::new(250, 204, 21),  // Yellow #FACC15
            Rgb::new(34, 197, 94),   // Green #22C55E
            Rgb::new(56, 189, 248),  // Blue #38BDF8
            Rgb::new(192, 132, 252), // Purple #C084FC
        ],
    };

    pub const LIGHT: Self = Self {
        background: Rgb::new(248, 250, 252),   // #F8FAFC
        grid_line: Rgb::new(226, 232, 240),    // #E2E8F0
        empty_cell: Rgb::new(241, 245, 249),   // #F1F5F9
        tile_body: Rgb::new(24, 24, 27),       // #18181B (high-contrast Qwirkle blocks)
        tile_border: Rgb::new(15, 23, 42),     // #0F172A
        highlight: Rgb::new(234, 179, 8),      // #EAB308
        anchor: Rgb::new(100, 116, 139),       // #64748B
        entropy_low: Rgb::new(191, 219, 254),  // #BFDBFE
        entropy_high: Rgb::new(226, 232, 240), // #E2E8F0
        age_early: Rgb::new(2, 132, 199),      // #0284C7
        age_late: Rgb::new(219, 39, 119),      // #DB2777
        colors: [
            Rgb::new(239, 68, 68),   // Red #EF4444
            Rgb::new(249, 115, 22),  // Orange #F97316
            Rgb::new(250, 204, 21),  // Yellow #FACC15
            Rgb::new(34, 197, 94),   // Green #22C55E
            Rgb::new(56, 189, 248),  // Blue #38BDF8
            Rgb::new(192, 132, 252), // Purple #C084FC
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

    /// 5-stop perceptual plasma ramp from `t = 0.0` (early core) to `t = 1.0` (late periphery).
    pub fn age_heatmap_color(t: f32) -> Rgb {
        const STOPS: [Rgb; 5] = [
            Rgb::new(253, 231, 37), // #FDE725
            Rgb::new(249, 142, 9),  // #F98E09
            Rgb::new(204, 71, 120), // #CC4778
            Rgb::new(92, 1, 166),   // #5C01A6
            Rgb::new(30, 27, 75),   // #1E1B4B
        ];
        let scaled = t.clamp(0.0, 1.0) * (STOPS.len() - 1) as f32;
        let idx = (scaled.floor() as usize).min(STOPS.len() - 2);
        let frac = scaled - idx as f32;
        STOPS[idx].lerp(STOPS[idx + 1], frac)
    }

    /// High-contrast territory color for `player_id` (neutral slate for `None`).
    pub const fn player_color(player_id: Option<usize>) -> Rgb {
        const PLAYERS: [Rgb; 12] = [
            Rgb::new(239, 68, 68),   // Red
            Rgb::new(56, 189, 248),  // Sky
            Rgb::new(34, 197, 94),   // Green
            Rgb::new(250, 204, 21),  // Yellow
            Rgb::new(192, 132, 252), // Purple
            Rgb::new(249, 115, 22),  // Orange
            Rgb::new(20, 184, 166),  // Teal
            Rgb::new(244, 114, 182), // Pink
            Rgb::new(163, 230, 53),  // Lime
            Rgb::new(99, 102, 241),  // Indigo
            Rgb::new(251, 146, 60),  // Amber-Orange
            Rgb::new(45, 212, 191),  // Cyan-Teal
        ];
        match player_id {
            Some(id) => PLAYERS[id % PLAYERS.len()],
            None => Rgb::new(100, 116, 139),
        }
    }

    /// Natural organic biome fill mapped to Qwirkle `Color`.
    pub const fn biome_color(color: Color) -> Rgb {
        match color {
            Color::Red => Rgb::new(194, 91, 74),     // #C25B4A terracotta
            Color::Orange => Rgb::new(224, 164, 88), // #E0A458 sandstone
            Color::Yellow => Rgb::new(201, 184, 91), // #C9B85B meadow
            Color::Green => Rgb::new(47, 111, 78),   // #2F6F4E forest
            Color::Blue => Rgb::new(40, 106, 140),   // #286A8C lagoon
            Color::Purple => Rgb::new(107, 91, 142), // #6B5B8E alpine
        }
    }

    /// Resolves `(tile_fill, shape_fill)` for a given [`RenderColorMode`].
    pub fn resolve_tile_colors(
        self,
        mode: RenderColorMode,
        tile_color: Color,
        step_index: usize,
        player_id: Option<usize>,
        max_step: f32,
    ) -> (Rgb, Rgb) {
        match mode {
            RenderColorMode::Qwirkle => (self.tile_body, self.tile_color(tile_color)),
            RenderColorMode::AgeHeatmap => {
                let bg = Self::age_heatmap_color(step_index as f32 / max_step.max(1.0));
                (bg, bg.contrasting_glyph())
            }
            RenderColorMode::PlayerTerritory => {
                let bg = Self::player_color(player_id);
                (bg, bg.contrasting_glyph())
            }
            RenderColorMode::OrganicBiome => {
                let bg = Self::biome_color(tile_color);
                (bg, bg.contrasting_glyph())
            }
        }
    }
}
