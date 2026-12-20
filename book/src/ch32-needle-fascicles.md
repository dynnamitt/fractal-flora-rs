# Needle fascicles

*Code at [`ch32`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch32). · [Contents](../TOC.md)*

[The last chapter's pine](ch31-golden-trees.md#running-it) has 147 shoots from this year, and it looks
dead. Time for some needles.

Break a twig off a real pine and look closely. The needles don't sit one by one. They come in small
bundles, two or three or five together, and a botanist calls the bundle a fascicle. The bundles spiral
round the twig. This year's hug it and point forward, last year's stand out, and a few years down the
branch there are none left.

None of that is hard to say in code. What takes some care is the randomness. A shoot can have dozens of
needles, each one wants ten random numbers, and several functions place them. They all draw from the same
stream, so they have to take turns.

"Done" meant that a 9 cm shoot, with four bundles per centimetre and five needles in each, has what you'd
expect:

```rust
assert_eq!(cards.len(), 36 * 5);
```

## Which wood has needles

A needle here isn't geometry yet. It's a `Card`: the point it grows from, the point where it ends and a
width, plus its age and a few small facts for whoever draws it. [Chapter 33](ch33-leaves-and-buds.md) looks at cards properly. For
now, placing a needle means finding two points.

One function decides what a branch gets:

**`crates/flora-core/src/foliage/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch32/crates/flora-core/src/foliage/mod.rs))

```rust
fn cards_on(node: &Node, rank: Rank, species: &Resolved) -> Vec<Card> {
    // A dead stub has no age, nor has wood that carries only stubs: both are bare.
    let Some(year) = rank.shoot_age else {
        return Vec::new();
    };
    let (needles, leaves) = (species.foliage.needles(), species.foliage.leaves());
    let is_tip = year == 0;
    // One stream, passed on: the order here is the order of the draws.
    let mut draws = node.key.stream(Stream::Foliage);
    let needles_here = needles
        .filter(|needles| year < needles.years)
        .map(|needles| needles_on(node, year, needles, &mut draws));
    let buds_here = needles
        .filter(|needles| is_tip && needles.buds)
        .map(|needles| buds_on(node, needles, &mut draws));
    let leaves_here = leaves
        .filter(|_| is_tip)
        .map(|leaves| leaves_on(node, leaves, species.form.phyllo, &mut draws));
    [needles_here, buds_here, leaves_here]
        .into_iter()
        .flatten()
        .flatten()
        .collect()
}
```

`rank.shoot_age` is [Chapter 29's](ch29-strahler-order-and-shoot-age.md#years-since-it-was-a-shoot) count of
forks to the nearest living tip. A plant puts out one generation of shoots a year, so that count is also
the age of the shoot's needles. Wood with no living tip above it has no age, and is done on the first line.

The rest is one question asked three times. `foliage.needles()` is
[an `Option`](ch06-fields-that-depend-on-a-kind.md#asking-an-enum-questions): `None` if the species has no
needles. `filter` turns it into `None` if this wood is too old. `map` places them if there's anything left.

Compare the JavaScript:

**`src/core/tree.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/tree.js))

```js
if(nd.stub)continue;   /* dead stubs carry no foliage */
const r=mulberry(nd.key^0x3d1e5a);
if(P.foliage==='needles'||P.foliage==='mixed')needles:{
  const yr=nd.tage;if(yr>=P.needleYears)break needles;          /* older wood is bare: needles shed after a few years */
  // …
}
```

That's a labelled block, which JavaScript has and almost nobody uses. What follows pushes cards into a shared
array, and the only way not to push is not to be there. `cards_on` returns its cards instead, so "no needles"
needs no jump and no flag. It's a list with nothing in it.

At the end you have three `Option`s that may each hold a `Vec`. The first `flatten` drops the `None`s, as in
[Chapter 4](ch04-every-error-at-once.md#collect-then-decide), and the second unpacks the lists.

## One stream, lent three times

`Stream::Foliage` is [one of the five](ch22-one-stream-per-branch.md#a-stream-for-each-decision) a branch can
ask its key for. Growth used to throw that key away once a branch was finished. Now `Node` keeps it, as a
`pub(crate)` field, so whatever grows on a branch later can draw from where that branch is.

[A branch's path](ch26-world-rules.md#a-path-is-a-scan) had its stream to itself, so the closure that drew from
it could take it over with `move`. Here needles, buds and leaves need the same stream in turn. So `cards_on` owns
it, and each closure gets to borrow it: `&mut draws`
([RPL 4.2](https://doc.rust-lang.org/book/ch04-02-references-and-borrowing.html)).

Three closures that all hold a `&mut` to the same thing sounds like just what the borrow checker forbids. It's
fine because `Option::map` runs its closure on the spot. By the semicolon the needles are placed, the closure
is gone, and the stream is free again, a couple of hundred draws further on.

Put it off, and it isn't fine. `needles.into_iter()` gives you an iterator of zero or one item, with the same
`filter` and `map`, and you could chain the three and collect at the end. That reads just as well. But an
iterator's `map` does nothing until somebody pulls on it, so all three closures would be waiting with the stream
in their hands:

```console
error[E0499]: cannot borrow `draws` as mutable more than once at a time
```

It's a better complaint than it looks. If they could all wait, the order of the draws would depend on who got
pulled first, and the order of the draws *is* the plant. The comment in the code says so, and the compiler makes
it true: the three statements take their turns from top to bottom.

Sharing has a price. The [chimera](ch02-named-choices.md#every-value-where-something-needs-them) among the test species has needles, buds and leaves at every tip. Set
`"buds": false`, and its 32,536 needles stay where they are, because they've had their turn already. All 4,848
leaves move. The neighbours never notice, though: another branch is another key.

## Round the shoot

Now one shoot:

**`crates/flora-core/src/foliage/needles.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch32/crates/flora-core/src/foliage/needles.rs))

```rust
pub(super) fn needles_on(
    node: &Node,
    year: u32,
    needles: &Needles,
    draws: &mut Mulberry32,
) -> Vec<Card> {
    let bundles = (node.length * needles.density).round().max(1.0) as u32;
    let start = draws.draw() * TAU;
    (0..bundles)
        .flat_map(|index| {
            let along = (f64::from(index) + 0.5) / f64::from(bundles);
            let share = BARE_SHARE + (1.0 - BARE_SHARE) * along;
            let azimuth = start + f64::from(index) * GOLDEN_ANGLE;
            let bundle = bundle_at(node.at(share), share, azimuth, year, needles, draws);
            fan(&bundle, needles.fascicle, draws)
        })
        .collect()
}
```

`density` is in bundles per centimetre, and even the shortest shoot gets one. The bundles are spread evenly
over the outer nine tenths, half a step in from either end. `node.at(share)` walks that far along
the branch, bends and all, and returns the [`Joint`](ch26-world-rules.md#a-direction-with-a-side) there.

Each bundle turns on from the one before by [the golden angle](ch27-relative-rules.md#which-way-round), the same
constant that turns the forks. It does more good here: a shoot can have 30 bundles on about four centimetres, and
none of them ends up straight above another. `start` is random, so neighbouring twigs don't all begin on the same
side.

Nothing is counted up from bundle to bundle. Place and azimuth are worked out from `index`, so this is a plain
pipeline over a range, with one exception: the stream.

### Why `fan` returns a `Vec`

The closure changes something it borrowed, so it's an `FnMut`
([RPL 13.1](https://doc.rust-lang.org/book/ch13-01-closures.html)). `flat_map` takes those. And though `draws` is
a `&mut`, which isn't `Copy`, you can pass it to `bundle_at` and then again to `fan`. The compiler lends out a
shorter `&mut` for each call, and you have yours back when the call returns.

When the call returns, that is. `fan` collects its few needles into a `Vec`, only for `flat_map` to take it apart
again. Why not hand back `impl Iterator<Item = Card>`, [as `azimuths` does](ch27-relative-rules.md#a-type-you-cant-write),
and save an allocation? Because that iterator would still be holding the stream when the closure is over:

```console
error: captured variable cannot escape `FnMut` closure body
```

A closure that can be called again can't let its one `&mut` out of the house. `move` was
[the way out](ch23-platform-maths.md#bits-written-down-once) when an iterator could take its data along. There's no
taking this along, since the next bundle needs it. So `fan` takes all its draws before it returns, and a small
`Vec` per bundle is what that costs.

## Opening out

A bundle has a place. It still needs a direction, a length, and an answer to whether it's about to drop:

**`crates/flora-core/src/foliage/needles.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch32/crates/flora-core/src/foliage/needles.rs))

```rust
fn bundle_at(
    joint: Joint,
    share: f64,
    azimuth: f64,
    year: u32,
    needles: &Needles,
    draws: &mut Mulberry32,
) -> Bundle {
    let tangent = joint.frame.tangent;
    let out = Frame::along(tangent, Vec3::UP)
        .normal
        .rotated(tangent, azimuth);
    let age = f64::from(year);
    let toward_tip = share * share;
    let (opening, length) = match year {
        0 => (
            YOUNG_SPREAD,
            YOUNG_LENGTH * (1.0 - YOUNG_TIP_SHORTENING * toward_tip),
        ),
        _ => (
            1.0 + SPREAD_PER_YEAR * (age - 1.0),
            1.0 - OLD_TIP_SHORTENING * toward_tip,
        ),
    };
    let angle =
        (needles.spread * opening).to_radians() * (1.0 + near_gaussian(draws) * SPREAD_NOISE);
    let lift = Vec3::new(0.0, LIFT - LIFT_LOST_PER_YEAR * age, 0.0);
    let direction = tangent * portable::cos(angle) + out * portable::sin(angle) + lift;
    // The last year a species keeps its needles; only then is there a draw to take.
    let oldest = year + 1 == needles.years && needles.years >= FEWEST_YEARS_TO_FADE;
    Bundle {
        base: joint.position,
        aim: Frame::along(direction.normalized().unwrap_or(tangent), tangent),
        azimuth,
        year,
        length: needles.len * length,
        fading: oldest && draws.draw() < FADING_SHARE,
    }
}
```

> **Geometry: a direction from two angles**
>
> Get Chapter 27's umbrella out again, and open it halfway. The ribs all lean away from the handle by the same
> angle, and each one points its own way round. Those two angles are enough to name any direction there is. Here
> the handle is the shoot, the lean is `angle`, and the way round is `azimuth`.
>
> Start with the way round. Take an arrow square to the shoot and
> [rotate it about the shoot](ch27-relative-rules.md#aiming-a-child) by `azimuth`. That's `out`, pointing
> straight away from the bark. Now the needle lies in the flat plane between `tangent` and `out`, and leaning is
> ordinary `cos` and `sin`:
>
> ```text
> tangent
>    ↑    ↗ direction
>    │  ╱
>    │╱ angle
>    •─────→ out
>
> direction = tangent·cos(angle) + out·sin(angle)
> ```
>
> At 0° it lies along the shoot, at 90° it stands straight out. It's the `let direction` line, before `lift`.
>
> *Read more:* [Spherical coordinate system](https://en.wikipedia.org/wiki/Spherical_coordinate_system)

`lift` is added on top: a push toward the sky, whichever way the shoot points. With the default `spread` of 50°,
the years come out like this:

| Year | Opens | Lift | Length at the tip of the shoot |
|---|---|---|---|
| 0 | 27.5° | 0.22 | 42% |
| 1 | 50° | 0.14 | 85% |
| 2 | 55° | 0.06 | 85% |
| 3 | 60° | −0.02 | 85% |
| 4 | 65° | −0.10 | 85% |

New needles hug the shoot and reach for the light, and they haven't grown out yet. Old ones open a little more
each year, and in their fourth the lift turns into a sag. Each arm of the `match` has a shortening constant of its
own, not half of a shared pair: [store a value the way it's used](ch08-advice.md#rules-as-data).

`fading` marks the yellow ones. In a species that keeps its needles three years or more, 18% of the oldest year's
bundles are about to drop. `&&` stops at the first `false`, so only that year takes a draw for it.
[Chapter 27](ch27-relative-rules.md#four-draws-needed-or-not) argued for drawing whether you need it or not, and
here you can see what it costs not to. Let the pine keep its needles for four years, not three. The 1,814 needles
on its two-year-old wood aren't the oldest any more, their bundles skip a draw, and every one of them comes
out a little different.

## Fanning out

What's left is to split a bundle into needles:

**`crates/flora-core/src/foliage/needles.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch32/crates/flora-core/src/foliage/needles.rs))

```rust
fn fan(bundle: &Bundle, count: u32, draws: &mut Mulberry32) -> Vec<Card> {
    let Frame { tangent, normal } = bundle.aim;
    let split = match count {
        1 => 0.0,
        _ => SPLIT,
    };
    (0..count)
        .map(|index| {
            let phase = f64::from(index) / f64::from(count) * TAU + bundle.azimuth;
            let across = portable::cos(phase) * split + near_gaussian(draws) * WANDER;
            let aside = portable::sin(phase) * split + near_gaussian(draws) * WANDER;
            let leaning = tangent + normal * across + bundle.aim.binormal() * aside;
            let direction = leaning.normalized().unwrap_or(tangent);
            let length = bundle.length * portable::exp(near_gaussian(draws) * LENGTH_NOISE);
            let tip = bundle.base + direction * length;
            Card {
                // The hard range of `foliage.years` ends at 5.
                year: bundle.year as u8,
                shade: shade(draws.draw()),
                fading: bundle.fading,
                ..Card::between(bundle.base, tip, WIDTH, Part::Needle)
            }
        })
        .collect()
}
```

`bundle.aim` is a frame of its own, with the bundle's direction as its tangent. The needles stand in a small
circle round it. `SPLIT` is 0.13, so each leans about 7° off the middle, and a pair stands some 15° apart. A
single needle has nothing to lean away from.

Then each one wanders a bit, and its length is stretched by `exp` of a draw, as
[a branch's is](ch31-golden-trees.md#the-corners). `shade` is a number that lets a viewer give neighbours slightly
different greens. That makes the ten draws: three [bell curves of three](ch26-world-rules.md#a-path-is-a-scan), and
one for the shade.

`Card::between` makes a plain card, and the
[struct update](ch03-say-each-field-once.md#defaults-as-one-expression) around it names what a needle has beyond that.

> **Review lesson: two arguments that must agree are one argument**
>
> Every needle of a bundle is as old as the bundle. But the age came in beside it, so you could ask for a
> three-year-old bundle with this year's needles, and get it.
>
> **Before:** **`crates/flora-core/src/foliage/needles.rs`** at `part6-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part6-impl/crates/flora-core/src/foliage/needles.rs))
>
> ```rust
>             fan(&bundle, year, needles.fascicle, draws)
> // …
> fn fan(bundle: &Bundle, year: u32, count: u32, draws: &mut Mulberry32) -> Vec<Card> {
>     // …
>                 year: year as u8,
> ```
>
> **After:** **`crates/flora-core/src/foliage/needles.rs`** at `part6-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part6-simplify/crates/flora-core/src/foliage/needles.rs))
>
> ```rust
> struct Bundle {
>     // …
>     /// Their age in years.
>     year: u32,
>     // …
> }
> // …
>             fan(&bundle, needles.fascicle, draws)
> // …
> fn fan(bundle: &Bundle, count: u32, draws: &mut Mulberry32) -> Vec<Card> {
>     // …
>                 year: bundle.year as u8,
> ```
>
> `bundle_at` already used the year to set the length and the angle. Now it passes on the year it used, and the
> two can't disagree. Two `u32`s in a row are gone from the call as well, so there's nothing left to swap.

## Running it

Here's the pine again, with its needles on:

```console
$ cp crates/flora-core/tests/species/pine.json .
$ cargo run -q --bin sampler -- pine.json > /dev/null
wrote pine.obj: 37108 vertices, 23422 triangles
```

It was 7,872 vertices the last time. An `.obj` has no cards, so `sampler` writes each one as two flat triangles, in a
group named after its part. How that's done is for [Chapter 33](ch33-leaves-and-buds.md), but it's enough to count by:

```console
$ needles() { awk '/^g / { part = $2 } /^f / { n[part]++ } END { print n["needle"] / 2 }' $1.obj; }
$ needles pine
6868
```

Now change how many years it keeps them:

```console
$ for years in 1 2 3 4 5; do
>   sed "s/\"form\": {}/\"foliage\": { \"years\": $years }/" pine.json > pine$years.json
>   cargo run -q --bin sampler -- pine$years.json > /dev/null
>   needles pine$years
> done
wrote pine1.obj: 20620 vertices, 15178 triangles
2746
wrote pine2.obj: 29852 vertices, 19794 triangles
5054
wrote pine3.obj: 37108 vertices, 23422 triangles
6868
wrote pine4.obj: 42644 vertices, 26190 triangles
8252
wrote pine5.obj: 46988 vertices, 28362 triangles
9338
```

Three is the default, so the middle one is the same pine. Each year further down adds fewer: 2,746, then 2,308,
then 1,814. Older shoots are longer, from 1.3 cm on average at the tips to 2.5 cm two years in, so they hold
more needles each. But there are fewer of them, 52 against 147, and that wins.

And the wood under it all? Ask for a bare pine, and compare the first 7,872 vertices:

```console
$ sed 's/"form": {}/"foliage": { "kind": "none" }/' pine.json > bare.json
$ cargo run -q --bin sampler -- bare.json > /dev/null
wrote bare.obj: 7872 vertices, 8804 triangles
$ for plant in bare pine1 pine5; do grep '^v ' $plant.obj | head -n 7872 | cksum; done
1292080134 253191
1292080134 253191
1292080134 253191
```

Not a digit moved. Foliage has taken tens of thousands of random numbers, and no branch has felt it. The wood was
finished before the first needle, and a key hands out
[a fresh stream every time](ch22-one-stream-per-branch.md#a-stream-for-each-decision), so nothing gets used up. What
a stream of its own adds is that the needles don't repeat the numbers that bent their branch.

That's the needles placed. The buds on those tips were drawn from the same streams, right after them, and the
sunflower is still owed its leaves.

---

Next: [Chapter 33, Leaves and buds](ch33-leaves-and-buds.md) · [Contents](../TOC.md)
