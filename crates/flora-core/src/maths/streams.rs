//! One random stream per branch: a branch's key is its path in the tree, hashed, and each kind of
//! decision it makes draws from its own stream salted from that key. Growing, pruning or adding a
//! draw on one branch can't shift the numbers of any other.
//!
//! It can't promise that no two branches draw alike. Keys are 32-bit hashes, so two branches can
//! land on the same key: about a third of a percent for a tree of 5461 branches. The tests check
//! one such tree, for seed 7 only. Streams can also overlap without sharing a seed (see
//! [`BranchKey::stream`]). Both are rare and harmless to a plant.

use super::random::{Mulberry32, hash_pair};

/// Hashed with the seed to make the root's key.
const ROOT_SALT: u32 = 0x5eed;

/// A branch's key: the seed and the child numbers on the path from the root, hashed together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BranchKey(u32);

impl BranchKey {
    /// The key of a tree's first branch.
    ///
    /// - `seed`: the tree's seed; any value.
    pub fn root(seed: u32) -> BranchKey {
        BranchKey(hash_pair(seed, ROOT_SALT))
    }

    /// The key of one of this branch's children.
    ///
    /// - `index`: which child, counting from 0. It is hashed as `index + 1`.
    pub fn child(self, index: u32) -> BranchKey {
        BranchKey(hash_pair(self.0, index.wrapping_add(1)))
    }

    /// This branch's stream for one kind of decision: the key xor the stream's salt. Cheaper than
    /// a hash, at a price: two branches whose keys differ by exactly two salts' xor share a stream
    /// between them, one for each decision. Rare (keys are 32-bit hashes) and harmless to a
    /// plant, so the streams keep the plain xor.
    ///
    /// Different seeds can still give the same draws. Every mulberry32 seed is a point on one
    /// 2³²-step cycle, so a seed a few steps along from another gives that stream's draws, shifted
    /// by those steps. In a tree of 5461 branches, five streams each, a rough count expects about
    /// 17 pairs of streams to overlap within their first 100 draws. Just as harmless, and no salt
    /// or hash avoids it: it comes with a 32-bit state.
    ///
    /// - `stream`: which decisions the draws are for.
    ///
    /// Returns a fresh stream; asking again gives the same draws from the start.
    pub fn stream(self, stream: Stream) -> Mulberry32 {
        Mulberry32::new(self.0 ^ stream as u32)
    }

    /// The first draw of one of this branch's streams, for a decision that needs no more.
    ///
    /// - `stream`: which decision the draw is for.
    ///
    /// Returns a number in `[0, 1)`, the same every time.
    pub fn draw(self, stream: Stream) -> f64 {
        self.stream(stream).next().expect("a stream never ends")
    }
}

/// The kinds of decision a branch draws for, each with its own stream. A variant's value is the
/// salt of its stream, and the compiler refuses two variants with the same value. New randomness
/// gets a new variant, never a draw inside an old stream.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stream {
    /// How gravity, light and wobble bend the branch as it grows.
    World = 0x0051_ed27,
    /// Each child's angles, length and whether it dies.
    Kids = 0x2c1b_3c6d,
    /// The turn of `random` phyllotaxis. Its salt is the first 32 bits of the fraction of √2.
    Phyllotaxis = 0x6a09_e667,
    /// Whether a shaded side branch dies back to a stub; drawn from the child's key.
    Stub = 0x0005_ab1e,
    /// Needles, leaves and buds.
    Foliage = 0x003d_1e5a,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maths::random::tests::as_u32s;
    use std::collections::HashSet;

    /// The first two draws of a stream, as `u32`s.
    fn first_two(stream: Mulberry32) -> Vec<u32> {
        as_u32s(stream, 2)
    }

    #[test]
    fn keys_hash_the_seed_then_each_child_number() {
        let root = BranchKey::root(7);
        assert_eq!(root, BranchKey(2735883342));
        assert_eq!(root.child(0), BranchKey(4047463411));
        assert_eq!(root.child(1), BranchKey(3728804080));
    }

    #[test]
    fn each_stream_is_salted_from_the_key() {
        let root = BranchKey::root(7);
        assert_eq!(
            first_two(root.stream(Stream::World)),
            [1378176997, 3735878958]
        );
        assert_eq!(first_two(root.stream(Stream::Kids)), [62579766, 3911185486]);
        assert_eq!(
            first_two(root.stream(Stream::Foliage)),
            [3475967853, 3057240808]
        );
        assert_eq!(
            first_two(root.child(0).stream(Stream::Stub)),
            [1672566554, 3329233519]
        );
    }

    #[test]
    fn drawing_from_one_stream_leaves_the_others_alone() {
        let root = BranchKey::root(7);
        let untouched = first_two(root.stream(Stream::Kids));
        let _ = root.stream(Stream::Phyllotaxis).take(1000).count();
        assert_eq!(first_two(root.stream(Stream::Kids)), untouched);
    }

    #[test]
    fn every_branch_of_a_big_tree_has_its_own_key() {
        let generations = std::iter::successors(Some(vec![BranchKey::root(7)]), |generation| {
            Some(
                generation
                    .iter()
                    .flat_map(|key| (0..4).map(|index| key.child(index)))
                    .collect(),
            )
        });
        let keys: Vec<BranchKey> = generations.take(7).flatten().collect();
        assert_eq!(keys.len(), 5461);
        assert_eq!(keys.iter().collect::<HashSet<_>>().len(), keys.len());
    }
}
