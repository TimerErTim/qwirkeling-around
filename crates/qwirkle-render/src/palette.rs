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
}
