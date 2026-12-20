# Relative rules

*Code at [`ch27`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch27). · [Contents](../TOC.md)*

Gravity treats every branch alike: down is down. A fork doesn't. "Lean 55° off your parent, and a
bit further round than the last one did" is measured from the parent, wherever the parent happens to
point. Apply that at every fork, and you get the same shape at every scale. This is where the fractal
comes in.

For each child, a fork has to settle which way round the stem it faces, how far it leans out, and
whether its bud survives at all. Then there's a whole tree, and the mesh can have it.

"Done" meant that a fork set to 60° opens by 60°:

```rust
assert!((degrees[1] - 60.0).abs() < 1e-9, "{degrees:?}");
```

## Which way round

The angle around the parent is the azimuth, and each fork turns on from the one below it. Botanists
call the pattern phyllotaxis. The species picks one of four:

**`crates/flora-core/src/growth/fork.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch27/crates/flora-core/src/growth/fork.rs))

```rust
/// The turn between leaves and branches that never line up: a whole turn over φ², 137.5°.
const GOLDEN_ANGLE: f64 = 2.399_963_229_728_653;
// …
fn roll(phyllo: Phyllo, last: f64, key: BranchKey) -> f64 {
    match phyllo {
        Phyllo::Planar => 0.0,
        Phyllo::Golden => last + GOLDEN_ANGLE,
        Phyllo::Decussate => last + FRAC_PI_2,
        Phyllo::Random => last + key.draw(Stream::Phyllotaxis) * TAU,
    }
}
```

[Chapter 2](ch02-named-choices.md#once-its-a-value) showed the same choice in JavaScript, as a chain of
string comparisons whose last arm caught every typo. Here there's no last arm, only four names
([RPL 6.2](https://doc.rust-lang.org/book/ch06-02-match.html)).

> **Geometry: the golden angle**
>
> Look down on a stem that puts out one branch per fork. Turn a quarter each time, and the fifth branch
> sits right above the first, in its shade. Turn a third, and it's the fourth. Any neat fraction of a
> turn comes back to where it started.
>
> So you want a turn that no simple fraction comes close to. The golden ratio, φ = (1 + √5) / 2, is as far from
> every simple fraction as a number can be. A turn made from it never lines up, and each new branch lands
> in one of the widest gaps left:
>
> ```text
> GOLDEN_ANGLE = TAU / φ²  = 2.39996… radians = 137.5°
> ```
>
> That's the constant above. Sunflower seeds and pine cones are laid out by very nearly the same turn.
>
> *Read more:* [Golden angle](https://en.wikipedia.org/wiki/Golden_angle)

`Random` draws from
[a stream of its own](ch22-one-stream-per-branch.md#new-randomness-new-stream), and needs just one
number from it.

> **Review lesson: a case that can't happen shouldn't get a quiet answer**
>
> `next()` returns an `Option`, though a random stream never ends. The `None` still needed something,
> and got `last`: no turn at all. A broken stream would have grown a plant that merely looked odd.
>
> **Before:** **`crates/flora-core/src/growth/fork.rs`** at `part5-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-impl/crates/flora-core/src/growth/fork.rs))
>
> ```rust
>         Phyllo::Random => key
>             .stream(Stream::Phyllotaxis)
>             .next()
>             .map_or(last, |draw| last + draw * TAU),
> ```
>
> **After:** **`crates/flora-core/src/growth/fork.rs`** at `part5-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-simplify/crates/flora-core/src/growth/fork.rs))
>
> ```rust
>         Phyllo::Random => last + key.draw(Stream::Phyllotaxis) * TAU,
> ```
>
> `BranchKey::draw` takes a stream's first number with `.expect("a stream never ends")`. The belief is
> written down once, and if it's ever wrong, you'll hear about it. The arm now reads like the two above
> it.

## A type you can't write

`roll` turns the fork as a whole. Within it, the side branches spread evenly, and the leader takes the
fork's own azimuth:

**`crates/flora-core/src/growth/fork.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch27/crates/flora-core/src/growth/fork.rs))

```rust
fn azimuths(roll: f64, kids: u32) -> impl Iterator<Item = f64> {
    let sides = kids - 1;
    let around = (0..sides).map(move |side| roll + TAU * f64::from(side) / f64::from(sides));
    std::iter::once(roll).chain(around)
}
```

With two children, leader and side get the same azimuth. They still part ways, because the leader's
[`lean`](ch25-the-kids-table-and-leonardos-rule.md#one-row-per-child) is negative.

You've seen a few of these return types go by. In JavaScript nobody asks what a function returns. The
generator spreads its side branches with an array:

**`src/core/tree.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/tree.js))

```js
Array.from({length:K-1},(_,c)=>({lead:false,s:1,phi:2*Math.PI*c/(K-1),rr:sR,lr:P.lenSide}))
```

Rust does ask. The honest answer here is a `Chain` of a `Once<f64>` and a `Map` over a `Range<u32>`
with a closure in it. And a closure's type has no name, so you couldn't write that out if you wanted to.
`impl Iterator<Item = f64>` says the part a caller needs: it's an iterator, and it yields `f64`s
([RPL 10.2](https://doc.rust-lang.org/book/ch10-02-traits.html)). The compiler still knows the whole
type, so there's no list on the heap and no dynamic call. And nothing is worked out until someone asks.

## Four draws, needed or not

Then comes noise. Each child draws four values from its parent's `Kids` stream:

**`crates/flora-core/src/growth/fork.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch27/crates/flora-core/src/growth/fork.rs))

```rust
fn kid_draws(key: BranchKey) -> impl Iterator<Item = KidDraws> {
    let mut draws = key.stream(Stream::Kids);
    std::iter::from_fn(move || {
        Some(KidDraws {
            angle: near_gaussian(&mut draws),
            azimuth: near_gaussian(&mut draws),
            length: near_gaussian(&mut draws),
            death: draws.next()?,
        })
    })
}
```

`from_fn` makes an iterator out of a closure that returns an `Option`, so `?` works inside it. The
stream moves into the closure, and a bell-curve value takes three numbers from it, both as in
[Chapter 26](ch26-world-rules.md#a-path-is-a-scan).

A species without jitter still draws its `angle`, and then multiplies it by zero. That looks wasteful.
But skip the draw, and every number after it moves up, so switching jitter on would also change which
buds die. This way a noise setting turns one thing up or down, and the rest of the plant stays put.

## A child before it grows

Now each child has a row in the `Kid` table, a key, an azimuth and its draws. Together they're a bud:

**`crates/flora-core/src/growth/fork.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch27/crates/flora-core/src/growth/fork.rs))

```rust
pub struct Bud {
    /// Which child.
    pub kid: Kid,
    /// The branch it would become.
    pub key: BranchKey,
    /// Its azimuth around its parent, in radians.
    pub azimuth: f64,
    draws: KidDraws,
}
// …
pub fn buds(
    kids: &[Kid],
    key: BranchKey,
    last: f64,
    species: &Resolved,
) -> impl Iterator<Item = Bud> {
    let phyllo = species.form.phyllo;
    // A planar plant has no room to turn.
    let jitter = match phyllo {
        Phyllo::Planar => 0.0,
        _ => species.noise.jitter,
    };
    let keys = (0..).map(move |index| key.child(index));
    kids.iter()
        .zip(keys)
        .zip(azimuths(roll(phyllo, last, key), species.form.kids))
        .zip(kid_draws(key))
        .map(move |(((&kid, key), around), draws)| Bud {
            kid,
            key,
            azimuth: around + (draws.azimuth * jitter).to_radians(),
            draws,
        })
}
```

Two of the four sequences never end, and that's fine: `zip` stops at the shortest.

Dead buds are still in there. Each one answers for itself:

**`crates/flora-core/src/growth/fork.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch27/crates/flora-core/src/growth/fork.rs))

```rust
    pub fn dies(&self, generation: u32, species: &Resolved) -> bool {
        let youth = f64::from(generation) / f64::from(species.form.depth);
        let share = match self.kid.leads {
            true => LEADER_DEATH,
            false => 1.0,
        };
        self.draws.death < species.noise.death * portable::pow(youth, DEATH_RISE) * share
    }
```

With the defaults, `death` is 0.3 and `depth` is 8. A side bud at the first fork dies
1.3% of the time, and one at the last fork 30%. `LEADER_DEATH` is 0.35, so a leader gets off with about
a third of that. Losing a twig is normal; losing the top of the trunk is a different plant.

The dead are filtered out after the zips, so a survivor keeps its own key, azimuth and draws whatever
happened to its siblings. In `growth/mod.rs`, that filter is a line in `shoots_from`.

> **Review lesson: take a tuple apart once, into a struct**
>
> Three `zip`s make a tuple in a tuple in a tuple. Each step that wanted a piece had to unpack it
> again, and each helper got the pieces as loose arguments.
>
> **Before:** **`crates/flora-core/src/growth/mod.rs`** at `part5-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-impl/crates/flora-core/src/growth/mod.rs))
>
> ```rust
>         self.kids
>             .iter()
>             .zip(around)
>             .zip(kid_draws(shoot.key))
>             .zip(0..)
>             .filter(move |_| self.forks(shoot))
>             .filter(move |&(((kid, _), draws), _)| !self.dies(kid, generation, draws))
>             .map(move |(((kid, around), draws), index)| {
>                 let azimuth = around + self.azimuth_jitter(draws);
>                 // …
>             })
> ```
>
> **After:** **`crates/flora-core/src/growth/mod.rs`** at `part5-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-simplify/crates/flora-core/src/growth/mod.rs))
>
> ```rust
>         let kids: &[Kid] = match self.forks(shoot) {
>             true => &self.kids,
>             false => &[],
>         };
>         buds(kids, shoot.key, shoot.azimuth, self.species)
>             .filter(move |bud| !bud.dies(generation, self.species))
>             .map(move |bud| self.sprout(bud, shoot, id, end))
> ```
>
> `buds` does the zipping and ends in a named value. After that, the pipeline reads as what happens to a
> bud: it dies, or it sprouts. And the helpers that shared a loose `draws` are methods on the thing the
> draws belong to.

The `match` on top replaces a `filter` that ignored its item, a hint
[you've met](ch26-world-rules.md#one-file-one-plant). Why not return an empty iterator for a tip? Because
`impl Iterator` hides a type, but it's still one type. `std::iter::empty()` in one arm and a pipeline in
the other is E0308, `` `match` arms have incompatible types ``. Two slices of `Kid` are the same type, even
when one is empty. So the choice moves to the input, and one pipeline serves both.

## Aiming a child

Turning those angles into a direction takes a rotation:

**`crates/flora-core/src/maths/vector.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch27/crates/flora-core/src/maths/vector.rs))

```rust
    pub fn rotated(self, axis: Vec3, angle: f64) -> Vec3 {
        let (sin, cos) = (portable::sin(angle), portable::cos(angle));
        self * cos + axis.cross(self) * sin + axis * (axis.dot(self) * (1.0 - cos))
    }
```

> **Geometry: rotating around an axis**
>
> Open an umbrella and spin the handle. The handle is the axis. Each rib has a part that runs along the
> handle and a part that sticks out from it. Spinning leaves the first part alone, and sends the second
> round in a circle.
>
> To go round a circle you need two directions at right angles: where you start, and where you'd be a
> quarter turn later. The quarter turn is the [cross product](ch26-world-rules.md#a-direction-with-a-side),
> `axis × v`. Mix the two with `cos` and `sin`, as for any circle. `v · cos` shrinks the part along the
> axis too, so the last term puts back what was lost:
>
> ```text
> v·cos + (axis × v)·sin + axis·(dot(axis, v)·(1 − cos))
> ```
>
> That's the last line of `rotated`, with `v` for `self`.
>
> *Read more:* [Rodrigues' rotation formula](https://en.wikipedia.org/wiki/Rodrigues%27_rotation_formula)

Aiming a bud is four of those:

**`crates/flora-core/src/growth/fork.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch27/crates/flora-core/src/growth/fork.rs))

```rust
    pub fn aimed(&self, end: Frame, species: &Resolved) -> Frame {
        let jitter = match self.kid.leads {
            true => species.noise.jitter * LEADER_JITTER,
            false => species.noise.jitter,
        };
        let angle = (self.kid.lean * species.form.angle + self.draws.angle * jitter).to_radians();
        let curled = end
            .tangent
            .rotated(end.normal, species.form.curl.to_radians());
        let hinge = end.normal.rotated(curled, self.azimuth);
        let tangent = curled
            .rotated(hinge, angle)
            .normalized()
            .expect("a turned unit vector keeps its length");
        Frame::along(tangent, end.normal.rotated(hinge, angle))
    }
```

Hold up a pencil. `form.curl` tips it over a little, the same way for every child of the fork. Lay a
hinge across it, and turn that hinge around the pencil to the child's azimuth. Then swing the pencil
open on the hinge by the fork angle.

Everything here starts from `end`, the parent's own frame. No line says "up", so a fork on a hanging
limb is the same fork as one on the trunk. The normal swings on the hinge along with the tangent, which
keeps the two square, and `Frame::along` only has
[rounding to clean up](ch26-world-rules.md#keeping-it-square).

There's an `expect` again, where the world rules had an `unwrap_or(tangent)`. Forces can cancel a
direction. A rotation can't.

## A tube per branch

Now the tree can be drawn. [Chapter 11's tube](ch11-six-sides.md#the-tube) stood upright from the
ground. This one takes a ring per joint, and goes wherever the joints go:

**`crates/flora-core/src/mesh/shapes.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch27/crates/flora-core/src/mesh/shapes.rs))

```rust
fn outward(frame: Frame) -> [Vec3; SIDES] {
    AROUND.map(|corner| frame.binormal() * corner.x + frame.normal * corner.z)
}
// …
pub fn sweep(rings: impl IntoIterator<Item = (Joint, f64)>, part: Part) -> Mesh {
    let (positions, normals): (Vec<_>, Vec<_>) = rings
        .into_iter()
        .flat_map(|(joint, radius)| {
            outward(joint.frame).map(|out| ((joint.position + out * radius).to_f32(), out.to_f32()))
        })
        .unzip();
    let ring = |index: usize| vertex_index(index * SIDES);
    let gaps = (positions.len() / SIDES).saturating_sub(1);
    Mesh {
        parts: vec![part; positions.len()],
        positions,
        normals,
        indices: (0..gaps * SIDES)
            .flat_map(|face| quad(ring(face / SIDES), ring(face / SIDES + 1), face % SIDES))
            .collect(),
    }
}
```

The table of six corners hasn't changed, but `outward` reads its x as "along the binormal" and its z as
"along the normal", so the flat hexagon tilts with the branch.

The rings come from the node, each with its radius:

**`crates/flora-core/src/mesh/tree.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch27/crates/flora-core/src/mesh/tree.rs))

```rust
fn tube(node: &Node, overlap: f64) -> Mesh {
    let last = node.steps();
    let narrowing = (node.end_radius - node.start_radius) / last as f64;
    let rings = node.joints.iter().enumerate().map(|(step, &joint)| {
        let radius = node.start_radius + narrowing * step as f64;
        let reach = match step {
            0 if node.parent.is_some() => -overlap,
            step if step == last => overlap,
            _ => 0.0,
        };
        (past(joint, reach * radius), radius)
    });
    sweep(rings, Part::Stem)
}
```

`past` moves a joint along its own tangent. So the first ring is pulled back a little and the last one
pushed on, except where the trunk stands on the ground.

> **Review lesson: before you make a part optional, list what it was doing**
>
> The ball on a branch's end did two jobs: it closed the tip, and it filled the notch where a bent axis
> opens up. With `wood.domes` off, which is the default, it was left out and nobody took over. Tips were
> open pipes, and forks had gaps.
>
> **Before:** **`crates/flora-core/src/mesh/tree.rs`** at `part5-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-simplify/crates/flora-core/src/mesh/tree.rs))
>
> ```rust
>     let tubes = tree.nodes.iter().map(tube);
>     let domes = tree.nodes.iter().filter(|_| resolved.wood.domes).map(dome);
>     Mesh::concat(tubes.chain(domes))
> ```
>
> **After:** **`crates/flora-core/src/mesh/tree.rs`** at `part5-review` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-review/crates/flora-core/src/mesh/tree.rs))
>
> ```rust
>     let (overlap, end): (f64, fn(&Node) -> Mesh) = match resolved.wood.domes {
>         true => (0.0, dome),
>         false => (OVERLAP, flat_end),
>     };
>     let tubes = tree.nodes.iter().map(|node| tube(node, overlap));
>     Mesh::concat(tubes.chain(tree.nodes.iter().map(end)))
> ```
>
> Both kinds of wood now answer both questions, side by side in one `match`: how far the tubes overlap,
> and what closes an end. The answers are plain values, a number and a function, so the pipeline below
> is the same for either.

`OVERLAP` is 0.45 of the radius. Two equal tubes that meet at a bend need `tan(bend / 2)` of it to close
the outside, so this covers bends up to about 48°.

`generate` is now `tree::of_tree(&grow(resolved), resolved)`, behind
[the signature it had](ch16-one-generator.md#one-door-in-the-core) when all it could make was a
sunflower. `sampler`, C and the client call it as before, and get trees.

## Running it

To see the phyllotaxis you want a stem with one branch per fork and nothing else. Keep the side branches
thin and `minR` high, and they never fork:

```console
$ cat golden.json
{
  "class": "experimental",
  "form": { "depth": 6, "angle": 60, "deflect": 0, "radSide": 0.3, "baseR": 2, "minR": 1, "phyllo": "golden" },
  "world": { "gravity": 0, "light": 0 },
  "noise": { "jitter": 0, "death": 0, "lenNoise": 0, "wobble": 0 }
}
$ for phyllo in decussate planar random; do sed "s/golden/$phyllo/" golden.json > $phyllo.json; done
```

The flat caps come last in the file, one per branch, six corners each. The trunk's is first, then a
leader and a side branch for each of the six forks. Average every second cap, and you have the tip of
each side branch. Seen from above, its direction is the azimuth, counted from −x, where azimuth 0 leans:

```console
$ azimuths() {
    grep '^v ' $1.obj | tail -n 72 |
      awk '{ x += $2; z += $4 }
        NR % 12 == 0 { printf "%.1f ", (atan2(z, -x) * 57.29578 + 360) % 360 }
        NR % 6 == 0 { x = z = 0 }
        END { print "" }'
  }
$ for phyllo in golden decussate planar random; do
    cargo run -q --bin sampler -- $phyllo.json > /dev/null
    azimuths $phyllo
  done
wrote golden.obj: 456 vertices, 652 triangles
137.5 275.0 52.5 190.0 327.5 105.0 
wrote decussate.obj: 456 vertices, 652 triangles
90.0 180.0 270.0 0.0 90.0 180.0 
wrote planar.obj: 456 vertices, 652 triangles
0.0 0.0 0.0 0.0 0.0 0.0 
wrote random.obj: 456 vertices, 652 triangles
23.7 156.7 333.9 217.9 324.8 92.9 
```

Decussate is back above its first branch at the fifth fork. Planar never leaves its side. Random puts
its third and fifth branches 9° apart. Golden has gone more than twice round, and no two of its branches
are closer than 32°.

That's a plant in a field of its own, with light all the way down. In a forest the low branches would
be in the shade, and they wouldn't last.

---

Next: [Chapter 28, Self-pruning stubs](ch28-self-pruning-stubs.md) · [Contents](../TOC.md)
