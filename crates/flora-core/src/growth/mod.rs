//! Growth: a species becomes a tree, branch by branch. The tree is an arena: every branch is a
//! [`Node`] in one `Vec`, and branches name each other by [`NodeId`], never by reference.

pub mod bounds;
pub(crate) mod fork;
pub mod pose;
mod prune;
pub mod rank;
pub mod trunk;
pub mod world;

use crate::maths::frame::{Frame, Joint};
use crate::maths::streams::BranchKey;
use crate::maths::vector::Vec3;
use crate::species::Resolved;
use crate::species::kinds::Taper;
use fork::{Bud, Kid, buds, kids_of};
use prune::{STUB_END, STUB_LENGTH_PER_RADIUS, is_shaded, shade_height};
use std::ops::{Index, Range};
use world::path;

/// The most branches a tree grows; the hard ranges of `form.depth` and `form.kids` allow far more.
pub const MAX_NODES: usize = 24_000;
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
    /// Its place in the streams: what grows on it draws from here.
    pub(crate) key: BranchKey,
    /// Which child of its parent it is, the leader 0; dead buds keep their numbers. The trunk is 0.
    pub child: u32,
    /// Whether it carries its parent's axis on. The trunk and every side branch start an axis.
    pub leads: bool,
    /// How many forks lie between it and the ground.
    pub generation: u32,
    /// Its length, in centimetres.
    pub length: f64,
    /// Its radius where it starts, in centimetres.
    pub start_radius: f64,
    /// Its radius where it ends, at the fork or the tip.
    pub end_radius: f64,
    /// Whether shade killed it back to a stub: short, bare and without children.
    pub stub: bool,
    /// The points of its axis, from its start to its end.
    pub joints: Vec<Joint>,
    /// Where its children lie in the arena: side by side, as they were pushed together.
    kids: Range<usize>,
}

impl Node {
    /// Its last joint: where its children start, or its tip.
    pub fn end(&self) -> Joint {
        self.joints[self.joints.len() - 1]
    }

    /// How many steps its axis takes: one fewer than its joints.
    pub fn steps(&self) -> usize {
        self.joints.len() - 1
    }

    /// The step that a share of the way along lies in, counted from 0.
    fn step_at(&self, share: f64) -> usize {
        ((share * self.steps() as f64) as usize).min(self.steps() - 1)
    }

    /// A point on its axis, with the frame of the step it lies in.
    ///
    /// - `share`: how far along, 0 at its start and 1 at its end.
    pub fn at(&self, share: f64) -> Joint {
        let steps = share * self.steps() as f64;
        let step = self.step_at(share);
        let (from, to) = (self.joints[step], self.joints[step + 1]);
        Joint {
            position: from.position + (to.position - from.position) * (steps - step as f64),
            // A joint's tangent is the way the step that ends there went.
            frame: to.frame,
        }
    }
}

/// A grown plant: its branches, breadth first, so a parent always comes before its children.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    /// Every branch; the trunk is the first.
    pub nodes: Vec<Node>,
    /// Whether growth stopped at [`MAX_NODES`] with shoots still waiting.
    pub capped: bool,
}

impl Tree {
    /// The children of a branch, the leader first.
    ///
    /// - `node`: a branch of this tree.
    ///
    /// Returns them as one slice of the arena, empty at a tip.
    pub fn kids(&self, node: &Node) -> &[Node] {
        &self.nodes[node.kids.clone()]
    }

    /// Every axis: a branch that leads nothing on, the leader at its end, that one's leader, and so
    /// on to the last. Each branch lies on exactly one.
    pub fn axes(&self) -> impl Iterator<Item = Vec<&Node>> {
        let leader = |node: &&Node| self.kids(node).first().filter(|kid| kid.leads);
        let starts = self.nodes.iter().filter(|node| !node.leads);
        starts.map(move |start| std::iter::successors(Some(start), leader).collect())
    }

    /// Every joint of every branch, breadth first.
    pub fn joints(&self) -> impl Iterator<Item = &Joint> {
        self.nodes.iter().flat_map(|node| &node.joints)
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
    /// Which child of its parent it is.
    child: u32,
    /// Whether it carries its parent's axis on.
    leads: bool,
    generation: u32,
    start: Joint,
    length: f64,
    radius: f64,
    /// Its azimuth around its parent, which its own fork turns on from.
    azimuth: f64,
    /// Whether shade has killed it already.
    stub: bool,
}

/// What stays the same for every branch of one plant: its species, and the children of its forks.
struct Habit<'species> {
    species: &'species Resolved,
    kids: Vec<Kid>,
    /// How high the shade reaches, if the species is pruned.
    shade: Option<f64>,
}

impl Habit<'_> {
    /// The first shoot: the trunk.
    fn trunk(&self) -> Shoot {
        Shoot {
            parent: None,
            key: BranchKey::root(self.species.seed),
            child: 0,
            leads: false,
            generation: 0,
            start: Joint {
                position: Vec3::default(),
                frame: Frame::UPRIGHT,
            },
            length: self.species.form.trunk_len,
            radius: self.species.form.base_r,
            azimuth: 0.0,
            stub: false,
        }
    }

    /// A shoot's radius at its end. Continuous taper narrows it to where its leader starts, so an
    /// axis has no step.
    fn end_radius(&self, shoot: Shoot) -> f64 {
        let kept = match (shoot.stub, self.species.wood.taper) {
            (true, _) => STUB_END,
            (false, Taper::Continuous) => self.kids[0].radius_ratio,
            (false, Taper::Stepped) => STEPPED_END,
        };
        shoot.radius * kept
    }

    /// The radius the children of a shoot share out: where the fork takes its wood from.
    fn fork_radius(&self, shoot: Shoot) -> f64 {
        match self.species.wood.taper {
            Taper::Continuous => shoot.radius,
            Taper::Stepped => self.end_radius(shoot),
        }
    }

    /// Whether a shoot forks at its end, or is a tip: dead, of the last generation, or too thin.
    fn forks(&self, shoot: Shoot) -> bool {
        let form = &self.species.form;
        !shoot.stub && shoot.generation < form.depth && self.end_radius(shoot) >= form.min_r
    }

    /// The shoots a shoot puts out at its end, the leader first: none at a tip, and one fewer for
    /// every bud that dies.
    ///
    /// - `shoot`: the parent.
    /// - `id`: the parent's place in the tree.
    /// - `end`: the parent's last joint, where they start.
    fn shoots_from(&self, shoot: Shoot, id: NodeId, end: Joint) -> impl Iterator<Item = Shoot> {
        let generation = shoot.generation + 1;
        let kids: &[Kid] = match self.forks(shoot) {
            true => &self.kids,
            false => &[],
        };
        buds(kids, shoot.key, shoot.azimuth, self.species)
            .filter(move |bud| !bud.dies(generation, self.species))
            .map(move |bud| self.sprout(bud, shoot, id, end))
    }

    /// The shoot a living bud becomes: a stub if it starts in the shade.
    fn sprout(&self, bud: Bud, parent: Shoot, id: NodeId, end: Joint) -> Shoot {
        let length = parent.length * bud.kid.length_ratio * bud.stretch(self.species);
        let radius = self.fork_radius(parent) * bud.kid.radius_ratio;
        let shaded = |shade| is_shaded(end.position.y, shade, bud.key);
        let stub = !bud.kid.leads && self.shade.is_some_and(shaded);
        Shoot {
            parent: Some(id),
            key: bud.key,
            child: bud.child,
            leads: bud.kid.leads,
            generation: parent.generation + 1,
            start: Joint {
                position: end.position,
                frame: bud.aimed(end.frame, self.species),
            },
            length: match stub {
                true => length.min(radius * STUB_LENGTH_PER_RADIUS),
                false => length,
            },
            radius,
            azimuth: bud.azimuth,
            stub,
        }
    }
}

/// Grows a species, breadth first.
///
/// - `resolved`: the species.
///
/// Returns its tree, cut off and marked [`Tree::capped`] if it reaches [`MAX_NODES`].
pub fn grow(resolved: &Resolved) -> Tree {
    let habit = Habit {
        species: resolved,
        kids: kids_of(&resolved.form),
        shade: shade_height(resolved),
    };
    // Imperative on purpose [P3]: the queue grows while it is walked, so an iterator over it
    // would still borrow it at the `extend`. `nodes.len()` is the index: the next shoot to grow.
    // Copying the shoot out ends the borrow.
    let mut shoots = vec![habit.trunk()];
    let mut nodes = Vec::new();
    while nodes.len() < MAX_NODES
        && let Some(&shoot) = shoots.get(nodes.len())
    {
        let joints = path(
            shoot.start,
            shoot.length,
            shoot.generation,
            shoot.key,
            resolved,
        );
        let end = joints[joints.len() - 1];
        let first_kid = shoots.len();
        // One shoot past the cap is enough to know that the tree was cut off.
        let room = (MAX_NODES + 1).saturating_sub(shoots.len());
        let id = NodeId(nodes.len());
        shoots.extend(habit.shoots_from(shoot, id, end).take(room));
        nodes.push(Node {
            parent: shoot.parent,
            key: shoot.key,
            child: shoot.child,
            leads: shoot.leads,
            generation: shoot.generation,
            length: shoot.length,
            start_radius: shoot.radius,
            end_radius: habit.end_radius(shoot),
            stub: shoot.stub,
            joints,
            // Shoots past the cap never grow, so no branch may name them.
            kids: first_kid.min(MAX_NODES)..shoots.len().min(MAX_NODES),
        });
    }
    Tree {
        capped: nodes.len() < shoots.len(),
        nodes,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::maths::portable;
    use crate::species::load;

    /// An experimental species: core defaults plus `modules`, the rest of its JSON.
    pub(crate) fn species_of(modules: &str) -> Resolved {
        load(&format!(r#"{{"class":"experimental",{modules}}}"#)).unwrap()
    }

    /// The tree of [`species_of`].
    pub(crate) fn tree_of(modules: &str) -> Tree {
        grow(&species_of(modules))
    }

    /// [`tree_of`] without any noise: every bud lives and every angle is as the form says.
    pub(crate) fn still_tree_of(modules: &str) -> Tree {
        tree_of(&format!(
            r#"{modules},"noise":{{"jitter":0,"death":0,"lenNoise":0,"wobble":0}}"#
        ))
    }

    #[test]
    fn every_fork_has_its_kids_until_the_last_generation() {
        let tree = still_tree_of(r#""form":{"depth":2,"kids":3}"#);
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
        let tree = still_tree_of(r#""form":{"depth":4,"kids":3}"#);
        assert_eq!(tree.nodes.len(), 121);
        assert_eq!(tree.nodes[0].parent, None);
        tree.nodes
            .iter()
            .enumerate()
            .skip(1)
            .for_each(|(index, node)| assert!(node.parent.unwrap() < NodeId(index), "{index}"));
    }

    #[test]
    fn the_kids_slices_hold_every_branch_once() {
        let tree = still_tree_of(r#""form":{"depth":4,"kids":3}"#);
        forks(&tree).for_each(|(node, kids)| {
            assert!(
                kids.iter()
                    .all(|kid| std::ptr::eq(&tree[kid.parent.unwrap()], node))
            );
        });
        // Breadth first, so reading every slice in order reads the arena in order, past the trunk.
        let kids = forks(&tree).flat_map(|(_, kids)| kids);
        assert!(kids.eq(&tree.nodes[1..]));
    }

    #[test]
    fn the_leader_comes_first_and_lengths_follow_their_ratios() {
        let tree = still_tree_of(r#""form":{"depth":1,"trunkLen":10,"lenLead":0.8,"lenSide":0.5}"#);
        let lengths: Vec<f64> = tree
            .kids(&tree.nodes[0])
            .iter()
            .map(|kid| kid.length)
            .collect();
        assert_eq!(lengths, [8.0, 5.0]);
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
        let end = tree.nodes[0].end();
        assert_eq!(end.frame, Frame::UPRIGHT);
        assert!((end.position - Vec3::new(0.0, 16.0, 0.0)).length() < 1e-9);
    }

    #[test]
    fn a_child_starts_where_its_parent_ends() {
        let tree = tree_of(r#""form":{"depth":4}"#);
        assert!(forks(&tree).count() > 0);
        forks(&tree).for_each(|(node, kids)| {
            let end = node.end().position;
            assert!(kids.iter().all(|kid| kid.joints[0].position == end));
        });
    }

    #[test]
    fn a_planar_tree_stays_in_its_plane() {
        let tree = tree_of(r#""form":{"depth":6,"phyllo":"planar"},"noise":{"wobble":0.5}"#);
        assert!(tree.joints().any(|joint| joint.position.x.abs() > 0.1));
        assert!(tree.joints().all(|joint| joint.position.z.abs() < 1e-9));
    }

    #[test]
    fn every_frame_is_two_unit_vectors_at_right_angles() {
        let tree = tree_of(r#""form":{"depth":8},"noise":{"wobble":0.5}"#);
        tree.joints().for_each(|Joint { frame, .. }| {
            assert!((frame.tangent.length() - 1.0).abs() < 1e-9, "{frame:?}");
            assert!((frame.normal.length() - 1.0).abs() < 1e-9, "{frame:?}");
            assert!(frame.tangent.dot(frame.normal).abs() < 1e-9, "{frame:?}");
        });
        assert!(tree.joints().count() > 2 * tree.nodes.len());
    }

    /// How each branch points where it starts.
    fn first_tangents(nodes: &[Node]) -> Vec<Vec3> {
        nodes
            .iter()
            .map(|node| node.joints[0].frame.tangent)
            .collect()
    }

    #[test]
    fn a_fork_opens_by_its_angle_and_the_leader_leans_away() {
        let tree = still_tree_of(
            r#""form":{"depth":1,"angle":60,"deflect":0.5,"phyllo":"planar"},"world":{"gravity":0,"light":0}"#,
        );
        let degrees: Vec<f64> = first_tangents(tree.kids(&tree.nodes[0]))
            .iter()
            .map(|tangent| portable::acos(tangent.y).to_degrees() * -tangent.x.signum())
            .collect();
        assert!((degrees[0] - -30.0).abs() < 1e-9, "{degrees:?}");
        assert!((degrees[1] - 60.0).abs() < 1e-9, "{degrees:?}");
    }

    #[test]
    fn three_or_more_kids_leave_the_leader_straight() {
        let tree = still_tree_of(
            r#""form":{"depth":1,"kids":4,"deflect":1},"world":{"gravity":0,"light":0}"#,
        );
        let tangents = first_tangents(tree.kids(&tree.nodes[0]));
        assert_eq!(tangents[0], Vec3::new(0.0, 1.0, 0.0));
        // The sides balance: spread evenly, they cancel out across.
        let sum: Vec3 = tangents[1..].iter().copied().sum();
        assert!(sum.x.abs() < 1e-9 && sum.z.abs() < 1e-9, "{sum:?}");
    }

    #[test]
    fn curl_tips_the_whole_fork_over() {
        let tree = still_tree_of(
            r#""form":{"depth":1,"kids":3,"curl":20},"world":{"gravity":0,"light":0}"#,
        );
        let leader = first_tangents(tree.kids(&tree.nodes[0]))[0];
        assert!((portable::acos(leader.y).to_degrees() - 20.0).abs() < 1e-9);
    }

    #[test]
    fn buds_die_more_often_the_more_death_there_is() {
        let count = |death| {
            tree_of(&format!(
                r#""form":{{"depth":8,"minR":0.02}},"noise":{{"death":{death}}}"#
            ))
            .nodes
            .len()
        };
        assert_eq!(count(0.0), 511);
        assert!(count(0.0) > count(0.2) && count(0.2) > count(0.6));
    }

    #[test]
    fn more_jitter_moves_the_same_branches() {
        let jittered = |jitter| tree_of(&format!(r#""noise":{{"jitter":{jitter},"death":0.4}}"#));
        let (calm, wild) = (jittered(5), jittered(30));
        let parents = |tree: &Tree| tree.nodes.iter().map(|n| n.parent).collect::<Vec<_>>();
        assert_eq!(parents(&calm), parents(&wild));
        assert_ne!(calm, wild);
    }

    #[test]
    fn length_noise_spreads_the_lengths_of_siblings() {
        let lengths = |noise| {
            tree_of(&format!(
                r#""form":{{"depth":1,"kids":5}},"noise":{{"lenNoise":{noise},"death":0}}"#
            ))
            .nodes[2..]
                .iter()
                .map(|node| node.length)
                .collect::<Vec<_>>()
        };
        assert!(lengths(0.0).iter().all(|&length| length == 16.0 * 0.618));
        assert!(lengths(0.5).windows(2).all(|pair| pair[0] != pair[1]));
        assert!(lengths(0.5).iter().all(|&length| length > 0.0));
    }

    /// The wild pine of the test species, grown from `seed`.
    fn wild_pine(seed: u32) -> Tree {
        let species = load(include_str!("../../tests/species/wildpine.json")).unwrap();
        grow(&Resolved { seed, ..species })
    }

    /// How many branches of a tree are stubs.
    pub(crate) fn stubs(tree: &Tree) -> usize {
        tree.nodes.iter().filter(|node| node.stub).count()
    }

    #[test]
    fn shade_kills_the_wild_pines_low_branches() {
        assert_eq!([7, 11, 23].map(|seed| stubs(&wild_pine(seed))), [31, 7, 6]);
    }

    #[test]
    fn without_pruning_there_are_no_stubs() {
        assert_eq!(stubs(&tree_of(r#""world":{"prune":0}"#)), 0);
    }

    #[test]
    fn a_stub_is_a_short_side_branch_without_children() {
        let tree = wild_pine(7);
        assert!(stubs(&tree) > 0);
        tree.nodes.iter().filter(|node| node.stub).for_each(|node| {
            assert!(tree.kids(node).is_empty(), "{node:?}");
            assert!(node.length <= node.start_radius * 2.5, "{node:?}");
            assert_eq!(node.end_radius, node.start_radius * 0.55, "{node:?}");
        });
    }

    #[test]
    fn pruning_leaves_the_branches_above_the_shade_alone() {
        let pruned = |prune| {
            still_tree_of(&format!(
                r#""form":{{"depth":5,"deflect":0}},"world":{{"prune":{prune}}}"#
            ))
        };
        let (bare, full) = (pruned(0.5), pruned(0.0));
        let top = |tree: &Tree| {
            let last = tree.nodes.iter().filter(|node| node.generation == 5);
            last.map(|node| node.end().position.y).fold(0.0, f64::max)
        };
        assert!(stubs(&bare) > 0 && bare.nodes.len() < full.nodes.len());
        assert_eq!(top(&bare), top(&full));
    }

    #[test]
    fn a_tree_past_the_cap_is_cut_off_and_says_so() {
        let tree = still_tree_of(r#""form":{"depth":12,"kids":8,"baseR":8,"minR":0.02}"#);
        assert!(tree.capped);
        assert_eq!(tree.nodes.len(), MAX_NODES);
        // Every child there is has its parent, and no slice reaches past the arena.
        let kids: usize = tree.nodes.iter().map(|node| tree.kids(node).len()).sum();
        assert_eq!(kids, MAX_NODES - 1);
        assert_eq!(tree.ranks().len(), MAX_NODES);
    }

    #[test]
    fn a_tree_under_the_cap_is_whole() {
        let tree = still_tree_of(r#""form":{"depth":12,"baseR":8,"minR":0.02}"#);
        assert_eq!((tree.nodes.len(), tree.capped), (8191, false));
    }

    #[test]
    fn the_seed_picks_the_plant() {
        let seeded = |seed| tree_of(&format!(r#""seed":{seed},"form":{{"depth":5}}"#));
        assert_eq!(seeded(1), seeded(1));
        assert_ne!(seeded(1), seeded(2));
    }

    /// Every branch that has children, with them.
    fn forks(tree: &Tree) -> impl Iterator<Item = (&Node, &[Node])> {
        tree.nodes
            .iter()
            .map(|node| (node, tree.kids(node)))
            .filter(|(_, kids)| !kids.is_empty())
    }

    #[test]
    fn every_branch_lies_on_one_axis_and_only_leaders_carry_one_on() {
        // Noise at its worst, so that leaders die too and side branches come first at some forks.
        let tree = tree_of(r#""form":{"depth":7,"kids":3},"noise":{"death":0.9}"#);
        let axes: Vec<Vec<&Node>> = tree.axes().collect();
        assert_eq!(axes.iter().map(Vec::len).sum::<usize>(), tree.nodes.len());
        assert!(axes.iter().any(|axis| axis.len() > 2));
        axes.iter().for_each(|axis| {
            assert!(!axis[0].leads);
            axis.windows(2).for_each(|pair| {
                assert!(pair[1].leads);
                assert!(std::ptr::eq(&tree[pair[1].parent.unwrap()], pair[0]));
                assert_eq!(pair[1].key, pair[0].key.child(0));
            });
        });
        let leaderless = |(_, kids): &(&Node, &[Node])| !kids[0].leads;
        assert!(forks(&tree).any(|fork| leaderless(&fork)));
    }

    #[test]
    fn continuous_taper_has_no_step_along_an_axis() {
        let tree = still_tree_of(r#""form":{"depth":5,"kids":3,"radSide":0.5,"baseR":2}"#);
        assert_eq!(tree.nodes[0].start_radius, 2.0);
        assert!(forks(&tree).count() > 0);
        forks(&tree).for_each(|(node, kids)| {
            assert_eq!(kids[0].start_radius, node.end_radius);
            assert_eq!(kids[1].start_radius, node.start_radius * 0.5);
        });
    }

    #[test]
    fn stepped_taper_narrows_a_little_then_steps_at_the_fork() {
        let tree = still_tree_of(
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
        let tree = still_tree_of(r#""form":{"depth":12,"baseR":1,"minR":0.5}"#);
        assert!(tree.nodes.len() > 1);
        tree.nodes.iter().for_each(|node| {
            assert_eq!(tree.kids(node).is_empty(), node.end_radius < 0.5);
        });
    }
}
