//! The rig: bones through a grown tree that can be turned after it has grown. A bone is one step of
//! a branch, and turning it carries everything beyond it: the rest of the branch and all that grows
//! on it. Whatever wants to shape a tree makes a [`Pose`]; this module only applies it.

use super::{Node, NodeId, Tree};
use crate::maths::frame::Joint;
use crate::maths::motion::Motion;
use crate::maths::vector::Vec3;
use std::collections::BTreeMap;

/// A branch's name: the child number at every fork from the trunk up. The trunk's is empty. Unlike
/// a [`NodeId`], it still names the same branch when the tree has more forks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct BranchPath(pub Vec<u32>);

/// One turn of one bone.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    /// The branch the bone is in.
    pub branch: BranchPath,
    /// Where along the branch, 0 at its start and 1 at its end. The bone there turns, around the
    /// joint it starts from.
    pub share: f64,
    /// The unit vector it turns around, as the tree has grown: the turns below carry it along.
    pub axis: Vec3,
    /// How far, in radians, counter-clockwise seen from the axis' tip.
    pub angle: f64,
}

/// The turns that shape a tree. Two turns of one bone are made in order, both around axes as the
/// tree has grown, the first one carrying the second.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pose {
    /// The turns, in any order between bones.
    pub turns: Vec<Turn>,
}

impl Pose {
    /// The turns by the branch they are on, for the branches a tree has.
    fn by_branch(&self, tree: &Tree) -> BTreeMap<NodeId, Vec<&Turn>> {
        let placed = self
            .turns
            .iter()
            .filter_map(|turn| tree.find(&turn.branch).map(|id| (id, turn)));
        placed.fold(BTreeMap::new(), |mut by_branch, (id, turn)| {
            by_branch.entry(id).or_default().push(turn);
            by_branch
        })
    }
}

impl Tree {
    /// The branch a path leads to, or `None` if this tree doesn't have it.
    pub fn find(&self, path: &BranchPath) -> Option<NodeId> {
        path.0.iter().try_fold(NodeId(0), |id, &child| {
            let kids = self[id].kids.clone();
            kids.map(NodeId).find(|&kid| self[kid].child == child)
        })
    }

    /// The path that leads to a branch of this tree.
    pub fn path_of(&self, node: &Node) -> BranchPath {
        let parent = |node: &&Node| node.parent.map(|id| &self[id]);
        let down: Vec<u32> = std::iter::successors(Some(node), parent)
            .filter(|node| node.parent.is_some())
            .map(|node| node.child)
            .collect();
        BranchPath(down.into_iter().rev().collect())
    }

    /// This tree with its bones turned.
    ///
    /// - `pose`: the turns; one on a branch this tree doesn't have does nothing.
    ///
    /// Returns the posed tree: the same branches, lengths and radii, in other places. Without turns
    /// it is an equal tree.
    pub fn posed(&self, pose: &Pose) -> Tree {
        let turns = pose.by_branch(self);
        if turns.is_empty() {
            return self.clone();
        }
        let count = self.nodes.len();
        let start = (Vec::with_capacity(count), Vec::with_capacity(count));
        // A parent comes before its children, so the motion at its end is always known first.
        let (nodes, _) = self.nodes.iter().enumerate().fold(
            start,
            |(mut nodes, mut ends): (Vec<Node>, Vec<Motion>), (index, node)| {
                let carried = node
                    .parent
                    .map_or(Motion::STILL, |NodeId(parent)| ends[parent]);
                let turns = turns.get(&NodeId(index)).map_or(&[][..], Vec::as_slice);
                let (joints, end) = node.posed(carried, turns);
                nodes.push(Node {
                    joints,
                    ..node.clone()
                });
                ends.push(end);
                (nodes, ends)
            },
        );
        Tree {
            nodes,
            capped: self.capped,
        }
    }
}

impl Node {
    /// Its joints when its bones are turned, and the motion of its end.
    ///
    /// - `carried`: the motion of its parent's end.
    /// - `turns`: the turns on this branch.
    fn posed(&self, carried: Motion, turns: &[&Turn]) -> (Vec<Joint>, Motion) {
        let motions: Vec<Motion> = (0..self.steps())
            .scan(carried, |motion, step| {
                let pivot = self.joints[step].position;
                *motion = turns
                    .iter()
                    .filter(|turn| self.step_at(turn.share) == step)
                    .fold(*motion, |motion, turn| {
                        motion.after_turn(pivot, turn.axis, turn.angle)
                    });
                Some(*motion)
            })
            .collect();
        let start = carried.joint(self.joints[0]);
        // A branch leaves its parent the way its first bone goes. The trunk stands on the ground,
        // which doesn't tilt with it.
        let frame = match self.parent {
            Some(_) => motions[0].joint(self.joints[0]).frame,
            None => start.frame,
        };
        let steps = motions
            .iter()
            .zip(&self.joints[1..])
            .map(|(motion, &joint)| motion.joint(joint));
        let joints = std::iter::once(Joint { frame, ..start }).chain(steps);
        (joints.collect(), motions[motions.len() - 1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth::tests::tree_of;
    use std::f64::consts::{FRAC_PI_2, FRAC_PI_3};

    /// Lengths and coordinates agree within this.
    const TOLERANCE: f64 = 1e-9;
    const TOWARD_VIEWER: Vec3 = Vec3::new(0.0, 0.0, 1.0);

    /// A tree with noise, dead buds among it.
    fn wild() -> Tree {
        tree_of(r#""form":{"depth":5,"kids":3},"noise":{"death":0.4}"#)
    }

    fn turn(branch: &[u32], share: f64, axis: Vec3, angle: f64) -> Turn {
        Turn {
            branch: BranchPath(branch.to_vec()),
            share,
            axis,
            angle,
        }
    }

    fn pose(turns: &[Turn]) -> Pose {
        Pose {
            turns: turns.to_vec(),
        }
    }

    /// Whether `node` is `above` or grows on it, however far out.
    fn grows_on(tree: &Tree, node: &Node, above: NodeId) -> bool {
        std::iter::successors(Some(node), |node| node.parent.map(|id| &tree[id]))
            .any(|node| std::ptr::eq(node, &tree[above]))
    }

    #[test]
    fn a_pose_without_turns_gives_an_equal_tree() {
        let tree = wild();
        assert_eq!(tree.posed(&Pose::default()), tree);
    }

    #[test]
    fn a_turned_bone_carries_what_grows_beyond_it_and_nothing_else() {
        let tree = wild();
        let branch = BranchPath(vec![0, 0]);
        let id = tree.find(&branch).unwrap();
        // Generation 2 takes 4 steps, so this is its third bone.
        let (step, axis) = (2, Vec3::new(0.6, 0.0, 0.8));
        let posed = tree.posed(&pose(&[turn(&branch.0, 0.6, axis, FRAC_PI_3)]));
        let pivot = tree[id].joints[step].position;
        let turned = |point: Vec3| pivot + (point - pivot).rotated(axis, FRAC_PI_3);
        let mut carried = 0;
        tree.nodes.iter().zip(&posed.nodes).for_each(|(old, new)| {
            old.joints
                .iter()
                .zip(&new.joints)
                .enumerate()
                .for_each(|(joint, (from, to))| {
                    let beyond = match std::ptr::eq(old, &tree[id]) {
                        true => joint > step,
                        false => grows_on(&tree, old, id),
                    };
                    let (place, way) = match beyond {
                        true => (
                            turned(from.position),
                            from.frame.tangent.rotated(axis, FRAC_PI_3),
                        ),
                        false => (from.position, from.frame.tangent),
                    };
                    carried += usize::from(beyond);
                    assert!((to.position - place).length() < TOLERANCE, "{old:?}");
                    assert!((to.frame.tangent - way).length() < TOLERANCE, "{old:?}");
                });
        });
        assert!(carried > 10);
    }

    #[test]
    fn turns_carry_the_turns_beyond_them() {
        let tree = tree_of(
            r#""form":{"depth":1,"trunkLen":12},"world":{"gravity":0,"light":0},"noise":{"wobble":0}"#,
        );
        // Up 4 cm, then toward -X. The second turn's axis was +Y and is carried to -X, so it only
        // turns the branch around its own length.
        let posed = tree.posed(&pose(&[
            turn(&[], 0.4, TOWARD_VIEWER, FRAC_PI_2),
            turn(&[], 0.7, Vec3::UP, FRAC_PI_2),
        ]));
        let end = posed.nodes[0].end();
        assert!((end.position - Vec3::new(-8.0, 4.0, 0.0)).length() < TOLERANCE);
        assert!((end.frame.tangent - Vec3::new(-1.0, 0.0, 0.0)).length() < TOLERANCE);
        // +Z turned around +Y is +X, and that turned toward the viewer's left is +Y.
        assert!((end.frame.normal - Vec3::UP).length() < TOLERANCE);
    }

    #[test]
    fn a_posed_tree_holds_together() {
        let tree = wild();
        let posed = tree.posed(&pose(&[
            turn(&[], 0.1, TOWARD_VIEWER, 1.0),
            turn(&[0], 0.0, Vec3::UP, -2.0),
            turn(&[0, 1], 0.9, Vec3::new(1.0, 0.0, 0.0), 2.5),
        ]));
        assert_ne!(posed, tree);
        posed.nodes.iter().zip(&tree.nodes).for_each(|(new, old)| {
            if let Some(parent) = new.parent {
                assert_eq!(new.joints[0].position, posed[parent].end().position);
            }
            let step = old.length / old.steps() as f64;
            new.joints.windows(2).for_each(|pair| {
                let run = pair[1].position - pair[0].position;
                assert!((run - pair[1].frame.tangent * step).length() < TOLERANCE);
            });
        });
    }

    #[test]
    fn a_branch_starts_the_way_its_first_bone_turns_and_the_trunk_flat_on_the_ground() {
        let tree = wild();
        let posed = tree.posed(&pose(&[
            turn(&[], 0.0, TOWARD_VIEWER, 0.5),
            turn(&[0], 0.0, TOWARD_VIEWER, -0.5),
        ]));
        assert_eq!(posed.nodes[0].joints[0], tree.nodes[0].joints[0]);
        let leader = tree.find(&BranchPath(vec![0])).unwrap();
        let [new, old] = [&posed, &tree].map(|tree| tree[leader].joints[0].frame);
        assert!((new.tangent - old.tangent).length() < TOLERANCE);
        assert!((new.normal - old.normal).length() < TOLERANCE);
    }

    #[test]
    fn a_path_leads_to_its_branch_past_dead_buds() {
        let tree = wild();
        assert_eq!(tree.find(&BranchPath::default()), Some(NodeId(0)));
        tree.nodes.iter().enumerate().for_each(|(index, node)| {
            assert_eq!(tree.find(&tree.path_of(node)), Some(NodeId(index)));
        });
        let skips = |node: &Node| (0..).zip(tree.kids(node)).any(|(n, kid)| kid.child != n);
        assert!(tree.nodes.iter().any(skips), "no bud died before a sibling");
    }

    #[test]
    fn a_path_names_the_same_branch_when_the_tree_has_more_forks() {
        let aged = |depth| {
            tree_of(&format!(
                r#""form":{{"depth":{depth}}},"noise":{{"death":0}}"#
            ))
        };
        let (young, old) = (aged(3), aged(6));
        assert!(young.nodes.len() > 10);
        young.nodes.iter().for_each(|node| {
            let same = old.find(&young.path_of(node)).unwrap();
            assert_eq!(old[same].key, node.key);
        });
    }

    #[test]
    fn a_turn_on_a_branch_the_tree_lacks_does_nothing() {
        let tree = wild();
        let missing = turn(&[0, 7], 0.5, Vec3::UP, 1.0);
        assert_eq!(tree.find(&missing.branch), None);
        assert_eq!(tree.posed(&pose(&[missing])), tree);
    }
}
