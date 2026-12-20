# Leaves and buds

*Code at [`ch33`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch33). · [Contents](../TOC.md)*

Needles are orderly. They keep to their spiral, and they know how old they are. A leaf does more or less what it
likes, as long as it gets some light.

So the placing is the easy half of this chapter. The other half is what becomes of a leaf once it has a place. It
isn't a triangle yet, and for most of its life it won't be one. It's a *card*: a line with a width.

The word is from games, where hair and foliage are often built from cards: flat pieces that stand in for detail too
fine to model. SpeedTree, a tool that makes trees for games, says
[leaf card](https://docs.unity.com/en-us/speedtree-modeler/10/glossary) for a leaf that always faces the camera. The
graphics card is no relation.

The mesh carries its cards in a list of their own, and only when a file is written do they get flattened into
something you could cut out of paper.

The sunflower has 34 tips with 8 leaves each, so this was "done":

```rust
assert_eq!((cards.len(), count(&cards, Part::Leaf)), (272, 272));
```

## Eight leaves at a tip

[`cards_on`](ch32-needle-fascicles.md#which-wood-has-needles) asks for leaves only on this year's shoots. This
is what answers:

**`crates/flora-core/src/foliage/leaves.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch33/crates/flora-core/src/foliage/leaves.rs))

```rust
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
            .unwrap_or(Vec3::UP);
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
```

The closure ignores its argument. Leaf 3 has no idea that it's leaf 3, and nothing is worked out from a number, as
[a bundle's azimuth](ch32-needle-fascicles.md#round-the-shoot) was. All that tells two leaves apart is where the
stream had got to.

> **Geometry: a random direction**
>
> Picture a swarm of gnats around your head. It's thick in the middle, thin at the edges, and round. Point at
> any one of them, and you've picked a direction without favouring any.
>
> The round part matters. Draw x, y and z evenly from −1 to 1 instead, and the gnats fill a box. A corner is
> √3 times as far off as the middle of a side, so there's more room for gnats that way, and you'd point right at
> a corner about five times as often (√3³). Draw each of them from a bell curve, and the corners all but melt away.
>
> Now press the swarm down to half its height, and lift it a little over half a unit. You're still pointing all
> round, but mostly up:
>
> ```text
> direction = normalize(bell, bell·0.5 + 0.6, bell)
> ```
>
> That's `let direction` above, with `RISE_NOISE` and `RISE` as the two numbers in the middle.
>
> *Read more:* [Sphere point picking](https://mathworld.wolfram.com/SpherePointPicking.html)

About seven leaves in eight end up pointing above the horizon. The rest hang, as a few always do. On a
[planar](ch27-relative-rules.md#which-way-round) plant, `depth` squeezes the swarm a second time, from front to
back, and the leaves stay near the plane the branches grow in.

`WIDTH` is 0.55 of the length, so long leaves are wide ones. And a leaf starts a little way out along its own
line, so eight of them don't all sprout from one point.

### In the order written

Three calls in one argument list all draw from the same stream, so it matters who goes first. Rust promises left
to right for arguments. For fields it's
[the order you write them in](ch16-one-generator.md#lending-the-arrays-keeping-the-box), not the order the struct
declares. C makes no such promise about arguments: there, two compilers could grow two different plants from this
line.

It also means that tidying up isn't free. Put `length` above `base`, and it still compiles. Every leaf points the
same way as before, but its length and its start have swapped draws, so all 272 come out different.

## One big bud and two small

Conifers get buds where their needles end. These aren't all alike, so each has a row in a table:

**`crates/flora-core/src/foliage/needles.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch33/crates/flora-core/src/foliage/needles.rs))

```rust
/// The buds at a tip: each one's length and width, as a share of the largest bud's.
const BUDS: [(f64, f64); 3] = [(1.0, 1.0), (0.65, 0.7), (0.65, 0.7)];
// …
pub(super) fn buds_on(node: &Node, needles: &Needles, draws: &mut Mulberry32) -> Vec<Card> {
    let Joint { position, frame } = node.end();
    BUDS.iter()
        .map(|&(length, width)| {
            let sway = Vec3::new(
                near_gaussian(draws) * BUD_SWAY,
                BUD_LIFT,
                near_gaussian(draws) * BUD_SWAY,
            );
            let direction = (frame.tangent + sway).normalized().unwrap_or(frame.tangent);
            let tip = position + direction * (needles.len * BUD_LENGTH * length);
            Card::between(position, tip, BUD_WIDTH * width, Part::Bud)
        })
        .collect()
}
```

There's no 3 in the function, and no `if` for the big one: a fourth bud would be a fourth row. A bud points the way its shoot does, give or take, and a bit more toward the sky.

Buds don't draw a shade. Each takes two bell curves of three draws, so a tip spends 18 numbers on its buds, and those
are the 18 that [the chimera's leaves](ch32-needle-fascicles.md#one-stream-lent-three-times) missed.

## A line with a width

Both functions return the same thing the needles did:

**`crates/flora-core/src/mesh/card.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch33/crates/flora-core/src/mesh/card.rs))

```rust
/// One needle, leaf or bud: 32 bytes without padding, laid out as C and a graphics card read it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    /// Where it grows from, in centimetres.
    pub base: [f32; 3],
    /// Where it ends.
    pub tip: [f32; 3],
    /// How wide it is at its widest, in centimetres.
    pub width: f32,
    /// What it is.
    pub part: Part,
    /// A needle's age: the forks between its shoot and the nearest living tip. 0 for the rest.
    pub year: u8,
    /// A random number of its own, so a viewer can tell neighbours apart; 128 for buds.
    pub shade: u8,
    /// Whether it is an old needle about to drop, which yellows first.
    pub fading: bool,
}
```

Look for what's missing: nothing here says which way the card faces. Anything that flat disappears when you see it
from the side, and a pine needle is 0.7 mm wide. So a viewer should turn each card toward its camera, every time
the camera moves. The library has no camera, so the type doesn't pretend to know.

It's small, too. A pine's 7,309 cards are 234 kB. As triangles, each would need four corners with a position, a
normal and a part, plus six indices: 124 bytes against 32, and out of date as soon as you walked round the tree.

## A list beside the triangles

`Part` gets three new variants, at the end, because
[ids are only ever appended](ch17-beginning-cbindgen.md#a-header-that-only-grows). `Mesh` gets one new field:

**`crates/flora-core/src/mesh/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch33/crates/flora-core/src/mesh/mod.rs))

```rust
pub struct Mesh {
    // …
    /// Three vertex indices per triangle.
    pub indices: Vec<u32>,
    /// Needles, leaves and buds, beside the triangles: a viewer widens each toward its camera, or
    /// [`Mesh::with_flat_cards`] makes triangles of them.
    pub cards: Vec<card::Card>,
}
```

Joining meshes takes one more line in [Chapter 10's `concat`](ch10-a-mesh-is-a-few-arrays.md#joining-without-copying),
`cards: extended(joined.cards, mesh.cards)`, and no thought. A card holds points, not indices, so there's nothing to
offset.

The tube, the cap and the ball have no cards, and end in `..Mesh::default()`.
[Chapter 16](ch16-one-generator.md#lending-the-arrays-keeping-the-box) argued for naming every field, when no field had
a sensible default. Here an empty list is the whole truth.

The tree puts the two halves together:

**`crates/flora-core/src/mesh/tree.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch33/crates/flora-core/src/mesh/tree.rs))

```rust
    let tubes = tree.nodes.iter().map(|node| tube(node, overlap));
    Mesh {
        cards: cards_of(tree, resolved),
        ..Mesh::concat(tubes.chain(tree.nodes.iter().map(end)))
    }
```

Struct update takes any value of the type, not only a default. "The wood, but with these cards" is one expression,
with no bare mesh lying around waiting for its leaves.

## Flat enough for a file

An `.obj` is triangles in a text file. It can't turn anything toward anybody. So for `sampler` each card has to
pick one side to face, for good, and it picks the sky, since that's what a leaf does:

**`crates/flora-core/src/mesh/card.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch33/crates/flora-core/src/mesh/card.rs))

```rust
fn flat(card: &Card) -> Mesh {
    let (base, axis) = (Vec3::from(card.base), card.axis());
    let frame = Frame::along(axis.normalized().unwrap_or(Vec3::UP), Vec3::UP);
    let middle = base + axis * widest(card.part);
    let aside = frame.binormal() * (f64::from(card.width) / 2.0);
    Mesh {
        positions: [base, middle + aside, base + axis, middle - aside]
            .map(Vec3::to_f32)
            .to_vec(),
        normals: vec![frame.normal.to_f32(); 4],
        parts: vec![card.part; 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        ..Mesh::default()
    }
}
// …
fn widest(part: Part) -> f64 {
    match part {
        Part::Leaf => 0.4,
        Part::Bud => 0.3,
        Part::Needle | Part::Stem | Part::Head => 0.0,
    }
}
```

You've met the maths. `Frame::along` takes "up" as the old normal, and
[removes the part that lies along the card](ch26-world-rules.md#keeping-it-square). What's left is as close to
straight up as a normal can get and still be square to the leaf. A level leaf faces straight up. One that rises at
24° tips 24° away from that. A leaf that points straight up has no better side, and `along` falls back on any.

The binormal is then the way to the leaf's right, seen from above:

```text
        2 tip
       ╱ ╲
      ╱   ╲
     ╱     ╲
left 3──•──1 right    • middle, 0.4 of the way up
      ╲   ╱
       ╲ ╱
        0 base
```

`0, 1, 2` and `0, 2, 3` both run
[counter-clockwise](ch11-six-sides.md#which-way-a-triangle-faces), so the front is the side toward the sky. From
below, a viewer that skips back faces shows you nothing. A needle is widest at 0, where it grows out, so its kite
is a plain long triangle.

`widest` could end in `_ => 0.0`. But the next part to become a card would then be drawn as a needle without
anyone deciding that. With [every variant named](ch06-fields-that-depend-on-a-kind.md#asking-an-enum-questions), the
compiler asks.

A kite is a whole `Mesh` with four vertices. That sounds heavy for one needle, but it means the index arithmetic is
already written. `with_flat_cards` hands the wood and all the kites to `concat`, and is done.

> **Review lesson: a list that's read once, in order, needn't be a list**
>
> Every kite was built and stored before the first was joined to the wood. Then `concat` read the list once, front to
> back, and threw it away.
>
> **Before:** **`crates/flora-core/src/mesh/card.rs`** at `part6-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part6-impl/crates/flora-core/src/mesh/card.rs))
>
> ```rust
>     pub fn with_flat_cards(self) -> Mesh {
>         let kites: Vec<Mesh> = self.cards.iter().map(flat).collect();
>         let wood = Mesh {
>             cards: Vec::new(),
>             ..self
>         };
>         Mesh::concat(std::iter::once(wood).chain(kites))
>     }
> ```
>
> **After:** **`crates/flora-core/src/mesh/card.rs`** at `part6-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part6-simplify/crates/flora-core/src/mesh/card.rs))
>
> ```rust
>     pub fn with_flat_cards(self) -> Mesh {
>         let wood = Mesh {
>             cards: Vec::new(),
>             ..self
>         };
>         // `..self` moved every field but the cards.
>         let kites = self.cards.iter().map(flat);
>         Mesh::concat(std::iter::once(wood).chain(kites))
>     }
> ```
>
> `concat` takes any iterator, so the pipeline can stay lazy. Now it pulls one kite at a time, and each is gone
> before the next is made.

For the chimera, with its 42,232 cards, that list was some 10 MB.

### What `..self` leaves behind

You might suspect the `collect` was there for the borrow checker, as
[`fan`'s is](ch32-needle-fascicles.md#why-fan-returns-a-vec). `self` gets taken apart to make `wood`, and the kites
still want to read `self.cards`.

But `..self` only takes the fields the literal doesn't name. `cards` is named, so the new mesh gets an empty list and
the old one stays in `self`. It's the [partial move](ch10-a-mesh-is-a-few-arrays.md#ownership-does-the-bookkeeping)
from Chapter 10, spelled with two dots. The borrow checker follows fields one by one, so the lazy version compiles
with the two `let`s in either order. Delete the `cards:` line, though, and the cards leave with the rest:

```console
error[E0382]: borrow of moved value: `self.cards`
```

In JavaScript, `{...mesh, cards: []}` would leave you with two whole objects sharing their arrays, and it would be
up to you to remember which one to use. Here the first mesh is spent. The method takes `self`, so the caller's is too:

**`crates/flora-core/src/bin/sampler.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch33/crates/flora-core/src/bin/sampler.rs))

```rust
    // A file can't hold a shader to turn the cards.
    let mesh = grown.with_flat_cards();
```

After that line there's no `grown` left to write to the file by mistake.

The *shader* in the comment is a small program that the graphics card runs while it draws. Pixar made the word public
in 1988 with RenderMan, where a shader could work out the colour of a surface. Ours comes in
[Chapter 36](ch36-the-card-shader.md), and turns the cards.

## Running it

The sunflower finally has its leaves:

```console
$ cargo run -q --bin sampler -- examples/sunflower.json > /dev/null
wrote examples/sunflower.obj: 4564 vertices, 6184 triangles
$ grep '^g' examples/sunflower.obj
g stem
g leaf
```

The wood is 3,476 of those vertices, and 272 kites of four make up the rest. So the first leaf starts at vertex
3,477, with its base, right, tip and left:

```console
$ grep '^v ' examples/sunflower.obj | sed -n '3477,3480p'
v -56.184074 171.73274 -9.587294
v -56.731148 172.40056 -11.41387
v -59.251274 173.40227 -11.85171
v -58.09076 172.40056 -9.57225
$ grep -A2 '^g leaf' examples/sunflower.obj
g leaf
f 3477//3477 3478//3478 3479//3479
f 3477//3477 3479//3479 3480//3480
```

Right and left are at the same height, to the last digit: the kite doesn't roll. And does every leaf face the sky?
The smallest y of all their normals will tell:

```console
$ grep '^vn ' examples/sunflower.obj | tail -n +3477 | LC_ALL=C sort -g -k3 | head -1
vn -0.4957213 0.031176629 0.8679219
```

Above zero, so yes. That leaf points almost straight up, and has hardly any sky side to offer.

The pine has its buds:

```console
$ cp crates/flora-core/tests/species/pine.json .
$ cargo run -q --bin sampler -- pine.json > /dev/null
wrote pine.obj: 37108 vertices, 23422 triangles
$ grep '^g' pine.obj | sort | uniq -c
    147 g bud
    147 g needle
      1 g stem
```

The cards come branch by branch, and at every living tip a run of needles ends in a group of three buds. That makes
147 tips, as many as [it had](ch31-golden-trees.md#running-it) when it was bare.

You can open either file in any 3D viewer. Look from above, and it's a plant. Look from below, and many viewers will
show you bare branches.

A chimera already carries 42,232 cards, and the fields allow far more than that. Somebody has to say stop.

---

Next: [Chapter 34, An iterator that stops](ch34-an-iterator-that-stops.md) · [Contents](../TOC.md)
