# A mesh is a few arrays

*Code at [`ch10`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch10). · [Contents](../TOC.md)*

Part I ended with a species that goes in as JSON and comes back out whole. You still can't look at
it. This part changes that: by its end, `sampler` writes a low-poly sunflower beside its input, a
six-sided stem with a ball on top, as a file any 3D viewer opens.

Before there are shapes, there has to be something to put them in. A viewer, a file format and a
graphics card all want the same thing: a list of points, and a list of triangles that say which
points they join. This chapter is about what that looks like as a Rust type, and how two shapes
become one without anything getting lost on the way.

"Done" was two triangles joined into one mesh. The second triangle's corners were `0, 1, 2` in its own
mesh. In the joined one they have to point past the first triangle's three vertices:

```rust
assert_eq!(joined.indices, [0, 1, 2, 3, 4, 5]);
```

## Four arrays

Here's the top of the new `mesh` module, with the two types everything else in this part builds on:

**`crates/flora-core/src/mesh/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch10/crates/flora-core/src/mesh/mod.rs))

```rust
//! Meshes: a few flat arrays the viewer draws as they are.
//!
//! `f32`, Y up, centimetres, counter-clockwise front faces. No colours: every vertex carries the
//! [`Part`] it belongs to, and the viewer picks a colour per part.

use crate::species::kinds::Choice;
use serde::Serialize;

pub mod obj;
pub mod shapes;
pub mod sunflower;

/// What a vertex belongs to; the viewer colours by it.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    /// The stem.
    Stem,
    /// The flower head.
    Head,
}

impl Choice for Part {}

/// A triangle mesh. `positions`, `normals` and `parts` have one entry per vertex; every three
/// `indices` make a triangle, wound counter-clockwise seen from its front.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// Where each vertex is.
    pub positions: Vec<[f32; 3]>,
    /// Each vertex's unit normal.
    pub normals: Vec<[f32; 3]>,
    /// Each vertex's part.
    pub parts: Vec<Part>,
    /// Three vertex indices per triangle.
    pub indices: Vec<u32>,
}
```

The module doc is the whole contract. Its last promise, that a front face is the side from which a
triangle's corners run counter-clockwise, is what the next two chapters work hardest to keep.

A `Mesh` is four `Vec`s side by side ([RPL 8.1](https://doc.rust-lang.org/book/ch08-01-vectors.html)):
three with one entry per vertex, and one of triangles, three indices at a time. That's a struct of
arrays, not an array of structs. The obvious alternative is a `Vec<Vertex>` with
`Vertex { position, normal, part }`, which reads nicer and suits nobody who consumes a mesh. An OBJ
file writes every position, then every normal. A graphics API takes one buffer per attribute. With
separate arrays, each consumer takes the one it wants as a plain slice, and nothing has to be pulled
apart first.

Indices let triangles share corners. The six-sided stem you'll meet next chapter has 12 vertices, two
rings of six, and 12 triangles that use each vertex several times. Without indices it would store 36
corners, each with its own copy of a normal. `u32` is the width graphics APIs expect, and half the
size of a `usize` on a 64-bit machine. Four billion vertices is more than any plant will get.

The four arrays have to agree: the first three the same length, the indices in whole triangles, none
past the last vertex. Nothing in the type enforces that. The fields are `pub` because everything
that reads a mesh wants plain slices, so the rule lives in the doc comment, and the module's tests
check it for every shape.

`Default` gives the empty mesh, four empty `Vec`s that haven't allocated anything. You'll see it again
in a moment, as the start of a fold.

## Parts, not colours

The mesh carries no colours. Every vertex says what it is, stem or head, and whoever draws the mesh
picks a colour per part. That keeps a taste decision (sunflower heads are yellow) out of a geometry
library, and a viewer can recolour the whole plant without asking for a new mesh. When the mesh is
written out in [Chapter 13](ch13-out-to-a-file.md), parts become OBJ groups: `g stem`, `g head`.

Those names come from serde. `Part` derives `Serialize` with `rename_all = "lowercase"` and joins
`Choice`, so `name_of(Part::Head)` is `"head"`, by the route
[Chapter 2](ch02-named-choices.md#a-name-for-messages) built for the species' enums. There's no
`Deserialize`: nothing ever reads a part from input.

`#[repr(u8)]` makes each part exactly one byte, `Stem` 0 and `Head` 1, in the order they're
declared. Without it, the layout is the compiler's choice. Rust code wouldn't notice, but Part III
hands these values to Zig across a C ABI, and there the layout has to be a promise.

So where does a vertex get its part? From whatever made it.

> **Review lesson: a value that needs fixing after it's made is missing a parameter**
>
> `tube` and `ball` labelled every vertex `Part::Stem`, whatever they were for, and `Mesh::as_part`
> relabelled the whole mesh afterwards. A ball came out as a stem until someone remembered to fix it,
> and forgetting compiled fine.
>
> **Before:** **`crates/flora-core/src/mesh/sunflower.rs`** at `part2-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part2-impl/crates/flora-core/src/mesh/sunflower.rs))
>
> ```rust
>     Mesh::concat([
>         tube(radius, height).as_part(Part::Stem),
>         ball([0.0, height, 0.0], radius * HEAD_RADIUS_PER_BASE_R).as_part(Part::Head),
>     ])
> ```
>
> **After:** **`crates/flora-core/src/mesh/sunflower.rs`** at `part2-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part2-simplify/crates/flora-core/src/mesh/sunflower.rs))
>
> ```rust
>     Mesh::concat([
>         tube(radius, height, Part::Stem),
>         ball(
>             [0.0, height, 0.0],
>             radius * HEAD_RADIUS_PER_BASE_R,
>             Part::Head,
>         ),
>     ])
> ```
>
> The part is an argument now, so no shape can be made without one, and the compiler asks for it at
> every call. `as_part` is gone, and with it the second `Vec` of labels it built only to throw the
> first one away.

## Joining without copying

The sunflower is two shapes, and a viewer wants one mesh. Here's how they meet:

**`crates/flora-core/src/mesh/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch10/crates/flora-core/src/mesh/mod.rs))

```rust
impl Mesh {
    /// Joins meshes into one: each mesh's indices are offset by the vertices before it.
    ///
    /// - `meshes`: the meshes, in order.
    ///
    /// Returns one mesh holding all of them; no meshes give the empty mesh.
    pub fn concat(meshes: impl IntoIterator<Item = Mesh>) -> Mesh {
        meshes.into_iter().fold(Mesh::default(), |joined, mesh| {
            let offset = vertex_index(joined.positions.len());
            Mesh {
                positions: extended(joined.positions, mesh.positions),
                normals: extended(joined.normals, mesh.normals),
                parts: extended(joined.parts, mesh.parts),
                indices: extended(joined.indices, mesh.indices.iter().map(|i| i + offset)),
            }
        })
    }

    /// The number of triangles.
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }
}

/// A vertex count or position as a mesh index.
///
/// - `n`: the count; a mesh this crate makes stays far below `u32::MAX` vertices.
///
/// Returns it as `u32`.
pub(crate) fn vertex_index(n: usize) -> u32 {
    u32::try_from(n).expect("a mesh has fewer than 2³² vertices")
}

/// `items` with `more` appended: the owned accumulator of [`Mesh::concat`]'s fold.
fn extended<T>(mut items: Vec<T>, more: impl IntoIterator<Item = T>) -> Vec<T> {
    items.extend(more);
    items
}
```

Joining is a `fold`, like the one [Chapter 7](ch07-layers.md#folding-the-layers) used to stack a
species' layers, seeded with the empty mesh. No meshes at all falls out for free: a fold over
nothing returns its seed, so `Mesh::concat([])` is `Mesh::default()`.

The one piece of real logic is the offset. A mesh's indices count from its own first vertex. Once it
sits behind other meshes, its vertex 0 is really vertex `joined.positions.len()`, so every one of its
indices moves up by that much. Positions, normals and parts need no change at all: they're appended
as they are. That's why the second triangle's `0, 1, 2` became `3, 4, 5`.

`mesh.indices.iter().map(|i| i + offset)` is lazy
([RPL 13.2](https://doc.rust-lang.org/book/ch13-02-iterators.html)). The shifted indices never exist
as a `Vec` of their own: `extend` pulls them one at a time straight into the joined array.

### Ownership does the bookkeeping

`concat` takes `impl IntoIterator<Item = Mesh>`, which means owned meshes, not references. You can
hand it an array literal, a `Vec`, or a `map` that builds meshes as it goes. Because it owns them,
nothing has to be cloned. Compare the standard library's `concat` on a slice of `Vec`s: it borrows
its input, so it has to clone every element, which is why it asks for `T: Clone`.

Inside the fold, the accumulator moves by value, as in Chapter 7, and so do its parts. The closure
moves each of `joined`'s four arrays into `extended`, gets each back grown, and puts them in
a new `Mesh` for the next step. The buffers travel from step to step, and none is ever copied whole.

Ownership also fixes the order of two lines. The offset is read before the struct literal, and it
has to be: the literal's first field moves `joined.positions` away. Moving fields out of `joined` one at a
time is fine (Rust calls it a partial move), but a field that's gone is gone: ask for
`joined.positions.len()` down in the `indices` field and the compiler refuses with "borrow of moved
value".

`extended` is generic over `T`, so one three-line helper serves `Vec<[f32; 3]>`, `Vec<Part>` and
`Vec<u32>`. Its `mut items` is the only `mut` in the module outside the tests, and a fair place for
it: the `Vec` belongs to `extended` for the length of the call, nobody else can watch it change, and
what comes back is a value. From the outside, `concat` deals only in values, meshes in and a mesh
out, and `Mesh` has no `&mut self` method anywhere.

`vertex_index` is the one conversion from a count to an index. `n as u32` would quietly wrap past
2³²; `u32::try_from` checks, and `expect` states the invariant if it ever breaks. It's `pub(crate)`
because the shapes use it too, when they number their own corners.

## Three floats in a row

Positions and normals are `[f32; 3]`, three floats in a fixed-size array. The mesh needs two
operations on them, and has two:

**`crates/flora-core/src/mesh/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch10/crates/flora-core/src/mesh/mod.rs))

```rust
/// `a + b`.
pub(crate) fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// `a · s`.
pub(crate) fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
    a.map(|c| c * s)
}
```

That's all the vector maths the library itself uses. The ball in Chapter 12 puts each vertex at
`add(center, scale(direction, radius))`, and nothing else adds or scales anything yet.

The JavaScript generator keeps the same helpers as arrow functions over plain arrays:

**`src/core/math.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/math.js))

```js
const add=(a,b)=>[a[0]+b[0],a[1]+b[1],a[2]+b[2]],sub=(a,b)=>[a[0]-b[0],a[1]-b[1],a[2]-b[2]],mul=(a,s)=>[a[0]*s,a[1]*s,a[2]*s];
```

The bodies are the same. What they work on isn't. A JS array is an object on the heap: every `add`
allocates a new one, passes it around by reference, and leaves the garbage collector to clean up. A
`[f32; 3]` is twelve bytes and `Copy`. It's passed and returned by value, like a number, and there's
nothing to free. The length is part of the type, too. JS's `add([1, 2], [3, 4])` cheerfully returns
`[4, 6, NaN]`; Rust's doesn't compile.

`scale` uses the array's own `map`, which returns a new array of the same length: no iterator, no
`collect`, no allocation. It's the smallest pipeline in the crate, and like the rest it returns a new
value instead of changing the one it was given.

Two loose functions over a bare array won't scale to a whole tree's worth of maths. Part IV replaces
them with a `Vec3` type and operators. For a stem and a ball, two are enough, and the module used to
offer more.

> **Review lesson: export what the library uses, and let the tests keep their own tools**
>
> All six `[f32; 3]` helpers were `pub`, so they were part of the crate's API. The library only ever
> called `add` and `scale`. `sub`, `dot` and `cross` were there for tests checking which way a face
> points, and `normalize` was used by nothing but its own test.
>
> **Before:** **`crates/flora-core/src/mesh/mod.rs`** at `part2-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part2-impl/crates/flora-core/src/mesh/mod.rs))
>
> ```rust
> pub fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
> // …
> pub fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
> // …
> pub fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
> // …
> pub fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
> // …
> pub fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
> // …
> pub fn normalize(a: [f32; 3]) -> [f32; 3] {
> // …
> #[cfg(test)]
> pub(crate) mod tests {
> ```
>
> **After:** **`crates/flora-core/src/mesh/mod.rs`** at `part2-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part2-simplify/crates/flora-core/src/mesh/mod.rs))
>
> ```rust
> pub(crate) fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
> // …
> pub(crate) fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
> // …
> #[cfg(test)]
> pub(crate) mod tests {
>     // …
>     pub(crate) fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
>     // …
>     pub(crate) fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
>     // …
>     pub(crate) fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
>     // …
> ```
>
> Every `pub` item is a promise to code outside the crate, and a vector maths API is a big promise
> from a crate whose job is plants. `pub(crate)` lets the shapes use `add` and `scale` without
> promising them to anyone else. The test-only three move into the `#[cfg(test)]` module, so they
> aren't even compiled into the library; that module is `pub(crate)` so other modules' tests can
> reach them. `normalize` is simply gone: code nobody calls still has to be read and kept right.

## Running it

Nothing in this chapter draws anything by itself, but by the end of the part `sampler` writes the
sunflower's mesh, and the join is right there in the file. The sunflower has no advice, so stderr
has one line:

```console
$ cargo run -q --bin sampler -- examples/sunflower.json > /dev/null
wrote examples/sunflower.obj: 32 vertices, 48 triangles
$ sed -n '76,81p' examples/sunflower.obj
f 6//6 11//11 12//12
f 6//6 12//12 1//1
f 1//1 12//12 7//7
g head
f 14//14 13//13 15//15
f 32//32 26//26 27//27
```

32 vertices is the stem's 12 plus the head's 20, and 48 triangles is 12 plus 36: `concat` adds,
it doesn't merge. OBJ counts from 1, so the stem's vertices are 1 to 12, and its last faces reach
12 and no further. Then `g head` starts the ball's group, and its first face uses vertex 13. In the
ball's own mesh that was vertex 0, its north pole. The 12 in between is the offset, read from the
stem's `positions.len()` before the head was appended.

The joining works on any meshes, so it's time to make one. [Chapter 11](ch11-six-sides.md) builds the
stem: a tube with six sides, every face looking outward.

---

Next: [Chapter 11, Six sides](ch11-six-sides.md) · [Contents](../TOC.md)
