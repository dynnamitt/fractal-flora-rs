//! A fork: what each child takes from its parent. Leonardo's rule shares out the wood: the
//! children's cross-sections add up to the parent's, so the squares of their radii do.

use crate::maths::random::near_gaussian;
use crate::maths::streams::{BranchKey, Stream};
use crate::species::fields::Form;
use crate::species::kinds::Phyllo;
use std::f64::consts::{FRAC_PI_2, TAU};

/// The turn between leaves and branches that never line up: a whole turn over φ², 137.5°.
pub const GOLDEN_ANGLE: f64 = 2.399_963_229_728_653;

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
    pub length: f64,
    /// Its radius over its parent's.
    pub radius: f64,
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
        length: form.len_side,
        radius: form.rad_side.min(side_max(form.kids)),
    };
    let sides = std::iter::repeat_n(side, form.kids as usize - 1);
    let side_wood: f64 = sides.clone().map(|kid| kid.radius * kid.radius).sum();
    let leader = Kid {
        leads: true,
        // One side branch pushes the leader the other way; several sides balance.
        lean: match form.kids {
            2 => -form.deflect,
            _ => 0.0,
        },
        length: form.len_lead,
        radius: (1.0 - side_wood).sqrt(),
    };
    std::iter::once(leader).chain(sides).collect()
}

/// Where the leader's side of a fork faces around its parent: each fork turns on from the last by
/// the species' phyllotaxis.
///
/// - `phyllo`: the species' phyllotaxis.
/// - `last`: the azimuth this branch itself has around its own parent, in radians.
/// - `key`: the branch that forks; `random` draws from its own stream.
///
/// Returns the azimuth in radians.
pub fn roll(phyllo: Phyllo, last: f64, key: BranchKey) -> f64 {
    match phyllo {
        Phyllo::Planar => 0.0,
        Phyllo::Golden => last + GOLDEN_ANGLE,
        Phyllo::Decussate => last + FRAC_PI_2,
        Phyllo::Random => key
            .stream(Stream::Phyllotaxis)
            .next()
            .map_or(last, |draw| last + draw * TAU),
    }
}

/// Each child's azimuth around its parent. With two children both lie in one plane: the side
/// branch leans one way and the leader the other. With more, the sides spread evenly around.
///
/// - `roll`: the fork's own azimuth, in radians.
/// - `kids`: children per fork, the leader among them; at least 2.
///
/// Returns the azimuths in radians, the leader's first.
pub fn azimuths(roll: f64, kids: u32) -> impl Iterator<Item = f64> {
    let sides = kids - 1;
    let around = (0..sides).map(move |side| roll + TAU * f64::from(side) / f64::from(sides));
    std::iter::once(roll).chain(around)
}

/// One child's draws from its parent's `Kids` stream. Every child takes its four whatever the
/// species does with them, so a noise setting scales the same draws and never reshuffles the plant.
#[derive(Clone, Copy, Debug)]
pub struct KidDraws {
    /// Added to the fork angle; a bell curve.
    pub angle: f64,
    /// Added to the azimuth; a bell curve.
    pub azimuth: f64,
    /// Stretches or shortens it; a bell curve.
    pub length: f64,
    /// The bud dies when this is under its chance of dying; even in `[0, 1)`.
    pub death: f64,
}

/// The draws of each child of a fork, in order.
///
/// - `key`: the branch that forks.
///
/// Returns an endless iterator: one [`KidDraws`] per child.
pub fn kid_draws(key: BranchKey) -> impl Iterator<Item = KidDraws> {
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
                    .map(|kid| kid.radius * kid.radius)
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
            assert!(leader.radius >= LEAD_MIN - TOLERANCE, "{count}: {leader:?}");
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
        assert_eq!(kids(2, 0.6)[1].radius, 0.6);
        assert_eq!(kids(8, 0.6)[7].radius, side_max(8));
    }
}
