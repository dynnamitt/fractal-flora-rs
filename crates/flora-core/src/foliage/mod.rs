//! Foliage: where every needle, leaf and bud of a tree sits. Each is a [`Card`]; nothing here
//! knows a camera.

mod leaves;
mod needles;

use crate::growth::rank::Rank;
use crate::growth::{Node, Tree};
use crate::maths::streams::Stream;
use crate::mesh::card::Card;
use crate::species::{Foliage, Resolved};
use leaves::leaves_on;
use needles::{buds_on, needles_on};

/// The most cards a plant gets; the hard ranges of the foliage fields allow far more.
pub const MAX_CARDS: usize = 160_000;

/// The cards of a tree, branch by branch in the order of [`Tree::nodes`].
///
/// - `tree`: the tree.
/// - `species`: the species it grew from.
///
/// Returns at most [`MAX_CARDS`]; a plant with that many was cut off.
pub fn cards_of(tree: &Tree, species: &Resolved) -> Vec<Card> {
    cards_up_to(MAX_CARDS, tree, species)
}

/// [`cards_of`] with a cap of its own. Lazy up to `take`, so no branch past the cap is visited.
fn cards_up_to(cap: usize, tree: &Tree, species: &Resolved) -> Vec<Card> {
    tree.nodes
        .iter()
        .zip(tree.ranks())
        .flat_map(|(node, rank)| cards_on(node, rank, species))
        .take(cap)
        .collect()
}

/// The cards of one branch.
///
/// - `node`: the branch.
/// - `rank`: its rank, which holds its age as a shoot.
/// - `species`: the species.
fn cards_on(node: &Node, rank: Rank, species: &Resolved) -> Vec<Card> {
    // A dead stub has no age, nor has wood that carries only stubs: both are bare.
    let Some(year) = rank.shoot_age else {
        return Vec::new();
    };
    let (needles, leaves) = match &species.foliage {
        Foliage::Needles(needles) => (Some(needles), None),
        Foliage::Leaves(leaves) => (None, Some(leaves)),
        Foliage::Mixed { needles, leaves } => (Some(needles), Some(leaves)),
        Foliage::None => (None, None),
    };
    let needles = needles.filter(|needles| year < needles.years);
    let is_tip = year == 0;
    // One stream, passed on: the order here is the order of the draws.
    let mut draws = node.key.stream(Stream::Foliage);
    let needles_here = needles.map(|needles| needles_on(node, year, needles, &mut draws));
    let buds_here = needles
        .filter(|needles| is_tip && needles.buds)
        .map(|needles| buds_on(node, needles, &mut draws));
    let leaves_here = leaves
        .filter(|_| is_tip)
        .map(|leaves| leaves_on(node, leaves, species.form.phyllo, &mut draws));
    [needles_here, buds_here, leaves_here]
        .into_iter()
        .flatten()
        .flatten()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth::grow;
    use crate::growth::tests::still_tree_of;
    use crate::mesh::Part;
    use crate::species::load;

    /// The cards of a species that is all JSON.
    fn cards(json: &str) -> Vec<Card> {
        let species = load(json).unwrap();
        cards_of(&grow(&species), &species)
    }

    /// How many of the cards are `part`.
    fn count(cards: &[Card], part: Part) -> usize {
        cards.iter().filter(|card| card.part == part).count()
    }

    /// The years of the needles on a still tree with three generations, four years apart.
    fn years_with(years: u32) -> Vec<u8> {
        let tree = still_tree_of(r#""form":{"depth":3}"#);
        let species = load(&format!(
            r#"{{"class":"conifer","foliage":{{"years":{years}}}}}"#
        ))
        .unwrap();
        let mut found: Vec<u8> = cards_of(&tree, &species)
            .iter()
            .filter(|card| card.part == Part::Needle)
            .map(|card| card.year)
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    #[test]
    fn a_conifer_has_the_references_needles() {
        assert_eq!(count(&cards(r#"{"class":"conifer"}"#), Part::Needle), 6868);
    }

    #[test]
    fn wood_older_than_its_needles_is_bare() {
        assert_eq!(years_with(1), [0]);
        assert_eq!(years_with(3), [0, 1, 2]);
        // The trunk is three forks from its tips: the oldest wood there is.
        assert_eq!(years_with(5), [0, 1, 2, 3]);
    }

    #[test]
    fn stubs_and_branches_that_carry_only_stubs_are_bare() {
        let species = load(include_str!("../../tests/species/wildpine.json")).unwrap();
        let tree = grow(&species);
        let bare = tree
            .nodes
            .iter()
            .zip(tree.ranks())
            .filter(|(_, rank)| rank.shoot_age.is_none());
        assert!(bare.clone().count() > 0);
        assert!(
            bare.clone()
                .all(|(node, rank)| cards_on(node, rank, &species).is_empty())
        );
    }

    #[test]
    fn a_conifer_has_three_buds_at_every_living_tip() {
        assert_eq!(count(&cards(r#"{"class":"conifer"}"#), Part::Bud), 441);
        let budless = r#"{"class":"conifer","foliage":{"buds":false}}"#;
        assert_eq!(count(&cards(budless), Part::Bud), 0);
    }

    #[test]
    fn a_sunflower_has_leaves_and_nothing_else() {
        let cards = cards(include_str!("../../../../examples/sunflower.json"));
        assert_eq!((cards.len(), count(&cards, Part::Leaf)), (272, 272));
    }

    #[test]
    fn a_mixed_tip_has_needles_then_buds_then_leaves() {
        let species = load(include_str!("../../tests/species/chimera.json")).unwrap();
        let tree = grow(&species);
        let cards = cards_of(&tree, &species);
        let counts = [Part::Needle, Part::Bud, Part::Leaf].map(|part| count(&cards, part));
        assert_eq!(counts, [32536, 4848, 4848]);
        let last = tree.nodes.len() - 1;
        let parts: Vec<Part> = cards_on(&tree.nodes[last], tree.ranks()[last], &species)
            .iter()
            .map(|card| card.part)
            .collect();
        assert!(parts.is_sorted_by_key(|part| match part {
            Part::Needle => 0,
            Part::Bud => 1,
            _ => 2,
        }));
        assert_eq!(parts[parts.len() - 6..][..3], [Part::Bud; 3]);
        assert_eq!(parts[parts.len() - 3..], [Part::Leaf; 3]);
    }

    #[test]
    fn foliage_past_the_cap_is_cut_off() {
        let species = load(include_str!("../../tests/inputs/too-many-cards.json")).unwrap();
        let tree = grow(&species);
        let capped = cards_of(&tree, &species);
        let whole = cards_up_to(usize::MAX, &tree, &species);
        assert_eq!(capped.len(), 160_000);
        assert!(whole.len() > MAX_CARDS);
        assert!(capped == whole[..MAX_CARDS]);
    }

    #[test]
    fn bare_wood_has_no_cards() {
        let bare = r#"{"class":"conifer","foliage":{"kind":"none"}}"#;
        assert_eq!(cards(bare), []);
    }
}
