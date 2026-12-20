# Advice

*Code at [`ch08`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch08). · [Contents](../TOC.md)*

A conifer with five children per fork is a valid species. Every field sits inside its hard range, so
`load` has nothing to refuse. It just isn't much of a conifer. And a plant whose branches curl hard
and grow away from the light isn't much of any plant.

Neither is an error, and odd species are half the fun. But `sampler` can say what it noticed. That's
advice, and it comes in three kinds. A value outside its class's *natural* range gets a warning.
A trait that no natural class has at all is *alien*. And one rule
reads two fields at once, because no single range can express it.

"Done" was the seeker, an experimental species with no warnings but two alien traits:
`form.curl = 20` and `world.light = -0.8`, each with `(no natural class goes there)`.

## Rules as data

[Chapter 7](ch07-layers.md#a-class-is-a-layer) used one field of `ClassRules`, the defaults. Here is
the whole struct, and two of the classes:

**`crates/flora-core/src/species/classes.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch08/crates/flora-core/src/species/classes.rs))

```rust
/// One class: what it sets, and what reads as natural for it.
#[derive(Debug)]
pub struct ClassRules {
    /// The class's name as messages use it, e.g. `herb or flower`.
    pub label: &'static str,
    /// Whether this is a natural class; only those decide what is alien.
    pub natural: bool,
    /// The class's layer, as species JSON (its `class` names itself).
    pub defaults: &'static str,
    /// Natural ranges: `(path, low, high)`.
    pub ranges: &'static [(&'static str, f64, f64)],
    /// Foliage kinds that fit; empty means the class has no opinion.
    pub foliage_kinds: &'static [FoliageKind],
}

const CONIFER: ClassRules = ClassRules {
    label: "conifer",
    natural: true,
    defaults: r#"{"class":"conifer","foliage":{"kind":"needles"},"world":{"gravity":0.9,"light":0.7}}"#,
    ranges: &[
        ("form.kids", 2.0, 3.0),
        ("form.angle", 40.0, 90.0),
        ("form.curl", -5.0, 5.0),
        ("world.gravity", 0.2, 1.5),
        ("world.light", 0.0, 1.2),
        ("form.depth", 4.0, 10.0),
    ],
    foliage_kinds: &[FoliageKind::Needles, FoliageKind::None],
};
// …
const EXPERIMENTAL: ClassRules = ClassRules {
    label: "experimental (alien)",
    natural: false,
    defaults: r#"{"class":"experimental"}"#,
    ranges: &[],
    foliage_kinds: &[],
};
```

Everything a class knows is a value, not code: no `fn check_conifer`, no `if` per class. One
function reads whichever table it's handed, and a new range is one more row.

`ranges` is a `&'static` slice of tuples, laid out in the binary like the `defaults` text in
[Chapter 7](ch07-layers.md#a-class-is-a-layer). These are bonsai-gen-rs's
[P2](https://github.com/Webstep/bonsai-gen-rs/blob/main/docs/rust-patterns.md#2-const-presets-with-struct-update-syntax),
presets as complete `const` values. P2's presets share fields through `..INFORMAL`; these don't,
since the slices are exactly where classes differ.

`natural` splits the six classes. Conifer, broadleaf, shrub and herb describe real plants and get a
say in what counts as alien. Experimental and reference don't, and with empty tables they never warn.

The JavaScript keeps the same table as an object:

**`src/core/schema.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/schema.js))

```js
    ranges:{'form.kids':[2,3],'form.angle':[40,90],'form.curl':[-5,5],'world.gravity':[0.2,1.5],'world.light':[0,1.2],'form.depth':[4,10]},
```

Any JS code holding that object can change it, and `[2,3]` could as well be `[2]` or `['2',3]`. The
Rust row has a fixed shape, a path and exactly two `f64`s, checked at compile time in a value nothing
can change. The path is still a string, so a test asks `Resolved::number` for every path in every
table: a typo like `form.kid` fails `cargo test` instead of quietly never warning.

> **Review lesson: store a value the way it's used**
>
> Every label was written for a heading, `Herb or flower`, and every message wanted it mid-sentence.
> So `advise` lowercased it on each call, allocating a fresh `String` for something known when the
> program was compiled.
>
> **Before:** **`crates/flora-core/src/species/classes.rs`** at `part1-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-impl/crates/flora-core/src/species/classes.rs))
>
> ```rust
>     /// The class's name for people, e.g. `Herb or flower`.
>     pub label: &'static str,
> // …
>     label: "Herb or flower",
> // …
>     let label = rules.label.to_lowercase();
> ```
>
> **After:** **`crates/flora-core/src/species/classes.rs`** at `part1-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-simplify/crates/flora-core/src/species/classes.rs))
>
> ```rust
>     /// The class's name as messages use it, e.g. `herb or flower`.
>     pub label: &'static str,
> // …
>     label: "herb or flower",
> // …
>     let label = rules.label;
> ```
>
> The label now has the one spelling its only reader needs. `label` stays a `&'static str` all the way
> into `format!`: no allocation, no `&label` borrows, and the doc comment says what the
> field is for instead of who it was imagined for.

## One function, three lists

`advise` takes a resolved species and returns what it noticed:

**`crates/flora-core/src/species/classes.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch08/crates/flora-core/src/species/classes.rs))

```rust
/// What a species does that its class wouldn't, or no natural class would. Never an error.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Advice {
    /// Values outside the class's natural ranges, unusual kinds, and the side-ratio cap.
    pub warnings: Vec<String>,
    /// Traits no natural class has.
    pub alien: Vec<String>,
}
// …
/// Advice for a resolved species: its class's natural ranges and kinds, the traits no natural class has, and the side-ratio cap.
///
/// - `resolved`: the species after all its layers.
///
/// Returns the warnings and alien traits, in the reference's order.
pub fn advise(resolved: &Resolved) -> Advice {
    let rules = resolved.class.rules();
    let label = rules.label;
    let out_of_range = rules.ranges.iter().filter_map(|&(path, low, high)| {
        resolved
            .number(path)
            .filter(|value| !(low..=high).contains(value))
            .map(|value| {
                format!("{path} = {value} is outside the natural {label} range {low}–{high}.")
            })
    });
    let unusual_kinds = [unusual(
        "foliage",
        resolved.foliage.kind(),
        rules.foliage_kinds,
        label,
    )];
    let cap = side_max(resolved.form.kids);
    let capped = (resolved.form.rad_side > cap + SIDE_EPSILON).then(|| {
        format!(
            "With {} children per fork, the side ratio is capped at {cap:.3} so the leader keeps {:.0}% of the radius.",
            resolved.form.kids,
            LEAD_MIN * 100.0
        )
    });
    Advice {
        warnings: out_of_range
            .chain(unusual_kinds.into_iter().flatten())
            .chain(capped)
            .collect(),
        alien: alien(resolved),
    }
}
```

The signature makes the promise. It takes `&Resolved`, a species that passed every hard check, and
returns `Advice`, not `Result`: advice can't fail. `sampler` prints it on stderr and exits 0.

`out_of_range` walks the class's table with `filter_map`: each row becomes a message or nothing. A
row only names its field as a string, so `resolved.number(path)` does the lookup, with the `match`
on `path.split_once('.')?` from [Chapter 3](ch03-say-each-field-once.md#names-as-constants). `?`
works on `Option` too: no dot, no number. Each module's generated `number` hands back even a `u32`
like `kids` as an `f64`, so one table type serves every field.

`filter` keeps the value only outside `low..=high`, and `map` makes it a sentence.
`unusual` is the kind check that
[Chapter 2](ch02-named-choices.md#a-name-for-messages)'s `names_of` lesson showed: a herb with needles gets
`foliage “needles” is unusual for a herb or flower (expects leaves or none).` It sits in an array of
`Option`s that `flatten` empties of its `None`s; today the array holds one.

`capped` uses `bool::then`, which runs its closure and wraps the result in `Some` only when the
`bool` is true, so a passed test becomes a message and a failed one becomes `None`.

The last line builds the warnings in one expression. `chain` takes `capped`, a bare
`Option<String>`, as it is: an `Option` iterates as zero or one items, the trick `both` used in
[Chapter 5](ch05-a-species-file.md#two-results-every-error). No `let mut warnings` with three
`if … push` blocks: the messages' order is the `chain`'s order, and `warnings` never exists half-filled.

## A rule across two fields

Hard ranges and natural ranges judge one field at a time. Leonardo's rule can't be written that way.
It says a tree's cross-section is roughly kept at every fork: the parent's area is the sum of its
children's. With radii as shares of the parent, that's

    1 = lead² + (kids − 1) · side²

where `side` is `radSide`, the ratio every side child gets. The leader takes what the sides leave.
Give three children a side ratio of 0.7 each and the two sides already use 0.98 of the area, so the
leader shrinks to a twig. The crate keeps the leader at least `LEAD_MIN`, 40 % of its parent:

**`crates/flora-core/src/species/classes.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch08/crates/flora-core/src/species/classes.rs))

```rust
/// The leader never drops below this share of its parent's radius (Leonardo's rule).
const LEAD_MIN: f64 = 0.4;
/// How far the side ratio may pass its cap before it counts, for float noise.
const SIDE_EPSILON: f64 = 1e-9;
// …
/// The largest side radius ratio that keeps the leader at `LEAD_MIN` of its parent.
fn side_max(kids: u32) -> f64 {
    ((1.0 - LEAD_MIN * LEAD_MIN) / f64::from(kids - 1)).sqrt()
}
```

That's the equation solved for `side` with `lead` at 0.4. The cap depends on `kids`, so whether a
`radSide` is too big depends on a second field. With two children the cap is 0.917, above
`radSide`'s hard limit of 0.707, so it never fires. With three it's 0.648, with four 0.529.

`kids - 1` can't underflow: `kids` has a hard range of 2–8, and `advise` only sees resolved species.
`SIDE_EPSILON` keeps a ratio typed as exactly the cap from tripping over a square root's last bit.

Nothing in the crate clamps the ratio yet. The message says what growth will do with it, and growth
comes in Part V, with the same rule. For now it's a heads-up that the value you typed
isn't the one you'll get.

## Alien

A warning compares a species with its own class. Alien compares it with all of them. A value is
alien when every natural class finds it outside its range, and a kind is alien when no natural class
lists it:

**`crates/flora-core/src/species/classes.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch08/crates/flora-core/src/species/classes.rs))

```rust
/// A kind none of the natural classes has, as an alien trait.
fn no_natural_class_has<T: Choice + PartialEq + 'static>(
    module: &str,
    kind: T,
    kinds_per_class: impl IntoIterator<Item = &'static [T]>,
) -> Option<String> {
    kinds_per_class
        .into_iter()
        .all(|kinds| !kinds.contains(&kind))
        .then(|| format!("{module} {} (no natural class has it)", name_of(kind)))
}

/// Traits outside every natural class: a range that every natural class has and all of them
/// leave, or a kind none of them has.
fn alien(resolved: &Resolved) -> Vec<String> {
    let natural: Vec<&ClassRules> = Class::ALL
        .iter()
        .map(|class| class.rules())
        .filter(|rules| rules.natural)
        .collect();
    let outside_all = |path: &str, value: f64| {
        natural.iter().all(|rules| {
            rules
                .ranges
                .iter()
                .find(|&&(p, _, _)| p == path)
                .is_some_and(|&(_, low, high)| !(low..=high).contains(&value))
        })
    };
    // A path counts only when every natural class has it, so the first one's paths are every candidate, in order.
    let candidates = natural.first().map_or(&[][..], |rules| rules.ranges);
    let ranges = candidates.iter().filter_map(|&(path, _, _)| {
        resolved
            .number(path)
            .filter(|&value| outside_all(path, value))
            .map(|value| format!("{path} = {value} (no natural class goes there)"))
    });
    let foliage = no_natural_class_has(
        "foliage",
        resolved.foliage.kind(),
        natural.iter().map(|r| r.foliage_kinds),
    );
    ranges.chain(foliage).collect()
}
```

The natural classes aren't listed anywhere: they're whatever `Class::ALL` holds with `natural` set.
That `Vec` is collected up front because both checks read it.

`outside_all` is the definition, word for word: for `all` natural classes, `find` the row for this
path, and the class agrees only `is_some_and` the value is outside it. A class with no row for the
path says no. Herbs have an opinion on `baseR` and conifers don't, so a thick stem can't be alien:
not every natural class has a say. The five paths that every natural class ranges (`kids`, `angle`,
`curl`, `gravity`, `light`) are the levers alien is meant for.

`map_or(&[][..], …)` falls back to an empty slice if no class were natural.

`no_natural_class_has` is `all` again, over the kinds lists instead of the ranges, ending in the
same `bool::then` that turns a yes into `Some(message)`. Its bound reuses `Choice` from
[Chapter 2](ch02-named-choices.md), the promise `name_of` needs.

> **Review lesson: let the rule pick the candidates**
>
> The paths to check were the union of every natural class's paths, deduplicated by a fold that
> rebuilt its `Vec` for every new path. But a path some class lacks can never be alien, so the union
> only added paths for `outside_all` to throw away.
>
> **Before:** **`crates/flora-core/src/species/classes.rs`** at `part1-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-impl/crates/flora-core/src/species/classes.rs))
>
> ```rust
> /// Traits outside every natural class: a range path where every natural class that has it says no, or a kind none has.
> fn alien(resolved: &Resolved) -> Vec<String> {
> // …
>     let paths = natural
>         .iter()
>         .flat_map(|rules| rules.ranges.iter().map(|&(path, _, _)| path))
>         .fold(Vec::<&str>::new(), |seen, path| {
>             match seen.contains(&path) {
>                 true => seen,
>                 false => seen.into_iter().chain([path]).collect(),
>             }
>         });
> // …
>     let ranges = paths.into_iter().filter_map(|path| {
> ```
>
> **After:** **`crates/flora-core/src/species/classes.rs`** at `part1-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-simplify/crates/flora-core/src/species/classes.rs))
>
> ```rust
> /// Traits outside every natural class: a range that every natural class has and all of them
> /// leave, or a kind none of them has.
> fn alien(resolved: &Resolved) -> Vec<String> {
> // …
>     // A path counts only when every natural class has it, so the first one's paths are every candidate, in order.
>     let candidates = natural.first().map_or(&[][..], |rules| rules.ranges);
>     let ranges = candidates.iter().filter_map(|&(path, _, _)| {
> ```
>
> Any one natural class's paths already hold every path that can pass, so the first class's table is
> the candidate list, in its own order, with no copying. Being a fold didn't make the old code
> functional in any way that helped: it was a set built the slow way. The cheapest deduplication is
> the one the rule makes unnecessary.

## Running it

The seeker from the first test is an experimental species with `curl` 20, `gravity` 1.2 and
`light` -0.8, among others:

```console
$ cargo run -q --bin sampler -- crates/flora-core/tests/species/seeker.json > /dev/null
alien: form.curl = 20 (no natural class goes there)
alien: world.light = -0.8 (no natural class goes there)
$ echo $?
0
```

No warnings: experimental has no ranges. Gravity 1.2 is heavy, but a conifer's range reaches 1.5.
Curl 20 is past even the herb's ±10, and every class wants light of 0 or more.

Now a herb that breaks all three rules at once:

```console
$ cat twister.json
{
  "class": "herb",
  "form": { "curl": 12, "kids": 3, "radSide": 0.7 }
}
$ cargo run -q --bin sampler -- twister.json > /dev/null
warning: form.curl = 12 is outside the natural herb or flower range -10–10.
warning: With 3 children per fork, the side ratio is capped at 0.648 so the leader keeps 40% of the radius.
alien: form.curl = 12 (no natural class goes there)
$ echo $?
0
```

One value, two messages: curl 12 is wrong for a herb, and the herb's range is the widest there is, so
it's wrong for every class. The cap reads `kids` and `radSide` together. The species still resolves,
and stdout still gets all of it.

---

Next: [Chapter 9, The sampler](ch09-the-sampler.md) · [Contents](../TOC.md)
