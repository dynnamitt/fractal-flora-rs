//! Growth: a species becomes a tree, branch by branch. The tree is an arena: every branch is a
//! [`Node`] in one `Vec`, and branches name each other by [`NodeId`], never by reference.

pub mod fork;
pub mod world;

use crate::maths::streams::BranchKey;
use crate::maths::vector::Vec3;
use crate::species::Resolved;
use crate::species::kinds::Taper;
use fork::{Kid, kids_of};
use std::ops::{Index, Range};
use world::{Frame, Joint, path};

/// How much of its start radius a branch keeps to its end when the taper is stepped.
const STEPPED_END: f64 = 0.94;

/// A branch's place in its [`Tree`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(usize);

/// One grown branch: from a fork to the next one, or to its tip.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// The branch it grew from; `None` for the trunk.
    pub parent: Option<NodeId>,
    /// How many forks lie between it and the ground.
    pub generation: u32,
    /// Its length, in centimetres.
    pub length: f64,
    /// Its radius where it starts, in centimetres.
    pub start_radius: f64,
    /// Its radius where it ends, at the fork or the tip.
    pub end_radius: f64,
    /// The points of its axis, from its start to its end.
    pub joints: Vec<Joint>,
    /// Where its children lie in the arena: side by side, as they were pushed together.
    kids: Range<usize>,
}

/// A grown plant: its branches, breadth first, so a parent always comes before its children.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    /// Every branch; the trunk is the first.
    pub nodes: Vec<Node>,
}

impl Tree {
    /// The children of a branch, the leader first.
    ///
    /// - `id`: the branch.
    ///
    /// Returns them as one slice of the arena, empty at a tip.
    pub fn kids(&self, id: NodeId) -> &[Node] {
        &self.nodes[self[id].kids.clone()]
    }
}

impl Index<NodeId> for Tree {
    type Output = Node;

    fn index(&self, NodeId(index): NodeId) -> &Node {
        &self.nodes[index]
    }
}

/// A branch about to grow. `Copy`, so taking one out of the queue borrows nothing.
#[derive(Clone, Copy, Debug)]
struct Shoot {
    parent: Option<NodeId>,
    key: BranchKey,
    generation: u32,
    start: Joint,
    length: f64,
    radius: f64,
}

/// What stays the same for every branch of one plant: its species, and the children of its forks.
struct Habit<'species> {
    species: &'species Resolved,
    kids: Vec<Kid>,
}

impl Habit<'_> {
    /// The first shoot: the trunk.
    fn trunk(&self) -> Shoot {
        Shoot {
            parent: None,
            key: BranchKey::root(self.species.seed),
            generation: 0,
            start: Joint {
                position: Vec3::default(),
                frame: Frame::UPRIGHT,
            },
            length: self.species.form.trunk_len,
            radius: self.species.form.base_r,
        }
    }

    /// A shoot's radius at its end. Continuous taper narrows it to where its leader starts, so an
    /// axis has no step.
    fn end_radius(&self, shoot: Shoot) -> f64 {
        match self.species.wood.taper {
            Taper::Continuous => shoot.radius * self.kids[0].radius,
            Taper::Stepped => shoot.radius * STEPPED_END,
        }
    }

    /// The radius the children of a shoot share out: where the fork takes its wood from.
    fn fork_radius(&self, shoot: Shoot) -> f64 {
        match self.species.wood.taper {
            Taper::Continuous => shoot.radius,
            Taper::Stepped => self.end_radius(shoot),
        }
    }

    /// Whether a shoot forks at its end, or is a tip: the last generation, or too thin.
    fn forks(&self, shoot: Shoot) -> bool {
        let form = &self.species.form;
        shoot.generation < form.depth && self.end_radius(shoot) >= form.min_r
    }

    /// The shoots a shoot puts out at its end, the leader first; none at a tip.
    ///
    /// - `shoot`: the parent.
    /// - `id`: the parent's place in the tree.
    /// - `end`: the parent's last joint, where they start.
    fn kids(&self, shoot: Shoot, id: NodeId, end: Joint) -> impl Iterator<Item = Shoot> {
        self.kids
            .iter()
            .zip(0..)
            .filter(move |_| self.forks(shoot))
            .map(move |(kid, index)| Shoot {
                parent: Some(id),
                key: shoot.key.child(index),
                generation: shoot.generation + 1,
                start: end,
                length: shoot.length * kid.length,
                radius: self.fork_radius(shoot) * kid.radius,
            })
    }
}

/// Grows a species, breadth first.
///
/// - `resolved`: the species.
///
/// Returns its tree.
pub fn grow(resolved: &Resolved) -> Tree {
    let habit = Habit {
        species: resolved,
        kids: kids_of(&resolved.form),
    };
    // Imperative on purpose [P3]: the queue grows while it is walked, so an iterator over it
    // would still borrow it at the `extend`. `nodes.len()` is the index: the next shoot to grow.
    // Copying the shoot out ends the borrow.
    let mut shoots = vec![habit.trunk()];
    let mut nodes = Vec::new();
    while let Some(&shoot) = shoots.get(nodes.len()) {
        let joints = path(
            shoot.start,
            shoot.length,
            shoot.generation,
            shoot.key,
            resolved,
        );
        let end = joints[joints.len() - 1];
        let first_kid = shoots.len();
        shoots.extend(habit.kids(shoot, NodeId(nodes.len()), end));
        nodes.push(Node {
            parent: shoot.parent,
            generation: shoot.generation,
            length: shoot.length,
            start_radius: shoot.radius,
            end_radius: habit.end_radius(shoot),
            joints,
            kids: first_kid..shoots.len(),
        });
    }
    Tree { nodes }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::species::load;

    /// The tree of an experimental species: core defaults plus `modules`, the rest of its JSON.
    pub(crate) fn tree_of(modules: &str) -> Tree {
        grow(&load(&format!(r#"{{"class":"experimental",{modules}}}"#)).unwrap())
    }

    /// A tree's ids, in order.
    pub(crate) fn ids(tree: &Tree) -> impl Iterator<Item = NodeId> + use<> {
        (0..tree.nodes.len()).map(NodeId)
    }

    #[test]
    fn every_fork_has_its_kids_until_the_last_generation() {
        let tree = tree_of(r#""form":{"depth":2,"kids":3}"#);
        let in_generation = |g| {
            tree.nodes
                .iter()
                .filter(|node| node.generation == g)
                .count()
        };
        assert_eq!([0, 1, 2, 3].map(in_generation), [1, 3, 9, 0]);
    }

    #[test]
    fn a_parent_comes_before_its_children() {
        let tree = tree_of(r#""form":{"depth":4,"kids":3}"#);
        assert_eq!(tree.nodes.len(), 121);
        assert_eq!(tree.nodes[0].parent, None);
        ids(&tree)
            .skip(1)
            .for_each(|id| assert!(tree[id].parent.unwrap() < id, "{id:?}"));
    }

    #[test]
    fn the_kids_slices_hold_every_branch_once() {
        let tree = tree_of(r#""form":{"depth":4,"kids":3}"#);
        let parents: Vec<_> = ids(&tree)
            .flat_map(|id| tree.kids(id).iter().map(move |kid| (kid.parent, Some(id))))
            .collect();
        assert!(parents.iter().all(|(named, real)| named == real));
        // Breadth first, so reading every slice in order reads the arena in order, past the trunk.
        let in_order = tree.nodes[1..].iter().map(|node| node.parent);
        assert!(parents.iter().map(|&(named, _)| named).eq(in_order));
        assert_eq!(parents.len(), 120);
    }

    #[test]
    fn the_leader_comes_first_and_lengths_follow_their_ratios() {
        let tree = tree_of(r#""form":{"depth":1,"trunkLen":10,"lenLead":0.8,"lenSide":0.5}"#);
        let lengths: Vec<f64> = tree.kids(NodeId(0)).iter().map(|kid| kid.length).collect();
        assert_eq!(lengths, [8.0, 5.0]);
    }

    /// Every joint of a tree.
    fn joints(tree: &Tree) -> impl Iterator<Item = &Joint> {
        tree.nodes.iter().flat_map(|node| &node.joints)
    }

    #[test]
    fn without_forces_the_trunk_stands_straight_in_equal_steps() {
        let tree = tree_of(
            r#""form":{"trunkLen":12},"world":{"gravity":0,"light":0},"noise":{"wobble":0}"#,
        );
        let heights: Vec<Vec3> = tree.nodes[0].joints.iter().map(|j| j.position).collect();
        let want: Vec<Vec3> = (0..=6)
            .map(|step| Vec3::new(0.0, 2.0 * f64::from(step), 0.0))
            .collect();
        assert_eq!(heights, want);
    }

    #[test]
    fn gravity_and_light_never_push_an_upright_trunk_over() {
        let tree = tree_of(r#""world":{"gravity":1.5,"light":1.5},"noise":{"wobble":0}"#);
        let end = tree.nodes[0].joints.last().unwrap();
        assert_eq!(end.frame, Frame::UPRIGHT);
        assert!((end.position - Vec3::new(0.0, 16.0, 0.0)).length() < 1e-9);
    }

    #[test]
    fn a_child_starts_where_its_parent_ends() {
        let tree = tree_of(r#""form":{"depth":4}"#);
        assert!(forks(&tree).count() > 0);
        forks(&tree).for_each(|(node, kids)| {
            let end = node.joints.last().unwrap().position;
            assert!(kids.iter().all(|kid| kid.joints[0].position == end));
        });
    }

    #[test]
    fn a_planar_tree_stays_in_its_plane() {
        let tree = tree_of(r#""form":{"depth":6,"phyllo":"planar"},"noise":{"wobble":0.5}"#);
        assert!(joints(&tree).any(|joint| joint.position.x.abs() > 0.1));
        assert!(joints(&tree).all(|joint| joint.position.z.abs() < 1e-9));
    }

    #[test]
    fn every_frame_is_two_unit_vectors_at_right_angles() {
        let tree = tree_of(r#""form":{"depth":8},"noise":{"wobble":0.5}"#);
        joints(&tree).for_each(|Joint { frame, .. }| {
            assert!((frame.tangent.length() - 1.0).abs() < 1e-9, "{frame:?}");
            assert!((frame.normal.length() - 1.0).abs() < 1e-9, "{frame:?}");
            assert!(frame.tangent.dot(frame.normal).abs() < 1e-9, "{frame:?}");
        });
        assert!(joints(&tree).count() > 2 * tree.nodes.len());
    }

    #[test]
    fn the_seed_picks_the_plant() {
        let seeded = |seed| tree_of(&format!(r#""seed":{seed},"form":{{"depth":5}}"#));
        assert_eq!(seeded(1), seeded(1));
        assert_ne!(seeded(1), seeded(2));
    }

    /// Every branch that has children, with them.
    fn forks(tree: &Tree) -> impl Iterator<Item = (&Node, &[Node])> {
        ids(tree)
            .map(|id| (&tree[id], tree.kids(id)))
            .filter(|(_, kids)| !kids.is_empty())
    }

    #[test]
    fn continuous_taper_has_no_step_along_an_axis() {
        let tree = tree_of(r#""form":{"depth":5,"kids":3,"radSide":0.5,"baseR":2}"#);
        assert_eq!(tree.nodes[0].start_radius, 2.0);
        assert!(forks(&tree).count() > 0);
        forks(&tree).for_each(|(node, kids)| {
            assert_eq!(kids[0].start_radius, node.end_radius);
            assert_eq!(kids[1].start_radius, node.start_radius * 0.5);
        });
    }

    #[test]
    fn stepped_taper_narrows_a_little_then_steps_at_the_fork() {
        let tree = tree_of(
            r#""form":{"depth":5,"kids":3,"radSide":0.5,"baseR":2},"wood":{"taper":"stepped"}"#,
        );
        assert_eq!(tree.nodes[0].end_radius, 2.0 * 0.94);
        assert!(forks(&tree).count() > 0);
        forks(&tree).for_each(|(node, kids)| {
            assert_eq!(kids[1].start_radius, node.end_radius * 0.5);
            assert!(kids[0].start_radius < node.end_radius);
        });
    }

    #[test]
    fn a_branch_too_thin_to_fork_is_a_tip() {
        let tree = tree_of(r#""form":{"depth":12,"baseR":1,"minR":0.5}"#);
        assert!(tree.nodes.len() > 1);
        ids(&tree).for_each(|id| {
            assert_eq!(
                tree.kids(id).is_empty(),
                tree[id].end_radius < 0.5,
                "{id:?}"
            )
        });
    }
}
