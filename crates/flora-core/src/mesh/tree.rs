//! A grown tree as a mesh: one swept tube per axis, and its foliage as cards.

use super::shapes::{SIDES, SIN_60, TWIG_SIDES, cap, sweep};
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
/// A twig's radius on the mesh over its own: as far around with three sides as with six, so it
/// looks as thick from all sides taken together.
const TWIG_WIDENING: f64 = 1.0 / SIN_60;

/// A point of an axis' outline: where the axis runs, and how thick the wood is there. A last
/// radius of 0 is a tip.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Outline {
    position: Vec3,
    radius: f64,
}

/// The mesh of a tree: one tube along every axis, from the ground or the parent's middle out to its
/// last leader's end. A living tip closes to a point; a stub, or an axis whose leader died and left
/// side branches, ends in a flat cap. Soft stems (`wood.domes`) round every end instead.
///
/// - `tree`: the tree.
/// - `resolved`: the species it grew from.
///
/// Returns every axis as one mesh, all of it [`Part::Stem`], with the tree's foliage as its cards.
pub fn of_tree(tree: &Tree, resolved: &Resolved) -> Mesh {
    let twig_radius = tree.nodes[0].start_radius * TWIG;
    let tubes = tree.axes().map(|axis| {
        let last = axis[axis.len() - 1];
        let end = match (
            resolved.wood.domes,
            last.stub || !tree.kids(last).is_empty(),
        ) {
            (true, _) => End::Dome,
            (false, true) => End::Flat,
            (false, false) => End::Point,
        };
        let (sides, widening) = match axis[0].start_radius < twig_radius {
            true => (TWIG_SIDES, TWIG_WIDENING),
            false => (SIDES, 1.0),
        };
        let outline = without_spares(&outline(&axis, end));
        tube(&outline, axis[0].joints[0].frame, sides, widening)
    });
    Mesh {
        cards: cards_of(tree, resolved),
        ..Mesh::concat(tubes)
    }
}

/// How an axis ends.
#[derive(Clone, Copy, Debug)]
enum End {
    /// Narrowed to nothing at its last joint.
    Point,
    /// Cut straight off at its last joint.
    Flat,
    /// Rounded off past its last joint, as half a ball.
    Dome,
}

/// An axis' outline, joint by joint. A fork is one point, as thick as the branch below it: where
/// stepped taper starts the leader thinner, the step becomes a slope up to the leader's next joint.
///
/// - `axis`: its branches, from the first out; at least 1.
/// - `end`: how it ends.
fn outline(axis: &[&Node], end: End) -> Vec<Outline> {
    let first = Outline {
        position: axis[0].joints[0].position,
        radius: axis[0].start_radius,
    };
    let steps = axis.iter().flat_map(|node| {
        let narrowing = (node.end_radius - node.start_radius) / node.steps() as f64;
        node.joints
            .iter()
            .enumerate()
            .skip(1)
            .map(move |(step, joint)| Outline {
                position: joint.position,
                radius: node.start_radius + narrowing * step as f64,
            })
    });
    let body = std::iter::once(first).chain(steps);
    let node = axis[axis.len() - 1];
    let (tip, radius) = (node.end(), node.end_radius);
    // A point on the axis past the last joint; both shares are of the radius there.
    let past = |along: f64, around: f64| Outline {
        position: tip.position + tip.frame.tangent * (radius * along),
        radius: radius * around,
    };
    match end {
        End::Flat => body.collect(),
        End::Point => {
            let joints: usize = axis.iter().map(|node| node.steps()).sum();
            body.take(joints).chain([past(0.0, 0.0)]).collect()
        }
        End::Dome => body
            .chain([past(FRAC_1_SQRT_2, FRAC_1_SQRT_2), past(1.0, 0.0)])
            .collect(),
    }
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

/// The tube around an outline, with a flat cap unless it closes to a point.
///
/// - `outline`: at least 2 points.
/// - `start`: the frame of its first ring.
/// - `sides`: segments around.
/// - `widening`: what every radius is multiplied by.
fn tube(outline: &[Outline], start: Frame, sides: usize, widening: f64) -> Mesh {
    let rings: Vec<(Joint, f64)> = outline
        .iter()
        .zip(frames(outline, start))
        .map(|(point, frame)| {
            let joint = Joint {
                position: point.position,
                frame,
            };
            (joint, point.radius * widening)
        })
        .collect();
    let (end, radius) = rings[rings.len() - 1];
    let closing = (radius > 0.0).then(|| cap(end, radius, sides, Part::Stem));
    Mesh::concat(std::iter::once(sweep(&rings, sides, Part::Stem)).chain(closing))
}

/// The frame of every ring of an outline. A ring between two runs leans halfway from one to the
/// other, so both reach it without a gap or a step; the last one stands square to its run. Each
/// normal turns as little as it can from the one before, so the sides of the tube don't twist.
///
/// - `outline`: at least 2 points.
/// - `start`: the first ring's frame.
fn frames(outline: &[Outline], start: Frame) -> impl Iterator<Item = Frame> {
    let runs: Vec<Vec3> = outline
        .windows(2)
        .map(|pair| pair[1].position - pair[0].position)
        // A run too short to have a direction goes on as the axis started.
        .map(|run| run.normalized().unwrap_or(start.tangent))
        .collect();
    let leaning = (0..runs.len()).map(move |index| {
        let next = runs.get(index + 1).copied().unwrap_or(runs[index]);
        // Two runs that go exactly there and back have no halfway.
        (runs[index] + next).normalized().unwrap_or(runs[index])
    });
    let turned = leaning.scan(start, |frame, tangent| {
        *frame = Frame::along(tangent, frame.normal);
        Some(*frame)
    });
    std::iter::once(start).chain(turned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth::tests::{species_of, still_tree_of, tree_of};
    use crate::mesh::obj::to_obj;
    use crate::mesh::tests::{assert_close, assert_well_formed, triangles};
    use std::collections::HashSet;

    /// A species that only says whether its wood has domes: all a tree's mesh asks of it.
    fn wood(domes: bool) -> Resolved {
        species_of(&format!(r#""wood":{{"domes":{domes}}}"#))
    }

    /// The outline of a tree's trunk axis, every joint in it.
    fn trunk_outline(tree: &Tree, end: End) -> Vec<Outline> {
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
        let outline = trunk_outline(&tree, End::Flat);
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
        let outline = trunk_outline(&tree, End::Flat);
        assert_close(outline[trunk.steps()].radius, trunk.end_radius);
        assert!(outline[trunk.steps() + 1].radius < leader.start_radius);
    }

    #[test]
    fn each_end_closes_its_own_way() {
        let tree = still_tree_of(r#""form":{"depth":2}"#);
        let end = tree.axes().next().unwrap()[2];
        let last = |ending| *trunk_outline(&tree, ending).last().unwrap();
        assert_eq!(last(End::Point).position, end.end().position);
        assert_eq!(last(End::Point).radius, 0.0);
        assert_eq!(last(End::Flat).position, end.end().position);
        assert_close(last(End::Flat).radius, end.end_radius);
        let past = (last(End::Dome).position - end.end().position).length();
        assert_close(past, end.end_radius);
        assert_eq!(last(End::Dome).radius, 0.0);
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
        let frames: Vec<Frame> = frames(&corner, Frame::UPRIGHT).collect();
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
        let stubs = tree.nodes.iter().filter(|node| node.stub).count();
        assert!((1..tree.axes().count()).contains(&stubs));
        let mesh = of_tree(&tree, &wood(false));
        assert_well_formed(&mesh);
        let tips = tree
            .nodes
            .iter()
            .filter(|node| tree.kids(node).is_empty())
            .map(|node| (node.stub, node.end().position.to_f32()));
        tips.for_each(|(stub, tip)| assert_eq!(mesh.positions.contains(&tip), !stub));
    }

    #[test]
    fn a_tube_is_open_only_where_it_starts() {
        let tree = tree_of(r#""form":{"depth":7},"world":{"prune":0.3}"#);
        let trunk = tree.nodes[0].start_radius;
        let around = |axis: Vec<&Node>| match axis[0].start_radius < TWIG * trunk {
            true => TWIG_SIDES,
            false => SIDES,
        };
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
    fn a_twig_has_three_sides_and_the_trunk_six() {
        let tree = still_tree_of(r#""form":{"depth":8}"#);
        let mesh = of_tree(&tree, &wood(false));
        let trunk = tree.nodes[0].start_radius;
        let on_ring = |node: &Node| {
            let start = node.joints[0].position;
            let widened = match node.start_radius < TWIG * trunk {
                true => TWIG_WIDENING,
                false => 1.0,
            };
            let tangent = node.joints[0].frame.tangent;
            let corners = mesh
                .positions
                .iter()
                .map(|&corner| Vec3::from(corner) - start);
            corners
                .filter(|out| (out.length() - node.start_radius * widened).abs() < 1e-5)
                .filter(|out| out.dot(tangent).abs() < 1e-5)
                .count()
        };
        assert_eq!(on_ring(&tree.nodes[0]), SIDES);
        let axes: Vec<Vec<&Node>> = tree.axes().collect();
        let twig = axes.last().unwrap()[0];
        assert!(twig.start_radius < TWIG * trunk);
        assert_eq!(on_ring(twig), TWIG_SIDES);
    }

    #[test]
    fn one_fork_obj_snapshot() {
        let tree = tree_of(r#""form":{"depth":1}"#);
        insta::assert_snapshot!(to_obj(&of_tree(&tree, &wood(false))));
    }
}
