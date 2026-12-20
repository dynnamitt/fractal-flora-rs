# World rules

*Code at [`ch26`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch26). · [Contents](../TOC.md)*

Everything a fork hands down so far is a ratio, and ratios don't know how big they are or which way
is up. Cut a limb off such a plant, scale it up, and you have the plant again. That's a fractal, and
it's why computer-drawn trees so often look like computer-drawn trees.

Real ones bend. Old limbs sag, young shoots turn up toward the light, and everything wobbles a little.
The first two rules are absolute: down is down for every branch, whatever its parent does.

Two things are missing. The wobble is random, so a species needs a `seed`. And a branch that bends
needs to know, all along its length, which way it points and which way its side faces.

"Done" meant that gravity bends old wood more than young, and leaves the last generation alone:

```rust
assert_eq!(drop(4), 0.0);
```

## One file, one plant

[Chapter 22](ch22-one-stream-per-branch.md#a-key-is-a-path) makes every random stream from the seed.
If the seed came from somewhere else, a species file would describe a thousand plants, and you'd have
to write down which one you liked. So it's a top-level key of the species, 7 if you leave it out.

It needs the same [two questions](ch04-every-error-at-once.md#the-check) as any whole-number field.
The `fields!` macro asked them inline, where a number outside every module can't get at them. So the
check is a function now, and both call it:

**`crates/flora-core/src/species/fields.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch26/crates/flora-core/src/species/fields.rs))

```rust
pub(super) fn number_error(
    path: &str,
    value: f64,
    hard: RangeInclusive<f64>,
    fits: bool,
) -> Option<String> {
    match (hard.contains(&value), fits) {
        (false, _) => Some(format!(
            "{path} = {value} is outside the hard range {}.",
            range_text(*hard.start(), *hard.end())
        )),
        (true, false) => Some(format!("{path} = {value} is not a whole number.")),
        (true, true) => None,
    }
}
```

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch26/crates/flora-core/src/species/mod.rs))

```rust
fn seed_from(seed: f64) -> Result<u32, Vec<String>> {
    let hard = 0.0..=f64::from(u32::MAX);
    number_error(SEED_KEY, seed, hard, seed.fract() == 0.0)
        .map_or(Ok(seed as u32), |message| Err(vec![message]))
}
```

The range is every `u32`, because that's what a stream starts from. An `f64` holds all of them
exactly, so no seed gets rounded on its way through JSON, or through C's `double`.

> **Review lesson: a closure that ignores its argument has the wrong caller**
>
> `apply` lays a sparse module over the one below. A seed has nothing to lay over: the new one
> replaces the old.
>
> **Before:** **`crates/flora-core/src/species/mod.rs`** at `part5-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-impl/crates/flora-core/src/species/mod.rs))
>
> ```rust
>         let seed = apply(&self.seed, layer.seed.as_ref(), |_, &seed| seed_from(seed));
> ```
>
> **After:** **`crates/flora-core/src/species/mod.rs`** at `part5-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-simplify/crates/flora-core/src/species/mod.rs))
>
> ```rust
>         let seed = layer.seed.map_or(Ok(self.seed), seed_from);
> ```
>
> The `_` was the hint. Without the detour, the line says it: the layer's seed, checked, or the one
> below.

C gets the seed for the price [Chapter 15](ch15-a-handle-across-the-c-abi.md#ids-c-cant-get-wrong)
promised, one const and one line at the end of a table:

**`crates/flora-ffi/src/lib.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch26/crates/flora-ffi/src/lib.rs))

```rust
    /// `seed`: which plant of the species to grow, a whole number.
    pub const SEED: FloraField = FloraField(29);
// …
const FIELD_PATHS: [&str; 30] = [
    "form.depth",
    // …
    "foliage.size",
    "seed",
];
```

In the header that's `FloraField_SEED`, id 29: last, because ids are only ever appended.

Then growth starts from it:

**`crates/flora-core/src/growth/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch26/crates/flora-core/src/growth/mod.rs))

```rust
    /// The first shoot: the trunk.
    fn trunk(&self) -> Shoot {
        Shoot {
            parent: None,
            key: BranchKey::root(self.species.seed),
            generation: 0,
            start: Joint {
                position: Vec3::default(),
                frame: Frame::UPRIGHT,
            },
            length: self.species.form.trunk_len,
            radius: self.species.form.base_r,
            azimuth: 0.0,
            stub: false,
        }
    }
```

## A direction with a side

`start` is a `Joint`: a point on a branch's axis, and the `Frame` the branch has there.

**`crates/flora-core/src/maths/frame.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch26/crates/flora-core/src/maths/frame.rs))

```rust
/// Which way a branch points, and which way its side faces: two unit vectors at right angles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Along the branch, toward its tip.
    pub tangent: Vec3,
    /// Away from its axis.
    pub normal: Vec3,
}

impl Frame {
    /// The trunk's frame where it leaves the ground: straight up, facing the viewer.
    pub const UPRIGHT: Frame = Frame {
        tangent: Vec3::new(0.0, 1.0, 0.0),
        normal: Vec3::new(0.0, 0.0, 1.0),
    };
    // …
    /// The third direction, square to the other two.
    pub fn binormal(self) -> Vec3 {
        self.tangent.cross(self.normal)
    }
}

/// A point on a branch's axis, with the frame the branch has there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joint {
    /// Where it is, in centimetres.
    pub position: Vec3,
    /// The branch's frame there.
    pub frame: Frame,
}
```

> **Geometry: a frame along a branch**
>
> Hold a stick and point it somewhere. That's the tangent: a unit vector, one of length 1, so it says
> "which way" and nothing about "how far". You can still roll the stick between your fingers without
> changing where it points. To pin the roll down, paint a dot on its side. The arrow from the axis
> toward the dot is the normal.
>
> With those two fixed, a third direction comes for free. The cross product of two vectors is at right
> angles to both, and if they are unit vectors at right angles themselves, it has length 1 too:
>
> ```text
>      tangent
>         ↑
>         │
>         •──→ binormal
>        ╱
>     normal (toward you)
>
> binormal = tangent × normal
> ```
>
> That's the body of `binormal`. The branch can now say "a bit to the right" wherever it points.
>
> *Read more:* [Moving frame](https://en.wikipedia.org/wiki/Moving_frame)

Only two of the three are stored. A stored binormal could disagree with the other two; a computed one
can't.

> **Review lesson: a shared type belongs below everything that uses it**
>
> The mesh draws rings around joints. To name the type, it had to import from the module about gravity
> and light.
>
> **Before:** **`crates/flora-core/src/mesh/shapes.rs`** at `part5-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-impl/crates/flora-core/src/mesh/shapes.rs))
>
> ```rust
> use crate::growth::world::Joint;
> ```
>
> **After:** **`crates/flora-core/src/mesh/shapes.rs`** at `part5-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-simplify/crates/flora-core/src/mesh/shapes.rs))
>
> ```rust
> use crate::maths::frame::Joint;
> ```
>
> A frame is geometry. Beside `Vec3`, growth and shapes both reach down for it, and shapes needn't know
> that anything grows.

## Keeping it square

Bend the tangent, and the old normal is no longer at right angles to it. `along` makes the new frame:

**`crates/flora-core/src/maths/frame.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch26/crates/flora-core/src/maths/frame.rs))

```rust
    pub fn along(tangent: Vec3, normal: Vec3) -> Frame {
        let square = normal - tangent * tangent.dot(normal);
        let spare = match tangent.x.abs() < NEAR_X {
            true => Vec3::new(1.0, 0.0, 0.0),
            false => Vec3::new(0.0, 0.0, 1.0),
        };
        let normal = match square.length() >= SHORTEST_NORMAL {
            true => square,
            false => tangent.cross(spare),
        };
        Frame {
            tangent,
            normal: normal
                .normalized()
                .expect("a spare axis is never along the tangent"),
        }
    }
```

> **Geometry: keeping a frame square**
>
> Shine a light straight at the branch from the side the normal is on, and the normal casts a shadow
> on it. While the two are at right angles, the shadow is a point. Once the branch has bent a little,
> the shadow has some length: the further the normal has tipped over, the longer it is.
>
> The dot product measures it. With a unit tangent, `tangent.dot(normal)` is how much of the normal lies
> along the tangent: 0 at right angles, 1 when they point the same way. Take that much away, and what's
> left is square to the branch, only a bit short. Stretch it back to length 1:
>
> ```text
> square = normal − tangent · dot(tangent, normal)
> normal = square / length(square)
> ```
>
> Those are the first line of `along` and its `normalized()`.
>
> *Read more:* [Gram–Schmidt process](https://en.wikipedia.org/wiki/Gram%E2%80%93Schmidt_process)

You could pick any fresh normal at each joint instead. But the mesh will join corner 0 of one ring to
corner 0 of the next, and a normal that jumps between them wrings the tube like a wet towel. Starting
from the old normal turns it as little as possible.

That leaves one bad case. If the branch has turned all the way into its normal, taking the shadow away
leaves nothing, and there's no direction in nothing. Then any normal will do, and crossing the tangent
with an axis it isn't near makes one. (It's two plain `match`es, for
[Chapter 6's reason](ch06-fields-that-depend-on-a-kind.md#applying-a-layer).)

`normalized` is new on `Vec3`, and won't let you forget that case:

**`crates/flora-core/src/maths/vector.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch26/crates/flora-core/src/maths/vector.rs))

```rust
    pub fn normalized(self) -> Option<Vec3> {
        let length = self.length();
        (length > 0.0).then(|| Vec3::new(self.x / length, self.y / length, self.z / length))
    }
```

The `Option` makes each caller say what a vector that points nowhere should mean. Here it's an
`expect`, because the `match` above has ruled it out. The next caller has a real answer.

## What bends a branch

A branch grows in a few equal steps, and each step bends the frame a little. The forces are worked out
once per branch, then shared out over its steps:

**`crates/flora-core/src/growth/world.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch26/crates/flora-core/src/growth/world.rs))

```rust
impl Forces {
    /// The forces on a branch, shared out over its steps. Gravity works on old wood and light on
    /// young, so `generation` sets how much of each it feels.
    fn on(generation: u32, steps: u32, resolved: &Resolved) -> Forces {
        let (world, depth) = (&resolved.world, f64::from(resolved.form.depth));
        let steps = f64::from(steps);
        let youth = f64::from(generation) / depth;
        let age = (depth - f64::from(generation)) / depth;
        Forces {
            lift: world.light * youth * youth * PULL / steps,
            droop: world.gravity * age * PULL / steps,
            wobble: resolved.noise.wobble / steps.sqrt(),
            planar: resolved.form.phyllo == Phyllo::Planar,
        }
    }

    /// The frame after one step.
    ///
    /// - `frame`: the frame before it.
    /// - `wobble`: two bell-curve draws: out of the plane, and inside it.
    fn bend(&self, frame: Frame, [out_of_plane, in_plane]: [f64; 2]) -> Frame {
        let Frame { tangent, normal } = frame;
        // Gravity's lever arm: how level the branch lies.
        let level = (1.0 - tangent.y * tangent.y).max(0.0).sqrt();
        let rise = Vec3::new(0.0, self.lift - self.droop * level, 0.0);
        let out_of_plane = match self.planar {
            true => 0.0,
            false => out_of_plane,
        };
        let pushed = tangent
            + rise
            + frame.binormal() * (in_plane * self.wobble)
            + normal * (out_of_plane * self.wobble);
        // Forces that cancel the tangent exactly leave it as it was.
        Frame::along(pushed.normalized().unwrap_or(tangent), normal)
    }
}
```

For a species of depth 4, the shares come out like this:

```text
generation       0      1      2      3      4
gravity (age)    1.00   0.75   0.50   0.25   0.00
light (youth²)   0.00   0.06   0.25   0.56   1.00
```

`rise` is the one vector here that ignores the frame: straight up or straight down, for every branch.
The wobble goes along the frame's own two sides.

Gravity also asks how the branch lies. Hold a broom upright and it weighs nothing to speak of. Hold it
straight out, and your wrist knows. `level` is that lever arm: the tangent has length 1 and `tangent.y`
is its rise, so by Pythagoras the rest is how far it reaches sideways. 0 for an upright trunk, 1 for a
level limb. The `.max(0.0)` is for a tangent that rounding has made a hair longer than 1, because
the square root of a negative is
[the `NaN` you've met](ch25-the-kids-table-and-leonardos-rule.md#a-floor-under-the-leader).

The pulls are divided by `steps`, the wobble by its square root. Pulls all go the same way, so they add
up. Random pushes partly cancel: four of them get you about twice as far as one, not four times.

And there's `normalized`'s other caller. Without wobble, light of the right strength cancels the
tangent of a shoot that points straight down. `unwrap_or(tangent)` says what happens then: that step
doesn't bend.

## A path is a `scan`

Now the steps. In JavaScript, position, tangent and normal are three `let`s, and a loop overwrites them:

**`src/core/tree.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/tree.js))

```js
const wr=mulberry(q.key^0x51ed27);let p=q.p,T=q.T,N=q.N;const pts=[p];
for(let i=0;i<n;i++){
  // …
  const g1=gs(wr),g2=gs(wr),B=cross(T,N),hz=Math.sqrt(Math.max(0,1-T[1]*T[1]));
  // …
  T=norm(d);N=reorth(N,T);p=add(p,mul(T,q.len/n));pts.push(p);
}
```

**`crates/flora-core/src/growth/world.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch26/crates/flora-core/src/growth/world.rs))

```rust
pub fn path(
    start: Joint,
    length: f64,
    generation: u32,
    key: BranchKey,
    resolved: &Resolved,
) -> Vec<Joint> {
    let steps = steps_in(generation);
    let step_length = length / f64::from(steps);
    let forces = Forces::on(generation, steps, resolved);
    // The stream is state, so it lives inside the closure that draws from it.
    let mut draws = key.stream(Stream::World);
    let wobbles =
        std::iter::repeat_with(move || [near_gaussian(&mut draws), near_gaussian(&mut draws)]);
    let bent = wobbles.take(steps as usize).scan(start, |joint, wobble| {
        let frame = forces.bend(joint.frame, wobble);
        *joint = Joint {
            position: joint.position + frame.tangent * step_length,
            frame,
        };
        Some(*joint)
    });
    std::iter::once(start).chain(bent).collect()
}
```

`scan` is [the fold](ch07-layers.md#folding-the-layers) that keeps its working. A `fold` carries a value
from step to step and returns the last one. `scan` carries it too, and also yields something at every
step. Here that's the joint itself, so the branch *is* the list of its states. The closure gets the
state as a `&mut Joint`, so there is a mutation, but only the closure can reach it, and it replaces a
whole `Joint` at once. No step can move the position and forget the normal.

The random stream shows the other difference. In the JS, `wr` is a function with a hidden counter:
`gs(wr)` advances it, and nothing at the call says so. In Rust a draw changes the stream, so it takes
`&mut draws`, where you can see it. `move` then hands the stream over to the closure, and nothing else
in `path` can draw from it.

Each wobble is a pair from a bell curve, so small pushes are common and big ones rare:

**`crates/flora-core/src/maths/random.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch26/crates/flora-core/src/maths/random.rs))

```rust
pub fn near_gaussian(draws: &mut impl Iterator<Item = f64>) -> f64 {
    (draws.take(3).sum::<f64>() - 1.5) * 2.0
}
```

It works like dice: one die is flat, the sum of three favours the middle. `take` would normally consume
the stream, but a `&mut` to an iterator is an iterator too, so it only consumes the reference. The next
call goes on where this one stopped.

How many steps a branch gets is a small table, and `find` picks the first row that fits:

**`crates/flora-core/src/growth/world.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch26/crates/flora-core/src/growth/world.rs))

```rust
/// Steps per branch: each row holds below its generation. Old wood is long and shows its curve.
const STEPS_BELOW: [(u32, u32); 3] = [(2, 6), (5, 4), (8, 2)];
```

Past the last row, it's one step. Those are the twigs, and nobody will ever see one bend.

## Running it

First the world. This plant has no noise, and its side branches leave at 90°, dead level:

```console
$ cat still.json
{
  "class": "experimental",
  "form": { "depth": 4, "angle": 90, "deflect": 0, "phyllo": "planar", "trunkLen": 40 },
  "world": { "gravity": 0, "light": 0 },
  "noise": { "jitter": 0, "death": 0, "lenNoise": 0, "wobble": 0 }
}
```

`heavy.json` is the same with gravity 1, and `bright.json` with light 1. Grow all three:

```console
$ for plant in still heavy bright; do cargo run -q --bin sampler -- $plant.json > /dev/null; done
wrote still.obj: 1152 vertices, 1684 triangles
wrote heavy.obj: 1152 vertices, 1684 triangles
wrote bright.obj: 1152 vertices, 1684 triangles
```

Average each ring's six corners, and you have the height of the axis there. Vertices 85–126 are the
trunk's side branch, generation 1: six steps, so seven rings. Vertices 517–546 are a shoot of the last
generation, at the top: four steps, five rings.

```console
$ heights() {
    grep '^v ' $1.obj | sed -n "$2p" |
      awk '{ y += $3 } NR % 6 == 0 { printf "%.1f ", y / 6; y = 0 } END { print "" }'
  }
$ heights still 85,126
40.0 40.0 40.0 40.0 40.0 40.0 40.0
$ heights heavy 85,126
40.0 39.3 37.9 36.0 33.7 30.9 27.3
$ heights bright 85,126
40.0 40.1 40.2 40.4 40.6 40.9 41.3
$ heights heavy 517,546
121.8 121.8 121.8 121.8 121.8
$ heights bright 517,546
121.8 122.9 124.9 127.4 130.7
```

The old limb sags by 12.7 cm and hardly notices the light. The young shoot climbs 8.9 cm toward the
light, and gravity doesn't move it at all.

Then the seed. `eight.json` is the sunflower with one more line, `"seed": 8`:

```console
$ cargo run -q --bin sampler -- examples/sunflower.json | grep seed
wrote examples/sunflower.obj: 3476 vertices, 5640 triangles
  "seed": 7,
$ cargo run -q --bin sampler -- eight.json | grep seed
wrote eight.obj: 2972 vertices, 4824 triangles
  "seed": 8,
```

Same species, another plant. Run either again and you get the same one back.

A branch now knows how to bend. It doesn't know where its children go: how far each leans out, which
way round the stem it faces, and whether its bud survives at all. Those rules are measured from the
parent's own frame, and they're next.

---

Next: [Chapter 27, Relative rules](ch27-relative-rules.md) · [Contents](../TOC.md)
