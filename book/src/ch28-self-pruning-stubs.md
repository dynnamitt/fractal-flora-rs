# Self-pruning stubs

*Code at [`ch28`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch28). · [Contents](../TOC.md)*

A pine in a field keeps its branches down to the grass. A pine in a forest is a bare pole with a tuft on
top. It's the same species. The difference is the neighbours: they shade its lower branches, and a
branch that can't pay for itself in sugar dies. The wood rots off, and a short stub stays in the trunk.
Foresters call it self-pruning.

A species asks for it with `world.prune`, from 0 to 0.9: the share of the tree's height that lies in
the shade. A side branch that starts below that becomes a stub. And there's the problem. Growth starts
at the ground, so the first fork has to know how tall the tree will be.

You could grow the whole tree, measure it, and then cut. But taking branches out of
[the arena](ch24-an-index-arena.md#the-tree) shifts every id behind them, and you'd have grown most of the
tree for nothing. The wild pine among the test species keeps 1,483 branches. Without shade it has
10,475.

So growth guesses the height, and a shaded branch never grows in the first place.

"Done" meant that three plants of that wild pine have the right number of stubs:

```rust
assert_eq!([7, 11, 23].map(|seed| stubs(&wild_pine(seed))), [31, 7, 6]);
```

## A height before there's a tree

The leader carries the axis on, and each leader is `form.lenLead` times as long as the one before it. Add
those lengths up, and you have roughly the height:

**`crates/flora-core/src/growth/prune.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch28/crates/flora-core/src/growth/prune.rs))

```rust
/// The height a tree will reach, guessed before it grows: its leader's lengths added up.
///
/// - `form`: the species' form.
///
/// Returns the height in centimetres; bends and noise make the real one differ.
pub fn estimated_height(form: &Form) -> f64 {
    std::iter::successors(Some(form.trunk_len), |length| Some(length * form.len_lead))
        .take(form.depth as usize + 1)
        .sum()
}

/// The height the shade reaches: `world.prune` of the tree's estimated height.
///
/// - `resolved`: the species.
///
/// Returns the height in centimetres, or `None` for a species that isn't pruned.
pub fn shade_height(resolved: &Resolved) -> Option<f64> {
    let prune = resolved.world.prune;
    (prune > 0.0).then(|| prune * estimated_height(&resolved.form))
}
```

`successors` takes a first value and a closure that makes the next value from the last. This one never
returns `None`, so the sequence never ends, and `take` cuts it off. The `+ 1` is the trunk: `depth`
counts generations of forks, and the trunk is generation 0.

There's a formula for a sum like this, and it divides by `1 - lenLead`. But `lenLead` may be 1, for a
leader that never gets shorter, and then the formula needs a special case. The sum doesn't. It's at most
13 additions, once per plant.

The guess reads only the form, so every plant of a species gets the same shade, whatever its seed. For the wild
pine it's 92.5 cm. With seed 7 the axis really ends at 88.4, which is close enough for shade.

## No shade isn't shade at zero

`shade_height` returns an `Option`. The same generator in JavaScript uses a number, and lets zero mean
"not pruned":

**`src/core/tree.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/tree.js))

```js
const Hest=P.lenLead>=0.999?P.trunkLen*(D+1):P.trunkLen*(1-Math.pow(P.lenLead,D+1))/(1-P.lenLead),h0=(P.prune||0)*Hest;
// …
const stub=!k.lead&&h0>0&&p[1]<h0*(0.85+0.3*mulberry(hk(q.key,c+1)^0x5ab1e)());
```

(That's the formula too, special case and all.) Leave out the `h0>0`, and a side branch on a limb that
droops below the ground is shaded in a tree without shade. Whoever uses `h0` has to remember that.

In Rust the question is settled once, where the height is made. An `Option<f64>` isn't a number, so you
can't compare a height with it until you've said what happens to the `None`.

[`grow`](ch24-an-index-arena.md#a-queue-that-grows-while-you-walk-it) calls `shade_height` before its
loop, and keeps the answer in `Habit`, beside the `Kid` table. Like the table, it's the same for every
fork.

## A ragged edge

A hard limit would look like somebody had been round with a saw and a spirit level. So each side branch
meets the edge of the shade at a height of its own:

**`crates/flora-core/src/growth/prune.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch28/crates/flora-core/src/growth/prune.rs))

```rust
/// The shade's edge is ragged: each side branch meets it somewhere between this share of its
/// height and [`EDGE_SPREAD`] more.
const EDGE_LOWEST: f64 = 0.85;
/// See [`EDGE_LOWEST`].
const EDGE_SPREAD: f64 = 0.3;
// …
/// Whether a side branch starts in the shade.
///
/// - `height`: how high it starts.
/// - `shade`: the height the shade reaches.
/// - `key`: the side branch, whose own stream says how far up the shade reaches just there. No
///   other draw moves, so pruning never reshuffles the branches it spares.
pub fn is_shaded(height: f64, shade: f64, key: BranchKey) -> bool {
    height < shade * (EDGE_LOWEST + EDGE_SPREAD * key.draw(Stream::Stub))
}
```

The wild pine has `prune` at 0.55, so its shade reaches 50.9 cm, give or take 15%. Everything under 43.3 is
always shaded, and everything over 58.5 never is. Its third fork is at 45.6, in between. With seed 7,
one of the two side branches there is a stub, and the other is alive.

[`key.draw`](ch27-relative-rules.md#which-way-round) takes the first number of a stream. This one is
`Stub`, with [a salt](ch22-one-stream-per-branch.md#a-key-is-a-path) of its own, `0x5ab1e`. Squint, and it says "sable".

The key is the side branch's, not its parent's, so
[asking costs the siblings nothing](ch22-one-stream-per-branch.md#new-randomness-new-stream). Neither does
not asking: the code is free to skip the question for a leader, or for a species without shade.

## A stub is a shoot with a short future

All that's left is to ask, at the moment a living bud turns into a shoot:

**`crates/flora-core/src/growth/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch28/crates/flora-core/src/growth/mod.rs))

```rust
    /// The shoot a living bud becomes: a stub if it starts in the shade.
    fn sprout(&self, bud: Bud, parent: Shoot, id: NodeId, end: Joint) -> Shoot {
        let length = parent.length * bud.kid.length_ratio * bud.stretch(self.species);
        let radius = self.fork_radius(parent) * bud.kid.radius_ratio;
        let shaded = |shade| is_shaded(end.position.y, shade, bud.key);
        let stub = !bud.kid.leads && self.shade.is_some_and(shaded);
        Shoot {
            parent: Some(id),
            key: bud.key,
            generation: parent.generation + 1,
            start: Joint {
                position: end.position,
                frame: bud.aimed(end.frame, self.species),
            },
            length: match stub {
                true => length.min(radius * STUB_LENGTH_PER_RADIUS),
                false => length,
            },
            radius,
            azimuth: bud.azimuth,
            stub,
        }
    }
```

The line with `let stub` is the whole rule. A leader is never a stub, or a pruned tree would stop at its
first fork. And `is_some_and` is where the `None` gets its answer: no shade, no stub.

`end` is the parent's last joint, where the new branch starts. So what counts is where a branch
is attached, not where its tip gets to. And it counts for any side branch, not only those on the main
stem. Of the 31 stubs at seed 7, five sit on the stem. The rest are twigs at the bottom of the crown, on
living limbs low enough for the ragged edge to reach.

What does being a stub change? Three things:

- **It's short.** At most 2.5 times its own radius where it starts (`STUB_LENGTH_PER_RADIUS`). The lowest
  side branches of the pine start with a radius of 1.5 cm, so 3.75 cm is what's left of one that would
  have been 10 cm long. The `min` is for a twig that was shorter to begin with: dying shouldn't make it
  longer.
- **It ends in a point, more or less.** It keeps 0.55 of its radius to its end (`STUB_END`), whatever the taper.
  That's the first row of the `match` in
  [`end_radius`](ch25-the-kids-table-and-leonardos-rule.md#where-the-wood-goes).
- **It never forks.** That's the `!shoot.stub` in
  [`forks`](ch25-the-kids-table-and-leonardos-rule.md#a-floor-under-the-leader). Everything that
  would have grown from it is gone too, and no code had to remove it.

The radius at its start isn't on the list. The living branch got its share of the wood by
Leonardo's rule, and so does the stub. A leader gains nothing from a neighbour's death.

That's also the difference from a bud that dies. A
[dead bud](ch27-relative-rules.md#a-child-before-it-grows) was never a branch, and leaves nothing. A
stub was one once, so it's a `Node` in the arena like any other, with joints and a parent, and the
mesh draws it with the same [`tube`](ch27-relative-rules.md#a-tube-per-branch) as the rest.

There's no pruning pass anywhere, then. `sprout` returns a finished `Shoot`, with `stub` already
decided, and nobody comes back later to change it.

## Who gets to call this

`prune.rs` marks two constants and three functions `pub`, and one file imports from it: `growth/mod.rs`.
[Chapter 10](ch10-a-mesh-is-a-few-arrays.md#three-floats-in-a-row) kept helpers out of the crate's API one
function at a time. For a whole file, the `mod` line does it.

> **Review lesson: make a module private, and the compiler can find its dead code**
>
> Only `growth` uses `prune`, but `pub mod` opened it to other crates. That kept the compiler quiet: a
> `pub` item nothing calls gets no warning, because a stranger might call it.
>
> **Before:** **`crates/flora-core/src/growth/mod.rs`** at `part5-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-impl/crates/flora-core/src/growth/mod.rs))
>
> ```rust
> pub mod bounds;
> pub mod fork;
> pub mod prune;
> pub mod rank;
> pub mod world;
> ```
>
> **After:** **`crates/flora-core/src/growth/mod.rs`** at `part5-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-simplify/crates/flora-core/src/growth/mod.rs))
>
> ```rust
> pub mod bounds;
> pub(crate) mod fork;
> mod prune;
> pub mod rank;
> pub mod world;
> ```
>
> Now every possible caller is in the crate, where the compiler can see it. When the last one goes, you'll
> hear about it: ``function `…` is never used``.

The items inside are still `pub`. That lets them out of `prune.rs`, and the private `mod` stops them at
`growth`. `estimated_height` doesn't even need that much, since only `shade_height`, in the same file,
calls it. But behind a private `mod`, a spare `pub` promises nothing to other crates.

`fork` gets the middle setting, because the
[advice](ch25-the-kids-table-and-leonardos-rule.md#advice-and-growth-share-the-rule) borrows `side_max`
from it.

## Running it

[Chapter 27](ch27-relative-rules.md#running-it)'s test stem is good for this too: a straight stem, six
forks, one thin side branch at each. This time there's a `seed`, and a `prune` to play with:

```console
$ cat shade.json
{
  "class": "experimental",
  "seed": 7,
  "form": { "depth": 6, "angle": 60, "deflect": 0, "radSide": 0.3, "baseR": 2, "minR": 1, "phyllo": "golden" },
  "world": { "gravity": 0, "light": 0, "prune": 0.0 },
  "noise": { "jitter": 0, "death": 0, "lenNoise": 0, "wobble": 0 }
}
```

As before, every second cap at the end of the file is the tip of a side branch. Measure how far each
one is from the stem, lowest first:

```console
$ reach() {
    grep '^v ' $1.obj | tail -n 72 |
      awk '{ x += $2 / 6; z += $4 / 6 }
        NR % 12 == 0 { printf "%.1f ", sqrt(x * x + z * z) }
        NR % 6 == 0 { x = z = 0 }
        END { print "" }'
  }
$ for prune in 0.0 0.3 0.5 0.75; do
    sed "s/0\.0/$prune/" shade.json > shade-$prune.json
    cargo run -q --bin sampler -- shade-$prune.json > /dev/null
    reach shade-$prune
  done
wrote shade-0.0.obj: 456 vertices, 652 triangles
8.8 7.2 6.0 4.9 4.1 3.4 
wrote shade-0.3.obj: 456 vertices, 652 triangles
1.4 7.2 6.0 4.9 4.1 3.4 
wrote shade-0.5.obj: 456 vertices, 652 triangles
1.4 1.4 6.0 4.9 4.1 3.4 
wrote shade-0.75.obj: 456 vertices, 652 triangles
1.4 1.4 1.3 4.9 4.1 3.4 
```

The shade climbs, and the branches go one by one. The ones above it don't move.

At 0.75 the edge runs from 42.5 to 57.6 cm. The fourth and fifth forks are at 48.7 and 55.9, so their
luck depends on the seed:

```console
$ for seed in 1 2 5; do
    sed "s/: 7/: $seed/" shade-0.75.json > seed-$seed.json
    cargo run -q --bin sampler -- seed-$seed.json > /dev/null
    reach seed-$seed
  done
wrote seed-1.obj: 456 vertices, 652 triangles
1.4 1.4 1.3 4.9 1.2 3.4 
wrote seed-2.obj: 456 vertices, 652 triangles
1.4 1.4 1.3 4.9 4.1 3.4 
wrote seed-5.obj: 456 vertices, 652 triangles
1.4 1.4 1.3 1.2 1.2 3.4 
```

With seed 1 the fifth branch dies and the fourth, right below it, lives. That's the ragged edge.

Now the wild pine, with all its noise. Grow it in the forest and out in the open, and look for corners
that only the forest one has:

```console
$ cp crates/flora-core/tests/species/wildpine.json forest.json
$ sed 's/"prune": 0.55/"prune": 0/' forest.json > open.json
$ for pine in open forest; do cargo run -q --bin sampler -- $pine.json > /dev/null; done
wrote open.obj: 205758 vertices, 202016 triangles
wrote forest.obj: 28002 vertices, 26344 triangles
$ corners() { grep '^v ' $1.obj | sort; }
$ comm -23 <(corners forest) <(corners open) | wc -l
546
```

Six sevenths of the mesh is gone. Of the 28,002 corners that are left, 27,456 are in the other tree too,
to the last digit. The 546 new ones all belong to stubs. Jitter, wobble, bud death: no branch that was
spared noticed a thing.

So there's dead wood among the living now, and thick limbs among thin twigs. To tell them apart, a
branch has to know what it carries, and that's a question you answer from the tips down.

---

Next: [Chapter 29, Strahler order and shoot age](ch29-strahler-order-and-shoot-age.md) · [Contents](../TOC.md)
