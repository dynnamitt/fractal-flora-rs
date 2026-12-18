//! The low-poly shapes a plant is made of. Every round shape has [`SIDES`] segments around.

use super::{Mesh, Part, vertex_index};
use crate::maths::vector::Vec3;
use std::f64::consts::FRAC_1_SQRT_2;

/// Segments around every tube and ball: the low-poly contract.
pub const SIDES: usize = 6;
/// Bands of a ball from pole to pole: one ring fewer between them.
pub const BANDS: usize = 4;
/// `(sin, cos)` of each ring's angle down from the north pole, a quarter turn per [`BANDS`]:
/// 45°, 90° and 135°, written out so the equator lies exactly level.
const RING_SIN_COS: [(f64, f64); BANDS - 1] = [
    (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
    (1.0, 0.0),
    (FRAC_1_SQRT_2, -FRAC_1_SQRT_2),
];

/// √3 / 2: the sine of 60°.
const SIN_60: f64 = 0.866_025_403_784_438_6;
/// The unit direction of each of the [`SIDES`] corners around the Y axis, turning from +X toward
/// +Z in sixths of a turn: `(cos a, 0, sin a)`, written out so no corner costs a sine.
const AROUND: [Vec3; SIDES] = [
    Vec3::new(1.0, 0.0, 0.0),
    Vec3::new(0.5, 0.0, SIN_60),
    Vec3::new(-0.5, 0.0, SIN_60),
    Vec3::new(-1.0, 0.0, 0.0),
    Vec3::new(-0.5, 0.0, -SIN_60),
    Vec3::new(0.5, 0.0, -SIN_60),
];

/// Corner `side` of a ring and the one after it, as indices from the ring's corner 0; the last
/// corner's next is corner 0.
fn corner_pair(side: usize) -> [u32; 2] {
    [side, (side + 1) % SIDES].map(vertex_index)
}

/// The two triangles of the quad between ring `lower` and ring `upper` at corner `side`, wound
/// so the quad faces out of a Y-axis shape whose corners turn from +X toward +Z.
///
/// - `lower`, `upper`: the index of each ring's corner 0; a ring's corners are consecutive.
/// - `side`: the quad's first corner, `0..SIDES`.
///
/// Returns six indices.
fn quad(lower: u32, upper: u32, side: usize) -> [u32; 6] {
    let [this, next] = corner_pair(side);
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
pub fn tube(radius: f64, height: f64, part: Part) -> Mesh {
    let (positions, normals): (Vec<_>, Vec<_>) = [0.0, height]
        .iter()
        .flat_map(|&y| {
            AROUND.iter().map(move |&direction| {
                let position = Vec3::new(direction.x * radius, y, direction.z * radius);
                (position.to_f32(), direction.to_f32())
            })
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
pub fn ball(center: Vec3, radius: f64, part: Part) -> Mesh {
    let rings = RING_SIN_COS.iter().flat_map(|&(sin, cos)| {
        AROUND
            .iter()
            .map(move |around| Vec3::new(around.x * sin, cos, around.z * sin))
    });
    let directions: Vec<Vec3> = std::iter::once(Vec3::new(0.0, 1.0, 0.0))
        .chain(rings)
        .chain(std::iter::once(Vec3::new(0.0, -1.0, 0.0)))
        .collect();
    let ring = |band: usize| vertex_index(1 + (band - 1) * SIDES);
    let (north_pole, south_pole) = (0, vertex_index(directions.len() - 1));
    let (top, bottom) = (ring(1), ring(BANDS - 1));
    let caps = (0..SIDES).flat_map(|side| {
        let [this, next] = corner_pair(side);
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
        positions: directions
            .iter()
            .map(|&direction| (center + direction * radius).to_f32())
            .collect(),
        normals: directions
            .iter()
            .map(|direction| direction.to_f32())
            .collect(),
        parts: vec![part; directions.len()],
        indices: caps.chain(bands).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maths::portable;
    use crate::mesh::tests::{TOLERANCE, assert_close, assert_well_formed, face_normal, triangles};

    /// The centre of a triangle.
    fn centroid(t: [Vec3; 3]) -> Vec3 {
        t.into_iter().sum::<Vec3>() * (1.0 / 3.0)
    }

    #[test]
    fn ball_sits_on_its_sphere_and_faces_out() {
        let center = Vec3::new(0.0, 5.0, 0.0);
        let mesh = ball(center, 3.0, Part::Head);
        assert_well_formed(&mesh);
        assert_eq!((mesh.positions.len(), mesh.triangle_count()), (20, 36));
        mesh.positions
            .iter()
            .for_each(|&p| assert_close((Vec3::from(p) - center).length(), 3.0));
        triangles(&mesh).for_each(|t| {
            let normal = face_normal(t);
            assert!(normal.length() > TOLERANCE, "{t:?} has no area");
            assert!(normal.dot(centroid(t) - center) > 0.0, "{t:?} faces in");
        });
    }

    #[test]
    fn tube_has_six_sides_and_faces_out() {
        let mesh = tube(2.0, 10.0, Part::Stem);
        assert_well_formed(&mesh);
        assert_eq!((mesh.positions.len(), mesh.triangle_count()), (12, 12));
        triangles(&mesh).for_each(|t| {
            let middle = centroid(t);
            let outward = Vec3::new(middle.x, 0.0, middle.z);
            assert!(face_normal(t).dot(outward) > 0.0, "{t:?} faces in");
        });
    }

    #[test]
    fn tube_corners_sit_on_its_radius_and_normals_point_away() {
        let mesh = tube(2.0, 10.0, Part::Stem);
        mesh.positions
            .iter()
            .zip(&mesh.normals)
            .for_each(|(&[x, y, z], &normal)| {
                assert_close(Vec3::from([x, 0.0, z]).length(), 2.0);
                assert!(y == 0.0 || y == 10.0);
                assert_eq!(normal, [x * 0.5, 0.0, z * 0.5]);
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
            ball(Vec3::default(), 1.0, Part::Stem)
                .parts
                .iter()
                .all(|&p| p == Part::Stem)
        );
    }

    #[test]
    fn the_corner_table_turns_in_sixths() {
        AROUND.iter().enumerate().for_each(|(side, corner)| {
            let angle = std::f64::consts::TAU * side as f64 / SIDES as f64;
            assert_close(corner.x, portable::cos(angle));
            assert_close(corner.z, portable::sin(angle));
            assert_eq!(corner.y, 0.0);
        });
    }

    #[test]
    fn the_ball_s_equator_is_level() {
        let mesh = ball(Vec3::new(0.0, 5.0, 0.0), 3.0, Part::Head);
        let equator = 1 + SIDES * (BANDS / 2 - 1);
        mesh.normals[equator..equator + SIDES]
            .iter()
            .for_each(|n| assert_eq!(n[1], 0.0, "{n:?}"));
    }

    #[test]
    fn the_ring_table_steps_by_a_band() {
        RING_SIN_COS
            .iter()
            .enumerate()
            .for_each(|(ring, &(sin, cos))| {
                let angle = std::f64::consts::PI * (ring + 1) as f64 / BANDS as f64;
                assert_close(sin, portable::sin(angle));
                assert_close(cos, portable::cos(angle));
            });
    }
}
