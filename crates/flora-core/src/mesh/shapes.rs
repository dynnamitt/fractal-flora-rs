//! The low-poly shapes a plant is made of. Every round shape has [`SIDES`] segments around.

use super::{Mesh, Part, vertex_index};
use crate::maths::frame::{Frame, Joint};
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
/// +Z in sixths of a turn: `(cos a, 0, sin a)`, written out so no corner costs a sine. A swept
/// tube reads x as its frame's binormal and z as its normal.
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
/// so the quad faces out of a shape whose corners turn from +X toward +Z as its axis runs along +Y.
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

/// The directions from a branch's axis to the corners of the ring around it.
fn outward(frame: Frame) -> [Vec3; SIDES] {
    AROUND.map(|corner| frame.binormal() * corner.x + frame.normal * corner.z)
}

/// A tube swept along an axis: one ring of [`SIDES`] corners per joint, open at both ends.
///
/// - `rings`: each joint of the axis, with the tube's radius there; at least 2 make a surface.
/// - `part`: what every vertex belongs to.
///
/// Returns 6 vertices per ring, with normals pointing straight away from the axis, and 12
/// triangles between each ring and the next, facing out.
pub fn sweep(rings: impl IntoIterator<Item = (Joint, f64)>, part: Part) -> Mesh {
    let (positions, normals): (Vec<_>, Vec<_>) = rings
        .into_iter()
        .flat_map(|(joint, radius)| {
            outward(joint.frame).map(|out| ((joint.position + out * radius).to_f32(), out.to_f32()))
        })
        .unzip();
    let ring = |index: usize| vertex_index(index * SIDES);
    let gaps = (positions.len() / SIDES).saturating_sub(1);
    Mesh {
        parts: vec![part; positions.len()],
        positions,
        normals,
        indices: (0..gaps * SIDES)
            .flat_map(|face| quad(ring(face / SIDES), ring(face / SIDES + 1), face % SIDES))
            .collect(),
        cards: Vec::new(),
    }
}

/// A flat cap that closes the end of a tube.
///
/// - `joint`: the end of the tube's axis.
/// - `radius`: the tube's radius there.
/// - `part`: what every vertex belongs to.
///
/// Returns 6 vertices on the tube's last ring, with normals along the axis, and 4 triangles that
/// face out of the tube.
pub fn cap(joint: Joint, radius: f64, part: Part) -> Mesh {
    Mesh {
        positions: outward(joint.frame)
            .map(|out| (joint.position + out * radius).to_f32())
            .to_vec(),
        normals: vec![joint.frame.tangent.to_f32(); SIDES],
        parts: vec![part; SIDES],
        // A fan from corner 0.
        indices: (1..SIDES - 1)
            .flat_map(|side| [vertex_index(side), 0, vertex_index(side + 1)])
            .collect(),
        cards: Vec::new(),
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
            .map(move |&around| Vec3::new(0.0, cos, 0.0) + around * sin)
    });
    let (positions, normals): (Vec<_>, Vec<_>) = std::iter::once(Vec3::new(0.0, 1.0, 0.0))
        .chain(rings)
        .chain(std::iter::once(Vec3::new(0.0, -1.0, 0.0)))
        .map(|direction| ((center + direction * radius).to_f32(), direction.to_f32()))
        .unzip();
    let ring = |band: usize| vertex_index(1 + (band - 1) * SIDES);
    let (north_pole, south_pole) = (0, vertex_index(positions.len() - 1));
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
        parts: vec![part; positions.len()],
        positions,
        normals,
        indices: caps.chain(bands).collect(),
        cards: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth::tests::tree_of;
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

    /// An upright tube of two rings, as joints: 10 tall, radius 2 below and 1 above.
    fn upright() -> [(Joint, f64); 2] {
        [(0.0, 2.0), (10.0, 1.0)].map(|(height, radius)| {
            let joint = Joint {
                position: Vec3::new(0.0, height, 0.0),
                frame: Frame::UPRIGHT,
            };
            (joint, radius)
        })
    }

    #[test]
    fn sweep_puts_a_ring_of_six_at_every_joint() {
        let mesh = sweep(upright(), Part::Stem);
        assert_well_formed(&mesh);
        assert_eq!((mesh.positions.len(), mesh.triangle_count()), (12, 12));
        mesh.positions
            .iter()
            .zip(&mesh.normals)
            .enumerate()
            .for_each(|(corner, (&[x, y, z], &normal))| {
                let (joint, radius) = upright()[corner / SIDES];
                assert_close(y.into(), joint.position.y);
                assert_close(Vec3::from([x, 0.0, z]).length(), radius);
                assert_close(
                    (Vec3::from(normal) * radius - Vec3::from([x, 0.0, z])).length(),
                    0.0,
                );
            });
    }

    #[test]
    fn a_cap_covers_the_whole_ring_and_faces_out_of_the_tube() {
        let end = tree_of(r#""form":{"depth":1}"#).nodes[1].end();
        let mesh = cap(end, 2.0, Part::Stem);
        assert_well_formed(&mesh);
        assert_eq!((mesh.positions.len(), mesh.triangle_count()), (6, 4));
        let area: f64 = triangles(&mesh)
            .map(|t| face_normal(t).dot(end.frame.tangent) / 2.0)
            .sum();
        // A hexagon of radius 2: six triangles with sides of 2.
        assert_close(area, 6.0 * SIN_60 * 2.0);
    }

    #[test]
    fn a_bent_sweep_faces_out_all_the_way() {
        let tree = tree_of(r#""form":{"depth":1},"noise":{"wobble":0.5}"#);
        let joints = &tree.nodes[0].joints;
        let mesh = sweep(joints.iter().map(|&joint| (joint, 0.5)), Part::Stem);
        assert_well_formed(&mesh);
        assert_eq!(mesh.triangle_count(), 12 * (joints.len() - 1));
        triangles(&mesh).enumerate().for_each(|(face, t)| {
            let step = face / (2 * SIDES);
            let axis = (joints[step].position + joints[step + 1].position) * 0.5;
            assert!(
                face_normal(t).dot(centroid(t) - axis) > 0.0,
                "face {face} looks in"
            );
        });
    }

    #[test]
    fn every_shape_carries_the_part_it_is_given() {
        assert!(
            sweep(upright(), Part::Head)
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
