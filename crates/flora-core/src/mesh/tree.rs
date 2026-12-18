//! A grown tree as a mesh: one swept tube per branch.

use super::shapes::{ball, sweep};
use super::{Mesh, Part};
use crate::growth::{Node, Tree};
use crate::species::Resolved;

/// The mesh of a tree: a tube along every branch, narrowing from its start radius to its end
/// radius. Soft stems (`wood.domes`) get a ball on every branch's end, which rounds the tips and
/// fills the forks.
///
/// - `tree`: the tree.
/// - `resolved`: the species it grew from.
///
/// Returns every branch as one mesh, all of it [`Part::Stem`].
pub fn of_tree(tree: &Tree, resolved: &Resolved) -> Mesh {
    let tubes = tree.nodes.iter().map(tube);
    let domes = tree.nodes.iter().filter(|_| resolved.wood.domes).map(dome);
    Mesh::concat(tubes.chain(domes))
}

/// A branch's tube.
fn tube(node: &Node) -> Mesh {
    let steps = node.steps() as f64;
    let narrowing = (node.end_radius - node.start_radius) / steps;
    let rings = node
        .joints
        .iter()
        .enumerate()
        .map(|(step, &joint)| (joint, node.start_radius + narrowing * step as f64));
    sweep(rings, Part::Stem)
}

/// The ball on a branch's end.
fn dome(node: &Node) -> Mesh {
    ball(node.end().position, node.end_radius, Part::Stem)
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
        let mesh = of_tree(&tree, &wood(false));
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
        let mesh_rings = mesh.positions.chunks_exact(SIDES);
        assert_eq!(mesh_rings.len(), rings.clone().count());
        rings.zip(mesh_rings).for_each(|((center, radius), ring)| {
            ring.iter()
                .for_each(|&corner| assert_close((Vec3::from(corner) - center).length(), radius));
        });
    }

    #[test]
    fn domes_put_a_ball_on_the_end_of_every_branch() {
        let tree = still_tree_of(r#""form":{"depth":2}"#);
        let vertices = |domes| of_tree(&tree, &wood(domes)).positions.len();
        let ball_vertices = ball(Vec3::default(), 1.0, Part::Stem).positions.len();
        assert_eq!(vertices(true) - vertices(false), 7 * ball_vertices);
        assert_well_formed(&of_tree(&tree, &wood(true)));
    }

    #[test]
    fn one_fork_obj_snapshot() {
        let tree = tree_of(r#""form":{"depth":1}"#);
        insta::assert_snapshot!(to_obj(&of_tree(&tree, &wood(false))));
    }
}
