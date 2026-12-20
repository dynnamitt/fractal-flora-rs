# One stream per branch

*Code at [`ch22`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch22). · [Contents](../TOC.md)*

[Chapter 21](ch21-mulberry32-and-hash-pair.md) built a random stream and a hash. The obvious way to
use them is one stream for the whole tree: seed it once, and let every branch take the next number
whenever it needs one.

That works until you change anything. Picture growth walking the tree branch by branch, all of them
drawing from the same `Mulberry32`. The fortieth branch to grow gets whatever numbers come after the
first thirty-nine had their turn. Now one bud low on the trunk dies. It grows no children, they draw
nothing, and every branch after it gets numbers that were meant for somebody else. One dead bud
reshuffles the whole crown. Adding a draw does the same: give each twig a little wobble, and every
number after the first twig moves along.

The seed still names a tree. It just isn't the one you saw yesterday.

What growth needs is for a branch's numbers to depend on two things only: where the branch is, and
which decision they're for. `maths/streams.rs` provides both, in two small types. A `BranchKey` is
built from the branch's path through the tree, and a `Stream` names one kind of decision, each with a
stream of its own.

"Done" meant the root's first child had a known key:

```rust
assert_eq!(root.child(0), BranchKey(4047463411));
```

## A key is a path

Why not just number the branches in the order they grow? Because that number has the same flaw as
the shared stream. A branch's place in the queue depends on how many branches grew before it, so one
dead bud renumbers everything after it.

A path doesn't have that problem. "The trunk's third child's first child" names the same branch
whatever happens anywhere else in the tree. So the key is the path, hashed:

**`crates/flora-core/src/maths/streams.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch22/crates/flora-core/src/maths/streams.rs))

```rust
//! One random stream per branch: a branch's key is its path in the tree, hashed, and each kind of
//! decision it makes draws from its own stream salted from that key. Growing, pruning or adding a
//! draw on one branch can't shift the numbers of any other.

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

    // …
}
```

`root` hashes the seed with `0x5eed`, which spells out what it's for, give or take a letter. It's a
*salt*: an extra number mixed in with an input, so that equal inputs can give different results. The
word is from password hashing, where each password gets a random salt of its own, and two people who
picked the same password still end up with different hashes. The salts in this file aren't random.
They're constants, one per purpose: this one is for making root keys, and each kind of decision
further down has its own. One key with two different salts starts two different streams.

`child` hashes the parent's key with the child's number. The key of the trunk's third child's first
child is `BranchKey::root(seed).child(2).child(0)`: a fold over the path, one hash per step, done by
whoever walks the tree.

The field inside `BranchKey(u32)` is private. Outside this module there's no way to make a key from a
number, or to read one back, so the only keys that exist are the ones `root` and `child` made. Every
key is a path because the type allows nothing else. (The module's own tests can still write
`BranchKey(4047463411)`, which is how they pin the known answers.)

`child` takes `self` by value and returns a new key. Nothing about a key ever changes: a parent's key
is the same before and after it has children, and Part V's growth will carry keys around and never
update one. That's also why `BranchKey` is `Copy` where `Mulberry32` deliberately isn't. Copying a
stream silently forks its state, as
[Chapter 21](ch21-mulberry32-and-hash-pair.md#a-stream-is-an-iterator) warned. A key has no state
to fork. It's four bytes of value, like a `u32`.

The `+ 1` is a convention, pinned by the known answers; `hash_pair` stirs a 0 just fine. It's a
`wrapping_add` ([Chapter 21](ch21-mulberry32-and-hash-pair.md#overflow-is-the-recipe)) so that the
last possible index wraps to 0 instead of panicking in a debug build. No tree will have four billion
children, but a function that can't panic doesn't need you to check.

### Where keys can't clash

Two branches with the same key would draw the same numbers. So when can that happen?
[Chapter 21](ch21-mulberry32-and-hash-pair.md#two-numbers-into-one) built `hash_pair` from odd
multiplies and xor-shifts, and every one of those steps can be undone. Hold one input fixed and
`hash_pair` maps different values of the other input to different outputs. Always, not just usually.

That rules out a lot. Two children of one parent never share a key. The third children of two
different parents never share one. Two seeds never give the same root. A clash needs two different
parents *and* two different child numbers to land on the same one of 2³² values.

That can happen, so the tests check a real tree: six generations below the root, four children per
branch, 5461 keys, no two equal. For 5461 random 32-bit values the chance of any clash at all is
about a third of a percent, and for seed 7 there is none.

## A stream for each decision

A key gives each branch numbers of its own. But a branch makes several kinds of decision as it grows:
how gravity and light bend it, where its children point, what foliage it carries. If those share the
branch's one stream, the old problem comes back in miniature. Add a draw to the bend, and every
child's angle shifts.

So each kind of decision gets its own stream, and the kinds are an enum:

**`crates/flora-core/src/maths/streams.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch22/crates/flora-core/src/maths/streams.rs))

```rust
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
```

The last method of `BranchKey` turns a key and a `Stream` into draws, and its body is one line:
`Mulberry32::new(self.0 ^ stream as u32)`. Each call returns a fresh stream, so asking twice gives
the same draws from the start. The only mutable state anywhere in this design is the `Mulberry32` a
caller has just asked for, held by the code that draws from it. Keys stay plain values.

An enum whose variants carry numbers is the part a JavaScript developer is least likely to expect.
In JavaScript a salt is a bare literal, written wherever a stream is made:

**`src/core/tree.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/tree.js))

```js
const kr=mulberry(q.key^0x2c1b3c6d),dr=[];for(let c=0;c<Math.max(3,K);c++)dr.push([gs(kr),gs(kr),gs(kr),kr()]);
const roll=planar?0:q.roll+(P.phyllo==='golden'?GA:P.phyllo==='decussate'?Math.PI/2:kr()*2*Math.PI);
```

Nothing stops a second call site from mistyping that number, or from reusing one that's already
taken, and then two kinds of decision quietly draw the same numbers. In Rust, `#[repr(u32)]` with an
explicit value per variant makes each salt part of the type. The salts sit in one list. `stream`
takes a `Stream`, not a `u32`, so there's no way to pass it a number of your own. And give two
variants the same value, and the build stops with error E0081, ``discriminant value `5369127`
assigned more than once``. The doc comment's promise is the compiler's, not a convention.

`stream as u32` reads a variant's value back. For a fieldless enum that's what `as` is for: there's
no derived `From`, and nothing gets truncated.

[Chapter 15](ch15-a-handle-across-the-c-abi.md#ids-c-cant-get-wrong) turned down a `#[repr(u32)]`
enum for ids, because C can hand in any `u32` at all and a Rust enum holding no variant is undefined
behaviour. Here the numbers only travel the other way, from enum to `u32`. Every `Stream` that
exists is one of five variants, so the enum is the right type.

### New randomness, new stream

Look at the second JavaScript line again. A `random` turn is drawn from the same stream as the
children, after all their draws. There are ten draws per child, for at least three children, so
which number becomes the turn depends on how many children there are. Change `kids` from 3 to 4 and
every random turn in the tree changes.

That's why `Phyllotaxis` has a stream of its own. Its salt is `0x6a09_e667`, the first 32 bits of
√2's fraction, which is also the first constant SHA-256 starts from. Cryptographers call that a
nothing-up-my-sleeve number, after the magician's line: anyone can work it out, so nobody can have
tuned it. The enum's doc comment states the general rule. New randomness gets a new variant, never
a draw added to an old stream. It's bonsai's
[[P7]](https://github.com/Webstep/bonsai-gen-rs/blob/main/docs/rust-patterns.md#7-one-random-stream-per-node-counter-based-randomness),
one random stream per node, taken one step further: one per node and decision.

`Stub` follows the same logic from a different side. Whether a shaded twig dies back is drawn from
the *child's* key, not the parent's `Kids` stream. So the decision costs its siblings nothing: their
angles come out the same whether or not the twig turns into a stub.

Draw a thousand numbers from `Phyllotaxis`, and `Kids` still starts where it did. That sounds too
obvious to test. It's obvious because there's no shared state for one stream to disturb.
Independence comes from the structure, not from everyone being careful.

## Xor, not a hash

Why `self.0 ^ stream as u32`, and not `hash_pair(self.0, stream as u32)`? Xor is one instruction,
and for a single branch it's perfect. Xor with a fixed key can be undone by xoring again, so five
different salts always give five different seeds. A branch's own streams can never coincide.

Across branches it's another matter. Branch A's `World` stream and branch B's `Kids` stream start
from the same seed whenever A's key xor B's key happens to equal the two salts xored together. That's
the price of the cheap way, and the code says so.

> **Review lesson: when you take the cheap way, say what it costs**
>
> The doc comment called the stream "salted by the stream's own number", which reads like a
> guarantee. Only a reader who worked out the xor would find the case where two branches share a
> stream.
>
> **Before:** **`crates/flora-core/src/maths/streams.rs`** at `part4-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part4-impl/crates/flora-core/src/maths/streams.rs))
>
> ```rust
>     /// This branch's stream for one kind of decision: the key salted by the stream's own number.
>     ///
>     /// - `stream`: which decisions the draws are for.
>     ///
>     /// Returns a fresh stream; asking again gives the same draws from the start.
>     pub fn stream(self, stream: Stream) -> Mulberry32 {
>         Mulberry32::new(self.0 ^ stream as u32)
>     }
> ```
>
> **After:** **`crates/flora-core/src/maths/streams.rs`** at `part4-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part4-simplify/crates/flora-core/src/maths/streams.rs))
>
> ```rust
>     /// This branch's stream for one kind of decision: the key xor the stream's salt. Cheaper than
>     /// a hash, at a price: two branches whose keys differ by exactly two salts' xor share a stream
>     /// between them, one for each decision. Rare (keys are 32-bit hashes) and harmless to a
>     /// plant, so the streams keep the plain xor.
>     ///
>     /// - `stream`: which decisions the draws are for.
>     ///
>     /// Returns a fresh stream; asking again gives the same draws from the start.
>     pub fn stream(self, stream: Stream) -> Mulberry32 {
>         Mulberry32::new(self.0 ^ stream as u32)
>     }
> ```
>
> The trade now sits where the choice is made: what xor saves, the exact case where it fails, and
> why that's acceptable. The next reader can weigh it without rediscovering the flaw, and swapping
> in `hash_pair` becomes a decision rather than a bug fix.

As for "harmless to a plant": the worst case is that two branches, somewhere in a tree of
thousands, bend and branch from the same numbers in different roles. No one looking at the plant
could tell. A cryptographer would object, and this isn't cryptography.

## Running it

Nothing in `sampler` grows a branch yet, so nothing there asks for a key. Part V's growth is the
first code that will. Until then the tests are where this chapter runs:

```console
$ cargo test -p flora-core --lib maths::streams
running 4 tests
test maths::streams::tests::each_stream_is_salted_from_the_key ... ok
test maths::streams::tests::drawing_from_one_stream_leaves_the_others_alone ... ok
test maths::streams::tests::keys_hash_the_seed_then_each_child_number ... ok
test maths::streams::tests::every_branch_of_a_big_tree_has_its_own_key ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 73 filtered out; finished in 0.00s
```

The first and third pin known answers. Change the root's salt or the `+ 1`, and both fail. Change a
stream's salt, and the first one does, unless it's `Phyllotaxis`: no known answer covers that one.

Keys and streams settle which numbers a branch gets, and they're the same numbers on every machine,
because they're integer maths. What growth computes from them is another matter: a branch's bend
goes through `sin` and `pow`, and those aren't integer maths at all.
[Chapter 23](ch23-platform-maths.md) makes them give the same bits everywhere too.

---

Next: [Chapter 23, Platform maths](ch23-platform-maths.md) · [Contents](../TOC.md)
