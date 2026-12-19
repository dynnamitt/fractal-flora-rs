//! Leaves: a few at every tip, each its own way.

use crate::growth::Node;
use crate::maths::frame::Frame;
use crate::maths::random::{Mulberry32, near_gaussian};
use crate::maths::vector::Vec3;
use crate::mesh::Part;
use crate::mesh::card::{Card, shade};
use crate::species::fields::Leaves;
use crate::species::kinds::Phyllo;

/// How far leaves favour up: their rise is a bell curve around this, half as wide as their sides.
const RISE: f64 = 0.6;
/// The width of that bell curve.
const RISE_NOISE: f64 = 0.5;
/// How far a planar plant's leaves leave its plane, as a share of any other plant's.
const PLANAR_DEPTH: f64 = 0.15;
/// The farthest a leaf starts from the tip, over `foliage.size`.
const FARTHEST_BASE: f64 = 0.4;
/// The shortest leaf, over `foliage.size`.
const SHORTEST: f64 = 0.8;
/// How much longer than that the longest is.
const LENGTH_RANGE: f64 = 0.4;
/// A leaf's width over its length.
const WIDTH: f64 = 0.55;

/// The leaves at a tip.
///
/// - `node`: the branch that ends there.
/// - `leaves`: the species' leaf fields.
/// - `phyllo`: the species' phyllotaxis; a planar plant's leaves stay near its plane.
/// - `draws`: the branch's foliage stream.
///
/// Returns `foliage.perTip` leaves.
pub(super) fn leaves_on(
    node: &Node,
    leaves: &Leaves,
    phyllo: Phyllo,
    draws: &mut Mulberry32,
) -> Vec<Card> {
    let end = node.end().position;
    let depth = match phyllo {
        Phyllo::Planar => PLANAR_DEPTH,
        _ => 1.0,
    };
    (0..leaves.per_tip)
        .map(|_| {
            // Struct fields and arguments are evaluated in the order written, and so drawn.
            let direction = Vec3::new(
                near_gaussian(draws),
                near_gaussian(draws) * RISE_NOISE + RISE,
                near_gaussian(draws) * depth,
            )
            .normalized()
            .unwrap_or(Frame::UPRIGHT.tangent);
            let base = end + direction * (leaves.size * FARTHEST_BASE * draws.draw());
            let length = leaves.size * (SHORTEST + LENGTH_RANGE * draws.draw());
            let tip = base + direction * length;
            Card {
                shade: shade(draws.draw()),
                ..Card::between(base, tip, length * WIDTH, Part::Leaf)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth::tests::still_tree_of;
    use crate::maths::streams::Stream;

    const SIZE: f64 = 2.0;

    /// Many leaves at one tip, and where that tip is.
    fn at_a_tip(per_tip: u32, phyllo: Phyllo) -> (Vec<Card>, Vec3) {
        let tree = still_tree_of(r#""form":{"depth":1}"#);
        let node = &tree.nodes[1];
        let leaves = Leaves {
            per_tip,
            size: SIZE,
        };
        let mut draws = node.key.stream(Stream::Foliage);
        let cards = leaves_on(node, &leaves, phyllo, &mut draws);
        assert_eq!(cards.len(), per_tip as usize);
        (cards, node.end().position)
    }

    /// A card's way from its base to its tip.
    fn axis(card: &Card) -> Vec3 {
        Vec3::from(card.tip) - Vec3::from(card.base)
    }

    #[test]
    fn a_tip_has_its_leaves_and_no_more() {
        let (cards, _) = at_a_tip(7, Phyllo::Golden);
        assert!(cards.iter().all(|card| card.part == Part::Leaf));
        at_a_tip(0, Phyllo::Golden);
    }

    #[test]
    fn leaves_start_near_the_tip_and_are_about_their_size() {
        let (cards, tip) = at_a_tip(200, Phyllo::Golden);
        cards.iter().for_each(|card| {
            let length = axis(card).length();
            assert!((0.8 * SIZE..1.2 * SIZE).contains(&length), "{length}");
            assert!((f64::from(card.width) - 0.55 * length).abs() < 1e-5);
            let from_tip = Vec3::from(card.base) - tip;
            assert!(from_tip.length() < 0.4 * SIZE);
            // Each starts a little way out along its own line.
            assert!(from_tip.cross(axis(card)).length() < 1e-4);
        });
    }

    #[test]
    fn more_leaves_point_up_than_down() {
        let (cards, _) = at_a_tip(200, Phyllo::Golden);
        let up = cards.iter().filter(|card| axis(card).y > 0.0).count();
        assert!(up > 150, "{up}");
    }

    #[test]
    fn a_planar_plants_leaves_stay_near_its_plane() {
        let depth = |phyllo| -> f64 {
            let (cards, _) = at_a_tip(200, phyllo);
            cards.iter().map(|card| axis(card).z.abs()).sum()
        };
        assert!(depth(Phyllo::Planar) < 0.4 * depth(Phyllo::Golden));
    }
}
