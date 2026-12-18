//! Growth: a species becomes a tree, branch by branch. The tree is an arena: every branch is a
//! [`Node`] in one `Vec`, and branches name each other by [`NodeId`], never by reference.

use crate::species::Resolved;
use crate::species::fields::Form;
use std::ops::{Index, Range};

/// A branch's place in its [`Tree`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(usize);

/// One grown branch: from a fork to the next one, or to its tip.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// The branch it grew from; `None` for the trunk.
    pub parent: Option<NodeId>,
    /// How many forks lie between it and the ground.
    pub generation: u32,
    /// Its length, in centimetres.
    pub length: f64,
    /// Where its children lie in the arena: side by side, as they were pushed together.
    kids: Range<usize>,
}

/// A grown plant: its branches, breadth first, so a parent always comes before its children.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    /// Every branch; the trunk is the first.
    pub nodes: Vec<Node>,
}

impl Tree {
    /// The children of a branch, the leader first.
    ///
    /// - `id`: the branch.
    ///
    /// Returns them as one slice of the arena, empty at a tip.
    pub fn kids(&self, id: NodeId) -> &[Node] {
        &self.nodes[self[id].kids.clone()]
    }
}

impl Index<NodeId> for Tree {
    type Output = Node;

    fn index(&self, NodeId(index): NodeId) -> &Node {
        &self.nodes[index]
    }
}

/// A branch about to grow. `Copy`, so taking one out of the queue borrows nothing.
#[derive(Clone, Copy, Debug)]
struct Shoot {
    parent: Option<NodeId>,
    generation: u32,
    length: f64,
}

impl Shoot {
    /// The first shoot: the trunk.
    fn trunk(form: &Form) -> Shoot {
        Shoot {
            parent: None,
            generation: 0,
            length: form.trunk_len,
        }
    }

    /// The shoots this one puts out at its end, the leader first; none in the last generation.
    ///
    /// - `id`: this shoot's place in the tree.
    /// - `form`: the species' form.
    fn kids(self, id: NodeId, form: &Form) -> impl Iterator<Item = Shoot> {
        let sides = std::iter::repeat_n(form.len_side, form.kids as usize - 1);
        std::iter::once(form.len_lead)
            .chain(sides)
            .filter(move |_| self.generation < form.depth)
            .map(move |ratio| Shoot {
                parent: Some(id),
                generation: self.generation + 1,
                length: self.length * ratio,
            })
    }
}

/// Grows a species, breadth first.
///
/// - `resolved`: the species.
///
/// Returns its tree.
pub fn grow(resolved: &Resolved) -> Tree {
    let form = &resolved.form;
    // Imperative on purpose [P3]: the queue grows while it is walked, so an iterator over it
    // would still borrow it at the `extend`. `nodes.len()` is the index: the next shoot to grow.
    // Copying the shoot out ends the borrow.
    let mut shoots = vec![Shoot::trunk(form)];
    let mut nodes = Vec::new();
    while let Some(&shoot) = shoots.get(nodes.len()) {
        let first_kid = shoots.len();
        shoots.extend(shoot.kids(NodeId(nodes.len()), form));
        nodes.push(Node {
            parent: shoot.parent,
            generation: shoot.generation,
            length: shoot.length,
            kids: first_kid..shoots.len(),
        });
    }
    Tree { nodes }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::species::load;

    /// The tree of an experimental species: core defaults plus `modules`, the rest of its JSON.
    pub(crate) fn tree_of(modules: &str) -> Tree {
        grow(&load(&format!(r#"{{"class":"experimental",{modules}}}"#)).unwrap())
    }

    /// A tree's ids, in order.
    pub(crate) fn ids(tree: &Tree) -> impl Iterator<Item = NodeId> + use<> {
        (0..tree.nodes.len()).map(NodeId)
    }

    #[test]
    fn every_fork_has_its_kids_until_the_last_generation() {
        let tree = tree_of(r#""form":{"depth":2,"kids":3}"#);
        let in_generation = |g| {
            tree.nodes
                .iter()
                .filter(|node| node.generation == g)
                .count()
        };
        assert_eq!([0, 1, 2, 3].map(in_generation), [1, 3, 9, 0]);
    }

    #[test]
    fn a_parent_comes_before_its_children() {
        let tree = tree_of(r#""form":{"depth":4,"kids":3}"#);
        assert_eq!(tree.nodes.len(), 121);
        assert_eq!(tree.nodes[0].parent, None);
        ids(&tree)
            .skip(1)
            .for_each(|id| assert!(tree[id].parent.unwrap() < id, "{id:?}"));
    }

    #[test]
    fn the_kids_slices_hold_every_branch_once() {
        let tree = tree_of(r#""form":{"depth":4,"kids":3}"#);
        let parents: Vec<_> = ids(&tree)
            .flat_map(|id| tree.kids(id).iter().map(move |kid| (kid.parent, Some(id))))
            .collect();
        assert!(parents.iter().all(|(named, real)| named == real));
        // Breadth first, so reading every slice in order reads the arena in order, past the trunk.
        let in_order = tree.nodes[1..].iter().map(|node| node.parent);
        assert!(parents.iter().map(|&(named, _)| named).eq(in_order));
        assert_eq!(parents.len(), 120);
    }

    #[test]
    fn the_leader_comes_first_and_lengths_follow_their_ratios() {
        let tree = tree_of(r#""form":{"depth":1,"trunkLen":10,"lenLead":0.8,"lenSide":0.5}"#);
        let lengths: Vec<f64> = tree.kids(NodeId(0)).iter().map(|kid| kid.length).collect();
        assert_eq!(lengths, [8.0, 5.0]);
    }
}
