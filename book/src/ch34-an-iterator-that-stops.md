# An iterator that stops

*Code at [`ch34`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch34). · [Contents](../TOC.md)*

Remember the crowded species from [Chapter 30](ch30-caps-and-bounds.md)? Eight children at every fork, cut off at
24,000 branches. Give it foliage, with every number that makes more cards at the top of its range:

```json
"foliage": { "kind": "mixed", "years": 5, "fascicle": 5, "density": 20, "perTip": 16 }
```

That's 5,594,000 needles, buds and leaves. At 32 bytes a card it's 179 MB, for one plant that's supposed to be low-poly.

So foliage gets a cap too: 160,000 cards. You could make them all and throw most of them away. This chapter is about not
making them in the first place, and about how little you have to write to get that. "Done" meant that a capped plant
has the same first cards as the whole one:

```rust
assert!(capped == whole[..MAX_CARDS]);
```

## Four calls

Here's all of it:

**`crates/flora-core/src/foliage/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch34/crates/flora-core/src/foliage/mod.rs))

```rust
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
    tree.ranked()
        .flat_map(|(node, rank)| cards_on(node, rank, species))
        .take(cap)
        .collect()
}
```

`ranked` pairs every branch with its rank. [`cards_on`](ch32-needle-fascicles.md#which-wood-has-needles) makes the cards
of one branch, `flat_map` strings those lists together, and `take` is the cap.

The cap is an argument so that a test can pass `usize::MAX` and see the whole plant. That function is private. Everyone else
gets `cards_of`, which has no cap to turn up.

## Who asks whom

Read top to bottom, the pipeline seems to place all the foliage and then keep some of it. It runs the other way. An iterator
[does nothing until it's asked](https://doc.rust-lang.org/book/ch13-02-iterators.html), and the asking starts at the bottom:

```text
collect   "a card, please"      →  take
take      "that's number 1,601" →  flat_map
flat_map  "this list is empty"  →  ranked     the next branch, and cards_on runs
```

Most of the time `flat_map` still has cards from the last branch, and the question stops there. Only an empty list sends it on
to the next branch. And after card 160,000, `take` stops asking, as it did for
[Chapter 30's queue](ch30-caps-and-bounds.md#one-too-many-on-purpose).

JavaScript's arrays have a `flatMap` too, but it returns a finished array, so a `slice` after it comes too late. The
generator there uses a loop, and has to cap it twice:

**`src/core/tree.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/tree.js))

```js
for(const nd of M.nodes){
  if(F.length>=MAXF)break;
  // …
}
F.length=Math.min(F.length,MAXF);   /* the node that crosses the cap may add many cards */
```

The first check stops the work between branches. The last line trims what the final branch added. (Yes, you can shorten an
array by assigning to its length.) Forget one, and you get too much work or too many cards. `take` counts cards, not branches,
so it's both lines at once, and the cap isn't mixed up with placing needles.

### Counting the visits

You don't have to believe the comment in the code. Put a spy in `cards_up_to`. `inspect` looks at each item on its way past
and hands it on unchanged:

```rust
    tree.ranked()
        .inspect(|_| eprintln!("branch"))
        .flat_map(|(node, rank)| cards_on(node, rank, species))
```

Then count the lines. (`crowded.json` is the species above. The command that makes it is under
[Running it](#running-it).)

```console
$ cargo run -q --bin sampler -- crowded.json 2>&1 > /dev/null | grep -c '^branch$'
295
```

That's 295 branches out of 24,000. Now put `.collect::<Vec<Card>>().into_iter()` in front of `.take(cap)`, so that the list is
finished before anyone counts, and run it again:

```console
24000
```

You get the same 160,000 cards, but in an optimised build here it takes 380 milliseconds, not 12.

The test at the top of the chapter passes both ways, because being lazy never changes the answer, only the work. So no test
will complain if someone slips a `collect` in there one day. That's what the comment is for.

### Where it isn't lazy

A pipeline is only as lazy as its steps, and the step here is a whole branch. `cards_on` returns a `Vec`, for
[a reason you've seen](ch32-needle-fascicles.md#one-stream-lent-three-times): needles, buds and leaves take turns with one
stream. So branch 295 got all its cards, and the last 110 were dropped without being asked for. One branch's worth is
the most you can lose that way.

The other spot is `ranked`:

**`crates/flora-core/src/growth/rank.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch34/crates/flora-core/src/growth/rank.rs))

```rust
    pub(crate) fn ranked(&self) -> impl Iterator<Item = (&Node, Rank)> {
        self.nodes.iter().zip(self.ranks())
    }
```

It returns an iterator, but `self.ranks()` is an argument, and arguments are worked out before the call. All 24,000 ranks exist
before the first card does. They have to: [a rank is counted from the tips](ch29-strahler-order-and-shoot-age.md#backwards-once),
and the trunk, which comes first here, needs all of them. An `impl Iterator` promises you items one at a time. It doesn't promise
that nothing happened before the first.

## Where the cut falls

The tree's own cap [kept the oldest branches](ch30-caps-and-bounds.md#where-the-cut-falls), and that was the kind thing to do.
Foliage follows the same order, trunk first, and there it's less kind:

```text
generation      0    1    2    3      4       5
branches        1    8   64  512  4,096  19,319
with cards      1    8   64  222      0       0
```

The trunk has its full 1,600 needles. The twigs, where you'd look for green, have none, and there isn't a leaf or a bud
on the plant, since those only grow at tips and the first tips are in generation 4. It's a bottle brush turned inside out.

That plant wants 35 times the limit, though. A conifer that's only 2% over has 63 of its 762 youngest shoots left bare,
all of them in the last generation. Either way you get a valid mesh that isn't what you asked for, so somebody has to tell you.

## Saying so

`cards_of` returns a plain list, without a flag like [`Tree::capped`](ch30-caps-and-bounds.md#why-not-refuse-it). `sampler`
looks at the length instead: exactly 160,000 cards means cut off. The message then goes through
[the same `then` and `chain`](ch30-caps-and-bounds.md#running-it) as the tree's.

> **Review lesson: when a thing gets a sibling, rename the first one too**
>
> `cut_off` was a fine name while only trees could be cut off. That left the second message with `thinned`, which isn't what
> happens: the first cards are all there, and the rest aren't.
>
> **Before:** **`crates/flora-core/src/bin/sampler.rs`** at `part6-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part6-impl/crates/flora-core/src/bin/sampler.rs))
>
> ```rust
>     let cut_off = tree.capped.then(|| {
>     // …
>     let thinned = cards_cut_off.then(|| {
>     // …
>         .chain(&cut_off)
>         .chain(&thinned)
> ```
>
> **After:** **`crates/flora-core/src/bin/sampler.rs`** at `part6-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part6-simplify/crates/flora-core/src/bin/sampler.rs))
>
> ```rust
>     let foliage_cut_off = (grown.cards.len() == MAX_CARDS).then(|| {
>     // …
>     let tree_cut_off = tree.capped.then(|| {
>     // …
>         .chain(&tree_cut_off)
>         .chain(&foliage_cut_off)
> ```
>
> Now the two names say what they share and how they differ.

The message also has to say what to do about it, and that went wrong in a more interesting way.

> **Review lesson: don't advise what you'd refuse**
>
> The warning always suggested a lower `foliage.density`, which is a field for needles. Do as you're told with a plant that
> has leaves, and the next run turns the whole file down: "foliage.density only exists for foliage kind needles or mixed, and
> this one is leaves."
>
> **Before:** **`crates/flora-core/src/bin/sampler.rs`** at `part6-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part6-simplify/crates/flora-core/src/bin/sampler.rs))
>
> ```rust
>         format!(
>             "The foliage was cut off at {MAX_CARDS} cards; a lower foliage.density or form.depth lets it finish."
>         )
> ```
>
> **After:** **`crates/flora-core/src/bin/sampler.rs`** at `part6-review` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part6-review/crates/flora-core/src/bin/sampler.rs))
>
> ```rust
>         format!(
>             "The foliage was cut off at {MAX_CARDS} cards; a lower {} or form.depth lets it finish.",
>             fields_that_thin(&resolved.foliage)
>         )
> // …
> fn fields_that_thin(foliage: &Foliage) -> &'static str {
>     match foliage {
>         Foliage::Needles(_) => "foliage.density",
>         Foliage::Leaves(_) => "foliage.perTip",
>         Foliage::Mixed { .. } | Foliage::None => "foliage.density, foliage.perTip",
>     }
> }
> ```
>
> The species already knows which fields it has, so the advice asks it.

Bare wood has no cards to cut off, so `Foliage::None` never gets here. It's listed because
[a `match` without `_`](ch06-fields-that-depend-on-a-kind.md#asking-an-enum-questions) makes the compiler ask about the next
kind of foliage, too.

### One plant too many

You may have spotted the hole. What if a plant has exactly 160,000 cards, and that's all of them? It's whole, and it's told
that it was cut off.

The tree's cap avoided this by [letting one extra shoot into the queue](ch30-caps-and-bounds.md#one-too-many-on-purpose) as
proof that there was more to come. Here nobody has looked. `take` stopped at 160,000 without asking for one more, which was
the whole point of it, so the list can't tell you if there was one. "A plant with that many was cut off", says the doc comment,
and that's a good guess, not a fact. The price is an unneeded warning on a plant you'll rarely meet. (You'll meet one below.)

## Golden foliage

The five [golden trees](ch31-golden-trees.md) get a second snapshot each. Thousands of cards are no more readable than a
whole `.obj`, so it's a summary again:

**`crates/flora-core/tests/golden_trees.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch34/crates/flora-core/tests/golden_trees.rs))

```rust
/// What a snapshot pins of a tree's foliage.
#[derive(Debug)]
#[allow(dead_code, reason = "read through Debug, by the snapshot")]
struct FoliageSummary {
    needles: usize,
    leaves: usize,
    buds: usize,
    fading: usize,
    first: Card,
    last: Card,
}
```

Four counts and two cards. To see what that's worth, tidy up a line from
[Chapter 32](ch32-needle-fascicles.md#opening-out). Swap the two sides of the `&&` in `bundle_at`, so that
`oldest && draws.draw() < FADING_SHARE` becomes `draws.draw() < FADING_SHARE && oldest`. It's the same question, and all the
counts stay the same. One card doesn't:

```console
   29    29 │         tip: [
   30       │-            14.984204,
   31       │-            32.75007,
   32       │-            5.3310313,
         30 │+            14.80613,
         31 │+            32.70746,
         32 │+            5.3903933,
```

That's the pine's last bud. Now every bundle takes the draw, where only those on the oldest wood did before. The bud comes after the
needles of its shoot in the same stream, so it gets other numbers. `last` is a good witness: one draw more or less before it on
that branch, and it moves.

It sees only its own branch, though. Change `YOUNG_SPREAD` from 0.55 to 0.75, and this year's needles open a third
wider. That's 2,746 of the pine's 6,868, and the snapshot still matches. The counts are the same, the first card is a two-year-old
needle, and the last one is a bud. [Chapter 31's warning](ch31-golden-trees.md#what-they-dont-see) holds for leaves as well as
for wood.

## Running it

First, the plant from the top of the chapter:

```console
$ sed 's/"noise": { "death": 0 }/&,\n  "foliage": { "kind": "mixed", "years": 5, "fascicle": 5, "density": 20, "perTip": 16 }/' \
>   crates/flora-core/tests/inputs/too-many-branches.json > crowded.json
$ cargo run -q --bin sampler -- crowded.json > /dev/null
warning: With 8 children per fork, the side ratio is capped at 0.346 so the leader keeps 40% of the radius.
warning: The tree was cut off at 24000 branches; a lower form.depth or form.kids lets it finish.
warning: The foliage was cut off at 160000 cards; a lower foliage.density, foliage.perTip or form.depth lets it finish.
alien: foliage mixed (no natural class has it)
wrote crowded.obj: 1272280 vertices, 1104560 triangles
$ grep '^g' crowded.obj
g stem
g needle
```

It asked for needles, buds and leaves, and got as far as needles.

Next, a broadleaf with 16 leaves at each of its 16,000 tips. The advice names a field it has:

```console
$ cp crates/flora-core/tests/inputs/too-many-leaves.json leaves.json
$ cargo run -q --bin sampler -- leaves.json > /dev/null
warning: The tree was cut off at 24000 branches; a lower form.depth or form.kids lets it finish.
warning: The foliage was cut off at 160000 cards; a lower foliage.perTip or form.depth lets it finish.
wrote leaves.obj: 1093180 vertices, 746360 triangles
```

Follow it, down to ten leaves and then to nine:

```console
$ for leaves in 10 9; do
>   sed -i "s/\"perTip\": [0-9]*/\"perTip\": $leaves/" leaves.json
>   cargo run -q --bin sampler -- leaves.json > /dev/null
> done
warning: The tree was cut off at 24000 branches; a lower form.depth or form.kids lets it finish.
warning: The foliage was cut off at 160000 cards; a lower foliage.perTip or form.depth lets it finish.
wrote leaves.obj: 1093180 vertices, 746360 triangles
warning: The tree was cut off at 24000 branches; a lower form.depth or form.kids lets it finish.
wrote leaves.obj: 1029180 vertices, 714360 triangles
```

Ten leaves at 16,000 tips is 160,000 on the nose. Nothing is missing from that plant, and there's the warning anyway. With nine it's
144,000, and `sampler` believes it.

So a plant now has at most 24,000 branches and 160,000 cards. Triangles have had a way out to C since
Part III. The cards still need one.

---

Next: [Chapter 35, Cards across the C ABI](ch35-cards-across-the-c-abi.md) · [Contents](../TOC.md)
