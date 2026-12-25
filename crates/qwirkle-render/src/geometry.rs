//! Shared normalized `[0, 1] x [0, 1]` geometry for all 6 Qwirkle shapes
//! so SVG and PNG backends render identical silhouettes.

use std::f32::consts::PI;

use qwirkle_core::Shape;

/// Normalized vector primitive inside a `[0, 1] x [0, 1]` tile interior box.
#[derive(Clone, Debug)]
pub enum ShapeGeometry {
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
    },
    Polygon(Vec<(f32, f32)>),
    Clover {
        center_r: f32,
        lobe_offset: f32,
        lobe_r: f32,
    },
}

/// Returns the canonical normalized geometry for a Qwirkle [`Shape`].
pub fn shape_geometry(shape: Shape) -> ShapeGeometry {
    match shape {
        Shape::Circle => ShapeGeometry::Circle {
            cx: 0.5,
            cy: 0.5,
            r: 0.31,
        },
        Shape::Square => {
            ShapeGeometry::Polygon(vec![(0.22, 0.22), (0.78, 0.22), (0.78, 0.78), (0.22, 0.78)])
        }
        Shape::Diamond => {
            ShapeGeometry::Polygon(vec![(0.50, 0.14), (0.86, 0.50), (0.50, 0.86), (0.14, 0.50)])
        }
        Shape::FourPointStar => star_polygon(4, 0.38, 0.14, -PI / 2.0),
        Shape::EightPointStar => star_polygon(8, 0.37, 0.19, -PI / 2.0),
        Shape::Clover => ShapeGeometry::Clover {
            center_r: 0.14,
            lobe_offset: 0.19,
            lobe_r: 0.145,
        },
    }
}

fn star_polygon(points: usize, outer_r: f32, inner_r: f32, start_angle: f32) -> ShapeGeometry {
    let total = points * 2;
    let mut verts = Vec::with_capacity(total);
    for i in 0..total {
        let angle = start_angle + (i as f32) * (PI / points as f32);
        let r = if i % 2 == 0 { outer_r } else { inner_r };
        verts.push((0.5 + r * angle.cos(), 0.5 + r * angle.sin()));
    }
    ShapeGeometry::Polygon(verts)
}

/// Returns the 4 lobe center positions for [`Shape::Clover`].
pub fn clover_lobes(lobe_offset: f32) -> [(f32, f32); 4] {
    [
        (0.5, 0.5 - lobe_offset),
        (0.5 + lobe_offset, 0.5),
        (0.5, 0.5 + lobe_offset),
        (0.5 - lobe_offset, 0.5),
    ]
}
