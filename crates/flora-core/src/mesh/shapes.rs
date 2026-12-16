//! The low-poly shapes a plant is made of. Every round shape has [`SIDES`] segments around.

use super::{Mesh, Part, add, cross, scale, vertex_index};
use std::f32::consts::PI;

/// Segments around every tube and ball: the low-poly contract.
pub const SIDES: usize = 6;
/// Bands of a ball from pole to pole: one ring fewer between them.
pub const BANDS: usize = 4;
/// A leaf's width as a share of its length.
pub const LEAF_WIDTH: f32 = 0.5;
/// √3 / 2: the sine of 60°.
const SIN_60: f32 = 0.866_025_4;
/// The unit direction of each of the [`SIDES`] corners around the Y axis, turning from +X toward
/// +Z in sixths of a turn: `(cos a, 0, sin a)`, written out so no corner costs a sine.
const AROUND: [[f32; 3]; SIDES] = [
    [1.0, 0.0, 0.0],
    [0.5, 0.0, SIN_60],
    [-0.5, 0.0, SIN_60],
    [-1.0, 0.0, 0.0],
    [-0.5, 0.0, -SIN_60],
    [0.5, 0.0, -SIN_60],
];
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

/// Corner `corner` of a closed outline of `count` corners, and the one after it.
///
/// Returns both as indices from the outline's first corner; the last corner's next is corner 0.
fn corner_pair(corner: usize, count: usize) -> [u32; 2] {
    [corner, (corner + 1) % count].map(vertex_index)
}

/// The two triangles of the quad between ring `lower` and ring `upper` at corner `side`, wound
/// so the quad faces out of a Y-axis shape whose corners turn from +X toward +Z.
///
/// - `lower`, `upper`: the index of each ring's corner 0; a ring's corners are consecutive.
/// - `side`: the quad's first corner, `0..SIDES`.
///
/// Returns six indices.
fn quad(lower: u32, upper: u32, side: usize) -> [u32; 6] {
    let [this, next] = corner_pair(side, SIDES);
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
/// - `part`: what every vertex belongs to.
///
/// Returns 12 vertices with normals pointing straight away from the axis, and 12 triangles
/// facing out.
pub fn tube(radius: f32, height: f32, part: Part) -> Mesh {
    let (positions, normals): (Vec<_>, Vec<_>) = [0.0, height]
        .iter()
        .flat_map(|&y| {
            AROUND
                .iter()
                .map(move |&direction @ [x, _, z]| ([x * radius, y, z * radius], direction))
        })
        .unzip();
    Mesh {
        parts: vec![part; positions.len()],
        positions,
        normals,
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
/// - `part`: what every vertex belongs to.
///
/// Returns 20 vertices with normals pointing away from the centre, and 36 triangles facing out,
/// none of them without area.
pub fn ball(center: [f32; 3], radius: f32, part: Part) -> Mesh {
    let rings = (1..BANDS).flat_map(|band| {
        let (sin, cos) = (PI * band as f32 / BANDS as f32).sin_cos();
        AROUND.iter().map(move |&[x, _, z]| [x * sin, cos, z * sin])
    });
    let normals: Vec<[f32; 3]> = std::iter::once([0.0, 1.0, 0.0])
        .chain(rings)
        .chain(std::iter::once([0.0, -1.0, 0.0]))
        .collect();
    let ring = |band: usize| vertex_index(1 + (band - 1) * SIDES);
    let (north_pole, south_pole) = (0, vertex_index(normals.len() - 1));
    let (top, bottom) = (ring(1), ring(BANDS - 1));
    let caps = (0..SIDES).flat_map(|side| {
        let [this, next] = corner_pair(side, SIDES);
        [
            top + this,
            north_pole,
            top + next,
            south_pole,
            bottom + this,
            bottom + next,
        ]
    });
    let bands = (1..BANDS - 1)
        .flat_map(|band| (0..SIDES).flat_map(move |side| quad(ring(band + 1), ring(band), side)));
    Mesh {
        positions: normals
            .iter()
            .map(|&direction| add(center, scale(direction, radius)))
            .collect(),
        parts: vec![part; normals.len()],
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
/// - `part`: what every vertex belongs to.
///
/// Returns 14 vertices and 12 triangles: the front (facing `across × direction`), then the back,
/// the front [`Mesh::flipped`].
pub fn hexa_leaf(
    base: [f32; 3],
    direction: [f32; 3],
    across: [f32; 3],
    length: f32,
    part: Part,
) -> Mesh {
    let half_width = LEAF_WIDTH * length / 2.0;
    let point = |(along, side): (f32, f32)| {
        add(
            add(base, scale(direction, along * length)),
            scale(across, side * half_width),
        )
    };
    let positions: Vec<[f32; 3]> = std::iter::once((LEAF_CENTER, 0.0))
        .chain(LEAF_CORNERS)
        .map(point)
        .collect();
    let front = Mesh {
        normals: vec![cross(across, direction); positions.len()],
        parts: vec![part; positions.len()],
        positions,
        indices: (0..LEAF_CORNERS.len())
            .flat_map(|corner| {
                let [this, next] = corner_pair(corner, LEAF_CORNERS.len());
                [0, this + 1, next + 1]
            })
            .collect(),
    };
    Mesh::concat([front.clone(), front.flipped()])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::tests::{TOLERANCE, assert_close, assert_well_formed, face_normal, triangles};
    use crate::mesh::{dot, sub};

    use crate::mesh::{add, scale};

    /// The centre of a triangle.
    fn centroid(t: [[f32; 3]; 3]) -> [f32; 3] {
        scale(add(add(t[0], t[1]), t[2]), 1.0 / 3.0)
    }

    #[test]
    fn ball_sits_on_its_sphere_and_faces_out() {
        let center = [0.0, 5.0, 0.0];
        let mesh = ball(center, 3.0, Part::Head);
        assert_well_formed(&mesh);
        assert_eq!((mesh.positions.len(), mesh.triangle_count()), (20, 36));
        mesh.positions.iter().for_each(|&p| {
            let offset = sub(p, center);
            assert_close(dot(offset, offset).sqrt(), 3.0);
        });
        triangles(&mesh).for_each(|t| {
            let normal = face_normal(t);
            assert!(dot(normal, normal).sqrt() > TOLERANCE, "{t:?} has no area");
            assert!(
                dot(normal, sub(centroid(t), center)) > 0.0,
                "{t:?} faces in"
            );
        });
    }

    #[test]
    fn hexa_leaf_is_double_sided() {
        let mesh = hexa_leaf([0.0; 3], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 4.0, Part::Leaf);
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
        let mesh = hexa_leaf(
            [1.0, 2.0, 3.0],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0],
            2.0,
            Part::Leaf,
        );
        triangles(&mesh)
            .zip(mesh.indices.chunks_exact(3))
            .for_each(|(corners, t)| {
                let normal = mesh.normals[t[0] as usize];
                assert!(dot(face_normal(corners), normal) > 0.0, "{t:?}");
                assert!(
                    t.iter().all(|&i| mesh.normals[i as usize] == normal),
                    "{t:?}"
                );
            });
    }

    #[test]
    fn every_shape_carries_the_part_it_is_given() {
        assert!(
            tube(1.0, 1.0, Part::Head)
                .parts
                .iter()
                .all(|&p| p == Part::Head)
        );
        assert!(
            ball([0.0; 3], 1.0, Part::Leaf)
                .parts
                .iter()
                .all(|&p| p == Part::Leaf)
        );
    }

    #[test]
    fn the_corner_table_turns_in_sixths() {
        AROUND.iter().enumerate().for_each(|(side, &[x, y, z])| {
            let angle = std::f32::consts::TAU * side as f32 / SIDES as f32;
            assert_close(x, angle.cos());
            assert_close(z, angle.sin());
            assert_eq!(y, 0.0);
        });
    }

    #[test]
    fn tube_has_six_sides_and_faces_out() {
        let mesh = tube(2.0, 10.0, Part::Stem);
        assert_well_formed(&mesh);
        assert_eq!((mesh.positions.len(), mesh.triangle_count()), (12, 12));
        triangles(&mesh).for_each(|t| {
            let [x, _, z] = centroid(t);
            assert!(dot(face_normal(t), [x, 0.0, z]) > 0.0, "{t:?} faces in");
        });
    }

    #[test]
    fn tube_corners_sit_on_its_radius_and_normals_point_away() {
        let mesh = tube(2.0, 10.0, Part::Stem);
        mesh.positions
            .iter()
            .zip(&mesh.normals)
            .for_each(|(&[x, y, z], &normal)| {
                assert_close((x * x + z * z).sqrt(), 2.0);
                assert!(y == 0.0 || y == 10.0);
                assert_eq!(normal, scale([x, 0.0, z], 0.5));
            });
    }
}
