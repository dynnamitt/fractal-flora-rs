//! What a branch is worth, told from its tips down: its Strahler order, as rivers are ranked, and
//! how long ago it was a young shoot.

use super::{Node, Tree};

/// A branch's rank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rank {
    /// Strahler order: 1 at a tip; where two children share the highest order, one more than it.
    pub order: u32,
    /// Forks between the branch and its nearest living tip, which is the years since it was a
    /// shoot; `None` when only dead stubs are left on it.
    pub shoot_age: Option<u32>,
}

impl Rank {
    /// The rank of a branch without children.
    fn of_tip(stub: bool) -> Rank {
        Rank {
            order: 1,
            shoot_age: (!stub).then_some(0),
        }
    }

    /// The rank of a branch from its children's.
    ///
    /// - `kids`: the children's ranks, in any order; at least one.
    fn above(kids: &[Rank]) -> Rank {
        let highest = kids.iter().map(|kid| kid.order).max().unwrap_or(0);
        let sharing = kids.iter().filter(|kid| kid.order == highest).count();
        Rank {
            order: highest + u32::from(sharing > 1),
            shoot_age: kids
                .iter()
                .filter_map(|kid| kid.shoot_age)
                .min()
                .map(|age| age + 1),
        }
    }
}

impl Tree {
    /// Every branch's rank, in one pass from the last branch to the trunk: children come after
    /// their parent in the arena, so theirs are always known first.
    ///
    /// Returns the ranks in the order of [`Tree::nodes`].
    pub fn ranks(&self) -> Vec<Rank> {
        let count = self.nodes.len();
        let from_the_tips =
            self.nodes
                .iter()
                .rev()
                .fold(Vec::with_capacity(count), |ranks: Vec<Rank>, node| {
                    // `ranks` runs backwards, so branch `i` lies at `count - 1 - i`.
                    let rank = match &ranks[count - node.kids.end..count - node.kids.start] {
                        [] => Rank::of_tip(node.stub),
                        kids => Rank::above(kids),
                    };
                    pushed(ranks, rank)
                });
        from_the_tips.into_iter().rev().collect()
    }

    /// Every branch with its rank, in the order of [`Tree::nodes`].
    pub(crate) fn ranked(&self) -> impl Iterator<Item = (&Node, Rank)> {
        self.nodes.iter().zip(self.ranks())
    }
}

/// `ranks` with `rank` at the end: the owned accumulator of [`Tree::ranks`]' fold.
fn pushed(mut ranks: Vec<Rank>, rank: Rank) -> Vec<Rank> {
    ranks.push(rank);
    ranks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth::tests::{still_tree_of, tree_of};

    #[test]
    fn a_whole_binary_tree_counts_its_generations() {
        let tree = still_tree_of(r#""form":{"depth":3}"#);
        assert_eq!(tree.ranks().len(), 15);
        tree.ranked().for_each(|(node, rank)| {
            assert_eq!(rank.order, 4 - node.generation, "{node:?}");
            assert_eq!(rank.shoot_age, Some(3 - node.generation), "{node:?}");
        });
    }

    #[test]
    fn unequal_children_pass_on_the_higher_order_and_the_nearer_tip() {
        // Side branches are too thin to fork, so every leader meets an order 1.
        let tree = still_tree_of(
            r#""form":{"depth":3,"radSide":0.3,"baseR":1,"minR":0.35,"phyllo":"planar"}"#,
        );
        assert_eq!(tree.nodes.len(), 7);
        let trunk = tree.ranks()[0];
        assert_eq!(
            trunk,
            Rank {
                order: 2,
                shoot_age: Some(1)
            }
        );
    }

    #[test]
    fn a_stub_has_no_shoot_age_and_gives_none() {
        let tree = tree_of(
            r#""form":{"depth":8,"kids":3,"trunkLen":16},"world":{"prune":0.6},"noise":{"death":0.5}"#,
        );
        assert!(tree.ranked().any(|(node, _)| node.stub));
        tree.ranked()
            .filter(|(node, _)| node.stub)
            .for_each(|(_, rank)| {
                assert_eq!(
                    rank,
                    Rank {
                        order: 1,
                        shoot_age: None
                    }
                )
            });
    }

    #[test]
    fn a_branch_with_only_stubs_left_has_no_shoot_age() {
        let ranks = |stub| {
            let tree = still_tree_of(r#""form":{"depth":1}"#);
            let nodes = tree
                .nodes
                .iter()
                .map(|node| Node {
                    stub: stub && node.generation == 1,
                    ..node.clone()
                })
                .collect();
            Tree { nodes, ..tree }.ranks()[0].shoot_age
        };
        assert_eq!((ranks(true), ranks(false)), (None, Some(1)));
    }
}
