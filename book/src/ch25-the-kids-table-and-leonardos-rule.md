# The `KIDS` table and Leonardo's rule

*Code at [`ch25`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch25). · [Contents](../TOC.md)*

A fork with three children has questions to settle for each of them. How long is it? How thick? Does
it carry the axis on, or leave to the side?

You could work that out at every fork, inside the growth loop. But the answers would be the same
every time. A side branch is 0.618 of its parent's length at the first fork, and 0.618 of its
parent's length at the hundredth. The parent shrinks; the share doesn't. That's what makes the plant
look like itself at every scale, and it also means that the answers are a table, made once per plant.

Filling in the table is mostly copying fields out of `form`. The exception is the leader's thickness.
No field sets it, because it's whatever Leonardo's rule leaves over.

"Done" meant that for 2 to 8 children, and side ratios from one end of the range to the other, the
wood adds up:

```rust
assert!((wood - 1.0).abs() < TOLERANCE, "{count} kids: {wood}");
```

## One row per child

**`crates/flora-core/src/growth/fork.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch25/crates/flora-core/src/growth/fork.rs))

```rust
/// One child of every fork, as ratios of its parent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kid {
    /// Whether it carries the axis on; the rest are side branches.
    pub leads: bool,
    /// How far it leans off its parent's line, as a share of `form.angle`; the leader leans back.
    pub lean: f64,
    /// Its length over its parent's.
    pub length_ratio: f64,
    /// Its radius over its parent's.
    pub radius_ratio: f64,
}
```

Read the first doc comment again: one child of *every* fork. A `Kid` isn't a branch. It has no place,
no parent and no centimetres. It's a row that says what the second child of any fork gets.

`lean` is a share too. A side branch leans by 1.0, the whole of `form.angle`. What that does to a
direction in space is Chapter 27's business.

`leads` may look redundant, since the leader is always the first row. But the rows don't stay in
place. Buds die, the dead ones are filtered out, and whoever is left can't tell from its position
what it was. So the answer travels with the row.

## Leonardo fills in the leader

[Chapter 8](ch08-advice.md#a-rule-across-two-fields) introduced the rule: the children's
cross-sections add up to their parent's. Areas go with the square of the radius and π cancels out, so
with every radius as a share of the parent's:

```text
1 = lead² + (kids − 1) · side²
```

The species sets `side`, as `form.radSide`. So the sides are made first, and the leader second:

**`crates/flora-core/src/growth/fork.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch25/crates/flora-core/src/growth/fork.rs))

```rust
/// The children of a species' forks, the leader first. The side ratio is `form.radSide`, capped
/// at [`side_max`]; the leader gets the wood that is left.
///
/// - `form`: the species' form.
///
/// Returns `form.kids` children, the same at every fork.
pub fn kids_of(form: &Form) -> Vec<Kid> {
    let side = Kid {
        leads: false,
        lean: 1.0,
        length_ratio: form.len_side,
        radius_ratio: form.rad_side.min(side_max(form.kids)),
    };
    let sides = std::iter::repeat_n(side, form.kids as usize - 1);
    let side_wood: f64 = sides
        .clone()
        .map(|kid| kid.radius_ratio * kid.radius_ratio)
        .sum();
    let leader = Kid {
        leads: true,
        // One side branch pushes the leader the other way; several sides balance.
        lean: match form.kids {
            2 => -form.deflect,
            _ => 0.0,
        },
        length_ratio: form.len_lead,
        radius_ratio: (1.0 - side_wood).sqrt(),
    };
    std::iter::once(leader).chain(sides).collect()
}
```

It takes a `&Form` and returns a new table. Nothing is pushed and nothing is patched afterwards: each
value is finished where it's made.

`form.kids as usize - 1` can't underflow. A `Form` that made it out of `load` has
[2 to 8 children](ch04-every-error-at-once.md#what-a-form-promises).

`sides` is used twice, once to add up the wood and once to build the table. Its `.clone()` copies
[the iterator, not a list](ch13-out-to-a-file.md#obj-in-five-words): one `Kid` and a count of how many
are left. The only list ever allocated is the `Vec` at the end.

Other tables in the crate are `const`, like the class rules in [Chapter 8](ch08-advice.md#rules-as-data).
This one depends on the species, so [`grow`](ch24-an-index-arena.md#a-queue-that-grows-while-you-walk-it)
calls `kids_of(&resolved.form)` once, before its loop. From then on every fork only reads the table,
through a `&self`.

> **Review lesson: when the type can't tell a ratio from a length, the name has to**
>
> A `Shoot` has a `length` and a `radius`, in centimetres. So did a `Kid`, where the same two names
> meant shares of the parent. All four are `f64`, so the compiler wouldn't notice a mix-up.
>
> **Before:** **`crates/flora-core/src/growth/fork.rs`** at `part5-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-impl/crates/flora-core/src/growth/fork.rs))
>
> ```rust
>     /// Its length over its parent's.
>     pub length: f64,
>     /// Its radius over its parent's.
>     pub radius: f64,
> // …
>     let side_wood: f64 = sides.clone().map(|kid| kid.radius * kid.radius).sum();
> // …
>         radius: (1.0 - side_wood).sqrt(),
> ```
>
> **After:** **`crates/flora-core/src/growth/fork.rs`** at `part5-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part5-simplify/crates/flora-core/src/growth/fork.rs))
>
> ```rust
>     /// Its length over its parent's.
>     pub length_ratio: f64,
>     /// Its radius over its parent's.
>     pub radius_ratio: f64,
> // …
>     let side_wood: f64 = sides
>         .clone()
>         .map(|kid| kid.radius_ratio * kid.radius_ratio)
>         .sum();
> // …
>         radius_ratio: (1.0 - side_wood).sqrt(),
> ```
>
> `kid.radius * kid.radius` read as square centimetres, and taking those from `1.0` makes no sense.
> Squared ratios are parts of a whole, and now the line says so. The doc comment always did, but it
> isn't there where the field is used.

## A floor under the leader

Suppose nothing limited the sides. Ask for three children with `radSide` at 0.7, and the two sides
take 98% of the wood. The leader gets 0.14 of its parent's radius, and that share applies again at
every fork. Start from the default 4 cm, and the axis is down to 0.57, then 0.08, then 0.01. Here's
the question each branch is asked at its end:

**`crates/flora-core/src/growth/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch25/crates/flora-core/src/growth/mod.rs))

```rust
    /// Whether a shoot forks at its end, or is a tip: dead, of the last generation, or too thin.
    fn forks(&self, shoot: Shoot) -> bool {
        let form = &self.species.form;
        !shoot.stub && shoot.generation < form.depth && self.end_radius(shoot) >= form.min_r
    }
```

`min_r` is 0.06 by default, so the axis would give up after two forks, in a species that asked for
eight generations.

It gets worse. Four children at the default `radSide` of 0.618 need 115% of the wood for the sides
alone. Now `1.0 - side_wood` is negative, and the square root of a negative `f64` isn't a panic or an
error in Rust. It's `NaN`. `NaN` is never `>=` anything, `form.min_r` included, so the trunk never
forks. You'd get a one-branch tree, a stump with `NaN` for an end radius, from a species where every
field is in range.

So the side ratio has a cap:

**`crates/flora-core/src/growth/fork.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch25/crates/flora-core/src/growth/fork.rs))

```rust
/// The leader never drops below this share of its parent's radius; a thinner one would stop the
/// plant after a few forks.
pub const LEAD_MIN: f64 = 0.4;

/// The largest side radius ratio that leaves the leader [`LEAD_MIN`] of its parent.
///
/// - `kids`: children per fork, the leader among them; at least 2.
pub fn side_max(kids: u32) -> f64 {
    ((1.0 - LEAD_MIN * LEAD_MIN) / f64::from(kids - 1)).sqrt()
}
```

It's the equation from before, solved for `side` with `lead` at 0.4. Here's the cap for every
number of children a species may have:

```text
kids        2      3      4      5      6      7      8
side_max  0.917  0.648  0.529  0.458  0.410  0.374  0.346
```

The hard range of `radSide` is 0.3–0.707. With two children the cap is above all of it and never
bites. With eight it's still above 0.3, so there's always something left to choose.

In `kids_of`, the cap is one `.min(…)`. `1.0 - side_wood` then never drops below 0.16, give or take a
rounding error, and the `NaN` can't happen. No branch checks for it, because no species can get there.

### Advice and growth share the rule

In Chapter 8 `side_max` was a private function in `classes.rs`, and `advise` used it to warn about a
ratio that nothing capped yet. Now something does, and the function lives beside the code it limits.
The advice imports it:

**`crates/flora-core/src/species/classes.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch25/crates/flora-core/src/species/classes.rs))

```rust
use crate::growth::fork::{LEAD_MIN, side_max};
```

If the warning had its own copy of the formula, the two could drift apart, and `sampler` would report
a cap that growth doesn't use. With one function, a new `LEAD_MIN` changes the plant, the number in
the message and the percentage after it.

This import makes a circle: `growth` uses `species`, and `species` uses `growth`. In JavaScript, two
files that import each other can catch one of them before its `const`s are set. Rust compiles a crate
as a whole and runs nothing on import, so modules may name each other freely. Only crates can't go in
circles.

## Where the wood goes

Ratios become centimetres in two small methods. The first says how thick a branch is at its far end:

**`crates/flora-core/src/growth/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch25/crates/flora-core/src/growth/mod.rs))

```rust
    /// A shoot's radius at its end. Continuous taper narrows it to where its leader starts, so an
    /// axis has no step.
    fn end_radius(&self, shoot: Shoot) -> f64 {
        let kept = match (shoot.stub, self.species.wood.taper) {
            (true, _) => STUB_END,
            (false, Taper::Continuous) => self.kids[0].radius_ratio,
            (false, Taper::Stepped) => STEPPED_END,
        };
        shoot.radius * kept
    }

    /// The radius the children of a shoot share out: where the fork takes its wood from.
    fn fork_radius(&self, shoot: Shoot) -> f64 {
        match self.species.wood.taper {
            Taper::Continuous => shoot.radius,
            Taper::Stepped => self.end_radius(shoot),
        }
    }
```

It's [a `match` on a tuple](ch04-every-error-at-once.md#the-check) again. The first row says that a
dead stub doesn't care about taper (stubs are Chapter 28's). The other rows are `wood.taper`, a choice
the species makes. Here's the same fork with each taper: four children, a 4 cm trunk, the sides at
their cap.

```text
             trunk           leader          each side
continuous   4.00 → 1.60     1.60 → 0.64     2.12 → 0.85
stepped      4.00 → 3.76     1.50 → 1.41     1.99 → 1.87
```

**Stepped** is the rule taken literally. The trunk keeps 94% of its radius (`STEPPED_END`), the
children share what's there at the fork, and you see a step where each one starts.

**Continuous**, the default, hides the step along the axis. The trunk narrows all the way down to its
leader's start radius, so the two meet at 1.60 and the axis reads as one long stem. It's why
`end_radius` looks up `self.kids[0]`: row 0 is the leader, and `kids_of` always puts it there.

But then the trunk is thin before its side branches have left. If they shared out the wood at its
*end*, they'd lose twice. That's what `fork_radius` is for: under continuous taper the children take
their shares of the radius the trunk *started* with. Leonardo's sum holds there instead of at the
fork.

The table also shows what the cap doesn't do. With four children the sides start thicker than the
leader, whichever taper you pick. The cap keeps the leader alive, not dominant. If you want a strong
trunk, lower `radSide`.

The last step is one line in the method that makes each child, where a share meets centimetres:

**`crates/flora-core/src/growth/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch25/crates/flora-core/src/growth/mod.rs))

```rust
        let radius = self.fork_radius(parent) * bud.kid.radius_ratio;
```

## Running it

Four children, and not a word about `radSide`. Noise is off, so that the numbers are easy to read:

```console
$ cat four.json
{
  "class": "experimental",
  "form": { "kids": 4 },
  "noise": { "jitter": 0, "death": 0, "lenNoise": 0, "wobble": 0 }
}
$ cargo run -q --bin sampler -- four.json | grep radSide
warning: With 4 children per fork, the side ratio is capped at 0.529 so the leader keeps 40% of the radius.
wrote four.obj: 58992 vertices, 72284 triangles
    "radSide": 0.618,
```

This is the species that would have been a stump. The resolved species still says 0.618, which is
what the default gave it. The cap is a rule of growth, not a correction of your file.

Now be greedy, and ask for 0.7:

```console
$ cat greedy.json
{
  "class": "experimental",
  "form": { "kids": 4, "radSide": 0.7 },
  "noise": { "jitter": 0, "death": 0, "lenNoise": 0, "wobble": 0 }
}
$ cargo run -q --bin sampler -- greedy.json | grep radSide
warning: With 4 children per fork, the side ratio is capped at 0.529 so the leader keeps 40% of the radius.
wrote greedy.obj: 58992 vertices, 72284 triangles
    "radSide": 0.7,
$ cmp four.obj greedy.obj && echo same
same
```

Past the cap, every ratio grows the same plant, byte for byte.

The radii are in there too. This trunk stands straight up, so the first corner of each ring has its
radius as `x`. Seven rings of six corners per branch puts the trunk's first and last ring at vertices
1 and 37, and the leader's at 43 and 79:

```console
$ grep '^v ' four.obj | sed -n '1p;37p;43p;79p'
v 4 0 0
v 1.6 16.72 0
v 1.6 15.28 0
v 0.64 29.408 0
```

4 to 1.6, 1.6 to 0.64: 40% each time, and no step in between. The heights overlap because each tube
reaches a little past the fork, so that bent joints don't show a gap.

Every branch now has its length and its thickness. It doesn't have a direction yet, and without
weather every plant would be a perfect fractal. Gravity and light come next.

---

Next: [Chapter 26, World rules](ch26-world-rules.md) · [Contents](../TOC.md)
