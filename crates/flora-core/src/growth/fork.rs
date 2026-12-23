//! A fork: what each child takes from its parent. Leonardo's rule shares out the wood: the
//! children's cross-sections add up to the parent's, so the squares of their radii do.

use crate::maths::frame::Frame;
use crate::maths::portable;
use crate::maths::random::near_gaussian;
use crate::maths::streams::{BranchKey, Stream};
use crate::species::Resolved;
use crate::species::fields::Form;
use crate::species::kinds::Phyllo;
use std::f64::consts::{FRAC_PI_2, TAU};

/// How steeply bud death rises toward the last generation: the power of a child's share of the depth.
const DEATH_RISE: f64 = 1.5;
/// A leader's chance to die, as a share of a side branch's.
const LEADER_DEATH: f64 = 0.35;
/// How much of the angle jitter reaches a leader.
const LEADER_JITTER: f64 = 0.5;
/// The turn between leaves and branches that never line up: a whole turn over φ², 137.5°.
pub(crate) const GOLDEN_ANGLE: f64 = 2.399_963_229_728_653;

/// The leader never drops below this share of its parent's radius; a thinner one would stop the
/// plant after a few forks.
pub const LEAD_MIN: f64 = 0.4;

/// The largest side radius ratio that leaves the leader [`LEAD_MIN`] of its parent.
///
/// - `kids`: children per fork, the leader among them; at least 2.
pub fn side_max(kids: u32) -> f64 {
    ((1.0 - LEAD_MIN * LEAD_MIN) / f64::from(kids - 1)).sqrt()
}

/// One child of every fork, as ratios of its parent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kid {
    /// Whether it carries the axis on; the rest are side branches.
    pub leads: bool,
    /// How far it leans off its parent's line, as a share of `form.angle`; the leader leans back.
    pub lean: f64,
    /// Its length over its parent's.
    pub length_ratio: f64,
    /// Its radius over its parent's.
    pub radius_ratio: f64,
}

/// The children of a species' forks, the leader first. The side ratio is `form.radSide`, capped
/// at [`side_max`]; the leader gets the wood that is left.
///
/// - `form`: the species' form.
///
/// Returns `form.kids` children, the same at every fork.
pub fn kids_of(form: &Form) -> Vec<Kid> {
    let side = Kid {
        leads: false,
        lean: 1.0,
        length_ratio: form.len_side,
        radius_ratio: form.rad_side.min(side_max(form.kids)),
    };
    let sides = std::iter::repeat_n(side, form.kids as usize - 1);
    let side_wood: f64 = sides
        .clone()
        .map(|kid| kid.radius_ratio * kid.radius_ratio)
        .sum();
    let leader = Kid {
        leads: true,
        // One side branch pushes the leader the other way; several sides balance.
        lean: match form.kids {
            2 => -form.deflect,
            _ => 0.0,
        },
        length_ratio: form.len_lead,
        radius_ratio: (1.0 - side_wood).sqrt(),
    };
    std::iter::once(leader).chain(sides).collect()
}

/// Which way a fork's first side branch leans around its parent: each fork turns on from the last
/// by the species' phyllotaxis.
///
/// - `phyllo`: the species' phyllotaxis.
/// - `last`: the azimuth this branch itself has around its own parent, in radians.
/// - `key`: the branch that forks; `random` draws from its own stream.
///
/// Returns the azimuth in radians.
fn roll(phyllo: Phyllo, last: f64, key: BranchKey) -> f64 {
    match phyllo {
        Phyllo::Planar => 0.0,
        Phyllo::Golden => last + GOLDEN_ANGLE,
        Phyllo::Decussate => last + FRAC_PI_2,
        Phyllo::Random => last + key.draw(Stream::Phyllotaxis) * TAU,
    }
}

/// Each child's azimuth around its parent. With two children both lie in one plane: the side
/// branch leans one way and the leader the other. With more, the sides spread evenly around.
///
/// - `roll`: the fork's own azimuth, in radians.
/// - `kids`: children per fork, the leader among them; at least 2.
///
/// Returns the azimuths in radians, the leader's first.
fn azimuths(roll: f64, kids: u32) -> impl Iterator<Item = f64> {
    let sides = kids - 1;
    let around = (0..sides).map(move |side| roll + TAU * f64::from(side) / f64::from(sides));
    std::iter::once(roll).chain(around)
}

/// One child's draws from its parent's `Kids` stream. Every child takes its four whatever the
/// species does with them, so a noise setting scales the same draws and never reshuffles the plant.
#[derive(Clone, Copy, Debug)]
struct KidDraws {
    /// Added to the fork angle; a bell curve.
    angle: f64,
    /// Added to the azimuth; a bell curve.
    azimuth: f64,
    /// Stretches or shortens it; a bell curve.
    length: f64,
    /// The bud dies when this is under its chance of dying; even in `[0, 1)`.
    death: f64,
}

/// The draws of each child of a fork, in order.
///
/// - `key`: the branch that forks.
///
/// Returns an endless iterator: one [`KidDraws`] per child.
fn kid_draws(key: BranchKey) -> impl Iterator<Item = KidDraws> {
    let mut draws = key.stream(Stream::Kids);
    std::iter::from_fn(move || {
        Some(KidDraws {
            angle: near_gaussian(&mut draws),
            azimuth: near_gaussian(&mut draws),
            length: near_gaussian(&mut draws),
            death: draws.next()?,
        })
    })
}

/// A child of one fork, before it grows: what the species gives every such child, and what noise
/// makes of this one.
#[derive(Clone, Copy, Debug)]
pub struct Bud {
    /// Which child.
    pub kid: Kid,
    /// Its number among the fork's buds, the leader 0.
    pub child: u32,
    /// The branch it would become.
    pub key: BranchKey,
    /// Its azimuth around its parent, in radians.
    pub azimuth: f64,
    draws: KidDraws,
}

/// The buds of a fork, the leader's first, dead ones among them.
///
/// - `kids`: the children of the species' forks.
/// - `key`: the branch that forks.
/// - `last`: the azimuth that branch has around its own parent, in radians.
/// - `species`: the species.
///
/// Returns one bud per child.
pub fn buds(
    kids: &[Kid],
    key: BranchKey,
    last: f64,
    species: &Resolved,
) -> impl Iterator<Item = Bud> {
    let phyllo = species.form.phyllo;
    // A planar plant has no room to turn.
    let jitter = match phyllo {
        Phyllo::Planar => 0.0,
        _ => species.noise.jitter,
    };
    let keys = (0..).map(move |child| (child, key.child(child)));
    kids.iter()
        .zip(keys)
        .zip(azimuths(roll(phyllo, last, key), species.form.kids))
        .zip(kid_draws(key))
        .map(move |(((&kid, (child, key)), around), draws)| Bud {
            kid,
            child,
            key,
            azimuth: around + (draws.azimuth * jitter).to_radians(),
            draws,
        })
}

impl Bud {
    /// Whether the bud dies before it grows: likelier toward the tips, and rarer for a leader.
    ///
    /// - `generation`: the generation it would grow in.
    /// - `species`: the species.
    pub fn dies(&self, generation: u32, species: &Resolved) -> bool {
        let youth = f64::from(generation) / f64::from(species.form.depth);
        let share = match self.kid.leads {
            true => LEADER_DEATH,
            false => 1.0,
        };
        self.draws.death < species.noise.death * portable::pow(youth, DEATH_RISE) * share
    }

    /// What noise multiplies its length by: 1 without noise, and never below 0.
    ///
    /// - `species`: the species.
    pub fn stretch(&self, species: &Resolved) -> f64 {
        portable::exp(self.draws.length * species.noise.len_noise)
    }

    /// The frame it starts with. All of this is measured from its parent's own frame, so it
    /// repeats at every scale: the fork curls over, turns to its azimuth, and opens by its angle.
    ///
    /// - `end`: the parent's frame at the fork.
    /// - `species`: the species.
    pub fn aimed(&self, end: Frame, species: &Resolved) -> Frame {
        let jitter = match self.kid.leads {
            true => species.noise.jitter * LEADER_JITTER,
            false => species.noise.jitter,
        };
        let angle = (self.kid.lean * species.form.angle + self.draws.angle * jitter).to_radians();
        let curled = end
            .tangent
            .rotated(end.normal, species.form.curl.to_radians());
        let hinge = end.normal.rotated(curled, self.azimuth);
        let tangent = curled
            .rotated(hinge, angle)
            .normalized()
            .expect("a turned unit vector keeps its length");
        Frame::along(tangent, end.normal.rotated(hinge, angle))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ratios agree within this.
    const TOLERANCE: f64 = 1e-12;

    /// The kids of a form with this many children and this side ratio.
    fn kids(kids: u32, rad_side: f64) -> Vec<Kid> {
        kids_of(&Form {
            kids,
            rad_side,
            ..Form::default()
        })
    }

    #[test]
    fn a_fork_keeps_its_parents_wood() {
        (2..=8).for_each(|count| {
            [0.3, 0.5, 0.707].iter().for_each(|&rad_side| {
                let wood: f64 = kids(count, rad_side)
                    .iter()
                    .map(|kid| kid.radius_ratio * kid.radius_ratio)
                    .sum();
                assert!((wood - 1.0).abs() < TOLERANCE, "{count} kids: {wood}");
            });
        });
    }

    #[test]
    fn the_leader_keeps_its_share() {
        (2..=8).for_each(|count| {
            let leader = kids(count, 0.707)[0];
            assert!(leader.leads);
            assert!(
                leader.radius_ratio >= LEAD_MIN - TOLERANCE,
                "{count}: {leader:?}"
            );
        });
    }

    #[test]
    fn the_sides_of_a_fork_spread_evenly_around_it() {
        let around: Vec<f64> = azimuths(1.0, 4).collect();
        let want = [1.0, 1.0, 1.0 + TAU / 3.0, 1.0 + TAU * 2.0 / 3.0];
        assert_eq!(around.len(), want.len());
        around
            .iter()
            .zip(want)
            .for_each(|(got, want)| assert!((got - want).abs() < TOLERANCE, "{around:?}"));
        assert!(azimuths(1.0, 2).eq([1.0, 1.0]));
    }

    #[test]
    fn each_phyllotaxis_turns_from_fork_to_fork() {
        let key = BranchKey::root(7);
        let phi = (1.0 + 5.0_f64.sqrt()) / 2.0;
        let golden = roll(Phyllo::Golden, 1.0, key) - 1.0;
        assert!((golden - TAU / (phi * phi)).abs() < TOLERANCE, "{golden}");
        assert_eq!(roll(Phyllo::Decussate, 1.0, key), 1.0 + FRAC_PI_2);
        assert_eq!(roll(Phyllo::Planar, 1.0, key), 0.0);
    }

    #[test]
    fn random_phyllotaxis_turns_every_branch_its_own_way() {
        let key = BranchKey::root(7);
        let turn = |key| roll(Phyllo::Random, 0.0, key);
        assert_eq!(turn(key), turn(key));
        assert_ne!(turn(key.child(0)), turn(key.child(1)));
        assert!((0..100).all(|child| (0.0..TAU).contains(&turn(key.child(child)))));
    }

    #[test]
    fn a_side_ratio_under_the_cap_is_kept() {
        assert_eq!(kids(2, 0.6)[1].radius_ratio, 0.6);
        assert_eq!(kids(8, 0.6)[7].radius_ratio, side_max(8));
    }
}
