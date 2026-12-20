# Golden trees

*Code at [`ch31`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch31). · [Contents](../TOC.md)*

Open `growth/fork.rs` and change `DEATH_RISE` from 1.5 to 1.6. It's the power that decides
[how fast bud death rises](ch27-relative-rules.md#a-child-before-it-grows) toward the tips. The crate compiles. All
130 unit tests in `src/` pass. And of the five
species this chapter watches, two now grow a different tree.

The unit tests aren't to blame. Each one checks a rule: a stub has no children, a fork keeps its parent's wood.
Those rules still hold. What no rule says is which tree you get when they've all had their turn, a few thousand
times over.

This chapter is one test file that looks at whole trees, in two ways. One asks if the tree is the *same* as
before. The other asks if it's *sound*, for trees nobody has looked at. "Done" for the first was this line:

```rust
insta::assert_debug_snapshot!(name, summary(&species(name)));
```

## Enough to notice, little enough to read

You've met snapshots: [Chapter 13](ch13-out-to-a-file.md#a-snapshot-of-a-whole-mesh) pinned the sunflower's `.obj`,
all 115 lines of it, and called the accepted copy the golden. Do the same to a grown tree and nobody will ever read
the file. The exact fractal is 75,648 vertices. When that snapshot fails, the diff is a wall of numbers, and you'll
accept it unread.

So a golden tree isn't the tree. It's a summary. (Golden as in testing, not as in
[the golden angle](ch27-relative-rules.md#which-way-round). The fractal's branches never turn by that.)

**`crates/flora-core/tests/golden_trees.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch31/crates/flora-core/tests/golden_trees.rs))

```rust
/// The species pinned by a snapshot.
const GOLDEN: [&str; 5] = ["pine", "white", "maple", "noisy", "fractal"];
// …
/// What a snapshot pins of a tree: enough that any change to growth shows, little enough to read.
#[derive(Debug)]
#[allow(dead_code, reason = "read through Debug, by the snapshot")]
struct Summary {
    branches_per_generation: Vec<usize>,
    steps: usize,
    stubs: usize,
    trunk_order: u32,
    youngest_shoots: usize,
    bounds: Bounds,
    last_branch_ends: Joint,
    vertices: usize,
    triangles: usize,
}
// …
fn summary(resolved: &Resolved) -> Summary {
    let (tree, mesh) = grown(resolved);
    let in_generation = |g| tree.nodes.iter().filter(|n| n.generation == g).count();
    let ranks = tree.ranks();
    Summary {
        branches_per_generation: (0..=resolved.form.depth).map(in_generation).collect(),
        steps: tree.nodes.iter().map(Node::steps).sum(),
        stubs: tree.nodes.iter().filter(|node| node.stub).count(),
        trunk_order: ranks[0].order,
        youngest_shoots: ranks.iter().filter(|r| r.shoot_age == Some(0)).count(),
        bounds: tree.bounds(),
        last_branch_ends: tree.nodes[tree.nodes.len() - 1].end(),
        vertices: mesh.positions.len(),
        triangles: mesh.triangle_count(),
    }
}
```

It reads like the contents of this part: generations, stubs, Strahler order, the box, most of them one small
pipeline over the arena. `last_branch_ends` is the far end of one of the longest chains of steps, so an error
anywhere along the way has had time to grow.

`assert_debug_snapshot!` prints the value with `{:#?}`, so `Summary` derives `Debug` and needs no formatting code.
It also explains the `allow`. No code reads these fields, and the compiler doesn't count a derived `Debug` as reading.
[Chapter 1](ch01-a-workspace-and-one-binary.md#testing-a-binary-from-the-outside) warned you about silencing that lint
to keep code for later. Here the warning really is wrong, and `reason` says why to the next person who wonders.

An `f64` prints as [the shortest decimal that reads back exactly](ch23-platform-maths.md#bits-written-down-once), so
the snapshot pins every last bit.

## Reading one

A golden says what the tree *was*, not that it was right. Somebody has to look before it's accepted, and `fractal` is
the one you can check with a pencil. It has no noise, no gravity and no light:

**`crates/flora-core/tests/snapshots/golden_trees__fractal.snap`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch31/crates/flora-core/tests/snapshots/golden_trees__fractal.snap))

```text
    trunk_order: 12,
    youngest_shoots: 2048,
    bounds: Bounds {
        low: Vec3 {
            x: -60.151006039003306,
            y: 0.0,
            z: 0.0,
        },
        high: Vec3 {
            x: 60.151006039003306,
            y: 89.35545371590423,
            z: 0.0,
        },
    },
    // …
            tangent: Vec3 {
                x: 0.5000000000000009,
                y: 0.8660254037844382,
                z: 0.0,
            },
```

Its left side mirrors its right to the last digit. It's flat, as a planar plant should be. Its last branch is a side
branch of a side branch all the way back to the trunk: eleven turns of 30°, 330° in all, and so 30° short of
upright. The sine of 30° is 0.5, plus the dust that eleven rotations leave behind.

### Reading a change

After that you read differences. Here's the edit from the top of the chapter, in the first lines of `insta`'s diff:

```console
    6     6 │         25,
    7       │-        67,
    8       │-        162,
    9       │-        387,
          7 │+        69,
          8 │+        168,
          9 │+        400,
   10    10 │     ],
   11       │-    steps: 1526,
         11 │+    steps: 1572,
```

That's `white`, the white pine. (The test stops at the first species that differs. The other one is `noisy`.) Youth is
a number from 0 to 1, and a higher power makes it smaller, so fewer buds die. At the very tips youth is 1, and no power
changes that. So the 13 extra branches of the last generation all have a parent that wasn't there before. Is that what
you meant by the edit? With a summary this short, you can tell.

`pine` and `maple` didn't move a digit. Their chances changed too, but no bud of theirs had a draw in the gap between
the old chance and the new one. One golden can miss a change like that, so there are five.

Here's a diff from the mesh. When [every branch got a closed end](ch27-relative-rules.md#a-tube-per-branch), the
fractal's snapshot changed like this:

```diff
-    vertices: 51078,
-    triangles: 53016,
+    vertices: 75648,
+    triangles: 69396,
```

Every line about the tree stayed put, so you know that growth wasn't touched. The difference is 24,570 vertices and
16,380 triangles, or 6 and 4 for each of 4,095 branches: one flat cap apiece.

Look at the minus lines again, though. The golden had pinned a mesh full of open pipes, and would have defended it for
years. The same change closed the gaps at the forks, and no line here shows it. Set `OVERLAP` in `mesh/tree.rs` to 0,
and all five goldens still match. They count vertices, and don't know where they are.

### The last digit

[Chapter 23](ch23-platform-maths.md#what-it-catches) claimed that golden trees grown with std's maths would pass on one
machine and fail on the next. Now you can try it. Point `portable` at std on a Linux machine with glibc 2.44, and only
the fractal still matches. The pine differs in one number:

```diff
-            z: 24.29198826638276,
+            z: 24.291988266382763,
```

No branch came or went in any of the four, this time. But the test would already be useless, red on somebody's laptop
for no fault of theirs. With the same bits everywhere, a golden needs no tolerance to argue over.

## Sound, whatever the seed

Five goldens are five trees. A species has four billion seeds, and
[a different plant in each](ch26-world-rules.md#one-file-one-plant). You can't read them all, and you can't say what they
should look like. You can say what must be true of every one of them:

**`crates/flora-core/tests/golden_trees.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch31/crates/flora-core/tests/golden_trees.rs))

```rust
/// Whether a joint is a real point with a square frame.
fn is_sound(Joint { position, frame }: &Joint) -> bool {
    let unit = |length: f64| (length - 1.0).abs() < TOLERANCE;
    position.length().is_finite()
        && unit(frame.tangent.length())
        && unit(frame.normal.length())
        && frame.tangent.dot(frame.normal).abs() < TOLERANCE
}
// …
/// Checks what holds for every tree of every species.
fn assert_sound(resolved: &Resolved, label: &str) {
    let (tree, mesh) = grown(resolved);
    assert!((1..=MAX_NODES).contains(&tree.nodes.len()), "{label}");
    tree.nodes.iter().for_each(|node| {
        assert!(node.joints.iter().all(is_sound), "{label}: {node:?}");
        assert!(node.length > 0.0, "{label}: {node:?}");
        assert!(
            0.0 < node.end_radius && node.end_radius <= node.start_radius,
            "{label}: {node:?}"
        );
        let parent = node.parent.map(|id| &tree[id]);
        assert!(
            parent.is_none_or(|parent| node.start_radius <= parent.start_radius
                && node.generation == parent.generation + 1
                && node.joints[0].position == parent.end().position),
            "{label}: {node:?}"
        );
    });
    assert!(is_drawable(&mesh), "{label}");
}
```

A frame is [square](ch26-world-rules.md#keeping-it-square) when its two arrows have length 1 and stand at right angles.
A branch has some length, gets no thicker toward its end, and starts exactly where its parent stops. `is_none_or` is how
the trunk gets out of the last one: no parent, or a parent for which this holds. (`is_drawable` asks the same kind of
questions of the mesh: real points, unit normals, and no index past the last vertex.)

Every check says what must be true, never what mustn't. That's for
[`NaN`](ch25-the-kids-table-and-leonardos-rule.md#a-floor-under-the-leader), which is never less or more than anything:
`0.0 < NaN` fails the test, while a check that panics on `end_radius <= 0.0` would wave it through.

Then you run it over everything you have:

**`crates/flora-core/tests/golden_trees.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch31/crates/flora-core/tests/golden_trees.rs))

```rust
#[test]
fn every_species_is_sound_from_every_seed() {
    let names: Vec<String> = fs::read_dir(SPECIES_DIR)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| path.file_stem().unwrap().to_str().unwrap().to_owned())
        .collect();
    assert!(!names.is_empty());
    names.iter().for_each(|name| {
        let species = species(name);
        (0..SEEDS).for_each(|seed| {
            let seeded = Resolved {
                seed,
                ..species.clone()
            };
            assert_sound(&seeded, &format!("{name} from seed {seed}"));
        });
    });
}
```

That's 11 species with 32 seeds each: 352 trees and some 380,000 branches, in about three seconds without optimisation. Drop
a new species in the folder, and it's in the sweep.

This is [property testing](https://github.com/Webstep/bonsai-gen-rs/blob/main/docs/rust-patterns.md#8-sweeping-seeds-as-a-property-test)
without the crate. A library like `proptest` invents random inputs, and shrinks a failing one until you can read it.
Here the input is small already. If `chimera from seed 19` fails, that label is the whole bug
report: write `"seed": 19` in the file, and `sampler` draws you the broken plant.

## The corners

The sweep has a blind spot, and it isn't the seeds. Try another edit that looks harmless. A child's length is stretched by
`exp(draw × lenNoise)`. For small numbers `exp(x)` is close to `1 + x`, which is cheaper, so write that instead.

The goldens fail, and they should: you changed how lengths are made. The numbers are a few per cent off, so you
accept them. The sweep passes, all 352 trees.

It always will. A draw is [never past ±3](ch26-world-rules.md#a-path-is-a-scan), so `1 + x` only drops below zero
when `lenNoise` is over a third. The most any file in the folder asks for is 0.18. No seed can find this one, because
the species never go there. The format lets you, though, all the way to 0.5.

So the third test leaves the species files alone and goes to the ends of every range:

**`crates/flora-core/tests/golden_trees.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch31/crates/flora-core/tests/golden_trees.rs))

```rust
#[test]
fn the_ends_of_every_hard_range_are_sound() {
    let shrub = Species::new(Class::Shrub);
    let ranges: Vec<(&str, f64, f64)> = [
        Form::HARD_RANGES,
        World::HARD_RANGES,
        Noise::HARD_RANGES,
        Leaves::HARD_RANGES,
        &[SEED_RANGE],
    ]
    .concat();
    ranges
        .iter()
        .flat_map(|&(path, low, high)| [(path, low), (path, high)])
        .for_each(|(path, value)| {
            let species = shrub.with_number(path, value).unwrap();
            assert_sound(species.resolved(), &format!("{path} = {value}"));
        });
    // All of them at once, too: every field at its low end, then every field at its high end.
    [0, 1].iter().for_each(|&end| {
        let extreme = ranges
            .iter()
            .try_fold(shrub.clone(), |species, &(path, low, high)| {
                species.with_number(path, [low, high][end])
            })
            .unwrap();
        assert_sound(extreme.resolved(), ["all lowest", "all highest"][end]);
    });
}
```

With the `1 + x` edit in place, it finds a branch of negative length, growing backwards:

```console
noise.lenNoise = 0.5: Node { parent: Some(NodeId(2)), generation: 2, length: -0.033759837369162465, …
```

[`with_number`](ch14-one-field-at-a-time.md#setting-a-number) returns a new `Species` and leaves the old one as it was, and both halves
of the test lean on that. The first starts from the same `shrub` 42 times, and no case can spoil the
next. The second is [the fold that stacked the layers](ch07-layers.md#folding-the-layers), with 21 fields for layers.

"All highest" isn't the wildest plant you can ask for. It has 16 branches. `world.prune` is at its high end
too, so shade turns every side branch into a stub. So is `form.minR`, and a branch that ends under a centimetre in
radius doesn't fork. Put those two at their low ends, and the same plant runs into the cap of 24,000.

The ranges aren't typed into the test. They come from the lines that declare the fields, which is
[Chapter 21's rule](ch21-mulberry32-and-hash-pair.md#draws-you-can-check-exactly) with more at stake: a wrong number in a copied table might be
noticed, but a missing row wouldn't. The field would go untested, and the test would stay green. The lists cost one more
item in [the `fields!` macro](ch03-say-each-field-once.md#what-the-macro-writes):

**`crates/flora-core/src/species/fields.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch31/crates/flora-core/src/species/fields.rs))

```rust
            /// Every number field: its path, and the ends of its hard range.
            pub const HARD_RANGES: &'static [(&'static str, f64, f64)] =
                &[$($((concat!($module, ".", $json), $lo as f64, $hi as f64),)?)+];
```

The inner `$( … )?` writes a row only for a field with a range. `phyllo` has none, so it leaves nothing behind, not
even a comma.

> **Review lesson: a failing case should say which case it is**
>
> Both ends went through one loop with one label. "Every field at one end" doesn't say which end, so a failure sent
> you off to find out. Picking the end took two closures and a spelled-out function type.
>
> **Before:** **`crates/flora-core/tests/golden_trees.rs`** at `part5-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-impl/crates/flora-core/tests/golden_trees.rs))
>
> ```rust
>     [|low, _| low, |_, high| high]
>         .iter()
>         .for_each(|end: &fn(f64, f64) -> f64| {
>             // …
>                     species.with_number(path, end(low, high))
>             // …
>             assert_sound(extreme.resolved(), "every field at one end");
>         });
> ```
>
> **After:** **`crates/flora-core/tests/golden_trees.rs`** at `part5-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-simplify/crates/flora-core/tests/golden_trees.rs))
>
> ```rust
>     [0, 1].iter().for_each(|&end| {
>         // …
>                 species.with_number(path, [low, high][end])
>         // …
>         assert_sound(extreme.resolved(), ["all lowest", "all highest"][end]);
>     });
> ```
>
> The end is now plain data, an index, so the same value picks the number and the name. A closure can only be
> called. It can't tell you what it's called.

## What they don't see

Flip the sign of `form.curl` in `aimed`, so that every plant curls the wrong way. All three tests pass.

They're right to, each on its own terms. A tree that curls the wrong way is perfectly sound. And none of the five goldens
curls at all, just as none is pruned: `stubs: 0`, five times. Curl would want a sixth golden, and `seeker.json`, which
curls by 20°, is sitting in the folder.

A golden pins what its species use, and a sweep knows what you thought to ask. Neither is proof, but they're cheap,
and they fail for different reasons.

## Running it

```console
$ cargo test -q -p flora-core --test golden_trees

running 3 tests
...
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.21s
```

`sampler` grows the same trees. Here's the golden pine, from its file and the default seed:

```console
$ cp crates/flora-core/tests/species/pine.json .
$ cargo run -q --bin sampler -- pine.json > /dev/null
wrote pine.obj: 7872 vertices, 8804 triangles
$ tail -3 crates/flora-core/tests/snapshots/golden_trees__pine.snap
    vertices: 7872,
    triangles: 8804,
}
```

Now three pines from the sweep, each with a seed put in at the top of the file:

```console
$ for seed in 1 2 3; do
>   sed "1s/{/{ \"seed\": $seed,/" pine.json > pine$seed.json
>   cargo run -q --bin sampler -- pine$seed.json > /dev/null
> done
wrote pine1.obj: 4212 vertices, 4704 triangles
wrote pine2.obj: 6132 vertices, 6944 triangles
wrote pine3.obj: 7092 vertices, 7984 triangles
```

Three plants nobody has ever looked at, and you know that every branch of them starts where its parent ends.

That's Part V. It began with one stem and a `Vec<Node>`, and it ends with a species file and a seed that grow the same
tree on every machine, and tests that speak up when they don't. The trees are still bare, though. That pine
has 147 shoots from this year, and not a needle on any of them.

---

Next: [Chapter 32, Needle fascicles](ch32-needle-fascicles.md) · [Contents](../TOC.md)
