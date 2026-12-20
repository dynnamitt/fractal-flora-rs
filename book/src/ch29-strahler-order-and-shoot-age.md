# Strahler order and shoot age

*Code at [`ch29`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch29). · [Contents](../TOC.md)*

Take two branches from the same plant, both three forks up from the ground. One is a limb that carries
a third of the crown. The other is a twig that never got to fork. A [`Node`](ch24-an-index-arena.md#a-number-with-a-type)
gives both the same `generation`, because it counts from the ground, and that's the wrong end. What a
branch is worth depends on what's above it.

So this chapter asks two questions from the tips down. How much does a branch carry? And how long is it
since it was a young shoot? Growth can't answer either one while it runs: when a branch is made, nothing
above it exists yet. The whole tree has to be there first.

"Done" meant that in a tree where every branch forks in two, three times over, the answers are the
generations counted backwards:

```rust
assert_eq!(rank.order, 4 - node.generation, "{node:?}");
```

## Ranked like rivers

People who map rivers had the first question long ago. A river is a tree too, with its tips up in the hills.
Robert Horton ranked its streams in the 1940s, and Arthur Strahler simplified the rules to these:

- A stream with nothing flowing into it has order 1.
- Where streams of different orders meet, the highest one carries on unchanged.
- Where the highest order arrives twice, the stream below gets one more.

Turn it upside down and it ranks branches. Here are two trees with seven branches and four tips
each:

```text
1   1   1   1        1   1
 \ /     \ /          \ /
  2       2            2   1
   \     /              \ /
    \   /                2   1
     \ /                  \ /
      3                    2
```

The left one gets to 3. The right one stays at 2, however tall you make it, because all it ever meets
is another twig. It's a stem with side shoots, and the left one is a crown.

Order can't be bought cheaply, then. A branch of order 2 needs two tips. Order 3 needs two branches of order 2,
and so on: at least 2ⁿ − 1 branches in a tree of order *n*. Keep that number, you'll need it at the end.

## Years since it was a shoot

The second question is about time. A plant like this puts out one generation of shoots a year, so a tip
is this year's wood, the branch below it is last year's, and every fork further down is another year.
Count the forks from a branch to its nearest tip, and you have its age as a shoot.

That's what a needle would want to know. Needles sit on a conifer's young wood for a few
years, and then they fall. Nothing here grows needles yet, but Part VI will, and it'll ask.

There's a catch, and [the last chapter](ch28-self-pruning-stubs.md#a-stub-is-a-shoot-with-a-short-future)
made it. A stub has no children either, but it isn't this year's wood. It's dead. It has no age as
a shoot at all, and neither has a branch that carries nothing but stubs.

Both answers go in one small struct:

**`crates/flora-core/src/growth/rank.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch29/crates/flora-core/src/growth/rank.rs))

```rust
/// A branch's rank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rank {
    /// Strahler order: 1 at a tip; where two children share the highest order, one more than it.
    pub order: u32,
    /// Forks between the branch and its nearest living tip, which is the years since it was a
    /// shoot; `None` when only dead stubs are left on it.
    pub shoot_age: Option<u32>,
}
```

The two numbers often move together, but they aren't the same number. The maple among the test species
shows it. At the end of its axis, four branches in a row have order 1. Each fork there lost its side bud,
so nothing ever joined, and the order had no reason to rise. Their ages are 3, 2, 1 and 0. The years passed
all the same.

"Nearest" is a choice, and it has an odd side. The white pine's trunk comes out with age 4, and the
leader it carries with age 5. The trunk isn't younger than its own leader. But on one of its side limbs,
four forks up, sits a twig whose buds all died, and that's the nearest tip. For needles it doesn't
matter. This pine keeps them for four years (`foliage.years`), and both branches are past that.

## A rank from the ranks above it

A branch's rank needs its children's ranks and nothing else. That makes the rule two small functions,
one for a branch without children and one for the rest:

**`crates/flora-core/src/growth/rank.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch29/crates/flora-core/src/growth/rank.rs))

```rust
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
```

Neither one has heard of a tree. `above` takes a slice of ranks and returns a rank, so you can check it
against the river rules line by line. `highest` is the best order among the children, `sharing`
is how many have it, and `u32::from(sharing > 1)` is the "one more": `true` becomes 1 and `false`
becomes 0.

The age is a pipeline: drop the children without one, take the youngest, add a year. If there was
nobody left to take, `min` returns `None`, `map` leaves it alone, and the branch has no age. Nobody
wrote a rule for limbs with only stubs on them. It's what's left when the `None`s are gone.

Don't trade the `filter_map` for a `map`, though. `Option` has an order of its own, and in it `None` is less
than every `Some`. The compiler stops you at first, because `min` now returns an `Option<Option<u32>>`, and you
can't add 1 to what's inside. Put a `flatten` after the `min` and it compiles, and one dead stub wins over every
living sibling.

Here's the same rule in JavaScript, both functions and the loop around them:

**`src/core/tree.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/tree.js))

```js
for(let i=nodes.length-1;i>=0;i--){const nd=nodes[i];if(!nd.kids.length){nd.ord=1;nd.tage=nd.stub?99:0;continue}   /* a dead stub keeps no wood young */let m=0,c=0,a=99;
  nd.kids.forEach(k=>{const o=nodes[k].ord;if(o>m){m=o;c=1}else if(o===m)c++;a=Math.min(a,nodes[k].tage+1)});nd.ord=c>1?m+1:m;nd.tage=a;}
```

A dead branch is 99 years old there. It's a handy trick: 99 loses every `Math.min`, so the arithmetic
needs no special case. But take the average age of a tree's branches, and the stubs are in there, 99 years
each. An `Option<u32>` makes you deal with the `None` first, as it did for
[the height of the shade](ch28-self-pruning-stubs.md#no-shade-isnt-shade-at-zero).

## Backwards, once

Now every branch needs its children ranked before itself. The textbook answer is recursion: rank a
branch by first ranking each child. The arena has a better one.
[Breadth first](ch24-an-index-arena.md#breadth-first-so-siblings-are-neighbours) means that a parent always
comes before its children. Read the arena from the back, and the children always come first:

**`crates/flora-core/src/growth/rank.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch29/crates/flora-core/src/growth/rank.rs))

```rust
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
}
```

It's [a fold](ch07-layers.md#folding-the-layers) whose running value is the list of answers so far. Each
step reads a few old answers and adds a new one. No stack, no "have I been here" flag, and each branch is
visited once.

The subscript is the only hard part. The list starts with the last branch, so everything in it lies
back to front. Here's [Chapter 24's](ch24-an-index-arena.md#breadth-first-so-siblings-are-neighbours) tree of 13
branches, at the moment the fold gets to branch 1, whose `kids` are `4..7`:

```text
ranks[…]     0   1   2   3   4   5   6   7   8   9  10
of branch   12  11  10   9   8   7   6   5   4   3   2
                                     └───────┘
                                     13-7..13-4
```

Siblings are neighbours in the arena, so they're neighbours here too, and the children's ranks are one slice.
They're in reverse, which is why the doc comment on `above` says "in any order". The largest, the count
and the smallest don't care.

The `match` takes that slice apart with a [slice pattern](ch01-a-workspace-and-one-binary.md#exactly-one-argument).
`[]` is a branch without children. Anything else gets the name `kids` and goes to `above`, so `above` never sees an empty
slice, and the `unwrap_or(0)` in there never has to answer.

### What a fold saves you from

You could also make a full-length `Vec<Rank>` up front and write each rank straight to its place. No
index arithmetic, and no second `rev` at the end. But it'd need something in every slot
before the real ranks arrive, say order 0, and a mistake in the walk would read one of those and carry on.
In the fold, a rank that isn't ready isn't in the list. Ask for it, and the slice is out of bounds and you get
a panic.

Nothing is written to the tree either. The JavaScript hangs `ord` and `tage` on each node as it goes. Here
`ranks` takes `&self` and returns a new `Vec`, in the order of `nodes`, and
[a `Node` stays finished from the moment it's pushed](ch24-an-index-arena.md#as-little-mutation-as-it-takes).
If you want them side by side, zip them: `tree.nodes.iter().zip(tree.ranks())`. If you don't, as the mesh doesn't,
you never pay for them.

What breadth first [doesn't give you](ch24-an-index-arena.md#breadth-first-so-siblings-are-neighbours) is a
whole limb as one slice, bonsai's
[[P13]](https://github.com/Webstep/bonsai-gen-rs/blob/main/docs/rust-patterns.md#13-contiguous-subtrees-in-the-arena).
Ranks don't miss it. They need a branch's children, not everything above them.

### A push that gives it back

The closure's last line calls a helper, the same
[owned accumulator](ch10-a-mesh-is-a-few-arrays.md#ownership-does-the-bookkeeping) that `Mesh::concat` has in
`extended`. The list moves in, gets one rank longer, and moves out. Nothing is copied, and
the one `mut` is in a function of two lines.

The borrow checker has an opinion on the order. `kids` borrows from `ranks`, and you can't move a list that
somebody is still reading. But `above` returns a `Rank` that holds no reference, so the borrow is over by the
time `pushed` takes the list.

> **Review lesson: don't give a name the crate already uses a second meaning**
>
> This crate already has a `with`. [`Form::with`](ch04-every-error-at-once.md#one-signature) borrows a form,
> leaves it as it was, and returns a new one or a list of errors. This `with` swallowed the list you gave it,
> and couldn't fail.
>
> **Before:** **`crates/flora-core/src/growth/rank.rs`** at `part5-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-impl/crates/flora-core/src/growth/rank.rs))
>
> ```rust
>                     with(ranks, rank)
>                 });
> // …
> fn with(mut ranks: Vec<Rank>, rank: Rank) -> Vec<Rank> {
>     ranks.push(rank);
>     ranks
> }
> ```
>
> **After:** **`crates/flora-core/src/growth/rank.rs`** at `part5-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-simplify/crates/flora-core/src/growth/rank.rs))
>
> ```rust
>                     pushed(ranks, rank)
>                 });
> // …
> fn pushed(mut ranks: Vec<Rank>, rank: Rank) -> Vec<Rank> {
>     ranks.push(rank);
>     ranks
> }
> ```
>
> `pushed` is `Vec::push` as a participle: the same operation, and you get the result back. `extended`
> is `Vec::extend` in the same form, so two helpers that work alike now sound alike.

## Running it

No corner of the mesh moves because of a rank, so `sampler` can't show you one. What it can show you is
how high an order could possibly be. Try three of the test species: an exact fractal, the maple, and a
pine.

```console
$ for plant in fractal maple pine; do
    cp crates/flora-core/tests/species/$plant.json .
    cargo run -q --bin sampler -- $plant.json > /dev/null
  done
wrote fractal.obj: 75648 vertices, 69396 triangles
wrote maple.obj: 13902 vertices, 14284 triangles
wrote pine.obj: 7872 vertices, 8804 triangles
```

The number of branches is hiding in those lines. A tube of *s* steps has 6*s* + 6 vertices and 12*s*
triangles, and its flat cap adds 6 and 4. Take the vertices twice, subtract the triangles, and the steps
cancel out. In wood without domes, like all three of these, every branch leaves exactly 20:

```console
$ echo $(((2 * 75648 - 69396) / 20)) $(((2 * 13902 - 14284) / 20)) $(((2 * 7872 - 8804) / 20))
4095 676 347
```

An order *n* takes at least 2ⁿ − 1 branches. So the fractal's trunk can have order 12 at most, the maple's 9,
and the pine's 8. The real ones are in the crate's
[snapshots](ch13-out-to-a-file.md#a-snapshot-of-a-whole-mesh) of whole trees, which Chapter 31 gets to.
One line from each will do for now:

```console
$ grep -h trunk_order crates/flora-core/tests/snapshots/*{fractal,maple,pine}.snap
    trunk_order: 12,
    trunk_order: 7,
    trunk_order: 7,
```

The fractal hits its ceiling. 4,095 is 2¹² − 1, so it hasn't got one branch more than order 12 needs.
The maple has nearly twice as many branches as the pine and gets no further. Buds die, some limbs stay
smaller than their neighbours, and where two unequal ones meet, the order stands still.

The rules themselves run as tests, and their names say the rest:

```console
$ cargo test -p flora-core --lib growth::rank
running 4 tests
test growth::rank::tests::unequal_children_pass_on_the_higher_order_and_the_nearer_tip ... ok
test growth::rank::tests::a_branch_with_only_stubs_left_has_no_shoot_age ... ok
test growth::rank::tests::a_whole_binary_tree_counts_its_generations ... ok
test growth::rank::tests::a_stub_has_no_shoot_age_and_gives_none ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 126 filtered out; finished in 0.00s
```

All of this took for granted that the whole tree is in the arena. Ask for eight children at every fork,
twelve generations and a `minR` of 0.02, and it won't be. Somebody has to say stop.

---

Next: [Chapter 30, Caps and bounds](ch30-caps-and-bounds.md) · [Contents](../TOC.md)
