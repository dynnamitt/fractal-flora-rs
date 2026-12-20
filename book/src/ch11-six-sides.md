# Six sides

*Code at [`ch11`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch11). · [Contents](../TOC.md)*

A sunflower's stem is a cylinder, and a mesh can't hold a cylinder. It only knows flat triangles, so
a round thing gets faked with a ring of flat sides. This book's plants keep the fake plain on
purpose: every tube and ball has six sides around, enough to read as round from a step back and few
enough to count by hand.

Counting by hand matters, because this chapter is about getting a small thing exactly right. Twelve
corners, two rings of six. Twelve triangles, two per side. And every triangle has to face out, away
from the axis, because a renderer decides which side of a triangle is its front from nothing but the
order of its three corners.

"Done" meant every face of the tube looks away from the axis. The test checks each triangle's
normal against the direction from the axis to the triangle's centre:

```rust
assert!(dot(face_normal(t), [x, 0.0, z]) > 0.0, "{t:?} faces in");
```

## Six directions, written down

Everything round in this part starts from the same six directions, one per corner, all flat in the
XZ plane:

**`crates/flora-core/src/mesh/shapes.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch11/crates/flora-core/src/mesh/shapes.rs))

```rust
//! The low-poly shapes a plant is made of. Every round shape has [`SIDES`] segments around.

use super::{Mesh, Part, add, scale, vertex_index};
use std::f32::consts::PI;

/// Segments around every tube and ball: the low-poly contract.
pub const SIDES: usize = 6;
/// Bands of a ball from pole to pole: one ring fewer between them.
pub const BANDS: usize = 4;

/// √3 / 2: the sine of 60°.
const SIN_60: f32 = 0.866_025_4;
/// The unit direction of each of the [`SIDES`] corners around the Y axis, turning from +X toward
/// +Z in sixths of a turn: `(cos a, 0, sin a)`, written out so no corner costs a sine.
const AROUND: [[f32; 3]; SIDES] = [
    [1.0, 0.0, 0.0],
    [0.5, 0.0, SIN_60],
    [-0.5, 0.0, SIN_60],
    [-1.0, 0.0, 0.0],
    [-0.5, 0.0, -SIN_60],
    [0.5, 0.0, -SIN_60],
];
```

`SIDES` is `pub` because six around is a promise the crate makes, written down once. `BANDS` is the
ball's, and waits for the next chapter.

Corner `k` sits at `k` sixths of a turn, and for sixths of a turn `(cos a, 0, sin a)` is no
mystery: 1, ½ and √3/2 with various signs, so the table just says so. `f32::sqrt` and `f32::cos`
aren't `const fn`s, so `SIN_60` has to be a literal, and a test checks each row against `cos` and
`sin` in case of a typo.

Being `const`, the table is baked into the binary, like the class rules
[in Chapter 8](ch08-advice.md#rules-as-data).

The JavaScript renderer draws its bark with one shared cylinder, and sets it up like this:

**`src/render/renderer.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/render/renderer.js))

```js
  function setSides(n){   /* rebuild the one cylinder that every bark instance shares */
    S=n;const ring=[],idx=[];for(let v=0;v<2;v++)for(let k=0;k<=S;k++)ring.push(k/S,v);
    for(let k=0;k<S;k++){const a=k,b=k+1,c=S+1+k,d=S+2+k;idx.push(a,c,b,b,c,d)}
    // …
```

There, the side count is a variable, and the ring gets rebuilt whenever it changes. JS's `const`
only means the name won't be rebound; nothing in it is known before the program runs. Rust's `const`
is a value the compiler has in hand, and a type can depend on it. The table's type is
`[[f32; 3]; SIDES]`: change `SIDES` to 8 and it stops compiling until someone writes eight rows.
"One row per side" is checked at compile time rather than hoped for at run time. The cost is that
six around is fixed for good, which is exactly what a contract is for.

> **Review lesson: a value that never changes is data, not a calculation**
>
> Every corner's direction came from a cosine and a sine, worked out again each time a shape asked:
> 24 times for a tube's six numbers. And the answers weren't exact: corner 3 should sit at `z = 0`,
> but the stem's OBJ had `v -1.2 0 -0.000000104907336`.
>
> **Before:** **`crates/flora-core/src/mesh/shapes.rs`** at `part2-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part2-impl/crates/flora-core/src/mesh/shapes.rs))
>
> ```rust
> /// The unit direction of corner `side` around the Y axis, turning from +X toward +Z.
> ///
> /// - `side`: the corner, `0..SIDES`; it wraps, so `SIDES` is corner 0 again.
> ///
> /// Returns `(cos a, 0, sin a)` for `a = side · 360° / SIDES`.
> fn around(side: usize) -> [f32; 3] {
>     let angle = TAU * (side % SIDES) as f32 / SIDES as f32;
>     [angle.cos(), 0.0, angle.sin()]
> }
> ```
>
> **After:** **`crates/flora-core/src/mesh/shapes.rs`** at `part2-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part2-simplify/crates/flora-core/src/mesh/shapes.rs))
>
> ```rust
> /// √3 / 2: the sine of 60°.
> const SIN_60: f32 = 0.866_025_4;
> /// The unit direction of each of the [`SIDES`] corners around the Y axis, turning from +X toward
> /// +Z in sixths of a turn: `(cos a, 0, sin a)`, written out so no corner costs a sine.
> const AROUND: [[f32; 3]; SIDES] = [
>     [1.0, 0.0, 0.0],
>     [0.5, 0.0, SIN_60],
>     [-0.5, 0.0, SIN_60],
>     [-1.0, 0.0, 0.0],
>     [-0.5, 0.0, -SIN_60],
>     [0.5, 0.0, -SIN_60],
> ];
> ```
>
> Six numbers that never change are data, so a `const` table holds them. The values are exact where
> exact values exist (0, ½, 1) and symmetric where the shape is. Code that walks the corners
> iterates the table instead of a range of numbers, and no shape does trigonometry for its sides any
> more.

## Which way a triangle faces

Six directions make two rings of corners. Between neighbouring corners on the two rings sits one
flat side, a quad, which is two triangles. Two small functions say which corners those are:

**`crates/flora-core/src/mesh/shapes.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch11/crates/flora-core/src/mesh/shapes.rs))

```rust
/// Corner `side` of a ring and the one after it, as indices from the ring's corner 0; the last
/// corner's next is corner 0.
fn corner_pair(side: usize) -> [u32; 2] {
    [side, (side + 1) % SIDES].map(vertex_index)
}

/// The two triangles of the quad between ring `lower` and ring `upper` at corner `side`, wound
/// so the quad faces out of a Y-axis shape whose corners turn from +X toward +Z.
///
/// - `lower`, `upper`: the index of each ring's corner 0; a ring's corners are consecutive.
/// - `side`: the quad's first corner, `0..SIDES`.
///
/// Returns six indices.
fn quad(lower: u32, upper: u32, side: usize) -> [u32; 6] {
    let [this, next] = corner_pair(side);
    [
        lower + this,
        upper + this,
        lower + next,
        lower + next,
        upper + this,
        upper + next,
    ]
}
```

`corner_pair` is where the ring closes: the sixth side runs from corner 5 back to corner 0, and
`% SIDES` is all it takes. The JS cylinder above loops `k<=S` instead, storing corner 0 again as
corner 6 so its bark texture doesn't smear across the seam. This mesh has no texture coordinates, so
there's no seam to protect, and every corner is stored once. The array's own `map` turns both
`usize`s into indices through `vertex_index`, the checked conversion from
[Chapter 10](ch10-a-mesh-is-a-few-arrays.md#joining-without-copying).

`quad` is the heart of the chapter. Stand outside the tube and look at one side. The corners turn
from +X toward +Z, and in a right-handed world with Y up that puts `next` on your left:

```text
upper + next ──── upper + this
     │             ╱     │
     │          ╱        │
     │       ╱           │
     │    ╱              │
lower + next ──── lower + this
```

The first triangle goes lower right, upper right, lower left. The second goes lower left, upper
right, upper left. Trace either with a finger and you go counter-clockwise, which is what the mesh
contract calls a front face. Both share the diagonal from `upper + this` to `lower + next`.

A triangle has no "outside" of its own. A renderer crosses two of its edges and calls the side the
result points to the front. That's the test's `face_normal`: `cross(b − a, c − a)`, which points
out of the side from which `a, b, c` run counter-clockwise. Many renderers then skip triangles whose
front faces away from the camera. Swap two indices in `quad` and every side of the stem faces the
axis: you'd look straight through the near wall at the inside of the far one.

`quad` returns `[u32; 6]` by value; there's no `Vec` for six numbers. It's only correct for corners
that turn the way `AROUND` does, which is why its doc says so: reverse the table and every face
flips. The function and the table make one promise between them.

## The tube

With the corners and the quads in place, a tube is two rings and six quads:

**`crates/flora-core/src/mesh/shapes.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch11/crates/flora-core/src/mesh/shapes.rs))

```rust
/// A tube along +Y from `y = 0`: two rings of [`SIDES`] corners, open at both ends.
///
/// - `radius`: the distance from the axis to each corner.
/// - `height`: the length along +Y.
/// - `part`: what every vertex belongs to.
///
/// Returns 12 vertices with normals pointing straight away from the axis, and 12 triangles
/// facing out.
pub fn tube(radius: f32, height: f32, part: Part) -> Mesh {
    let (positions, normals): (Vec<_>, Vec<_>) = [0.0, height]
        .iter()
        .flat_map(|&y| {
            AROUND
                .iter()
                .map(move |&direction @ [x, _, z]| ([x * radius, y, z * radius], direction))
        })
        .unzip();
    Mesh {
        parts: vec![part; positions.len()],
        positions,
        normals,
        indices: (0..SIDES)
            .flat_map(|side| quad(0, vertex_index(SIDES), side))
            .collect(),
    }
}
```

It's one expression per array, no loop and no `let mut`. The sunflower calls it as
`tube(radius, height, Part::Stem)`; the `part` argument is the one
[Chapter 10's lesson](ch10-a-mesh-is-a-few-arrays.md#parts-not-colours) added.

For each of the two heights, `flat_map` walks the six directions and yields a pair: the corner's
position, the direction stretched to `radius` and lifted to `y`, and its normal, the direction
itself. Bottom ring first, so the top ring starts at vertex `SIDES`: that's the
`quad(0, vertex_index(SIDES), side)` in the indices.

The closure's parameter is a pattern doing three jobs. `&` copies the `[f32; 3]` out of the
reference `iter()` hands over, `direction @` names the whole array, and `[x, _, z]` takes it apart
at the same time. That's an `@` binding
([RPL 19.3](https://doc.rust-lang.org/book/ch19-03-pattern-syntax.html#-bindings)), and it saves
writing `direction[0]` and `direction[2]` in the body.

The inner closure is `move`. It runs later, when `unzip` pulls on the iterator, and by then `y`, a
parameter of the outer closure, is gone. Without `move` the compiler says so: "closure may outlive
the current function, but it borrows `y`". With it, the closure takes its own copies of `y` and
`radius`, two `f32`s that cost nothing to copy.

`unzip` ends the pipeline: it takes an iterator of pairs and builds two collections, one from each
half. `(Vec<_>, Vec<_>)` says which collections, and the compiler fills in the `_`s.

The field order in the `Mesh` literal isn't cosmetic. `parts` reads `positions.len()` before the
shorthand on the next line moves `positions` away. Swap them and you get the "borrow of moved
value" error from [Chapter 10](ch10-a-mesh-is-a-few-arrays.md#ownership-does-the-bookkeeping),
this time on a whole local instead of a field.

> **Review lesson: build arrays that must line up in one walk, then split them**
>
> `corners()` was a closure that built the same iterator twice, once for positions and once for
> normals, so every direction was worked out twice. `parts` got its length a third way, from
> arithmetic. Three arrays that have to agree vertex by vertex came from three separate walks.
>
> **Before:** **`crates/flora-core/src/mesh/shapes.rs`** at `part2-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part2-impl/crates/flora-core/src/mesh/shapes.rs))
>
> ```rust
> pub fn tube(radius: f32, height: f32) -> Mesh {
>     let rings = [0.0, height];
>     let corners = || {
>         rings
>             .iter()
>             .flat_map(|&y| (0..SIDES).map(move |side| (y, around(side))))
>     };
>     Mesh {
>         positions: corners()
>             .map(|(y, [x, _, z])| [x * radius, y, z * radius])
>             .collect(),
>         normals: corners().map(|(_, direction)| direction).collect(),
>         parts: vec![Part::Stem; rings.len() * SIDES],
>         // …
>     }
> }
> ```
>
> **After:** **`crates/flora-core/src/mesh/shapes.rs`** at `part2-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part2-simplify/crates/flora-core/src/mesh/shapes.rs))
>
> ```rust
> pub fn tube(radius: f32, height: f32, part: Part) -> Mesh {
>     let (positions, normals): (Vec<_>, Vec<_>) = [0.0, height]
>         .iter()
>         .flat_map(|&y| {
>             AROUND
>                 .iter()
>                 .map(move |&direction @ [x, _, z]| ([x * radius, y, z * radius], direction))
>         })
>         .unzip();
>     Mesh {
>         parts: vec![part; positions.len()],
>         positions,
>         normals,
>         // …
>     }
> }
> ```
>
> Each step of the pipeline yields a vertex's position and normal as one pair, and `unzip` splits
> them at the very end. Position `k` and normal `k` come from the same item, so they can't drift out
> of step, and `parts` reads its length from what was built. It's still one expression with no
> mutation: the pipeline just carries two values per step instead of one.

### Normals that point at corners

Each corner's normal is `AROUND[k]` itself, its direction from the axis, not the normal of either
side it touches. A side's true normal points at its middle, 30° from both of its corners'. A
renderer blends the corner normals across each triangle, so the light shades the stem as if it were
round while the outline stays a hexagon. That's the usual low-poly look, and it comes free from
sharing corners. Hard edges would need each side to own its four corners: 24 vertices instead of 12.

Both rings get the same six normals, all horizontal, which is right for straight walls. The tube is
open at both ends: the bottom stands on the ground and the top disappears into the head, so there's
no cap to make.

## Running it

The sampler writes the whole sunflower, and the stem comes first. Its twelve corners are the first
twelve vertices of the file, and its faces are the first group:

```console
$ cargo run -q --bin sampler -- examples/sunflower.json > /dev/null
wrote examples/sunflower.obj: 32 vertices, 48 triangles
$ sed -n '2,13p' examples/sunflower.obj
v 1.2 0 0
v 0.6 0 1.0392305
v -0.6 0 1.0392305
v -1.2 0 0
v -0.6 0 -1.0392305
v 0.6 0 -1.0392305
v 1.2 40 0
v 0.6 40 1.0392305
v -0.6 40 1.0392305
v -1.2 40 0
v -0.6 40 -1.0392305
v 0.6 40 -1.0392305
$ sed -n '66,68p' examples/sunflower.obj
g stem
f 1//1 7//7 2//2
f 2//2 7//7 8//8
```

The sunflower's `baseR` is 1.2 and its `trunkLen` is 40: two rings of six, at heights 0 and 40,
each corner 1.2 from the axis. The numbers are as clean as the table: `0.6`, not `0.59999996`, and
corner 3 sits exactly on the X axis at `-1.2 0 0`.

The first face is `quad(0, 6, 0)` with OBJ's count-from-1 added: bottom corner 0, top corner 0,
bottom corner 1. Lower right, upper right, lower left, from the outside. The second is the other
half of the same side. Open it in a viewer that culls back faces and the stem stays solid from every
angle.

A tube is the easy round shape: every corner sits at the same distance from a line. The head needs
every corner at the same distance from a point, with poles that don't fit the pattern.
[Chapter 12](ch12-a-low-poly-ball.md) builds the ball.

---

Next: [Chapter 12, A low-poly ball](ch12-a-low-poly-ball.md) · [Contents](../TOC.md)
