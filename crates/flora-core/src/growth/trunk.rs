//! The trunk's line: how `form.trunkLean`, `trunkBend`, `trunkBends` and `trunkBendRatio` shape the
//! trunk and the leaders that carry it on, as a pose of the grown tree.

use super::pose::{BranchPath, Pose, Turn};
use super::{Node, Tree, grow};
use crate::maths::frame::Joint;
use crate::maths::portable;
use crate::maths::vector::Vec3;
use crate::species::Resolved;
use crate::species::fields::Form;
use std::f64::consts::{FRAC_PI_3, PI};

/// A `trunkBendRatio` this near to 1 makes even bends: its logarithm is too small to divide by.
const EVEN: f64 = 1e-9;
/// The farthest a trunk is turned where it leaves the ground, however strong its lean and bend.
const FOOT_LIMIT: f64 = FRAC_PI_3;
/// How much of its length a trunk has risen at least, until it is its own radius above the ground.
/// A little less than one at [`FOOT_LIMIT`] rises, so that only a trunk that already grew toward
/// the ground is held up.
const LEAST_RISE: f64 = 0.4;
/// How sharply a bent trunk may turn from one step to the next before its steps are split, in
/// radians: 15°.
const SHARPEST: f64 = PI / 12.0;
/// The most pieces a step of a bent trunk is split into. Every natural bend stays under
/// [`SHARPEST`] with fewer; many strong bends on a short trunk keep some corners.
const MOST_PIECES: usize = 8;
/// What a trunk turns around: straight away from the viewer, so that a positive angle goes toward +X.
const AWAY: Vec3 = Vec3::new(0.0, 0.0, -1.0);

/// A species' tree in its final shape: grown, then posed.
///
/// - `resolved`: the species.
///
/// Returns the tree that [`grow`] gives, with its trunk leaned and bent.
pub fn shaped(resolved: &Resolved) -> Tree {
    let tree = grow(resolved);
    match Line::of(&resolved.form) {
        None => tree,
        Some(line) => {
            let tree = line.smoothed(tree);
            let pose = line.pose(&tree);
            tree.posed(&pose)
        }
    }
}

/// The line a trunk follows. It lies in the plane that faces the viewer.
#[derive(Clone, Copy, Debug)]
struct Line {
    /// The tilt of the line that the trunk swings around, in radians.
    lean: f64,
    /// How far the trunk swings off that line, in radians.
    bend: f64,
    /// How many times it bows out on its way up.
    bends: f64,
    /// The length of each bend over the one below it.
    ratio: f64,
}

/// One step of the trunk's axis.
struct Bone {
    /// The branch it is in.
    branch: BranchPath,
    /// Its middle, as a share of that branch's length.
    share: f64,
    /// How far it is turned from the way it grew, in radians; toward +X is positive.
    heading: f64,
}

impl Line {
    /// The line of a form, or `None` for a trunk that stays as it has grown.
    fn of(form: &Form) -> Option<Line> {
        let line = Line {
            lean: form.trunk_lean.to_radians(),
            bend: form.trunk_bend.to_radians(),
            bends: form.trunk_bends,
            ratio: form.trunk_bend_ratio,
        };
        (line.lean != 0.0 || line.bend != 0.0).then_some(line)
    }

    /// How many bends lie below a point of the trunk. The bends' lengths are a geometric series, so
    /// their number is a logarithm of the length, unless they are even.
    ///
    /// - `share`: how far up the trunk's whole length, from 0 to 1.
    fn bends_below(&self, share: f64) -> f64 {
        match (self.ratio - 1.0).abs() < EVEN {
            true => share * self.bends,
            false => {
                let past_the_top = portable::pow(self.ratio, self.bends);
                portable::ln(1.0 - share * (1.0 - past_the_top)) / portable::ln(self.ratio)
            }
        }
    }

    /// How far the trunk is turned from the way it grew, in radians; toward +X is positive.
    ///
    /// - `share`: how far up the trunk's whole length, from 0 to 1.
    fn heading(&self, share: f64) -> f64 {
        let bends = self.bends_below(share);
        let heading = self.lean + self.bend * portable::cos(PI * bends);
        // Halfway up the first bend the swing is over and only the lean is left, which is never
        // past the limit: the trunk takes over from there without a jump.
        match bends < 0.5 {
            true => heading.clamp(-FOOT_LIMIT, FOOT_LIMIT),
            false => heading,
        }
    }

    /// The bones of a trunk's axis, from the ground up.
    ///
    /// - `tree`: the tree.
    /// - `pieces`: how many bones to make of each step.
    fn bones(&self, tree: &Tree, pieces: usize) -> Vec<Bone> {
        let axis = trunk_axis(tree);
        let whole: f64 = axis.iter().map(|node| node.length).sum();
        let starts = axis.iter().scan(0.0, |below, node| {
            let start = *below;
            *below += node.length;
            Some(start)
        });
        let on_branch = |(node, start): (&&Node, f64)| {
            let (branch, length) = (tree.path_of(node), node.length);
            let count = node.steps() * pieces;
            (0..count).map(move |bone| {
                let share = (bone as f64 + 0.5) / count as f64;
                Bone {
                    branch: branch.clone(),
                    share,
                    heading: self.heading((start + length * share) / whole),
                }
            })
        };
        axis.iter().zip(starts).flat_map(on_branch).collect()
    }

    /// A tree whose trunk has enough steps to follow this line without a sharp corner, as far as
    /// [`MOST_PIECES`] goes.
    fn smoothed(&self, tree: Tree) -> Tree {
        let is_smooth = |&pieces: &usize| {
            let bones = self.bones(&tree, pieces);
            let turn = |pair: &[Bone]| (pair[1].heading - pair[0].heading).abs();
            bones.windows(2).map(turn).all(|turn| turn <= SHARPEST)
        };
        let pieces = (1..MOST_PIECES).find(is_smooth).unwrap_or(MOST_PIECES);
        let axis = trunk_axis(&tree);
        let on_the_axis = |node: &Node| axis.iter().any(|on| std::ptr::eq(*on, node));
        let nodes = tree.nodes.iter().map(|node| match on_the_axis(node) {
            true => node.split(pieces),
            false => node.clone(),
        });
        Tree {
            nodes: nodes.collect(),
            capped: tree.capped,
        }
    }

    /// The bones of a trunk's axis, one for each step, turned back up where the way the trunk grew and
    /// this line together would take it into the ground.
    ///
    /// - `tree`: the tree.
    fn bones_above_ground(&self, tree: &Tree) -> Vec<Bone> {
        let steps = trunk_axis(tree).into_iter().flat_map(|node| {
            let narrowing = (node.end_radius - node.start_radius) / node.steps() as f64;
            let ends = node.joints.windows(2).zip(1..);
            ends.map(move |(pair, step)| {
                let radius = node.start_radius + narrowing * f64::from(step);
                (pair[1].position - pair[0].position, radius)
            })
        });
        let held_up = |(height, length): &mut (f64, f64),
                       (bone, (run, radius)): (Bone, (Vec3, f64))| {
            *length += run.length();
            let lowest = f64::min(radius, *length * LEAST_RISE);
            let heading = held_up(bone.heading, run, lowest - *height);
            *height += run.y * portable::cos(heading) - run.x * portable::sin(heading);
            Some(Bone { heading, ..bone })
        };
        let bones = self.bones(tree, 1).into_iter().zip(steps);
        bones.scan((0.0, 0.0), held_up).collect()
    }

    /// The pose that bends a tree's trunk along this line. Every side branch turns back where it
    /// starts, so it goes with the trunk and still points the way it has grown.
    fn pose(&self, tree: &Tree) -> Pose {
        let bones = self.bones_above_ground(tree);
        let turn = |branch: BranchPath, share: f64, angle: f64| Turn {
            branch,
            share,
            axis: AWAY,
            angle,
        };
        let along = bones.iter().scan(0.0, |heading, bone| {
            let angle = bone.heading - *heading;
            *heading = bone.heading;
            Some(turn(bone.branch.clone(), bone.share, angle))
        });
        let back = trunk_axis(tree).into_iter().flat_map(|node| {
            let branch = tree.path_of(node);
            let last = bones.iter().rfind(|bone| bone.branch == branch);
            let heading = last.map_or(0.0, |bone| bone.heading);
            let sides = tree.kids(node).iter().filter(|kid| !kid.leads);
            sides.map(move |kid| turn(tree.path_of(kid), 0.0, -heading))
        });
        Pose {
            turns: along.chain(back).collect(),
        }
    }
}

/// A step's heading, turned no farther from upright than lets the step rise enough.
///
/// - `heading`: how far the step is turned from the way it grew, in radians; toward +X is positive.
/// - `run`: the step as it grew.
/// - `rise`: how far up it must go at least; below 0 it may go down.
fn held_up(heading: f64, run: Vec3, rise: f64) -> f64 {
    // The turn keeps the step's depth, so only what the viewer sees of it can rise.
    let seen = (run.x * run.x + run.y * run.y).sqrt();
    if seen == 0.0 {
        return heading;
    }
    let grown = portable::acos((run.y / seen).clamp(-1.0, 1.0)).copysign(run.x);
    let slant = grown + heading;
    match seen * portable::cos(slant) >= rise {
        true => heading,
        false => portable::acos((rise / seen).clamp(-1.0, 1.0)).copysign(slant) - grown,
    }
}

/// The trunk and the leaders that carry it on.
fn trunk_axis(tree: &Tree) -> Vec<&Node> {
    tree.axes().next().expect("a tree has a trunk")
}

impl Node {
    /// This branch with every step cut into equal pieces.
    ///
    /// - `pieces`: how many; at least 1.
    fn split(&self, pieces: usize) -> Node {
        let cut = |pair: &[Joint]| {
            let (from, to) = (pair[0], pair[1]);
            let run = to.position - from.position;
            let inner = (1..pieces).map(move |piece| Joint {
                position: from.position + run * (piece as f64 / pieces as f64),
                ..to
            });
            inner.chain([to])
        };
        let start = std::iter::once(self.joints[0]);
        Node {
            joints: start.chain(self.joints.windows(2).flat_map(cut)).collect(),
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth::MAX_NODES;
    use crate::growth::tests::species_of;

    /// Lengths, coordinates and angles agree within this.
    const TOLERANCE: f64 = 1e-9;

    /// A species without noise or forces, with three children at every fork, so its leaders go
    /// straight on and its trunk only bends by its fields.
    fn still(trunk: &str) -> Resolved {
        species_of(&format!(
            r#""form":{{"depth":6,"kids":3,{trunk}}},"world":{{"gravity":0,"light":0}},
            "noise":{{"jitter":0,"death":0,"lenNoise":0,"wobble":0}}"#
        ))
    }

    /// The same with every kind of noise and force.
    fn wild(trunk: &str) -> Resolved {
        species_of(&format!(r#""form":{{"depth":6,"kids":3,{trunk}}}"#))
    }

    fn line(trunk: &str) -> Line {
        Line::of(&still(trunk).form).unwrap()
    }

    /// How far a direction in the viewer's plane points off from upright, in degrees.
    fn degrees(tangent: Vec3) -> f64 {
        portable::acos(tangent.y).to_degrees() * tangent.x.signum()
    }

    /// The heading of every step of the trunk's axis, in degrees.
    fn headings(tree: &Tree) -> Vec<f64> {
        let axis = tree.axes().next().unwrap();
        let steps = axis.iter().flat_map(|node| &node.joints[1..]);
        steps.map(|joint| degrees(joint.frame.tangent)).collect()
    }

    /// The branches that start at the trunk's axis and don't carry it on.
    fn sides(tree: &Tree) -> Vec<&Node> {
        let axis = tree.axes().next().unwrap();
        let kids = axis.iter().flat_map(|node| tree.kids(node));
        kids.filter(|kid| !kid.leads).collect()
    }

    #[test]
    fn a_trunk_without_lean_or_bend_stays_as_it_grew() {
        [wild(r#""trunkBends":4"#), wild(r#""trunkLean":0"#)]
            .iter()
            .for_each(|species| assert_eq!(shaped(species), grow(species)));
    }

    #[test]
    fn a_lean_tilts_the_whole_trunk_by_its_angle() {
        let headings = headings(&shaped(&still(r#""trunkLean":25"#)));
        assert!(headings.len() > 20);
        headings
            .iter()
            .for_each(|heading| assert!((heading - 25.0).abs() < 1e-6, "{headings:?}"));
    }

    /// Checks where each of three bends ends, as shares of the trunk's length.
    fn assert_bends_end_at(ratio: &str, ends: [f64; 4]) {
        let line = line(&format!(
            r#""trunkBend":30,"trunkBends":3,"trunkBendRatio":{ratio}"#
        ));
        (0..).zip(ends).for_each(|(bends, share)| {
            let below = line.bends_below(share);
            assert!(
                (below - f64::from(bends)).abs() < 1e-6,
                "{below} at {share}"
            );
        });
    }

    #[test]
    fn each_bend_is_as_much_longer_than_the_one_below_as_the_ratio_says() {
        let even = [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0];
        assert_bends_end_at("0.5", [0.0, 4.0 / 7.0, 6.0 / 7.0, 1.0]);
        assert_bends_end_at("1", even);
        assert_bends_end_at("2", [0.0, 1.0 / 7.0, 3.0 / 7.0, 1.0]);
        // Next to 1, where the logarithm gives out, it is as good as even.
        assert_bends_end_at("1.0000000000000002", even);
        assert_bends_end_at("1.00000001", even);
    }

    #[test]
    fn a_bend_swings_to_both_sides_of_the_lean() {
        let line = line(r#""trunkLean":10,"trunkBend":30,"trunkBendRatio":1"#);
        let swings = [(0.0, 40.0), (0.5, -20.0), (1.0, 40.0)];
        swings.iter().for_each(|&(share, want)| {
            let got = line.heading(share).to_degrees();
            assert!((got - want).abs() < 1e-6, "{got} at {share}");
        });
    }

    #[test]
    fn the_leaders_bend_with_the_trunk() {
        let tree = shaped(&still(r#""trunkBend":40"#));
        let headings = headings(&tree);
        let (low, high) = headings.iter().fold((0.0_f64, 0.0_f64), |(low, high), &h| {
            (low.min(h), high.max(h))
        });
        assert!(low < -39.0 && high > 39.0, "{low} to {high}");
        // The trunk's own shoot ends long before the second swing to the right.
        assert!(headings[headings.len() - 1] > 35.0, "{headings:?}");
    }

    #[test]
    fn a_negative_bend_is_the_mirror_image() {
        let of = |bend| headings(&shaped(&still(&format!(r#""trunkBend":{bend}"#))));
        assert!(of(40)[0] > 30.0);
        of(40)
            .iter()
            .zip(of(-40))
            .for_each(|(right, left)| assert!((right + left).abs() < 1e-6));
    }

    #[test]
    fn side_branches_move_with_the_trunk_and_keep_their_direction() {
        let (fields, straight) = (r#""trunkLean":20,"trunkBend":60"#, r#""trunkLean":0"#);
        let (bent, grown) = (shaped(&wild(fields)), grow(&wild(straight)));
        let (new, old) = (sides(&bent), sides(&grown));
        assert!(old.len() >= 8 && new.len() == old.len());
        new.iter().zip(&old).for_each(|(new, old)| {
            let shift = new.joints[0].position - old.joints[0].position;
            assert!(shift.length() > 0.1);
            new.joints.iter().zip(&old.joints).for_each(|(new, old)| {
                assert!((new.position - old.position - shift).length() < TOLERANCE);
                assert!((new.frame.tangent - old.frame.tangent).length() < TOLERANCE);
                assert!((new.frame.normal - old.frame.normal).length() < TOLERANCE);
            });
        });
    }

    #[test]
    fn side_branches_keep_their_direction_where_the_leader_died() {
        let species = |fields: &str| {
            species_of(&format!(
                r#""form":{{"depth":6,"kids":3{fields}}},"noise":{{"death":0.9}}"#
            ))
        };
        let leaderless = |seed| {
            let tree = grow(&Resolved {
                seed,
                ..species("")
            });
            let axis = trunk_axis(&tree);
            !tree.kids(axis[axis.len() - 1]).is_empty()
        };
        let seeds: Vec<u32> = (0..64).filter(|&seed| leaderless(seed)).collect();
        assert!(seeds.len() > 5);
        seeds.iter().for_each(|&seed| {
            let of = |fields| Resolved {
                seed,
                ..species(fields)
            };
            let bent = shaped(&of(r#","trunkLean":20,"trunkBend":60"#));
            let grown = grow(&of(""));
            sides(&bent)
                .iter()
                .zip(sides(&grown))
                .for_each(|(new, old)| {
                    let turned = new.joints[0].frame.tangent - old.joints[0].frame.tangent;
                    assert!(turned.length() < TOLERANCE, "seed {seed}");
                });
        });
    }

    #[test]
    fn a_tree_cut_off_at_the_cap_still_says_so_when_it_is_bent() {
        let tree = shaped(&species_of(
            r#""form":{"depth":12,"kids":8,"baseR":8,"minR":0.02,"trunkBend":40}"#,
        ));
        assert!(tree.capped);
        assert_eq!(tree.nodes.len(), MAX_NODES);
    }

    #[test]
    fn a_strong_bend_is_smooth() {
        let headings = headings(&shaped(&still(r#""trunkBend":100"#)));
        let sharpest = headings
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0, f64::max);
        assert!((5.0..=15.0).contains(&sharpest), "{sharpest}");
    }

    #[test]
    fn a_split_trunk_keeps_its_length_and_its_forks() {
        let trunk = |tree: &Tree| {
            let axis = tree.axes().next().unwrap();
            axis.iter()
                .map(|node| {
                    let run = |pair: &[Joint]| (pair[1].position - pair[0].position).length();
                    node.joints.windows(2).map(run).sum::<f64>()
                })
                .collect::<Vec<f64>>()
        };
        let (bent, grown) = (still(r#""trunkBend":100"#), still(r#""trunkBend":0"#));
        let (bent, grown) = (shaped(&bent), grow(&grown));
        assert!(bent.nodes[0].steps() > grown.nodes[0].steps());
        assert_eq!(bent.nodes.len(), grown.nodes.len());
        trunk(&bent)
            .iter()
            .zip(trunk(&grown))
            .for_each(|(new, old)| assert!((new - old).abs() < TOLERANCE, "{new} not {old}"));
    }

    #[test]
    fn a_step_is_held_up_only_as_far_as_it_must() {
        let run = Vec3::new(1.0, 1.0, 5.0);
        let rise = |heading: f64| run.rotated(AWAY, heading).y;
        // It grew 45° toward +X: it still rises after 30° more, but not after 60° or 170°.
        assert_eq!(held_up(PI / 6.0, run, 0.2), PI / 6.0);
        [PI / 3.0, 17.0 * PI / 18.0].iter().for_each(|&heading| {
            let held = held_up(heading, run, 0.2);
            assert!((rise(held) - 0.2).abs() < TOLERANCE && held < heading);
        });
        // One that can't rise enough goes straight up, and one that may sink is left alone.
        assert!((rise(held_up(0.0, run, 9.0)) - 2.0_f64.sqrt()).abs() < TOLERANCE);
        assert_eq!(held_up(3.0, run, -9.0), 3.0);
        assert_eq!(held_up(1.0, Vec3::new(0.0, 0.0, 1.0), 1.0), 1.0);
    }

    #[test]
    fn the_foot_never_leans_far_enough_to_enter_the_ground() {
        let steepest = line(r#""trunkLean":60,"trunkBend":110"#);
        assert!((steepest.heading(0.0) - PI / 3.0).abs() < TOLERANCE);
        // No jump where the limit ends, halfway up the first bend.
        let headings: Vec<f64> = (0..=1000)
            .map(|step| steepest.heading(f64::from(step) / 1000.0))
            .collect();
        let jumps = headings.windows(2).map(|pair| (pair[1] - pair[0]).abs());
        assert!(jumps.fold(0.0, f64::max) < 0.02);
    }
}
