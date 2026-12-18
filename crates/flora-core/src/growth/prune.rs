//! Self-pruning: trees that stand close lose their lower branches to shade. A side branch that
//! starts low dies back to a short stub; the trunk below the crown stays bare.

use crate::maths::streams::{BranchKey, Stream};
use crate::species::Resolved;
use crate::species::fields::Form;

/// A stub is at most this many of its own start radii long.
pub const STUB_LENGTH_PER_RADIUS: f64 = 2.5;
/// How much of its start radius a stub keeps to its end: it has rotted to a point.
pub const STUB_END: f64 = 0.55;
/// The shade's edge is ragged: each side branch meets it somewhere between this share of its
/// height and [`EDGE_SPREAD`] more.
const EDGE_LOWEST: f64 = 0.85;
/// See [`EDGE_LOWEST`].
const EDGE_SPREAD: f64 = 0.3;

/// The height a tree will reach, guessed before it grows: its leader's lengths added up.
///
/// - `form`: the species' form.
///
/// Returns the height in centimetres; bends and noise make the real one differ.
pub fn estimated_height(form: &Form) -> f64 {
    std::iter::successors(Some(form.trunk_len), |length| Some(length * form.len_lead))
        .take(form.depth as usize + 1)
        .sum()
}

/// The height the shade reaches: `world.prune` of the tree's estimated height.
///
/// - `resolved`: the species.
///
/// Returns the height in centimetres, or `None` for a species that isn't pruned.
pub fn shade_height(resolved: &Resolved) -> Option<f64> {
    let prune = resolved.world.prune;
    (prune > 0.0).then(|| prune * estimated_height(&resolved.form))
}

/// Whether a side branch starts in the shade.
///
/// - `height`: how high it starts.
/// - `shade`: the height the shade reaches.
/// - `key`: the side branch, whose own stream says how far up the shade reaches just there. No
///   other draw moves, so pruning never reshuffles the branches it spares.
pub fn is_shaded(height: f64, shade: f64, key: BranchKey) -> bool {
    key.stream(Stream::Stub)
        .next()
        .is_some_and(|draw| height < shade * (EDGE_LOWEST + EDGE_SPREAD * draw))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The estimate for a trunk of 10 cm with three more generations.
    fn height(len_lead: f64) -> f64 {
        estimated_height(&Form {
            depth: 3,
            trunk_len: 10.0,
            len_lead,
            ..Form::default()
        })
    }

    #[test]
    fn the_height_is_the_leaders_lengths_added_up() {
        assert!((height(0.5) - (10.0 + 5.0 + 2.5 + 1.25)).abs() < 1e-9);
    }

    #[test]
    fn a_leader_that_never_shortens_still_has_a_height() {
        assert!((height(1.0) - 40.0).abs() < 1e-9, "{}", height(1.0));
    }
}
