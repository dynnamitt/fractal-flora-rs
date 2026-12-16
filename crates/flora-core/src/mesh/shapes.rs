//! The low-poly shapes a plant is made of. Every round shape has [`SIDES`] segments around.

use super::{Mesh, Part, vertex_index};
use super::{add, scale};
use std::f32::consts::{PI, TAU};

/// Segments around every tube and ball: the low-poly contract.
pub const SIDES: usize = 6;
/// Bands of a ball from pole to pole: one ring fewer between them.
pub const BANDS: usize = 4;

/// The unit direction of corner `side` around the Y axis, turning from +X toward +Z.
///
/// - `side`: the corner, `0..SIDES`; it wraps, so `SIDES` is corner 0 again.
///
/// Returns `(cos a, 0, sin a)` for `a = side · 360° / SIDES`.
fn around(side: usize) -> [f32; 3] {
    let angle = TAU * (side % SIDES) as f32 / SIDES as f32;
    [angle.cos(), 0.0, angle.sin()]
}

/// The two triangles of the quad between ring `lower` and ring `upper` at corner `side`, wound
/// so the quad faces out of a Y-axis shape whose corners turn from +X toward +Z.
///
/// - `lower`, `upper`: the index of each ring's corner 0; a ring's corners are consecutive.
/// - `side`: the quad's first corner, `0..SIDES`.
///
/// Returns six indices.
fn quad(lower: u32, upper: u32, side: usize) -> [u32; 6] {
    let [this, next] = [side, (side + 1) % SIDES].map(vertex_index);
    [
        lower + this,
        upper + this,
        lower + next,
        lower + next,
        upper + this,
        upper + next,
    ]
}

/// A tube along +Y from `y = 0`: two rings of [`SIDES`] corners, open at both ends.
///
/// - `radius`: the distance from the axis to each corner.
/// - `height`: the length along +Y.
///
/// Returns 12 vertices with normals pointing straight away from the axis, 12 triangles facing
/// out, every vertex `Part::Stem`.
pub fn tube(radius: f32, height: f32) -> Mesh {
    let rings = [0.0, height];
    let corners = || {
        rings
            .iter()
            .flat_map(|&y| (0..SIDES).map(move |side| (y, around(side))))
    };
    Mesh {
        positions: corners()
            .map(|(y, [x, _, z])| [x * radius, y, z * radius])
            .collect(),
        normals: corners().map(|(_, direction)| direction).collect(),
        parts: vec![Part::Stem; rings.len() * SIDES],
        indices: (0..SIDES)
            .flat_map(|side| quad(0, vertex_index(SIDES), side))
            .collect(),
    }
}

/// A low-poly ball: a pole on top and at the bottom, `BANDS − 1` rings of [`SIDES`] corners
/// between them.
///
/// - `center`: the ball's centre.
/// - `radius`: the distance from the centre to every vertex.
///
/// Returns 20 vertices with normals pointing away from the centre and 36 triangles facing out,
/// none of them without area; every vertex `Part::Stem`.
pub fn ball(center: [f32; 3], radius: f32) -> Mesh {
    let north = [0.0, 1.0, 0.0];
    let south = [0.0, -1.0, 0.0];
    let rings = (1..BANDS).flat_map(|band| {
        let polar = PI * band as f32 / BANDS as f32;
        (0..SIDES).map(move |side| {
            let [x, _, z] = around(side);
            [x * polar.sin(), polar.cos(), z * polar.sin()]
        })
    });
    let normals: Vec<[f32; 3]> = std::iter::once(north)
        .chain(rings)
        .chain(std::iter::once(south))
        .collect();
    let ring = |band: usize| vertex_index(1 + (band - 1) * SIDES);
    let south_pole = vertex_index(normals.len() - 1);
    let caps = (0..SIDES).flat_map(|side| {
        let [this, next] = [side, (side + 1) % SIDES].map(vertex_index);
        let last = ring(BANDS - 1);
        [
            ring(1) + this,
            0,
            ring(1) + next,
            south_pole,
            last + this,
            last + next,
        ]
    });
    let bands = (1..BANDS - 1)
        .flat_map(|band| (0..SIDES).flat_map(move |side| quad(ring(band + 1), ring(band), side)));
    Mesh {
        positions: normals
            .iter()
            .map(|&direction| add(center, scale(direction, radius)))
            .collect(),
        parts: vec![Part::Stem; normals.len()],
        normals,
        indices: caps.chain(bands).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::tests::{assert_well_formed, face_normal, triangles};
    use crate::mesh::{add, dot, scale, sub};

    /// The centre of a triangle.
    fn centroid(t: [[f32; 3]; 3]) -> [f32; 3] {
        scale(add(add(t[0], t[1]), t[2]), 1.0 / 3.0)
    }

    #[test]
    fn ball_sits_on_its_sphere_and_faces_out() {
        let center = [0.0, 5.0, 0.0];
        let mesh = ball(center, 3.0);
        assert_well_formed(&mesh);
        assert_eq!((mesh.positions.len(), mesh.triangle_count()), (20, 36));
        mesh.positions.iter().for_each(|&p| {
            let offset = sub(p, center);
            assert!((dot(offset, offset).sqrt() - 3.0).abs() < 1e-5, "{p:?}");
        });
        triangles(&mesh).for_each(|t| {
            let normal = face_normal(t);
            assert!(dot(normal, normal) > 1e-6, "{t:?} has no area");
            assert!(
                dot(normal, sub(centroid(t), center)) > 0.0,
                "{t:?} faces in"
            );
        });
    }

    #[test]
    fn tube_has_six_sides_and_faces_out() {
        let mesh = tube(2.0, 10.0);
        assert_well_formed(&mesh);
        assert_eq!((mesh.positions.len(), mesh.triangle_count()), (12, 12));
        triangles(&mesh).for_each(|t| {
            let [x, _, z] = centroid(t);
            assert!(dot(face_normal(t), [x, 0.0, z]) > 0.0, "{t:?} faces in");
        });
    }

    #[test]
    fn tube_corners_sit_on_its_radius_and_normals_point_away() {
        let mesh = tube(2.0, 10.0);
        mesh.positions
            .iter()
            .zip(&mesh.normals)
            .for_each(|(&[x, y, z], &normal)| {
                assert!(((x * x + z * z).sqrt() - 2.0).abs() < 1e-5);
                assert!(y == 0.0 || y == 10.0);
                assert_eq!(normal, scale([x, 0.0, z], 0.5));
            });
    }
}
