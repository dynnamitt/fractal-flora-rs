//! The low-poly shapes a plant is made of. Every tube has [`SIDES`] segments around, or
//! [`TWIG_SIDES`].

use super::{Mesh, Part, vertex_index};
use crate::maths::frame::{Frame, Joint};
use crate::maths::vector::Vec3;

/// Segments around a tube: the low-poly contract.
pub const SIDES: usize = 6;
/// Segments around a thin twig: every second corner of a tube's.
pub const TWIG_SIDES: usize = 3;

/// √3 / 2: the sine of 60°.
pub(super) const SIN_60: f64 = 0.866_025_403_784_438_6;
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

/// Corner `side` of a ring of `sides` and the one after it, as indices from the ring's corner 0;
/// the last corner's next is corner 0.
fn corner_pair(side: usize, sides: usize) -> [u32; 2] {
    [side, (side + 1) % sides].map(vertex_index)
}

/// The two triangles of the quad between ring `lower` and ring `upper`, wound so the quad faces
/// out of a shape whose corners turn from +X toward +Z as its axis runs along +Y.
///
/// - `lower`, `upper`: the index of each ring's corner 0; a ring's corners are consecutive.
/// - `[this, next]`: the quad's two corners, from [`corner_pair`].
///
/// Returns six indices.
fn quad(lower: u32, upper: u32, [this, next]: [u32; 2]) -> [u32; 6] {
    [
        lower + this,
        upper + this,
        lower + next,
        lower + next,
        upper + this,
        upper + next,
    ]
}

/// The directions from a branch's axis to the `sides` corners of the ring around it.
///
/// - `sides`: [`SIDES`] or [`TWIG_SIDES`].
fn outward(frame: Frame, sides: usize) -> impl Iterator<Item = Vec3> {
    AROUND
        .into_iter()
        .step_by(SIDES / sides)
        .map(move |corner| frame.binormal() * corner.x + frame.normal * corner.z)
}

/// A tube swept along an axis: one ring of corners per joint, open at both ends. A last radius of
/// 0 closes the tube instead: that joint is one vertex, the point the ring before it runs out to.
///
/// - `rings`: each joint of the axis, with the tube's radius there; at least 2 make a surface.
/// - `sides`: segments around, [`SIDES`] or [`TWIG_SIDES`].
/// - `part`: what every vertex belongs to.
///
/// Returns `sides` vertices per ring, with normals pointing straight away from the axis (a point's
/// runs along it), and two triangles per side between each ring and the next, or one per side up
/// to a point, all facing out.
pub fn sweep(rings: &[(Joint, f64)], sides: usize, part: Part) -> Mesh {
    let (open, point) = match rings.split_last() {
        Some((&(joint, 0.0), open)) => (open, Some(joint)),
        _ => (rings, None),
    };
    let corners = open.iter().flat_map(|&(joint, radius)| {
        outward(joint.frame, sides).map(move |out| (joint.position + out * radius, out))
    });
    let (positions, normals): (Vec<_>, Vec<_>) = corners
        .chain(point.map(|joint| (joint.position, joint.frame.tangent)))
        .map(|(position, normal)| (position.to_f32(), normal.to_f32()))
        .unzip();
    let ring = |index: usize| vertex_index(index * sides);
    let gaps = open.len().saturating_sub(1);
    let walls = (0..gaps).flat_map(|gap| {
        (0..sides).flat_map(move |side| quad(ring(gap), ring(gap + 1), corner_pair(side, sides)))
    });
    let tip = point.into_iter().flat_map(|_| {
        (0..sides).flat_map(|side| {
            let [this, next] = corner_pair(side, sides).map(|corner| ring(gaps) + corner);
            [this, ring(open.len()), next]
        })
    });
    Mesh {
        parts: vec![part; positions.len()],
        positions,
        normals,
        indices: walls.chain(tip).collect(),
        ..Mesh::default()
    }
}

/// A flat cap that closes the end of a tube.
///
/// - `joint`: the end of the tube's axis.
/// - `radius`: the tube's radius there.
/// - `sides`: the tube's segments around.
/// - `part`: what every vertex belongs to.
///
/// Returns the corners of the tube's last ring again, with normals along the axis, and two
/// triangles fewer than `sides`, facing out of the tube.
pub fn cap(joint: Joint, radius: f64, sides: usize, part: Part) -> Mesh {
    Mesh {
        positions: outward(joint.frame, sides)
            .map(|out| (joint.position + out * radius).to_f32())
            .collect(),
        normals: vec![joint.frame.tangent.to_f32(); sides],
        parts: vec![part; sides],
        // A fan from corner 0.
        indices: (1..sides - 1)
            .flat_map(|side| [vertex_index(side), 0, vertex_index(side + 1)])
            .collect(),
        ..Mesh::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth::tests::tree_of;
    use crate::maths::portable;
    use crate::mesh::tests::{assert_close, assert_well_formed, face_normal, triangles};

    /// The centre of a triangle.
    fn centroid(t: [Vec3; 3]) -> Vec3 {
        t.into_iter().sum::<Vec3>() * (1.0 / 3.0)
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
        let mesh = sweep(&upright(), SIDES, Part::Stem);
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
        let mesh = cap(end, 2.0, SIDES, Part::Stem);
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
        let rings: Vec<_> = joints.iter().map(|&joint| (joint, 0.5)).collect();
        let mesh = sweep(&rings, SIDES, Part::Stem);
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
    fn a_last_radius_of_0_closes_the_tube_to_a_point() {
        let [base, (tip, _)] = upright();
        [SIDES, TWIG_SIDES].iter().for_each(|&sides| {
            let mesh = sweep(&[base, (tip, 0.0)], sides, Part::Stem);
            assert_well_formed(&mesh);
            assert_eq!(
                (mesh.positions.len(), mesh.triangle_count()),
                (sides + 1, sides)
            );
            assert_eq!(mesh.positions[sides], tip.position.to_f32());
            assert_faces_away_from_the_y_axis(&mesh);
        });
    }

    #[test]
    fn a_twig_has_three_sides() {
        let mesh = sweep(&upright(), TWIG_SIDES, Part::Stem);
        assert_well_formed(&mesh);
        assert_eq!((mesh.positions.len(), mesh.triangle_count()), (6, 6));
        assert_faces_away_from_the_y_axis(&mesh);
        let cap = cap(upright()[1].0, 1.0, TWIG_SIDES, Part::Stem);
        assert_well_formed(&cap);
        assert_eq!((cap.positions.len(), cap.triangle_count()), (3, 1));
        assert!(triangles(&cap).all(|t| face_normal(t).y > 0.0));
    }

    fn assert_faces_away_from_the_y_axis(mesh: &Mesh) {
        triangles(mesh).for_each(|t| {
            let level = Vec3 {
                y: 0.0,
                ..centroid(t)
            };
            assert!(face_normal(t).dot(level) > 0.0, "{t:?} faces in");
        });
    }

    #[test]
    fn every_shape_carries_the_part_it_is_given() {
        let [_, (end, radius)] = upright();
        [
            sweep(&upright(), SIDES, Part::Head),
            cap(end, radius, SIDES, Part::Head),
        ]
        .iter()
        .for_each(|mesh| assert!(mesh.parts.iter().all(|&part| part == Part::Head)));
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
}
