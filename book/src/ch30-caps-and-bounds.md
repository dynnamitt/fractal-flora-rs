# Caps and bounds

*Code at [`ch30`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch30). · [Contents](../TOC.md)*

Eight children at every fork, and twelve generations of forks. Both numbers are inside their hard ranges, so
the species loads without a complaint. Multiply it out and you get a plant of 78 billion branches.

You won't, as it happens. Long before the twelfth generation the twigs are too thin to fork, and growth
ends at 69,097. That's still more than anyone wants in a low-poly mesh, and nothing in the file told you the number.

So this chapter is about two sizes. How many branches may a tree have, and what happens to the one that
wants more? And how much room does a finished tree take up?

The first answer is 24,000, and the tree is cut off there. "Done" meant that the cut leaves no loose ends. Every
branch but the trunk is still the child of exactly one parent:

```rust
assert_eq!(kids, MAX_NODES - 1);
```

## Why not refuse it

Everything else that's wrong with a species is [caught before growth starts](ch04-every-error-at-once.md). A depth of
14 gets a full sentence back. Why not this?

Because you can't tell from the file. Take that same species and change `form.minR`, the radius below which a
branch stops forking, from 0.02 to its default, 0.06. Depth and children are as wild as before, and it grows 7,265
branches. A rule on `depth` and `kids` would refuse a plant that's perfectly all right. Dead buds and shade thin the
crown out too, and both depend on the seed. The only sure way to count the branches is to grow them.

By then it's too late to refuse, and that's where `Result` stops fitting. A `Result` is
[one or the other](https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html): a tree, or
the reason there isn't one. Here there's a tree *and* something to say about it. Return an `Err`, and 24,000
good branches go in the bin along with the bad news.

So `grow` always returns a `Tree`, and the news is a field on it:

**`crates/flora-core/src/growth/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch30/crates/flora-core/src/growth/mod.rs))

```rust
/// The most branches a tree grows; the hard ranges of `form.depth` and `form.kids` allow far more.
pub const MAX_NODES: usize = 24_000;
// …
/// A grown plant: its branches, breadth first, so a parent always comes before its children.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    /// Every branch; the trunk is the first.
    pub nodes: Vec<Node>,
    /// Whether growth stopped at [`MAX_NODES`] with shoots still waiting.
    pub capped: bool,
}
```

A flag has a price. The compiler makes you deal with an `Err`, and nobody makes you read a `bool`.
[`generate`](ch16-one-generator.md#one-door-in-the-core) doesn't: it hands over the mesh and drops the tree, flag
and all, so a C caller never learns that the plant was cut. `sampler` grows the tree itself, and does look.

## Stopping a queue

The rest of the cap is four spots in the loop from
[Chapter 24](ch24-an-index-arena.md#a-queue-that-grows-while-you-walk-it). Here it is again:

**`crates/flora-core/src/growth/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch30/crates/flora-core/src/growth/mod.rs))

```rust
    while nodes.len() < MAX_NODES
        && let Some(&shoot) = shoots.get(nodes.len())
    {
        // …
        let first_kid = shoots.len();
        // One shoot past the cap is enough to know that the tree was cut off.
        let room = (MAX_NODES + 1).saturating_sub(shoots.len());
        let id = NodeId(nodes.len());
        shoots.extend(habit.shoots_from(shoot, id, end).take(room));
        nodes.push(Node {
            // …
            // Shoots past the cap never grow, so no branch may name them.
            kids: first_kid.min(MAX_NODES)..shoots.len().min(MAX_NODES),
        });
    }
    Tree {
        capped: nodes.len() < shoots.len(),
        nodes,
    }
```

The `while` is the cap itself. It has two ways to end: 24,000 branches have grown, or there's no next shoot.

The last expression tells the two apart without a `let mut capped = false` that some branch has to remember
to set. Each turn grows one shoot into one node. If there are fewer nodes than shoots at the end, somebody was
still waiting. That's the whole definition of "cut off", written as a comparison.

### One too many, on purpose

The queue holds 24,001 shoots at most, not 24,000, and that one extra is what the comparison lives on. Suppose a
plant has exactly 24,000 branches. It's whole, and it mustn't be flagged. Let the queue stop at 24,000 too, and a
plant that wanted ten times that looks just the same: as many nodes as shoots. The extra shoot never grows. It only has to be
in the queue, as proof that there was more to come.

It mustn't leak out, though. A branch [names its children by a range](ch24-an-index-arena.md#one-index-two-vectors)
worked out before they've grown, and near the cap that range can point past the end of the arena. Later, `tree.kids(node)`
would panic on it. Hence the two `min`s. A branch whose children all fell outside gets
`24_000..24_000`, which is an empty slice, and legal: a range may start right at the end of a `Vec`, as long as
it has nothing in it.

After that, a capped tree is an ordinary tree. A branch that lost its children to the cap looks like any other tip.
The mesh closes it with a cap of the other kind, [`Tree::ranks`](ch29-strahler-order-and-shoot-age.md#backwards-once)
gives it order 1, and neither has heard of `MAX_NODES`.

> **Review lesson: put the limit where the work is made**
>
> The loop stopped at 24,000 branches, but the queue didn't. Every branch kept adding its children,
> and those past the cap were worked out, stored and never grown. For the species above that's 60,977
> shoots queued.
>
> **Before:** **`crates/flora-core/src/growth/mod.rs`** at `part5-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-impl/crates/flora-core/src/growth/mod.rs))
>
> ```rust
>         let first_kid = shoots.len();
>         shoots.extend(habit.kids(shoot, NodeId(nodes.len()), end));
> ```
>
> **After:** **`crates/flora-core/src/growth/mod.rs`** at `part5-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-simplify/crates/flora-core/src/growth/mod.rs))
>
> ```rust
>         let first_kid = shoots.len();
>         // One shoot past the cap is enough to know that the tree was cut off.
>         let room = (MAX_NODES + 1).saturating_sub(shoots.len());
>         let id = NodeId(nodes.len());
>         shoots.extend(habit.shoots_from(shoot, id, end).take(room));
> ```
>
> The children come from a lazy pipeline, so `take(room)` doesn't throw any away. It stops asking,
> and the ones past the cap are never made.

(`habit.kids` and `habit.shoots_from` are the same method under two names.)

That's one more thing [an `impl Iterator`](ch27-relative-rules.md#a-type-you-cant-write) buys you. Had `shoots_from`
returned a `Vec`, the work would be done before the loop could object. Once the queue is full, `room` is 0, and
`take(0)` doesn't ask even once.

### Where the cut falls

Which 24,000 branches do you get? The oldest ones. The queue is
[breadth first](ch24-an-index-arena.md#breadth-first-so-siblings-are-neighbours), so a generation is finished before
the next one starts, and only the last one it reaches can be cut short:

```text
generation      0    1    2    3      4       5       6
branches        1    8   64  512  4,096  19,319       0
wanted          1    8   64  512  4,096  32,768  31,648
```

Grow each limb to its last twig before starting the next, and the leader's limb alone takes 18,241. The second
gets what's left and wants more, and the other six never sprout. Here all eight are there.

They aren't equals, mind. The queue works through generation 5 one limb at a time too. The first four limbs get
all 4,096 of their branches, the fifth gets 2,935, and the last three get none. Those three are neighbours around
the trunk, so it's a whole plant with one side a year behind.

## The box around it

The other size is how far the tree reaches. The usual answer is a bounding box, the smallest box that holds
everything, with its sides along x, y and z. Two opposite corners describe it, so it's a struct with two fields:

**`crates/flora-core/src/growth/bounds.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch30/crates/flora-core/src/growth/bounds.rs))

```rust
/// The corners of the smallest upright box around a tree's axes, in centimetres. The wood is a
/// little wider: the box leaves out the radii.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// The lowest x, y and z.
    pub low: Vec3,
    /// The highest x, y and z.
    pub high: Vec3,
}

impl Bounds {
    /// The box around one point.
    fn around(point: Vec3) -> Bounds {
        Bounds {
            low: point,
            high: point,
        }
    }

    /// The box around this one and another.
    fn and(self, other: Bounds) -> Bounds {
        Bounds {
            low: each(self.low, other.low, f64::min),
            high: each(self.high, other.high, f64::max),
        }
    }
}

impl Tree {
    /// The box around every joint of the tree.
    pub fn bounds(&self) -> Bounds {
        self.joints()
            .map(|joint| Bounds::around(joint.position))
            .reduce(Bounds::and)
            .expect("a tree has a trunk, and every branch has joints")
    }
}

/// Two vectors joined coordinate by coordinate.
fn each(a: Vec3, b: Vec3, join: fn(f64, f64) -> f64) -> Vec3 {
    Vec3::new(join(a.x, b.x), join(a.y, b.y), join(a.z, b.z))
}
```

The familiar way to write this is six variables and a loop: three start at plus infinity, three at minus infinity,
and six `if`s move them. Here there are two small ideas instead. A point is a box with no size. Two
boxes have a box around them both. The rest is a pipeline: make every joint a box, and join the boxes until one is left.

`reduce` is [a fold](ch07-layers.md#folding-the-layers) that takes its first item as the starting value. That suits a
box, because there's no good empty one to start from. The infinities do work, but a box whose low corner is above its high one
is a strange thing to have in a variable called `bounds`.

The price is a question: what if there's no first item? JavaScript's `reduce` throws a `TypeError` then. Rust's
returns an `Option`, so you have to answer it where you call. The answer here is
[an `expect` that says why it can't happen](ch09-the-sampler.md#writing-the-species-back-out): `grow` always starts
with a trunk, and a branch always has joints.

`each` takes the operation as an argument, so one line of x, y and z serves both corners. `f64::min` goes in by
name, as [a plain function pointer](ch14-one-field-at-a-time.md#finding-a-field-by-its-path).

You may wonder why it isn't `iter().min()`. That wants items with a total order, and `f64` hasn't got one, because of
[the `NaN` you've met](ch25-the-kids-table-and-leonardos-rule.md#a-floor-under-the-leader). `f64::min` settles it by
ignoring `NaN` and returning the other number. Handy, but it means the box won't warn you about a broken joint. It'll
look fine without it.

Nothing that draws uses the box yet. The client's camera
[finds the plant's top from the mesh](ch19-the-plant-in-raylib-and-flecs.md#one-frame). Chapter 31 will want it, though: six
numbers that move when almost anything about a plant's shape does.

## Running it

The crowded species is one of the test inputs:

```console
$ cp crates/flora-core/tests/inputs/too-many-branches.json crowded.json
$ cat crowded.json
{
  "class": "experimental",
  "form": { "depth": 12, "kids": 8, "baseR": 8, "minR": 0.02 },
  "noise": { "death": 0 }
}
$ cargo run -q --bin sampler -- crowded.json > /dev/null
warning: With 8 children per fork, the side ratio is capped at 0.346 so the leader keeps 40% of the radius.
warning: The tree was cut off at 24000 branches; a lower form.depth or form.kids lets it finish.
wrote crowded.obj: 632280 vertices, 784560 triangles
```

A warning on stderr, and the mesh is written all the same. The exit code is 0. In `sampler` the flag becomes a message the
way [Chapter 8's](ch08-advice.md#one-function-three-lists) did, with `then` and `chain`:

**`crates/flora-core/src/bin/sampler.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch30/crates/flora-core/src/bin/sampler.rs))

```rust
    let cut_off = tree.capped.then(|| {
        format!(
            "The tree was cut off at {MAX_NODES} branches; a lower form.depth or form.kids lets it finish."
        )
    });
    let err = advice
        .warnings
        .iter()
        .chain(&cut_off)
        // …
```

The message can't come from `advise` like the others. That one reads the species, and this is something only the tree knows.

[Chapter 29's sum](ch29-strahler-order-and-shoot-age.md#running-it) gets the number of branches out of the last line:

```console
$ echo $(((2 * 632280 - 784560) / 20))
24000
```

You can get a side of the box from the `.obj` too. This asks for the lowest and the highest x:

```console
$ awk '$1 == "v" { if ($2 < low) low = $2; if ($2 > high) high = $2 } END { print low, high }' crowded.obj
-37.58185 20.168312
```

`tree.bounds()` gives −37.563 and 20.145 for the same plant. The 0.02 cm on either side is the wood, which the box
leaves out. And this is the familiar way, with both variables starting at zero because `awk` says so. That's only right
because the trunk stands at x = 0. Plant the tree a metre to the side, and zero would be in the answer without any wood there.

Now thicken the thinnest branch that may fork, and leave the rest alone:

```console
$ sed -i 's/0.02/0.06/' crowded.json
$ cargo run -q --bin sampler -- crowded.json > /dev/null
warning: With 8 children per fork, the side ratio is capped at 0.346 so the leader keeps 40% of the radius.
wrote crowded.obj: 230640 vertices, 315980 triangles
$ echo $(((2 * 230640 - 315980) / 20))
7265
```

Still depth 12 and eight children, and no second warning. This tree is whole: every twig got too thin to fork by
generation 5.

Growth is finished with that: it forks, bends, dies back, and knows when to stop. What's missing is a way to notice if
any of it changes behind your back.

---

Next: [Chapter 31, Golden trees](ch31-golden-trees.md) · [Contents](../TOC.md)
