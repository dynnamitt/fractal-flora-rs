//! Growth: a species becomes a tree, branch by branch. The tree is an arena: every branch is a
//! [`Node`] in one `Vec`, and branches name each other by [`NodeId`], never by reference.

pub mod bounds;
pub mod fork;
pub mod prune;
pub mod rank;
pub mod world;

use crate::maths::portable;
use crate::maths::streams::BranchKey;
use crate::maths::vector::Vec3;
use crate::species::Resolved;
use crate::species::kinds::{Phyllo, Taper};
use fork::{Kid, KidDraws, azimuths, kid_draws, kids_of, roll};
use prune::{STUB_END, STUB_LENGTH_PER_RADIUS, is_shaded, shade_height};
use std::ops::{Index, Range};
use world::{Frame, Joint, path};

/// How steeply bud death rises toward the last generation: the power of a child's share of the depth.
const DEATH_RISE: f64 = 1.5;
/// A leader's chance to die, as a share of a side branch's.
const LEADER_DEATH: f64 = 0.35;
/// How much of the angle jitter reaches a leader.
const LEADER_JITTER: f64 = 0.5;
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
            (false, Taper::Continuous) => self.kids[0].radius,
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
    fn kids(&self, shoot: Shoot, id: NodeId, end: Joint) -> impl Iterator<Item = Shoot> {
        let form = &self.species.form;
        let generation = shoot.generation + 1;
        let around = azimuths(roll(form.phyllo, shoot.azimuth, shoot.key), form.kids);
        self.kids
            .iter()
            .zip(around)
            .zip(kid_draws(shoot.key))
            .zip(0..)
            .filter(move |_| self.forks(shoot))
            .filter(move |&(((kid, _), draws), _)| !self.dies(kid, generation, draws))
            .map(move |(((kid, around), draws), index)| {
                let azimuth = around + self.azimuth_jitter(draws);
                let key = shoot.key.child(index);
                let length = shoot.length * kid.length * self.stretch(draws);
                let radius = self.fork_radius(shoot) * kid.radius;
                let stub = !kid.leads
                    && self
                        .shade
                        .is_some_and(|shade| is_shaded(end.position.y, shade, key));
                Shoot {
                    parent: Some(id),
                    key,
                    generation,
                    start: Joint {
                        position: end.position,
                        frame: self.aimed(end.frame, kid, azimuth, draws),
                    },
                    length: match stub {
                        true => length.min(radius * STUB_LENGTH_PER_RADIUS),
                        false => length,
                    },
                    radius,
                    azimuth,
                    stub,
                }
            })
    }

    /// Whether a bud dies before it grows: likelier toward the tips, and rarer for a leader.
    fn dies(&self, kid: &Kid, generation: u32, draws: KidDraws) -> bool {
        let height = f64::from(generation) / f64::from(self.species.form.depth);
        let share = match kid.leads {
            true => LEADER_DEATH,
            false => 1.0,
        };
        draws.death < self.species.noise.death * portable::pow(height, DEATH_RISE) * share
    }

    /// How far noise turns a child around its parent, in radians; a planar plant has no room to.
    fn azimuth_jitter(&self, draws: KidDraws) -> f64 {
        match self.species.form.phyllo {
            Phyllo::Planar => 0.0,
            _ => (draws.azimuth * self.species.noise.jitter).to_radians(),
        }
    }

    /// What noise multiplies a child's length by: 1 without noise, and never below 0.
    fn stretch(&self, draws: KidDraws) -> f64 {
        portable::exp(draws.length * self.species.noise.len_noise)
    }

    /// The frame a child starts with. All of this is measured from its parent's own frame, so it
    /// repeats at every scale: the fork curls over, turns to its azimuth, and opens by its angle.
    ///
    /// - `end`: the parent's frame at the fork.
    /// - `kid`: which child.
    /// - `azimuth`: its azimuth, in radians.
    /// - `draws`: its noise.
    fn aimed(&self, end: Frame, kid: &Kid, azimuth: f64, draws: KidDraws) -> Frame {
        let form = &self.species.form;
        let jitter = match kid.leads {
            true => self.species.noise.jitter * LEADER_JITTER,
            false => self.species.noise.jitter,
        };
        let angle = (kid.lean * form.angle + draws.angle * jitter).to_radians();
        let curled = end.tangent.rotated(end.normal, form.curl.to_radians());
        let hinge = end.normal.rotated(curled, azimuth);
        let tangent = curled.rotated(hinge, angle);
        Frame::along(
            tangent.normalized().unwrap_or(tangent),
            end.normal.rotated(hinge, angle),
        )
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
        shoots.extend(habit.kids(shoot, NodeId(nodes.len()), end));
        nodes.push(Node {
            parent: shoot.parent,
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

    /// The tree of an experimental species: core defaults plus `modules`, the rest of its JSON.
    pub(crate) fn tree_of(modules: &str) -> Tree {
        grow(&load(&format!(r#"{{"class":"experimental",{modules}}}"#)).unwrap())
    }

    /// [`tree_of`] without any noise: every bud lives and every angle is as the form says.
    pub(crate) fn still_tree_of(modules: &str) -> Tree {
        tree_of(&format!(
            r#"{modules},"noise":{{"jitter":0,"death":0,"lenNoise":0,"wobble":0}}"#
        ))
    }

    /// A tree's ids, in order.
    pub(crate) fn ids(tree: &Tree) -> impl Iterator<Item = NodeId> + use<> {
        (0..tree.nodes.len()).map(NodeId)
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
        ids(&tree)
            .skip(1)
            .for_each(|id| assert!(tree[id].parent.unwrap() < id, "{id:?}"));
    }

    #[test]
    fn the_kids_slices_hold_every_branch_once() {
        let tree = still_tree_of(r#""form":{"depth":4,"kids":3}"#);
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
        let tree = still_tree_of(r#""form":{"depth":1,"trunkLen":10,"lenLead":0.8,"lenSide":0.5}"#);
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
        let degrees: Vec<f64> = first_tangents(tree.kids(NodeId(0)))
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
        let tangents = first_tangents(tree.kids(NodeId(0)));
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
        let leader = first_tangents(tree.kids(NodeId(0)))[0];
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
    fn stubs(tree: &Tree) -> usize {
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
        let stubs: Vec<NodeId> = ids(&tree).filter(|&id| tree[id].stub).collect();
        assert!(!stubs.is_empty());
        stubs.iter().for_each(|&id| {
            let node = &tree[id];
            assert!(tree.kids(id).is_empty(), "{id:?}");
            assert!(node.length <= node.start_radius * 2.5, "{id:?}");
            assert_eq!(node.end_radius, node.start_radius * 0.55, "{id:?}");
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
        let kids: usize = ids(&tree).map(|id| tree.kids(id).len()).sum();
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
        ids(tree)
            .map(|id| (&tree[id], tree.kids(id)))
            .filter(|(_, kids)| !kids.is_empty())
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
        ids(&tree).for_each(|id| {
            assert_eq!(
                tree.kids(id).is_empty(),
                tree[id].end_radius < 0.5,
                "{id:?}"
            )
        });
    }
}
