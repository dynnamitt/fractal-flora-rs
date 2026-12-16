//! The low-poly shapes a plant is made of. Every round shape has [`SIDES`] segments around.

use super::{Mesh, Part, vertex_index};
use super::{add, cross, scale};
use std::f32::consts::{PI, TAU};

/// Segments around every tube and ball: the low-poly contract.
pub const SIDES: usize = 6;
/// Bands of a ball from pole to pole: one ring fewer between them.
pub const BANDS: usize = 4;
/// A leaf's width as a share of its length.
pub const LEAF_WIDTH: f32 = 0.5;
/// A hexa leaf's corners, going round its front counter-clockwise from the base:
/// (share of the length along it, share of the half-width across it).
const LEAF_CORNERS: [(f32, f32); 6] = [
    (0.0, 0.0),
    (0.25, 1.0),
    (0.75, 1.0),
    (1.0, 0.0),
    (0.75, -1.0),
    (0.25, -1.0),
];
/// Where a hexa leaf's fan starts, as a share of its length.
const LEAF_CENTER: f32 = 0.5;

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

/// A six-sided leaf seen from both sides: a hexagon from `base` to `base + direction · length`,
/// widest (`LEAF_WIDTH · length`) at ¼ and ¾ of its length, fanned from its centre.
///
/// - `base`: where the leaf starts.
/// - `direction`: the unit direction from base to tip.
/// - `across`: a unit direction perpendicular to `direction`, along the leaf's width.
/// - `length`: from base to tip.
///
/// Returns 14 vertices and 12 triangles: the front (facing `across × direction`) and then the
/// back, the same corners with reversed normals and winding; every vertex `Part::Stem`.
pub fn hexa_leaf(base: [f32; 3], direction: [f32; 3], across: [f32; 3], length: f32) -> Mesh {
    let half_width = LEAF_WIDTH * length / 2.0;
    let point = |along: f32, side: f32| {
        add(
            add(base, scale(direction, along * length)),
            scale(across, side * half_width),
        )
    };
    let outline: Vec<[f32; 3]> = std::iter::once(point(LEAF_CENTER, 0.0))
        .chain(LEAF_CORNERS.iter().map(|&(along, side)| point(along, side)))
        .collect();
    let front = cross(across, direction);
    let vertices = vertex_index(outline.len());
    let fan = |corner: usize| [corner + 1, (corner + 1) % LEAF_CORNERS.len() + 1].map(vertex_index);
    let front_faces = (0..LEAF_CORNERS.len()).flat_map(|corner| {
        let [this, next] = fan(corner);
        [0, this, next]
    });
    let back_faces = (0..LEAF_CORNERS.len()).flat_map(|corner| {
        let [this, next] = fan(corner);
        [vertices, vertices + next, vertices + this]
    });
    Mesh {
        positions: [outline.as_slice(), outline.as_slice()].concat(),
        normals: [
            vec![front; outline.len()],
            vec![scale(front, -1.0); outline.len()],
        ]
        .concat(),
        parts: vec![Part::Stem; 2 * outline.len()],
        indices: front_faces.chain(back_faces).collect(),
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
    fn hexa_leaf_is_double_sided() {
        let mesh = hexa_leaf([0.0; 3], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 4.0);
        assert_well_formed(&mesh);
        assert_eq!((mesh.positions.len(), mesh.triangle_count()), (14, 12));
        let widest = mesh
            .positions
            .iter()
            .map(|p| p[0].abs())
            .fold(0.0, f32::max);
        let tip = mesh.positions.iter().map(|p| p[1]).fold(0.0, f32::max);
        assert_eq!((widest, tip), (1.0, 4.0));
        let (front, back) = mesh.normals.split_at(7);
        assert!(front.iter().all(|&n| n == [0.0, 0.0, 1.0]));
        assert!(back.iter().all(|&n| n == [0.0, 0.0, -1.0]));
    }

    #[test]
    fn each_leaf_face_winds_toward_its_normal() {
        let mesh = hexa_leaf([1.0, 2.0, 3.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0], 2.0);
        mesh.indices.chunks_exact(3).for_each(|t| {
            let corners = [0, 1, 2].map(|c| mesh.positions[t[c] as usize]);
            let normal = mesh.normals[t[0] as usize];
            assert!(dot(face_normal(corners), normal) > 0.0, "{t:?}");
            assert!(
                t.iter().all(|&i| mesh.normals[i as usize] == normal),
                "{t:?}"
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
