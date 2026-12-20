# `Vec3` without allocation

*Code at [`ch20`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch20). · [Contents](../TOC.md)*

Part III ended with a sunflower you can stretch with the arrow keys. It's still a stem and a ball,
and the maths behind it fits in two helpers: `add` and `scale` over `[f32; 3]`, from
[Chapter 10](ch10-a-mesh-is-a-few-arrays.md#three-floats-in-a-row). That won't carry a tree. Part V
bends shoots toward the light, pulls them down under gravity and keeps a frame of directions at
every step, and all of that is sums, scales, dot products and cross products, over and over.

This part builds the maths that growth stands on, one piece per chapter, starting with the vector.
The vector needs two things the helpers don't have:
expressions that read like the maths on paper, and enough precision that a few hundred steps in a
row don't drift. The rule this chapter sets for the rest of the book is short: `f64` for everything
computed, `f32` only where a value is stored in a mesh.

"Done" meant the cross product turned the right way:

```rust
assert_eq!(X.cross(Y), Z);
```

## A type the size of three numbers

The vector gets a module of its own, `maths`, next to `mesh` and `species`. Here is the type and
everything it does by name:

**`crates/flora-core/src/maths/vector.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch20/crates/flora-core/src/maths/vector.rs))

```rust
//! `Vec3`: a point or a direction in space, three `f64`s that are copied, never allocated.

use std::iter::Sum;
use std::ops::{Add, Mul, Sub};

/// A point or a direction: Y up, centimetres. `Copy`, so every operation gives a new value.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    /// Across.
    pub x: f64,
    /// Up.
    pub y: f64,
    /// Toward the viewer.
    pub z: f64,
}

impl Vec3 {
    /// The vector `(x, y, z)`.
    pub const fn new(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3 { x, y, z }
    }

    /// The dot product: how far `self` reaches along `other`, times `other`'s length.
    ///
    /// - `other`: the second vector.
    ///
    /// Returns `x·x′ + y·y′ + z·z′`; zero when the two are at right angles.
    pub fn dot(self, other: Vec3) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// The cross product, right-handed: at right angles to both, `x × y = z`.
    ///
    /// - `other`: the second vector.
    ///
    /// Returns a vector whose length is the area of the parallelogram the two span.
    pub fn cross(self, other: Vec3) -> Vec3 {
        Vec3::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    /// The length, by Pythagoras.
    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    /// The vector as a mesh stores it: each coordinate rounded to `f32` once.
    pub fn to_f32(self) -> [f32; 3] {
        [self.x, self.y, self.z].map(|coordinate| coordinate as f32)
    }
}

impl From<[f32; 3]> for Vec3 {
    /// A mesh's `f32` coordinates, widened without loss.
    fn from([x, y, z]: [f32; 3]) -> Vec3 {
        Vec3::new(x.into(), y.into(), z.into())
    }
}
```

Named fields instead of an array: `v.y` says "up" where `v[1]` says "the second one". And
`Vec3` is a type of its own, so a function that wants a point can't be handed some other three
floats by accident.

The derives carry most of the design. `Copy` makes a `Vec3` behave like a number: passing it copies
its 24 bytes, and the original stays usable. So every method takes `self`, as
[Chapter 2's enums](ch02-named-choices.md#once-its-a-value) do: a copy this small costs about what a
reference would, and the caller writes `a.dot(b)` instead of `a.dot(&b)`. And like the `[f32; 3]`
[in Chapter 10](ch10-a-mesh-is-a-few-arrays.md#three-floats-in-a-row), it's never allocated, so
there's nothing to free.

`Default` is the zero vector, and the `Sum` below leans on it. `PartialEq` without `Eq` is the
honest choice for floats: NaN isn't equal to itself, so `f64` only offers partial equality, and a
struct of `f64`s can't promise more.

There is no `&mut self` anywhere, and no `+=`. Every operation hands back a new vector and leaves its
inputs alone, like the rest of the crate's APIs. With a `Copy` type that costs nothing: there's no
buffer to reuse, so mutating in place would save no allocation, only make it harder to tell which
value you're looking at.

`new` is a `const fn`, so a `Vec3` can sit in a `const` table. You'll see that in a moment, when the
six corner directions of every round shape become `Vec3`s.

`to_f32` is the one way down to the mesh's precision. It uses the array's own `map`, as
[`scale` did](ch10-a-mesh-is-a-few-arrays.md#three-floats-in-a-row), and rounds each coordinate
exactly once. The way back up is `From<[f32; 3]>`. Widening `f32` to `f64` loses nothing, and the
standard library says so by implementing `From<f32> for f64`. That's what `.into()` uses, rather
than an `as` cast, which would accept a narrowing just as quietly. Today only the tests read a mesh
back as `Vec3`s, to check which way its faces point.

## Operators are traits

The by-name methods cover what has no symbol. The rest get the symbols you'd write on paper:

**`crates/flora-core/src/maths/vector.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch20/crates/flora-core/src/maths/vector.rs))

```rust
impl Add for Vec3 {
    type Output = Vec3;

    fn add(self, other: Vec3) -> Vec3 {
        Vec3::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}

impl Sub for Vec3 {
    type Output = Vec3;

    fn sub(self, other: Vec3) -> Vec3 {
        Vec3::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }
}

impl Mul<f64> for Vec3 {
    type Output = Vec3;

    fn mul(self, scale: f64) -> Vec3 {
        Vec3::new(self.x * scale, self.y * scale, self.z * scale)
    }
}

impl Sum for Vec3 {
    fn sum<I: Iterator<Item = Vec3>>(vectors: I) -> Vec3 {
        vectors.fold(Vec3::default(), Add::add)
    }
}
```

In Rust, `a + b` is sugar for `Add::add(a, b)`, so any type that implements `std::ops::Add` gets a
`+`. The trait is declared as `Add<Rhs = Self>`: the right-hand side defaults to the type itself,
which is why `impl Add for Vec3` needs no type parameter. `Mul<f64>` overrides that default, so the
right-hand side of `*` is a number. `Output` is an associated type, and says what the expression
evaluates to. [RPL 20.2](https://doc.rust-lang.org/book/ch20-02-advanced-traits.html) walks through
both mechanisms with a `Point` type of its own.

What isn't implemented matters as much. `v * 2.0` compiles; `2.0 * v` doesn't, because that would
be `Mul<Vec3> for f64`, and nobody wrote it. There's no `Neg` either, so a reversed vector is
`v * -1.0`. And there's no `Mul<Vec3> for Vec3` at all: "multiply two vectors" could mean a dot
product, a cross product or a component-wise product, so each gets a name and none gets a `*`.

`Sum` lets an iterator of vectors end in `.sum()`. Its body is a `fold`: start from the zero vector
and add each item in turn. `Add::add` goes in as a plain function value, because a trait method is
a function with the receiver as its first argument. An empty iterator sums to `Vec3::default()`,
which is the right answer and needs no special case.

JavaScript has no operator overloading, so the generator's vector code nests calls instead. Here is
how it finds a point a fraction `u` of the way along a segment:

**`src/core/tree.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/tree.js))

```js
const pos=add(nd.pts[k],mul(sub(nd.pts[k+1],nd.pts[k]),u)),T=norm(sub(nd.pts[k+1],nd.pts[k]));
```

You read that inside out. Write `a + b` on two JS arrays and you don't get an error, you get the
string `"1,23,4"`. In Rust, the same point would be `a + (b - a) * u`, in the order the maths is
written. That isn't a convenience bolted on: `+` is a trait call, checked like any other. Try to add
a `Vec3` to an `[f32; 3]` and the compiler refuses, because no `Add<[f32; 3]> for Vec3` exists.

## `f64` to compute, `f32` to store

The mesh doesn't change. Its positions and normals are still `Vec<[f32; 3]>`, because that's what
[`flora-ffi` hands to C](ch16-one-generator.md#a-struct-c-can-read) and what a GPU wants, and an
`f32` is plenty for a vertex a viewer will draw. What changes is everything before the store.

An `f32` holds about seven significant digits. Every operation rounds, and the rounding adds up. A
stem and a ball take a handful of operations per vertex, so nobody notices. A grown branch will be
the end of a chain: turn the direction a few degrees, step, turn again, a few hundred times. In
`f64`, with about sixteen digits, the same chain loses nothing a mesh could ever show. So the shapes
now take `f64` and work in `Vec3`, and round once, on the way into the `Mesh`.

The corner table from [Chapter 11](ch11-six-sides.md#six-directions-written-down) is the first thing
to move up:

**`crates/flora-core/src/mesh/shapes.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch20/crates/flora-core/src/mesh/shapes.rs))

```rust
/// √3 / 2: the sine of 60°.
const SIN_60: f64 = 0.866_025_403_784_438_6;
/// The unit direction of each of the [`SIDES`] corners around the Y axis, turning from +X toward
/// +Z in sixths of a turn: `(cos a, 0, sin a)`, written out so no corner costs a sine.
const AROUND: [Vec3; SIDES] = [
    Vec3::new(1.0, 0.0, 0.0),
    Vec3::new(0.5, 0.0, SIN_60),
    Vec3::new(-0.5, 0.0, SIN_60),
    Vec3::new(-1.0, 0.0, 0.0),
    Vec3::new(-0.5, 0.0, -SIN_60),
    Vec3::new(0.5, 0.0, -SIN_60),
];
```

`const fn new` is what makes this compile: the table is still worked out by the compiler, only now
its rows are `Vec3`s and `SIN_60` carries all the digits an `f64` can hold.

The ball's ring angles get a table of their own, for the same reason.
[Chapter 12](ch12-a-low-poly-ball.md#the-unit-sphere-comes-first) worked them out with `sin_cos`,
and it showed: every equator normal pointed a hair below level, `vn 1 -0.00000004371139 0`. There
are only three rings, at 45°, 90° and 135°, and all six numbers can be written down exactly:

**`crates/flora-core/src/mesh/shapes.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch20/crates/flora-core/src/mesh/shapes.rs))

```rust
/// `(sin, cos)` of each ring's angle down from the north pole, a quarter turn per [`BANDS`]:
/// 45°, 90° and 135°, written out so the equator lies exactly level.
const RING_SIN_COS: [(f64, f64); BANDS - 1] = [
    (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
    (1.0, 0.0),
    (FRAC_1_SQRT_2, -FRAC_1_SQRT_2),
];
```

`FRAC_1_SQRT_2` is std's 1/√2 (from `std::f64::consts`): the sine and the cosine of 45°. The
equator's row is `(1.0, 0.0)` as written, not the result of a `cos`, so its normals now read
`vn 1 0 0`, and drawing a ball costs no sine at all.

The tube shows the new shape of a vertex:

**`crates/flora-core/src/mesh/shapes.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch20/crates/flora-core/src/mesh/shapes.rs))

```rust
pub fn tube(radius: f64, height: f64, part: Part) -> Mesh {
    let (positions, normals): (Vec<_>, Vec<_>) = [0.0, height]
        .iter()
        .flat_map(|&y| {
            AROUND.iter().map(move |&direction| {
                let position = Vec3::new(0.0, y, 0.0) + direction * radius;
                (position.to_f32(), direction.to_f32())
            })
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

It's the pipeline [Chapter 11 built](ch11-six-sides.md#the-tube), with the maths in `Vec3` and a
`to_f32` at the end of each half of the pair. The `@` pattern that took the corner apart is gone,
because nothing needs its components any more: the position is the ring's centre plus the direction
stretched to the radius, and the expression says exactly that.

The ball does the same, and it's worth a look because of what it lost:

**`crates/flora-core/src/mesh/shapes.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch20/crates/flora-core/src/mesh/shapes.rs))

```rust
pub fn ball(center: Vec3, radius: f64, part: Part) -> Mesh {
    let rings = RING_SIN_COS.iter().flat_map(|&(sin, cos)| {
        AROUND
            .iter()
            .map(move |&around| Vec3::new(0.0, cos, 0.0) + around * sin)
    });
    let (positions, normals): (Vec<_>, Vec<_>) = std::iter::once(Vec3::new(0.0, 1.0, 0.0))
        .chain(rings)
        .chain(std::iter::once(Vec3::new(0.0, -1.0, 0.0)))
        .map(|direction| ((center + direction * radius).to_f32(), direction.to_f32()))
        .unzip();
    // …
}
```

[Chapter 12](ch12-a-low-poly-ball.md#the-unit-sphere-comes-first) built the ball's normals first and
mapped them to positions, because one array was simply a function of the other. That's no longer
true: the directions are `f64` and both stored arrays are `f32`, so neither is the other. The ball
now builds both from one walk over the directions and splits them with `unzip`, for the reason
[Chapter 11's lesson](ch11-six-sides.md#the-tube) gave: arrays that must line up come from the same
item. `center + direction * radius` is Chapter 10's `add(center, scale(direction, radius))`, read
left to right.

The caller moves up too. `sunflower` used to convert the species' two lengths with `as f32` before
anything else. Now it passes `form.trunk_len` and `form.base_r` through as the `f64`s they are, the
head's centre is `Vec3::new(0.0, height, 0.0)`, and the only narrowing left in the whole mesh is
`to_f32`. The two helpers, and the test-only `sub`, `dot` and `cross` that
[Chapter 10's lesson](ch10-a-mesh-is-a-few-arrays.md#three-floats-in-a-row) moved into the tests,
are gone: `Vec3` does all five.

Both of those points were once written component by component.

> **Review lesson: write vector maths with the vector's operators**
>
> Both shapes built a vector by hand from another's components: `x` and `z` scaled, `y` swapped
> in. It reads as three coordinates worked out one by one, and it quietly assumes the direction's
> `y` is zero.
>
> **Before:** **`crates/flora-core/src/mesh/shapes.rs`** at `part4-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part4-impl/crates/flora-core/src/mesh/shapes.rs))
>
> ```rust
>             AROUND.iter().map(move |&direction| {
>                 let position = Vec3::new(direction.x * radius, y, direction.z * radius);
>                 (position.to_f32(), direction.to_f32())
>             })
> // …
>             .map(move |around| Vec3::new(around.x * sin, cos, around.z * sin))
> ```
>
> **After:** **`crates/flora-core/src/mesh/shapes.rs`** at `part4-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part4-simplify/crates/flora-core/src/mesh/shapes.rs))
>
> ```rust
>             AROUND.iter().map(move |&direction| {
>                 let position = Vec3::new(0.0, y, 0.0) + direction * radius;
>                 (position.to_f32(), direction.to_f32())
>             })
> // …
>             .map(move |&around| Vec3::new(0.0, cos, 0.0) + around * sin)
> ```
>
> After says what each point is: a centre on the axis plus a direction stretched to size. It stays
> right for any direction, level or not.

## Running it

Nothing a user sees should change, and almost nothing does. The sampler writes the same sunflower
with the same counts:

```console
$ cargo run -q --bin sampler -- examples/sunflower.json > /dev/null
wrote examples/sunflower.obj: 32 vertices, 48 triangles
$ sed -n '14,20p;48p' examples/sunflower.obj
v 0 44.8 0
v 3.3941126 43.39411 0
v 1.6970563 43.39411 2.9393878
v -1.6970563 43.39411 2.9393878
v -3.3941126 43.39411 0
v -1.6970563 43.39411 -2.9393878
v 1.6970563 43.39411 -2.9393878
vn 0.35355338 0.70710677 0.61237246
```

Put that beside [Chapter 12's output](ch12-a-low-poly-ball.md#running-it): the head's first ring
used to end in `2.9393876`, and now ends in `2.9393878`. That coordinate is 4.8 × sin 45° × sin 60°,
which is 2.93938769… exactly. The two nearest `f32`s are 2.93938756 and 2.93938780, and the second
is the closer one. The old code rounded `SIN_60`, the square root of ½ and each product to `f32` on
the way, and the errors added up to the wrong neighbour. The new code carries all of it in `f64` and
rounds once, so it lands on the nearest `f32`. The normal's `0.6123724` became `0.61237246` for the
same reason. The stem's coordinates, which take one multiplication each, didn't change at all.

One digit in the seventh place is invisible on screen. It's still the point of the chapter: every
coordinate is now the `f32` closest to the true value, and nothing upstream of the mesh rounds.
The next thing growth needs is
randomness that comes out the same every time, and
[Chapter 21](ch21-mulberry32-and-hash-pair.md) builds it from a few lines of wrapping integer maths.

---

Next: [Chapter 21, mulberry32 and `hash_pair`](ch21-mulberry32-and-hash-pair.md) · [Contents](../TOC.md)
