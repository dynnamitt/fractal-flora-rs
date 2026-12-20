# A low-poly ball

*Code at [`ch12`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch12). · [Contents](../TOC.md)*

The stem has a top, and the top needs a flower. For now the sunflower's head is a ball: round enough
to read as a head from across the room, plain enough to count by hand.

A tube was easy because every corner sits the same distance from a line, so two copies of one ring
did the job. A ball's corners sit the same distance from a point, and its rings change size on the
way down. At the top and the bottom they shrink to nothing. A ring with no size is a pole, and a pole
doesn't fit the pattern every other ring follows. That's where this chapter spends its time.

"Done" meant every vertex sits on the sphere, every face points away from the centre, and no triangle
is a sliver with no area. The facing check is one line:

```rust
assert!(dot(normal, sub(centroid(t), center)) > 0.0, "{t:?} faces in");
```

## Twenty points on a globe

Picture a globe with lines of latitude. The ball is cut into `BANDS` bands from pole to pole, four,
so three rings sit between the poles: one 45° down from the north pole, one on the equator, one at
135°. Each ring has `SIDES` corners, the six directions of `AROUND` from
[Chapter 11](ch11-six-sides.md#six-directions-written-down). Add one vertex for each pole and you
have 1 + 3 × 6 + 1 = 20 vertices, numbered from the top down:

```text
              0               north pole
  1   2   3   4   5   6       ring(1), 45°
  7   8   9  10  11  12       ring(2), the equator
 13  14  15  16  17  18       ring(3), 135°
             19               south pole
```

An even number of bands puts a ring on the equator, so the ball's widest point is a real ring of
corners and not the middle of a face.

**`crates/flora-core/src/mesh/shapes.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch12/crates/flora-core/src/mesh/shapes.rs))

```rust
/// A low-poly ball: a pole on top and at the bottom, `BANDS − 1` rings of [`SIDES`] corners
/// between them.
///
/// - `center`: the ball's centre.
/// - `radius`: the distance from the centre to every vertex.
/// - `part`: what every vertex belongs to.
///
/// Returns 20 vertices with normals pointing away from the centre, and 36 triangles facing out,
/// none of them without area.
pub fn ball(center: [f32; 3], radius: f32, part: Part) -> Mesh {
    let rings = (1..BANDS).flat_map(|band| {
        let (sin, cos) = (PI * band as f32 / BANDS as f32).sin_cos();
        AROUND.iter().map(move |&[x, _, z]| [x * sin, cos, z * sin])
    });
    let normals: Vec<[f32; 3]> = std::iter::once([0.0, 1.0, 0.0])
        .chain(rings)
        .chain(std::iter::once([0.0, -1.0, 0.0]))
        .collect();
    let ring = |band: usize| vertex_index(1 + (band - 1) * SIDES);
    let (north_pole, south_pole) = (0, vertex_index(normals.len() - 1));
    let (top, bottom) = (ring(1), ring(BANDS - 1));
    let caps = (0..SIDES).flat_map(|side| {
        let [this, next] = corner_pair(side);
        [
            top + this,
            north_pole,
            top + next,
            south_pole,
            bottom + this,
            bottom + next,
        ]
    });
    let bands = (1..BANDS - 1)
        .flat_map(|band| (0..SIDES).flat_map(move |side| quad(ring(band + 1), ring(band), side)));
    Mesh {
        positions: normals
            .iter()
            .map(|&direction| add(center, scale(direction, radius)))
            .collect(),
        parts: vec![part; normals.len()],
        normals,
        indices: caps.chain(bands).collect(),
    }
}
```

`ball` has the same shape as `tube`: plain values in, a new `Mesh` out. The sunflower calls it with
the top of the stem as the centre and `Part::Head` as the part; how big the head gets is
[Chapter 13](ch13-out-to-a-file.md)'s question. Inside, it's a few lazy iterators and one `collect`
per array, with no loop and no `let mut`. The rest of the chapter takes it a piece at a time.

## The unit sphere comes first

Look at what gets built first: `normals`, not `positions`. On a ball, the normal at a vertex points
straight away from the centre, so the normals are the corners of a ball of radius 1 around the
origin. Build that unit ball once and the real one is a `map` over it,
`add(center, scale(direction, radius))`, the use
[Chapter 10](ch10-a-mesh-is-a-few-arrays.md#three-floats-in-a-row) promised for its two helpers.

Position `k` comes from normal `k`, so the two arrays line up by construction. The tube needed
`unzip` to get the same guarantee, because its positions and normals were two different things
worked out from one direction. Here one array is simply a function of the other, and a `map` says so.

The list of normals is itself a pipeline, in index order. `std::iter::once` makes an iterator of
exactly one item, the north pole. `chain` appends the three rings, then the south pole, and `collect`
builds the `Vec` in one go. The pipeline's order is the numbering in the picture above, with no
index arithmetic to place the poles and no `push` at either end.

Each ring comes from its band's polar angle, `PI * band / BANDS`: the angle down from the north pole,
so 45°, 90° and 135°. A point at that angle on a unit ball sits at height `cos` and at distance `sin`
from the axis. The ring is `AROUND` shrunk by `sin` and lifted to `cos`. The inner closure is `move`
for the reason [Chapter 11](ch11-six-sides.md#the-tube) gave: it runs after the outer closure has
returned, so it takes its own copies of `sin` and `cos`.

Those two numbers depend on the band and nothing else, and that decides where they're worked out.

> **Review lesson: work that depends only on the outer step belongs in the outer step**
>
> The polar angle belongs to a band, but its sine and cosine were taken inside the closure that
> runs once per corner. Every corner paid for three trigonometry calls, 54 for the ball, to get
> three distinct pairs of numbers.
>
> **Before:** **`crates/flora-core/src/mesh/shapes.rs`** at `part2-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part2-impl/crates/flora-core/src/mesh/shapes.rs))
>
> ```rust
>     let rings = (1..BANDS).flat_map(|band| {
>         let polar = PI * band as f32 / BANDS as f32;
>         (0..SIDES).map(move |side| {
>             let [x, _, z] = around(side);
>             [x * polar.sin(), polar.cos(), z * polar.sin()]
>         })
>     });
> ```
>
> **After:** **`crates/flora-core/src/mesh/shapes.rs`** at `part2-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part2-simplify/crates/flora-core/src/mesh/shapes.rs))
>
> ```rust
>     let rings = (1..BANDS).flat_map(|band| {
>         let (sin, cos) = (PI * band as f32 / BANDS as f32).sin_cos();
>         AROUND.iter().map(move |&[x, _, z]| [x * sin, cos, z * sin])
>     });
> ```
>
> The pair is worked out once per band, six calls in all, and the per-corner closure is down to
> three multiplications. `sin_cos` is no faster than calling both: std writes it as
> `(self.sin(), self.cos())`. What it gives you is the pair as one value, taken apart in a single
> `let`, so the inner closure has nothing left to recompute.

One spot still shows that the bands do trigonometry. `PI` as an `f32` is a hair more than π, so the
equator's cosine isn't 0 but `-0.00000004371139`, and that's the Y of every equator normal. The
positions don't carry it: 40 plus 4.8 times that rounds back to exactly 40 in `f32`. A normal that
far off is still a unit vector to within rounding, and no renderer will shade it any differently.

## Bands are tubes that lean

Between neighbouring rings sits a band of six quads, and `quad` from
[Chapter 11](ch11-six-sides.md#which-way-a-triangle-faces) already knows how to make them. It asks for
a lower ring and an upper ring. The numbers grow going south, so for band `b` the lower ring is
`ring(b + 1)` and the upper one is `ring(b)`. The `ring` closure turns a ring number into the index of
its corner 0, `1 + (band − 1) × 6`: 1, 7 and 13.

Why `quad` works here at all: its doc says it winds faces for a Y-axis shape whose corners turn from
+X toward +Z. Every ring of the ball turns that way, because every ring is `AROUND` again, just
smaller. A band is a short tube whose two rings have different radii, a slice of
a cone. Leaning the side in or out doesn't change which way round its corners run when you look at it
from outside, so the same six indices face out on a ball too. Two bands of six quads give 24
triangles.

`bands` nests one `flat_map` in another: for each band, for each side, the six indices of one quad.
`quad` returns a `[u32; 6]` by value, and arrays implement `IntoIterator` by value, so `flat_map`
flattens them straight into the stream without a `Vec` in sight. The inner closure is `move` again,
this time so it owns its `band`.

The normals point at corners, not at the middle of faces, so the head shades smooth and keeps a
faceted outline, [just like the stem](ch11-six-sides.md#normals-that-point-at-corners).

## The caps: a quad with a ring missing

The poles need triangles too, and this is where the pattern breaks.

The textbook way to make a sphere treats each pole as a ring like any other: a full ring of corners
that all happen to sit on the same point. Then every band, the polar ones included, is quads, and one
loop makes the lot. The catch is that each quad touching a pole has two corners in the same place.
Half of it is a real triangle. The other half names one point twice and has no area at all.

A triangle without area is worse than a wasted draw. Its face normal is the cross product of two
parallel edges, which is the zero vector, and anything that normalizes it gets NaN. Mesh checkers flag
such triangles as degenerate. This ball has none.

The caps avoid them like this. Hand `quad` a "ring" that is just the north pole as its upper ring,
and its six indices come out as

```text
top + this,  pole,  top + next,      top + next,  pole,  pole
```

The second triangle names the pole twice: that's the empty half. Drop it, and the first is exactly
what the caps write: `top + this, north_pole, top + next`. At the south pole, the pole is the lower
ring instead, so the first triangle is the empty one and the second survives:
`south_pole, bottom + this, bottom + next`. Each cap is a band whose quads lost their empty halves.
The winding is still `quad`'s, so the caps face out without any new reasoning.

That's why each pole is a single vertex. Six copies of one point would add ten vertices and twelve
triangles with nothing to show for them. So the ball has 20 vertices, and 6 + 6 + 24 = 36 triangles.

`north_pole`, `top` and `bottom` are just `0`, `ring(1)` and `ring(BANDS - 1)`, but with names the
six-element array reads as the two triangles it is, mirroring each other line for line. All of them
are worked out once, before the closure, not once per side.

The corners come from [`corner_pair`](ch11-six-sides.md#which-way-a-triangle-faces), the same
function `quad` uses: the wrap from the last corner back to 0 is a rule written in one place, for the
reason [Chapter 2's lesson](ch02-named-choices.md#a-name-for-messages) gave for a phrase used twice.

## One mesh out

The `Mesh` literal at the end puts it together. `positions` is the `map` over `normals`, `parts` is
one `part` per normal, and `indices` chains the caps and the bands into one `collect`. Caps come first
only because they're defined first; a renderer doesn't care about the order of triangles.

The field order matters for [the same reason as the tube's](ch11-six-sides.md#the-tube): `positions`
and `parts` read `normals` before the shorthand `normals` field moves it.

## Running it

The head follows the stem in the sunflower's OBJ file. The stem's twelve vertices come first, so the
ball's vertex 0 is the file's 13th, on line 14 after a comment line:

```console
$ cargo run -q --bin sampler -- examples/sunflower.json > /dev/null
wrote examples/sunflower.obj: 32 vertices, 48 triangles
$ sed -n '14,20p;33p' examples/sunflower.obj
v 0 44.8 0
v 3.3941126 43.39411 0
v 1.6970563 43.39411 2.9393876
v -1.6970563 43.39411 2.9393876
v -3.3941126 43.39411 0
v -1.6970563 43.39411 -2.9393876
v 1.6970563 43.39411 -2.9393876
v 0 35.2 0
$ sed -n '53p' examples/sunflower.obj
vn 1 -0.00000004371139 0
$ sed -n '79,81p' examples/sunflower.obj
g head
f 14//14 13//13 15//15
f 32//32 26//26 27//27
```

The head is centred on the top of the stem at height 40, with a radius of 4.8. The north pole is at
40 + 4.8 = 44.8 and the south pole at 35.2, inside the stem; the ball hides the stem's top end, which
is why the tube needed no cap. The first ring is 4.8 × cos 45° = 3.394 above the centre and the same
distance from the axis. Its second corner is that distance times ½ and √3/2, the second row of
`AROUND`. The height prints as `43.39411` with fewer decimals than the X beside it, because an `f32`
has about seven significant digits and the 43 spends two of them.

The `vn` line is the first equator normal, with the cosine of not-quite-90° as its Y. Its vertex,
`v 4.8 40 0`, came out clean.

The faces are the two caps' first triangles, with the stem's twelve vertices and OBJ's count-from-1
added to every index. `14 13 15` is `top + 0`, the north pole, `top + 1`. `32 26 27` is the south
pole, `bottom + 0`, `bottom + 1`. Every side yields one triangle for each pole, so the two caps take
turns for the first twelve faces, and the bands follow.

The library now makes both shapes of the sunflower, and Chapter 10's `concat` already joins them.
What's left is deciding how big the head should be and writing the result somewhere a viewer can open
it. [Chapter 13](ch13-out-to-a-file.md) does both.

---

Next: [Chapter 13, Out to a file](ch13-out-to-a-file.md) · [Contents](../TOC.md)
