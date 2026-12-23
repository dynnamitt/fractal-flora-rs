//! A grown tree as a mesh: one swept tube per axis, and its foliage as cards.

use super::shapes::{Profile, tube};
use super::{Mesh, Part};
use crate::foliage::cards_of;
use crate::growth::{Node, Tree};
use crate::maths::frame::{Frame, Joint};
use crate::maths::vector::Vec3;
use crate::species::Resolved;
use std::f64::consts::FRAC_1_SQRT_2;

/// A ring is spare when the outline without it stays within this share of its radius.
const SPARE: f64 = 0.08;
/// An axis that starts under this share of the trunk's radius is a twig, with fewer sides.
const TWIG: f64 = 0.15;

/// How far past a fork whose leader died the wood goes on at least, over its radius there.
const SNAG: f64 = 0.9;

/// How an axis ends: the outline's points from its last joint on, as shares of the radius there:
/// how far past the joint, and how thick.
type End = [(f64, f64)];
/// Narrowed to nothing at the last joint.
const POINT: &End = &[(0.0, 0.0)];
/// Cut straight off at the last joint.
const FLAT: &End = &[(0.0, 1.0)];
/// Rounded off past the last joint, as half a ball.
const DOME: &End = &[(0.0, 1.0), (FRAC_1_SQRT_2, FRAC_1_SQRT_2), (1.0, 0.0)];

/// A point of an axis' outline: where the axis runs, and how thick the wood is there. A last
/// radius of 0 is a tip.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Outline {
    position: Vec3,
    radius: f64,
}

/// The mesh of a tree: one tube along every axis, from the ground or the parent's middle out to its
/// last leader's end. A living tip closes to a point and a stub ends in a flat cap. So does an axis
/// whose leader died and left side branches, a little past the fork. Soft stems (`wood.domes`)
/// round every end instead.
///
/// - `tree`: the tree.
/// - `resolved`: the species it grew from.
///
/// Returns every axis as one mesh, all of it [`Part::Stem`], with the tree's foliage as its cards.
pub fn of_tree(tree: &Tree, resolved: &Resolved) -> Mesh {
    let tubes = tree.axes().map(|axis| tube_of(&axis, tree, resolved));
    Mesh {
        cards: cards_of(tree, resolved),
        ..Mesh::concat(tubes)
    }
}

/// The tube along one axis of a tree.
///
/// - `axis`: its branches, from the first out; at least 1.
/// - `tree`: the tree.
/// - `resolved`: the species it grew from.
fn tube_of(axis: &[&Node], tree: &Tree, resolved: &Resolved) -> Mesh {
    let profile = profile_of(axis[0].start_radius, tree.nodes[0].start_radius);
    tube(&rings_of(axis, tree, resolved), profile, Part::Stem)
}

/// The rings of the tube along one axis: the same arguments as [`tube_of`].
fn rings_of(axis: &[&Node], tree: &Tree, resolved: &Resolved) -> Vec<(Joint, f64)> {
    let last = axis[axis.len() - 1];
    let start = axis[0].joints[0].frame;
    let outline = without_spares(&outline(axis, &end_of(last, tree, resolved)));
    let rings = rings(&outline, start);
    match axis[0].parent {
        None => resting_on_the_ground(rings, start.tangent),
        Some(_) => rings,
    }
}

/// How the axis of a tree ends.
///
/// - `last`: the axis' last branch.
/// - `tree`: the tree.
/// - `resolved`: the species it grew from.
fn end_of(last: &Node, tree: &Tree, resolved: &Resolved) -> Vec<(f64, f64)> {
    let end = match (resolved.wood.domes, last.stub, tree.kids(last)) {
        (true, _, _) => DOME,
        (_, true, _) => FLAT,
        (_, _, []) => POINT,
        (_, _, sides) => return vec![(snag_past(last, sides), 1.0)],
    };
    end.to_vec()
}

/// How far past its fork a snag is cut off, over its radius: far enough to cover where its side
/// branches start. One that stands square to it takes the most, as it may on a trunk that bends.
///
/// - `last`: the branch whose leader died.
/// - `sides`: the side branches it has.
fn snag_past(last: &Node, sides: &[Node]) -> f64 {
    let along = last.end().frame.tangent;
    let reach = |side: &Node| {
        let lean = side.joints[0].frame.tangent.dot(along);
        side.start_radius * (1.0 - lean * lean).max(0.0).sqrt()
    };
    let farthest = sides.iter().map(reach).fold(0.0, f64::max);
    SNAG.max(farthest / last.end_radius)
}

/// A trunk's rings, each one that would dip into the ground tilted until it rests on it. A thick
/// trunk has them where it leaves the ground at a slant.
///
/// - `rings`: the rings, the first one on the ground.
/// - `up`: the way straight up from the ground.
fn resting_on_the_ground(rings: Vec<(Joint, f64)>, up: Vec3) -> Vec<(Joint, f64)> {
    let ground = rings[0].0.position;
    let rested = |(joint, radius): (Joint, f64)| {
        let height = (joint.position - ground).dot(up);
        // How far the ring may stand from level: the sine of that angle.
        let most = (height / radius.max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
        let tangent = joint.frame.tangent;
        let rise = tangent.dot(up);
        let sideways = tangent - up * rise;
        let frame = match sideways.normalized() {
            Some(side) if sideways.length() > most => {
                let level = up * (1.0 - most * most).sqrt().copysign(rise);
                Frame::along(level + side * most, joint.frame.normal)
            }
            _ => joint.frame,
        };
        (Joint { frame, ..joint }, radius)
    };
    rings.into_iter().map(rested).collect()
}

/// What the tube of an axis looks like cut across.
///
/// - `radius`: the radius it starts with.
/// - `trunk_radius`: the radius the trunk starts with.
fn profile_of(radius: f64, trunk_radius: f64) -> Profile {
    match radius < TWIG * trunk_radius {
        true => Profile::TWIG,
        false => Profile::WOOD,
    }
}

/// An axis' outline, joint by joint. A fork is one point, as thick as the branch below it: where
/// stepped taper starts the leader thinner, the step becomes a slope up to the leader's next joint.
///
/// - `axis`: its branches, from the first out; at least 1.
/// - `end`: how it ends.
fn outline(axis: &[&Node], end: &End) -> Vec<Outline> {
    let first = Outline {
        position: axis[0].joints[0].position,
        radius: axis[0].start_radius,
    };
    let steps = axis.iter().flat_map(|node| {
        let narrowing = (node.end_radius - node.start_radius) / node.steps() as f64;
        let joints = node.joints.iter().enumerate().skip(1);
        joints.map(move |(step, joint)| Outline {
            position: joint.position,
            radius: node.start_radius + narrowing * step as f64,
        })
    });
    let body: Vec<Outline> = std::iter::once(first).chain(steps).collect();
    let last = axis[axis.len() - 1];
    let (joint, radius) = (last.end(), last.end_radius);
    let closing = end.iter().map(|&(past, thick)| Outline {
        position: joint.position + joint.frame.tangent * (radius * past),
        radius: radius * thick,
    });
    // `end` says what becomes of the last joint.
    let before = body[..body.len() - 1].iter().copied();
    before.chain(closing).collect()
}

/// An outline without the points that a straight run past them already gives (Ramer, Douglas and
/// Peucker's way): the point farthest off the run from first to last stays if it is farther than
/// [`SPARE`], and splits the outline into two that are treated alike.
fn without_spares(outline: &[Outline]) -> Vec<Outline> {
    let [first, between @ .., last] = outline else {
        return outline.to_vec();
    };
    let farthest = between
        .iter()
        .map(|point| point.off(first, last))
        .enumerate()
        .max_by(|(_, one), (_, other)| one.total_cmp(other));
    match farthest {
        Some((index, off)) if off > SPARE => {
            let split = index + 1;
            let below = without_spares(&outline[..=split]);
            let above = without_spares(&outline[split..]);
            // The split point ends one half and starts the other.
            [&below, &above[1..]].concat()
        }
        _ => vec![*first, *last],
    }
}

impl Outline {
    /// How far this point lies off the straight run between two others, in place and in radius
    /// together, over its own radius.
    fn off(&self, from: &Outline, to: &Outline) -> f64 {
        let run = to.position - from.position;
        let along = (self.position - from.position).dot(run) / run.dot(run).max(f64::MIN_POSITIVE);
        let share = along.clamp(0.0, 1.0);
        let position = from.position + run * share;
        let radius = from.radius + (to.radius - from.radius) * share;
        ((self.position - position).length() + (self.radius - radius).abs()) / self.radius
    }
}

/// The rings a tube has along an outline.
///
/// - `outline`: at least 2 points.
/// - `start`: the frame of the first ring.
fn rings(outline: &[Outline], start: Frame) -> Vec<(Joint, f64)> {
    let ring = |(point, frame): (&Outline, Frame)| {
        let position = point.position;
        (Joint { position, frame }, point.radius)
    };
    outline
        .iter()
        .zip(frames(outline, start))
        .map(ring)
        .collect()
}

/// The frame of every ring of an outline. A ring between two runs leans halfway from one to the
/// other, so both reach it without a gap or a step; the last one stands square to its run. Each
/// normal turns as little as it can from the one before, so the sides of the tube don't twist.
///
/// - `outline`: at least 2 points.
/// - `start`: the first ring's frame.
fn frames(outline: &[Outline], start: Frame) -> Vec<Frame> {
    let runs: Vec<Vec3> = outline
        .windows(2)
        .map(|pair| pair[1].position - pair[0].position)
        // A run too short to have a direction goes on as the axis started.
        .map(|run| run.normalized().unwrap_or(start.tangent))
        .collect();
    // The last run is its own next, so its ring stands square to it.
    let nexts = runs.iter().skip(1).chain(runs.last());
    // Two runs that go exactly there and back have no halfway.
    let leaning = runs
        .iter()
        .zip(nexts)
        .map(|(&run, &next)| (run + next).normalized().unwrap_or(run));
    let turned = leaning.scan(start, |frame, tangent| {
        *frame = Frame::along(tangent, frame.normal);
        Some(*frame)
    });
    std::iter::once(start).chain(turned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth::tests::{species_of, still_tree_of, stubs, tree_of};
    use crate::growth::trunk::shaped;
    use crate::mesh::obj::to_obj;
    use crate::mesh::tests::{TOLERANCE, assert_close, assert_well_formed, triangles};
    use crate::species::fields::Form;
    use crate::species::load;
    use std::collections::HashSet;

    /// A species that only says whether its wood has domes: all a tree's mesh asks of it.
    fn wood(domes: bool) -> Resolved {
        species_of(&format!(r#""wood":{{"domes":{domes}}}"#))
    }

    /// The outline of a tree's trunk axis, every joint in it.
    fn trunk_outline(tree: &Tree, end: &End) -> Vec<Outline> {
        outline(&tree.axes().next().unwrap(), end)
    }

    /// Points up the Y axis, as `(height, radius)`.
    fn upright(points: &[(f64, f64)]) -> Vec<Outline> {
        let outline = |&(height, radius)| Outline {
            position: Vec3::UP * height,
            radius,
        };
        points.iter().map(outline).collect()
    }

    #[test]
    fn an_axis_is_one_outline_with_one_point_at_each_fork() {
        let tree = tree_of(r#""form":{"depth":5},"noise":{"death":0}"#);
        let axis = tree.axes().next().unwrap();
        assert_eq!(axis.len(), 6);
        let outline = trunk_outline(&tree, FLAT);
        let steps: usize = axis.iter().map(|node| node.steps()).sum();
        assert_eq!(outline.len(), steps + 1);
        axis.iter().for_each(|node| {
            let ends = |point: &&Outline| point.position == node.end().position;
            let at_the_end: Vec<&Outline> = outline.iter().filter(ends).collect();
            assert_eq!(at_the_end.len(), 1);
            assert_close(at_the_end[0].radius, node.end_radius);
        });
        // It only ever narrows.
        let narrows = |pair: &[Outline]| pair[0].radius > pair[1].radius;
        assert!(outline.windows(2).all(narrows));
    }

    #[test]
    fn stepped_taper_becomes_a_slope_past_the_fork() {
        let tree = still_tree_of(r#""form":{"depth":1},"wood":{"taper":"stepped"}"#);
        let [trunk, leader] = [&tree.nodes[0], &tree.nodes[1]];
        assert!(leader.start_radius < trunk.end_radius);
        let outline = trunk_outline(&tree, FLAT);
        assert_close(outline[trunk.steps()].radius, trunk.end_radius);
        assert!(outline[trunk.steps() + 1].radius < leader.start_radius);
    }

    #[test]
    fn each_end_closes_its_own_way() {
        let tree = still_tree_of(r#""form":{"depth":2}"#);
        let end = tree.axes().next().unwrap()[2];
        let last = |ending| *trunk_outline(&tree, ending).last().unwrap();
        assert_eq!(last(POINT).position, end.end().position);
        assert_eq!(last(POINT).radius, 0.0);
        assert_eq!(last(FLAT).position, end.end().position);
        assert_close(last(FLAT).radius, end.end_radius);
        let past = (last(DOME).position - end.end().position).length();
        assert_close(past, end.end_radius);
        assert_eq!(last(DOME).radius, 0.0);
    }

    #[test]
    fn only_rings_that_shape_the_outline_stay() {
        // A straight cone needs its two ends.
        let cone = upright(&[(0.0, 4.0), (5.0, 3.0), (10.0, 2.0), (15.0, 1.0)]);
        assert_eq!(without_spares(&cone), [cone[0], cone[3]]);
        // A waist stays, and what is straight on either side of it goes.
        let waist = upright(&[
            (0.0, 4.0),
            (5.0, 3.0),
            (10.0, 2.0),
            (15.0, 3.0),
            (20.0, 4.0),
        ]);
        assert_eq!(without_spares(&waist), [waist[0], waist[2], waist[4]]);
        // A bend stays; one within the tolerance goes.
        let bent = |aside: f64| {
            let shifted = Outline {
                position: Vec3::new(aside, 5.0, 0.0),
                radius: 1.0,
            };
            let straight = upright(&[(0.0, 1.0), (10.0, 1.0)]);
            without_spares(&[straight[0], shifted, straight[1]]).len()
        };
        assert_eq!((bent(SPARE * 1.1), bent(SPARE * 0.9)), (3, 2));
    }

    #[test]
    fn a_ring_at_a_bend_leans_halfway() {
        let corner =
            [Vec3::default(), Vec3::UP, Vec3::new(1.0, 1.0, 0.0)].map(|position| Outline {
                position,
                radius: 0.1,
            });
        let frames = frames(&corner, Frame::UPRIGHT);
        let tangents = [Vec3::UP, Vec3::new(1.0, 1.0, 0.0), Vec3::new(1.0, 0.0, 0.0)];
        frames.iter().zip(tangents).for_each(|(frame, tangent)| {
            assert_close(frame.tangent.dot(tangent), tangent.length());
            // Square to the bend, so nothing turns it.
            assert_close(frame.normal.z, 1.0);
        });
        assert_eq!(frames.len(), 3);
    }

    #[test]
    fn a_living_tip_is_a_point_and_a_stub_is_cut_off() {
        let tree = still_tree_of(r#""form":{"depth":3},"world":{"prune":0.6}"#);
        assert!((1..tree.axes().count()).contains(&stubs(&tree)));
        let mesh = of_tree(&tree, &wood(false));
        assert_well_formed(&mesh);
        let tips = tree
            .nodes
            .iter()
            .filter(|node| tree.kids(node).is_empty())
            .map(|node| (node.stub, node.end().position.to_f32()));
        tips.for_each(|(stub, tip)| assert_eq!(mesh.positions.contains(&tip), !stub));
    }

    /// A species grown from each of many seeds.
    fn seeded(species: &Resolved, seeds: u32) -> impl Iterator<Item = Resolved> {
        (0..seeds).map(|seed| Resolved {
            seed,
            ..species.clone()
        })
    }

    /// How far each snag of a species reaches past the first rings of its side branches, over the
    /// snag's radius.
    fn snag_clearances(species: &Resolved) -> Vec<f64> {
        let tree = shaped(species);
        let snags = tree.axes().filter_map(|axis| {
            let last = axis[axis.len() - 1];
            let outline = without_spares(&outline(&axis, &end_of(last, &tree, species)));
            let (cap, _) = *rings(&outline, axis[0].joints[0].frame).last()?;
            let fork = last.end();
            let past = (cap.position - fork.position).dot(fork.frame.tangent);
            let highest = highest_base(last, &tree);
            (!tree.kids(last).is_empty()).then(|| (past - highest) / last.end_radius)
        });
        snags.collect()
    }

    #[test]
    fn a_dead_leaders_snag_covers_where_the_side_branches_start() {
        let maple = load(include_str!("../../tests/species/maple.json")).unwrap();
        // Three children, so a side branch is thicker than the leader, and a trunk that bends away
        // from under its side branches until they stand square to it.
        let shrub =
            r#"{"class":"shrub","form":{"trunkLean":20,"trunkBend":30},"noise":{"death":0.6}}"#;
        [maple, load(shrub).unwrap()].iter().for_each(|species| {
            let clearances: Vec<f64> = seeded(species, 32)
                .flat_map(|species| snag_clearances(&species))
                .collect();
            assert!(clearances.len() > 100);
            let least = clearances.iter().copied().fold(f64::MAX, f64::min);
            assert!(least >= -TOLERANCE, "{least}");
        });
    }

    /// A species with its trunk leaned and bent, from many seeds.
    fn bent(json: &str, line: [f64; 4], seeds: u32) -> impl Iterator<Item = Resolved> {
        let plain = load(json).unwrap();
        let [trunk_lean, trunk_bend, trunk_bends, trunk_bend_ratio] = line;
        let form = Form {
            trunk_lean,
            trunk_bend,
            trunk_bends,
            trunk_bend_ratio,
            ..plain.form
        };
        let species = Resolved { form, ..plain };
        (0..seeds).map(move |seed| Resolved {
            seed,
            ..species.clone()
        })
    }

    /// The bent trunks to try: natural ones, and the ends of the hard ranges.
    const LINES: [[f64; 4]; 7] = [
        [30.0, 50.0, 1.0, 0.618],
        [30.0, 40.0, 2.0, 0.618],
        [30.0, 50.0, 2.0, 1.0],
        [0.0, -50.0, 3.0, 1.5],
        [60.0, -110.0, 3.0, 1.0],
        [60.0, 110.0, 6.0, 2.0],
        [60.0, 110.0, 2.0, 0.618],
    ];
    const THICK: [&str; 3] = [
        include_str!("../../../../examples/pine.json"),
        include_str!("../../../../examples/cherry.json"),
        include_str!("../../../../examples/elm.json"),
    ];

    /// How far a point lies from the line through a tube's rings.
    fn from_the_middle(rings: &[(Joint, f64)], point: Vec3) -> f64 {
        let off = |pair: &[(Joint, f64)]| {
            let (from, run) = (pair[0].0.position, pair[1].0.position - pair[0].0.position);
            let share = ((point - from).dot(run) / run.dot(run)).clamp(0.0, 1.0);
            (point - (from + run * share)).length()
        };
        rings.windows(2).map(off).fold(f64::MAX, f64::min)
    }

    #[test]
    fn every_side_branch_starts_in_the_middle_of_a_bent_trunk() {
        THICK.iter().for_each(|json| {
            LINES.iter().for_each(|&line| {
                bent(json, line, 48).for_each(|species| {
                    let tree = shaped(&species);
                    let axis = tree.axes().next().unwrap();
                    let rings = rings_of(&axis, &tree, &species);
                    let forks = axis
                        .iter()
                        .filter(|node| tree.kids(node).iter().any(|kid| !kid.leads));
                    forks.for_each(|node| {
                        let off = from_the_middle(&rings, node.end().position) / node.end_radius;
                        assert!(off < 2.0 * SPARE, "{line:?}, seed {}: {off}", species.seed);
                    });
                });
            });
        });
    }

    #[test]
    fn a_bent_trunk_never_runs_into_the_ground() {
        THICK.iter().for_each(|json| {
            LINES.iter().for_each(|&line| {
                bent(json, line, 48).for_each(|species| {
                    let tree = shaped(&species);
                    let axis = tree.axes().next().unwrap();
                    let trunk = tube_of(&axis, &tree, &species);
                    let lowest = trunk
                        .positions
                        .iter()
                        .map(|p| p[1])
                        .fold(f32::MAX, f32::min);
                    assert!(lowest > -1e-4, "{line:?}, seed {}: {lowest}", species.seed);
                });
            });
        });
    }

    /// How far past a fork the first rings of its branches reach, along the branch below it.
    fn highest_base(node: &Node, tree: &Tree) -> f64 {
        let along = node.end().frame.tangent;
        let reach = |kid: &Node| {
            let lean = kid.joints[0].frame.tangent.dot(along);
            kid.start_radius * (1.0 - lean * lean).max(0.0).sqrt()
        };
        tree.kids(node).iter().map(reach).fold(0.0, f64::max)
    }

    #[test]
    fn domes_round_every_end() {
        let tree =
            tree_of(r#""form":{"depth":6},"world":{"prune":0.3},"noise":{"death":0.6,"wobble":0}"#);
        let mesh = of_tree(&tree, &wood(true));
        let ends: Vec<&Node> = tree.axes().map(|axis| axis[axis.len() - 1]).collect();
        // Every kind of end is there: stubs, dead leaders and living tips.
        assert!(ends.iter().any(|node| node.stub));
        assert!(ends.iter().any(|node| !tree.kids(node).is_empty()));
        let living = |node: &&&Node| !node.stub && tree.kids(node).is_empty();
        assert!(ends.iter().any(|node| living(&node)));
        ends.iter().for_each(|node| {
            let Joint { position, frame } = node.end();
            let top = position + frame.tangent * node.end_radius;
            assert!(mesh.positions.contains(&top.to_f32()), "{node:?}");
        });
    }

    #[test]
    fn a_tube_is_open_only_where_it_starts() {
        let tree = tree_of(r#""form":{"depth":7},"world":{"prune":0.3}"#);
        let trunk_radius = tree.nodes[0].start_radius;
        let around = |axis: Vec<&Node>| profile_of(axis[0].start_radius, trunk_radius).sides();
        let starts: usize = tree.axes().map(around).sum();
        [false, true].iter().for_each(|&domes| {
            let mesh = of_tree(&tree, &wood(domes));
            assert_well_formed(&mesh);
            // By place, not by index: a cap has corners of its own.
            let edges: HashSet<[[u32; 3]; 2]> = triangles(&mesh)
                .flat_map(|[a, b, c]| [[a, b], [b, c], [c, a]])
                .map(|edge| edge.map(|corner| corner.to_f32().map(f32::to_bits)))
                .collect();
            let open = edges.iter().filter(|&&[a, b]| !edges.contains(&[b, a]));
            assert_eq!(open.count(), starts, "domes: {domes}");
        });
    }

    #[test]
    fn an_axis_under_15_percent_of_the_trunk_is_a_twig() {
        assert_eq!(profile_of(0.29, 2.0), Profile::TWIG);
        assert_eq!(profile_of(0.31, 2.0), Profile::WOOD);
        assert_eq!((Profile::TWIG.sides(), Profile::WOOD.sides()), (3, 6));
    }

    #[test]
    fn one_fork_obj_snapshot() {
        let tree = tree_of(r#""form":{"depth":1}"#);
        insta::assert_snapshot!(to_obj(&of_tree(&tree, &wood(false))));
    }
}
