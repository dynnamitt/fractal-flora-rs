//! A branch's way through the world. These rules are absolute, measured against gravity and
//! light, so they are what keeps a plant from being an exact fractal: gravity bends old wood by
//! its lever arm, light lifts young shoots, and a wobble of its own stream roughens every step.

use crate::maths::random::near_gaussian;
use crate::maths::streams::{BranchKey, Stream};
use crate::maths::vector::Vec3;
use crate::species::Resolved;
use crate::species::kinds::Phyllo;

/// Steps per branch: each row holds below its generation. Old wood is long and shows its curve.
const STEPS_BELOW: [(u32, u32); 3] = [(2, 6), (5, 4), (8, 2)];
/// Steps of the branches past every row of [`STEPS_BELOW`].
const STEPS_LAST: u32 = 1;
/// How far gravity and light at 1 tilt a level branch over its whole length, as the rise added to
/// its unit tangent.
const PULL: f64 = 1.4;
/// A normal shorter than this has lost its direction: the tangent has turned into it.
const SHORTEST_NORMAL: f64 = 1e-6;
/// A tangent nearer to the X axis than this takes +Z as its spare normal, not +X.
const NEAR_X: f64 = 0.9;

/// Which way a branch points, and which way its side faces: two unit vectors at right angles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Along the branch, toward its tip.
    pub tangent: Vec3,
    /// Away from its axis.
    pub normal: Vec3,
}

impl Frame {
    /// The trunk's frame where it leaves the ground: straight up, facing the viewer.
    pub const UPRIGHT: Frame = Frame {
        tangent: Vec3::new(0.0, 1.0, 0.0),
        normal: Vec3::new(0.0, 0.0, 1.0),
    };

    /// The frame along a new tangent that turns the old normal as little as it can.
    ///
    /// - `tangent`: a unit vector.
    /// - `normal`: the normal before; it loses the part that runs along `tangent`.
    ///
    /// Returns the frame; with nothing left of `normal`, any direction square to `tangent` serves.
    pub fn along(tangent: Vec3, normal: Vec3) -> Frame {
        let square = normal - tangent * tangent.dot(normal);
        let spare = match tangent.x.abs() < NEAR_X {
            true => Vec3::new(1.0, 0.0, 0.0),
            false => Vec3::new(0.0, 0.0, 1.0),
        };
        Frame {
            tangent,
            normal: Some(square)
                .filter(|square| square.length() >= SHORTEST_NORMAL)
                .unwrap_or_else(|| tangent.cross(spare))
                .normalized()
                .expect("a spare axis is never along the tangent"),
        }
    }

    /// The third direction, square to the other two.
    pub fn binormal(self) -> Vec3 {
        self.tangent.cross(self.normal)
    }
}

/// A point on a branch's axis, with the frame the branch has there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joint {
    /// Where it is, in centimetres.
    pub position: Vec3,
    /// The branch's frame there.
    pub frame: Frame,
}

/// A branch's axis, grown in a few equal steps; each bends under the world's rules.
///
/// - `start`: where the branch begins, and how it points there.
/// - `length`: its length.
/// - `generation`: how many forks lie below it; low ones are old wood and take more steps.
/// - `key`: the branch, whose own stream the wobble draws from.
/// - `resolved`: the species.
///
/// Returns the joints: `start`, then the end of each step.
pub fn path(
    start: Joint,
    length: f64,
    generation: u32,
    key: BranchKey,
    resolved: &Resolved,
) -> Vec<Joint> {
    let steps = steps_in(generation);
    let step_length = length / f64::from(steps);
    let forces = Forces::on(generation, steps, resolved);
    // The stream is state, so it lives inside the closure that draws from it.
    let mut draws = key.stream(Stream::World);
    let wobbles =
        std::iter::repeat_with(move || [near_gaussian(&mut draws), near_gaussian(&mut draws)]);
    let bent = wobbles.take(steps as usize).scan(start, |joint, wobble| {
        let frame = forces.bend(joint.frame, wobble);
        *joint = Joint {
            position: joint.position + frame.tangent * step_length,
            frame,
        };
        Some(*joint)
    });
    std::iter::once(start).chain(bent).collect()
}

/// How many steps a branch of `generation` takes.
fn steps_in(generation: u32) -> u32 {
    STEPS_BELOW
        .iter()
        .find(|&&(below, _)| generation < below)
        .map_or(STEPS_LAST, |&(_, steps)| steps)
}

/// What bends a branch in each of its steps.
struct Forces {
    /// Light's lift: added to the tangent's rise.
    lift: f64,
    /// Gravity's pull on a level branch: taken off the tangent's rise.
    droop: f64,
    /// How far a wobble of 1 pushes the tangent aside.
    wobble: f64,
    /// Whether the branch may only wobble inside the plane.
    planar: bool,
}

impl Forces {
    /// The forces on a branch, shared out over its steps. Gravity works on old wood and light on
    /// young, so `generation` sets how much of each it feels.
    fn on(generation: u32, steps: u32, resolved: &Resolved) -> Forces {
        let (world, depth) = (&resolved.world, f64::from(resolved.form.depth));
        let steps = f64::from(steps);
        let youth = f64::from(generation) / depth;
        let age = (depth - f64::from(generation)) / depth;
        Forces {
            lift: world.light * youth * youth * PULL / steps,
            droop: world.gravity * age * PULL / steps,
            wobble: resolved.noise.wobble / steps.sqrt(),
            planar: resolved.form.phyllo == Phyllo::Planar,
        }
    }

    /// The frame after one step.
    ///
    /// - `frame`: the frame before it.
    /// - `wobble`: two bell-curve draws: out of the plane, and inside it.
    fn bend(&self, frame: Frame, [out_of_plane, in_plane]: [f64; 2]) -> Frame {
        let Frame { tangent, normal } = frame;
        // Gravity's lever arm: how level the branch lies.
        let level = (1.0 - tangent.y * tangent.y).max(0.0).sqrt();
        let rise = Vec3::new(0.0, self.lift - self.droop * level, 0.0);
        let out_of_plane = match self.planar {
            true => 0.0,
            false => out_of_plane,
        };
        let pushed = tangent
            + rise
            + frame.binormal() * (in_plane * self.wobble)
            + normal * (out_of_plane * self.wobble);
        // Forces that cancel the tangent exactly leave it as it was.
        Frame::along(pushed.normalized().unwrap_or(tangent), normal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::load;

    /// Lengths and coordinates agree within this.
    const TOLERANCE: f64 = 1e-9;

    /// Where a branch of `generation`, 10 cm long and leaning 45° toward +X, ends in a world
    /// without wobble.
    fn leaning_end(generation: u32, world: &str) -> Vec3 {
        let species = format!(
            r#"{{"class":"experimental","form":{{"depth":4}},"noise":{{"wobble":0}},"world":{world}}}"#
        );
        let half = 0.5_f64.sqrt();
        let start = Joint {
            position: Vec3::default(),
            frame: Frame {
                tangent: Vec3::new(half, half, 0.0),
                normal: Vec3::new(0.0, 0.0, 1.0),
            },
        };
        let key = BranchKey::root(7);
        path(start, 10.0, generation, key, &load(&species).unwrap())
            .last()
            .unwrap()
            .position
    }

    #[test]
    fn a_branch_without_forces_runs_straight() {
        let end = leaning_end(1, r#"{"gravity":0,"light":0}"#);
        let want = 10.0 * 0.5_f64.sqrt();
        assert!(
            (end - Vec3::new(want, want, 0.0)).length() < TOLERANCE,
            "{end:?}"
        );
    }

    #[test]
    fn gravity_bends_old_wood_and_spares_the_last_generation() {
        let free = r#"{"gravity":0,"light":0}"#;
        let heavy = r#"{"gravity":1,"light":0}"#;
        let drop = |generation| leaning_end(generation, free).y - leaning_end(generation, heavy).y;
        assert!(
            drop(0) > drop(2) && drop(2) > 0.1,
            "{} {}",
            drop(0),
            drop(2)
        );
        assert_eq!(drop(4), 0.0);
    }

    #[test]
    fn light_lifts_young_shoots_and_spares_the_trunk() {
        let dark = r#"{"gravity":0,"light":0}"#;
        let bright = r#"{"gravity":0,"light":1}"#;
        let lift = |generation| leaning_end(generation, bright).y - leaning_end(generation, dark).y;
        assert!(
            lift(4) > lift(2) && lift(2) > 0.1,
            "{} {}",
            lift(4),
            lift(2)
        );
        assert_eq!(lift(0), 0.0);
    }
}
