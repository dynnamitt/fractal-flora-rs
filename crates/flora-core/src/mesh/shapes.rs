//! The low-poly shapes a plant is made of. Every round shape has [`SIDES`] segments around.

use super::{Mesh, Part, vertex_index};
use std::f32::consts::TAU;

/// Segments around every tube and ball: the low-poly contract.
pub const SIDES: usize = 6;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::tests::{assert_well_formed, face_normal, triangles};
    use crate::mesh::{add, dot, scale};

    /// The centre of a triangle.
    fn centroid(t: [[f32; 3]; 3]) -> [f32; 3] {
        scale(add(add(t[0], t[1]), t[2]), 1.0 / 3.0)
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
