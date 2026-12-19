//! A grown tree as a mesh: one swept tube per branch, and its foliage as cards.

use super::shapes::{ball, cap, sweep};
use super::{Mesh, Part};
use crate::foliage::cards_of;
use crate::growth::{Node, Tree};
use crate::maths::frame::Joint;
use crate::species::Resolved;

/// How far a tube without domes reaches past a fork, over its radius there. Two tubes that reach
/// into each other leave no gap on the outside of a bend of up to about 48°: twice the angle
/// whose tangent this is.
const OVERLAP: f64 = 0.45;

/// The mesh of a tree: a tube along every branch, narrowing from its start radius to its end
/// radius, and something to close its end. Soft stems (`wood.domes`) get a ball, which rounds the
/// tips and fills the forks. Other wood gets a flat cap, and its tubes overlap at the forks.
///
/// - `tree`: the tree.
/// - `resolved`: the species it grew from.
///
/// Returns every branch as one mesh, all of it [`Part::Stem`], with the tree's foliage as its cards.
pub fn of_tree(tree: &Tree, resolved: &Resolved) -> Mesh {
    let (overlap, end): (f64, fn(&Node) -> Mesh) = match resolved.wood.domes {
        true => (0.0, dome),
        false => (OVERLAP, flat_end),
    };
    let tubes = tree.nodes.iter().map(|node| tube(node, overlap));
    Mesh {
        cards: cards_of(tree, resolved),
        ..Mesh::concat(tubes.chain(tree.nodes.iter().map(end)))
    }
}

/// A branch's tube.
///
/// - `node`: the branch.
/// - `overlap`: how far the tube reaches past its first and last joint, over its radius there. A
///   trunk's first joint stays on the ground.
fn tube(node: &Node, overlap: f64) -> Mesh {
    let last = node.steps();
    let narrowing = (node.end_radius - node.start_radius) / last as f64;
    let rings = node.joints.iter().enumerate().map(|(step, &joint)| {
        let radius = node.start_radius + narrowing * step as f64;
        let reach = match step {
            0 if node.parent.is_some() => -overlap,
            step if step == last => overlap,
            _ => 0.0,
        };
        (past(joint, reach * radius), radius)
    });
    sweep(rings, Part::Stem)
}

/// A joint moved straight on along its branch, or back by a negative `distance`.
fn past(joint: Joint, distance: f64) -> Joint {
    Joint {
        position: joint.position + joint.frame.tangent * distance,
        ..joint
    }
}

/// The ball on a branch's end.
fn dome(node: &Node) -> Mesh {
    ball(node.end().position, node.end_radius, Part::Stem)
}

/// The flat cap on a branch's end, where its overlapping tube stops.
fn flat_end(node: &Node) -> Mesh {
    let radius = node.end_radius;
    cap(past(node.end(), OVERLAP * radius), radius, Part::Stem)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth::tests::{species_of, still_tree_of, tree_of};
    use crate::maths::vector::Vec3;
    use crate::mesh::obj::to_obj;
    use crate::mesh::shapes::SIDES;
    use crate::mesh::tests::{assert_close, assert_well_formed};

    /// A species that only says whether its wood has domes: all a tree's mesh asks of it.
    fn wood(domes: bool) -> Resolved {
        species_of(&format!(r#""wood":{{"domes":{domes}}}"#))
    }

    #[test]
    fn every_branch_is_a_tube_from_its_start_radius_to_its_end_radius() {
        let tree = tree_of(r#""form":{"depth":5}"#);
        let mesh = of_tree(&tree, &wood(true));
        assert_well_formed(&mesh);
        assert!(mesh.parts.iter().all(|&part| part == Part::Stem));
        let rings = tree.nodes.iter().flat_map(|node| {
            let steps = node.steps() as f64;
            node.joints.iter().enumerate().map(move |(step, joint)| {
                let along = step as f64 / steps;
                let radius = node.start_radius * (1.0 - along) + node.end_radius * along;
                (joint.position, radius)
            })
        });
        // The tubes come before the balls.
        let mesh_rings = mesh.positions.chunks_exact(SIDES);
        rings.zip(mesh_rings).for_each(|((center, radius), ring)| {
            ring.iter()
                .for_each(|&corner| assert_close((Vec3::from(corner) - center).length(), radius));
        });
    }

    #[test]
    fn domes_put_a_ball_on_the_end_of_every_branch() {
        let tree = still_tree_of(r#""form":{"depth":2}"#);
        let mesh = of_tree(&tree, &wood(true));
        let tube_vertices: usize = tree
            .nodes
            .iter()
            .map(|node| node.joints.len() * SIDES)
            .sum();
        let ball_vertices = ball(Vec3::default(), 1.0, Part::Stem).positions.len();
        assert_eq!(mesh.positions.len(), tube_vertices + 7 * ball_vertices);
        assert_well_formed(&mesh);
    }

    /// The centre of every ring of a mesh, in order.
    fn ring_centers(mesh: &Mesh) -> Vec<Vec3> {
        mesh.positions
            .chunks_exact(SIDES)
            .map(|ring| {
                let corners = ring.iter().map(|&corner| Vec3::from(corner));
                corners.fold(Vec3::default(), |sum, corner| sum + corner) * (1.0 / SIDES as f64)
            })
            .collect()
    }

    #[test]
    fn without_domes_the_tubes_reach_into_each_other_at_a_fork() {
        let tree = still_tree_of(r#""form":{"depth":1}"#);
        let mesh = of_tree(&tree, &wood(false));
        assert_well_formed(&mesh);
        let centers = ring_centers(&mesh);
        let [trunk, leader] = [&tree.nodes[0], &tree.nodes[1]];
        let fork = trunk.end();
        // The trunk stands on the ground, not in it.
        assert_close(centers[0].y, 0.0);
        let past = |center: Vec3, tangent: Vec3| (center - fork.position).dot(tangent);
        assert_close(
            past(centers[trunk.steps()], fork.frame.tangent),
            0.45 * trunk.end_radius,
        );
        assert_close(
            past(centers[trunk.steps() + 1], leader.joints[0].frame.tangent),
            -0.45 * leader.start_radius,
        );
    }

    #[test]
    fn without_domes_every_branch_ends_in_a_flat_cap() {
        let tree = still_tree_of(r#""form":{"depth":2}"#);
        let mesh = of_tree(&tree, &wood(false));
        let caps = mesh.positions.len() - tree.nodes.len() * SIDES;
        let centers = ring_centers(&mesh);
        tree.nodes.iter().enumerate().for_each(|(index, node)| {
            let first = caps + index * SIDES;
            let facing = Vec3::from(mesh.normals[first]);
            assert_close(facing.dot(node.end().frame.tangent), 1.0);
            let past = (centers[first / SIDES] - node.end().position).length();
            assert_close(past, 0.45 * node.end_radius);
        });
    }

    #[test]
    fn one_fork_obj_snapshot() {
        let tree = tree_of(r#""form":{"depth":1}"#);
        insta::assert_snapshot!(to_obj(&of_tree(&tree, &wood(false))));
    }
}
