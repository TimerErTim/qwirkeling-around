//! Compact bit-packed tile model, 37-bit tile masks, and 2D coordinates.

use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// One of the 6 Qwirkle tile colors.
#[repr(u8)]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Color {
    Red = 0,
    Orange = 1,
    Yellow = 2,
    Green = 3,
    Blue = 4,
    Purple = 5,
}

impl Color {
    pub const ALL: [Color; 6] = [
        Color::Red,
        Color::Orange,
        Color::Yellow,
        Color::Green,
        Color::Blue,
        Color::Purple,
    ];

    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Color::Red),
            1 => Some(Color::Orange),
            2 => Some(Color::Yellow),
            3 => Some(Color::Green),
            4 => Some(Color::Blue),
            5 => Some(Color::Purple),
            _ => None,
        }
    }

    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// One of the 6 Qwirkle tile shapes.
#[repr(u8)]
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    Circle = 0,
    FourPointStar = 1,
    Diamond = 2,
    Square = 3,
    EightPointStar = 4,
    Clover = 5,
}

impl Shape {
    pub const ALL: [Shape; 6] = [
        Shape::Circle,
        Shape::FourPointStar,
        Shape::Diamond,
        Shape::Square,
        Shape::EightPointStar,
        Shape::Clover,
    ];

    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Shape::Circle),
            1 => Some(Shape::FourPointStar),
            2 => Some(Shape::Diamond),
            3 => Some(Shape::Square),
            4 => Some(Shape::EightPointStar),
            5 => Some(Shape::Clover),
            _ => None,
        }
    }

    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// Zero-allocation bit-packed tile: `(color << 3) | shape`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Ord, PartialOrd)]
pub struct Tile(pub u8);

#[derive(Serialize, Deserialize)]
struct TileSerde {
    color: Color,
    shape: Shape,
}

impl Serialize for Tile {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        TileSerde {
            color: self.color(),
            shape: self.shape(),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Tile {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let helper = TileSerde::deserialize(deserializer)?;
        Ok(Tile::new(helper.color, helper.shape))
    }
}

const fn build_all_tiles() -> [Tile; 36] {
    let mut out = [Tile(0); 36];
    let mut c = 0u8;
    while c < 6 {
        let mut s = 0u8;
        while s < 6 {
            let idx = (c * 6 + s) as usize;
            out[idx] = Tile((c << 3) | s);
            s += 1;
        }
        c += 1;
    }
    out
}

impl Tile {
    pub const ALL: [Tile; 36] = build_all_tiles();

    pub const fn new(color: Color, shape: Shape) -> Self {
        Self((color.as_u8() << 3) | shape.as_u8())
    }

    pub const fn from_raw(color: u8, shape: u8) -> Option<Self> {
        if color < 6 && shape < 6 {
            Some(Self((color << 3) | shape))
        } else {
            None
        }
    }

    pub const fn from_index(index: u8) -> Option<Self> {
        if index < 36 {
            let color = index / 6;
            let shape = index % 6;
            Some(Self((color << 3) | shape))
        } else {
            None
        }
    }

    pub const fn color_u8(self) -> u8 {
        self.0 >> 3
    }

    pub const fn shape_u8(self) -> u8 {
        self.0 & 0b111
    }

    pub const fn color(self) -> Color {
        match Color::from_u8(self.color_u8()) {
            Some(c) => c,
            None => panic!("invalid tile color bits"),
        }
    }

    pub const fn shape(self) -> Shape {
        match Shape::from_u8(self.shape_u8()) {
            Some(s) => s,
            None => panic!("invalid tile shape bits"),
        }
    }

    pub const fn color_bit(self) -> u8 {
        1u8 << self.color_u8()
    }

    pub const fn shape_bit(self) -> u8 {
        1u8 << self.shape_u8()
    }

    /// Dense index in `0..36` (`color * 6 + shape`) for direct `TileMask` indexing.
    pub const fn index(self) -> u8 {
        self.color_u8() * 6 + self.shape_u8()
    }

    pub const fn bit(self) -> u64 {
        1u64 << self.index()
    }
}

const fn build_same_color() -> [TileMask; 6] {
    let mut out = [TileMask::NONE; 6];
    let mut c = 0u8;
    while c < 6 {
        let mut mask = 0u64;
        let mut s = 0u8;
        while s < 6 {
            mask |= 1u64 << (c * 6 + s);
            s += 1;
        }
        out[c as usize] = TileMask(mask);
        c += 1;
    }
    out
}

const fn build_same_shape() -> [TileMask; 6] {
    let mut out = [TileMask::NONE; 6];
    let mut s = 0u8;
    while s < 6 {
        let mut mask = 0u64;
        let mut c = 0u8;
        while c < 6 {
            mask |= 1u64 << (c * 6 + s);
            c += 1;
        }
        out[s as usize] = TileMask(mask);
        s += 1;
    }
    out
}

const fn build_compatible_with_tile() -> [TileMask; 36] {
    let same_color = build_same_color();
    let same_shape = build_same_shape();
    let mut out = [TileMask::NONE; 36];
    let mut c = 0u8;
    while c < 6 {
        let mut s = 0u8;
        while s < 6 {
            let idx = (c * 6 + s) as usize;
            let self_bit = 1u64 << idx;
            out[idx] = TileMask((same_color[c as usize].0 | same_shape[s as usize].0) & !self_bit);
            s += 1;
        }
        c += 1;
    }
    out
}

/// 37-bit mask over the 36 unique Qwirkle tiles (bits `0..36`) plus `Empty` (bit `36`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default, Serialize, Deserialize)]
pub struct TileMask(pub u64);

impl TileMask {
    pub const EMPTY_BIT: u64 = 1u64 << 36;
    pub const NONE: Self = Self(0);
    pub const ALL_TILES: Self = Self((1u64 << 36) - 1);
    pub const ALL_STATES: Self = Self((1u64 << 37) - 1);
    pub const EMPTY_ONLY: Self = Self(Self::EMPTY_BIT);

    pub const SAME_COLOR: [TileMask; 6] = build_same_color();
    pub const SAME_SHAPE: [TileMask; 6] = build_same_shape();
    pub const COMPATIBLE_WITH_TILE: [TileMask; 36] = build_compatible_with_tile();

    pub const fn from_tile(tile: Tile) -> Self {
        Self(tile.bit())
    }

    pub const fn contains_tile(self, tile: Tile) -> bool {
        (self.0 & tile.bit()) != 0
    }

    pub const fn allows_empty(self) -> bool {
        (self.0 & Self::EMPTY_BIT) != 0
    }

    pub const fn tile_bits(self) -> Self {
        Self(self.0 & Self::ALL_TILES.0)
    }

    pub const fn count_states(self) -> u32 {
        (self.0 & Self::ALL_STATES.0).count_ones()
    }

    pub const fn count_tiles(self) -> u32 {
        self.tile_bits().0.count_ones()
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn is_collapsed(self) -> bool {
        self.0.count_ones() == 1
    }

    pub const fn is_collapsed_empty(self) -> bool {
        self.0 == Self::EMPTY_BIT
    }

    pub const fn single_tile(self) -> Option<Tile> {
        if self.0.count_ones() == 1 && (self.0 & Self::EMPTY_BIT) == 0 {
            let idx = self.0.trailing_zeros() as u8;
            Tile::from_index(idx)
        } else {
            None
        }
    }

    pub fn insert_tile(&mut self, tile: Tile) {
        self.0 |= tile.bit();
    }

    pub fn remove_tile(&mut self, tile: Tile) {
        self.0 &= !tile.bit();
    }

    pub const fn without_empty(self) -> Self {
        Self(self.0 & !Self::EMPTY_BIT)
    }

    pub const fn with_empty(self) -> Self {
        Self(self.0 | Self::EMPTY_BIT)
    }

    pub fn iter_tiles(self) -> impl Iterator<Item = Tile> {
        let mut bits = self.tile_bits().0;
        std::iter::from_fn(move || {
            if bits == 0 {
                None
            } else {
                let idx = bits.trailing_zeros() as u8;
                bits &= bits - 1;
                Tile::from_index(idx)
            }
        })
    }
}

impl BitAnd for TileMask {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for TileMask {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl BitOr for TileMask {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for TileMask {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// Computes the mask of tiles legally appendable to a Qwirkle line containing `tiles`.
///
/// Returns `None` if `tiles` itself violates Qwirkle rules (duplicate tile, length > 6,
/// or ≥2 tiles sharing neither a single color nor a single shape).
pub fn allowed_tiles_for_line(tiles: &[Tile]) -> Option<TileMask> {
    match tiles.len() {
        0 => Some(TileMask::ALL_TILES),
        1 => Some(TileMask::COMPATIBLE_WITH_TILE[tiles[0].index() as usize]),
        2..=6 => {
            let mut color_mask = 0u8;
            let mut shape_mask = 0u8;
            let mut used = 0u64;
            for &tile in tiles {
                let bit = tile.bit();
                if (used & bit) != 0 {
                    return None;
                }
                used |= bit;
                color_mask |= tile.color_bit();
                shape_mask |= tile.shape_bit();
            }
            let single_color = color_mask.count_ones() == 1;
            let single_shape = shape_mask.count_ones() == 1;
            if single_color == single_shape {
                // Either neither is unique (invalid) or both are unique (duplicate, caught above).
                return None;
            }
            if tiles.len() == 6 {
                return Some(TileMask::NONE);
            }
            if single_color {
                let c = tiles[0].color_u8() as usize;
                Some(TileMask(TileMask::SAME_COLOR[c].0 & !used))
            } else {
                let s = tiles[0].shape_u8() as usize;
                Some(TileMask(TileMask::SAME_SHAPE[s].0 & !used))
            }
        }
        _ => None,
    }
}

/// Orthogonal board axis.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    pub const ALL: [Axis; 2] = [Axis::Horizontal, Axis::Vertical];

    pub const fn perpendicular(self) -> Self {
        match self {
            Axis::Horizontal => Axis::Vertical,
            Axis::Vertical => Axis::Horizontal,
        }
    }

    pub const fn delta(self) -> (i32, i32) {
        match self {
            Axis::Horizontal => (1, 0),
            Axis::Vertical => (0, 1),
        }
    }
}

/// Integer coordinate on an unbounded 2D grid.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Ord, PartialOrd, Serialize, Deserialize)]
pub struct Coord {
    pub x: i32,
    pub y: i32,
}

impl Coord {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub const fn offset(self, axis: Axis, delta: i32) -> Self {
        let (dx, dy) = axis.delta();
        Self {
            x: self.x + dx * delta,
            y: self.y + dy * delta,
        }
    }

    pub const fn neighbors4(self) -> [Coord; 4] {
        [
            Self::new(self.x - 1, self.y),
            Self::new(self.x + 1, self.y),
            Self::new(self.x, self.y - 1),
            Self::new(self.x, self.y + 1),
        ]
    }
}

/// Axis-aligned inclusive bounding box over grid coordinates.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub struct Bounds {
    pub min_x: i32,
    pub max_x: i32,
    pub min_y: i32,
    pub max_y: i32,
}

impl Bounds {
    pub const fn single(coord: Coord) -> Self {
        Self {
            min_x: coord.x,
            max_x: coord.x,
            min_y: coord.y,
            max_y: coord.y,
        }
    }

    pub const fn width(self) -> u32 {
        (self.max_x as i64 - self.min_x as i64 + 1) as u32
    }

    pub const fn height(self) -> u32 {
        (self.max_y as i64 - self.min_y as i64 + 1) as u32
    }

    pub const fn area(self) -> u64 {
        self.width() as u64 * self.height() as u64
    }

    pub fn expand(&mut self, coord: Coord) {
        self.min_x = self.min_x.min(coord.x);
        self.max_x = self.max_x.max(coord.x);
        self.min_y = self.min_y.min(coord.y);
        self.max_y = self.max_y.max(coord.y);
    }

    pub const fn union(self, other: Self) -> Self {
        Self {
            min_x: if self.min_x < other.min_x {
                self.min_x
            } else {
                other.min_x
            },
            max_x: if self.max_x > other.max_x {
                self.max_x
            } else {
                other.max_x
            },
            min_y: if self.min_y < other.min_y {
                self.min_y
            } else {
                other.min_y
            },
            max_y: if self.max_y > other.max_y {
                self.max_y
            } else {
                other.max_y
            },
        }
    }

    pub const fn padded(self, margin: i32) -> Self {
        Self {
            min_x: self.min_x - margin,
            max_x: self.max_x + margin,
            min_y: self.min_y - margin,
            max_y: self.max_y + margin,
        }
    }
}

/// A placed tile with provenance metadata for export and visualization.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Serialize, Deserialize)]
pub struct PlacedTile {
    pub coord: Coord,
    pub tile: Tile,
    pub step_index: usize,
    pub player_id: Option<usize>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_bit_packing_roundtrip() {
        let mut seen_indices = [false; 36];
        for (expected_idx, &tile) in Tile::ALL.iter().enumerate() {
            let reconstructed = Tile::new(tile.color(), tile.shape());
            assert_eq!(reconstructed, tile);
            assert_eq!(Tile::from_raw(tile.color_u8(), tile.shape_u8()), Some(tile));
            assert_eq!(Tile::from_index(expected_idx as u8), Some(tile));
            assert_eq!(tile.index() as usize, expected_idx);
            assert!(!seen_indices[expected_idx]);
            seen_indices[expected_idx] = true;
            assert_eq!(TileMask::from_tile(tile).single_tile(), Some(tile));
        }
        assert!(Tile::from_raw(6, 0).is_none());
        assert!(Tile::from_raw(0, 6).is_none());
        assert!(Tile::from_index(36).is_none());
    }

    #[test]
    fn tile_mask_tables_are_consistent() {
        assert_eq!(TileMask::ALL_TILES.count_tiles(), 36);
        assert_eq!(TileMask::ALL_STATES.count_states(), 37);
        assert!(TileMask::ALL_STATES.allows_empty());
        assert!(!TileMask::ALL_TILES.allows_empty());

        for c in 0..6 {
            assert_eq!(TileMask::SAME_COLOR[c].count_tiles(), 6);
            assert_eq!(TileMask::SAME_SHAPE[c].count_tiles(), 6);
        }
        for &tile in &Tile::ALL {
            let compat = TileMask::COMPATIBLE_WITH_TILE[tile.index() as usize];
            assert_eq!(compat.count_tiles(), 10);
            assert!(!compat.contains_tile(tile));
        }
    }

    #[test]
    fn allowed_tiles_for_line_rules() {
        assert_eq!(allowed_tiles_for_line(&[]), Some(TileMask::ALL_TILES));

        let r_circle = Tile::new(Color::Red, Shape::Circle);
        let r_square = Tile::new(Color::Red, Shape::Square);
        let b_circle = Tile::new(Color::Blue, Shape::Circle);
        let b_square = Tile::new(Color::Blue, Shape::Square);

        assert_eq!(
            allowed_tiles_for_line(&[r_circle]),
            Some(TileMask::COMPATIBLE_WITH_TILE[r_circle.index() as usize])
        );

        let same_color = allowed_tiles_for_line(&[r_circle, r_square]).unwrap();
        assert_eq!(same_color.count_tiles(), 4);
        assert!(!same_color.contains_tile(r_circle));
        assert!(!same_color.contains_tile(r_square));
        assert!(same_color.contains_tile(Tile::new(Color::Red, Shape::Diamond)));
        assert!(!same_color.contains_tile(b_circle));

        assert_eq!(allowed_tiles_for_line(&[r_circle, r_circle]), None);
        assert_eq!(allowed_tiles_for_line(&[r_circle, b_square]), None);
        assert_eq!(
            allowed_tiles_for_line(&[r_circle, r_square, b_circle]),
            None
        );

        let full_line: Vec<Tile> = Shape::ALL
            .iter()
            .map(|&s| Tile::new(Color::Green, s))
            .collect();
        assert_eq!(allowed_tiles_for_line(&full_line), Some(TileMask::NONE));

        let mut too_long = full_line;
        too_long.push(Tile::new(Color::Green, Shape::Circle));
        assert_eq!(allowed_tiles_for_line(&too_long), None);
    }
}
