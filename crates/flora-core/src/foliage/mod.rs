//! Foliage: where every needle, leaf and bud of a tree sits. Each is a [`Card`]; nothing here
//! knows a camera.

mod needles;

use crate::growth::rank::Rank;
use crate::growth::{Node, Tree};
use crate::maths::streams::Stream;
use crate::mesh::card::Card;
use crate::species::{Foliage, Resolved};
use needles::needles_on;

/// The cards of a tree, branch by branch in the order of [`Tree::nodes`].
///
/// - `tree`: the tree.
/// - `species`: the species it grew from.
pub fn cards_of(tree: &Tree, species: &Resolved) -> Vec<Card> {
    tree.nodes
        .iter()
        .zip(tree.ranks())
        .flat_map(|(node, rank)| cards_on(node, rank, species))
        .collect()
}

/// The cards of one branch.
///
/// - `node`: the branch.
/// - `rank`: its rank, which holds its age as a shoot.
/// - `species`: the species.
fn cards_on(node: &Node, rank: Rank, species: &Resolved) -> Vec<Card> {
    let needles = match &species.foliage {
        Foliage::Needles(needles) | Foliage::Mixed { needles, .. } => Some(needles),
        Foliage::Leaves(_) | Foliage::None => None,
    };
    let mut draws = node.key.stream(Stream::Foliage);
    needles
        // A dead stub has no age, nor has wood that carries only stubs: both are bare.
        .zip(rank.shoot_age)
        .filter(|(needles, year)| *year < needles.years)
        .map(|(needles, year)| needles_on(node, year, needles, &mut draws))
        .unwrap_or_default()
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
    fn bare_wood_has_no_cards() {
        let bare = r#"{"class":"conifer","foliage":{"kind":"none"}}"#;
        assert_eq!(cards(bare), []);
    }
}
