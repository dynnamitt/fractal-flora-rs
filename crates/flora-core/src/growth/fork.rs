//! A fork: what each child takes from its parent. Leonardo's rule shares out the wood: the
//! children's cross-sections add up to the parent's, so the squares of their radii do.

use crate::species::fields::Form;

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
        length: form.len_side,
        radius: form.rad_side.min(side_max(form.kids)),
    };
    let sides = std::iter::repeat_n(side, form.kids as usize - 1);
    let side_wood: f64 = sides.clone().map(|kid| kid.radius * kid.radius).sum();
    let leader = Kid {
        leads: true,
        length: form.len_lead,
        radius: (1.0 - side_wood).sqrt(),
    };
    std::iter::once(leader).chain(sides).collect()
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
    fn a_side_ratio_under_the_cap_is_kept() {
        assert_eq!(kids(2, 0.6)[1].radius, 0.6);
        assert_eq!(kids(8, 0.6)[7].radius, side_max(8));
    }
}
