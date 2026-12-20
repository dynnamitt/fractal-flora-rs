# Named choices

*Code at [`ch02`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch02). · [Contents](../TOC.md)*

The last chapter ended on a resolved sunflower, and most of what `sampler` printed was numbers. Four
values weren't: `"class": "herb"`, `"phyllo": "golden"`, `"taper": "continuous"` and
`"kind": "leaves"`. Each one is a pick from a short, fixed list. Branches turn around the stem in one
of four ways. A stem narrows in one of two. A species belongs to one of six classes.

In the file these are strings, because JSON has nothing else to offer. Inside the program they
shouldn't stay strings. A string can hold `"spiral"`, `"Golden"` or `"golden "`, and every piece of
code that reads one would have to wonder which it got. The fix is to check the name once, at the
border, and turn it into a value that can only be one of the right things. In Rust that value is an
enum.

What "done" meant for this chapter is a name that isn't on the list being refused, with the list
spelled out:

```console
unknown variant `spiral`, expected one of `planar`, `golden`, `decussate`, `random` at line 3 column 30
```

The interesting part is how little code produces that line.

## Four enums

Here's the first of them, the one that says how a fork's children turn around their parent:

**`crates/flora-core/src/species/kinds.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/species/kinds.rs))

```rust
//! Named choices: enums that serde reads and writes by name.

use serde::{Deserialize, Serialize};

/// Joins kind names in a message.
const KIND_SEP: &str = " or ";

/// How the children of a fork turn around their parent, fork after fork.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phyllo {
    /// One plane.
    Planar,
    /// The golden angle, 137.5°.
    Golden,
    /// 90°, opposite pairs.
    Decussate,
    /// A random turn.
    Random,
}
```

It's a plain fieldless enum ([RPL 6.1](https://doc.rust-lang.org/book/ch06-01-defining-an-enum.html)):
four variants, no data. Each variant carries a one-line doc comment, because the crate
[denies missing docs](ch01-a-workspace-and-one-binary.md#a-library-with-a-binary-attached) and a
variant is a public item like any other. The comments double as the only description a reader of the
species format gets, so they say what the choice does to the plant, not what the word means.

The other three look the same. `Taper` has two variants (`Continuous`, `Stepped`), `FoliageKind` four
(`Needles`, `Leaves`, `Mixed`, `None`) and `Class` six (`Conifer`, `Broadleaf`, `Shrub`, `Herb`,
`Experimental`, `Reference`). Every one has the same two attribute lines on top.

`FoliageKind::None` might make you blink. Isn't `None` taken? Only as `Option::None` in the prelude.
Inside the enum the variant is always reached as `FoliageKind::None` or `Self::None`, so the two never
meet. In JSON it's the string `"none"`, not `null`: bare wood is a choice a species makes, not a
missing value.

A species file may also say `"bark": {"kind": "birch"}`. Nothing in this crate draws bark, so there's
no enum for it: the species reader accepts the key and throws it away unread (Chapter 5 shows how).
The price: a file that says `"brich"` gets through as quietly as one that says `"birch"`, because no
list was ever consulted.

## What derive writes for you

The derive line asks for seven traits. Five are about using the value, and a later section gets to
them. The last two, `Serialize` and `Deserialize`, are serde's, and they're the ones doing this
chapter's work.

`#[derive(Deserialize)]` is a procedural macro
([RPL 20.5](https://doc.rust-lang.org/book/ch20-05-macros.html)). At compile time it reads the enum
and writes an `impl Deserialize for Phyllo` next to it. For a fieldless enum, the generated code holds
a constant list of the variant names and a `match` from each name to its variant. A string that
matches nothing becomes serde's `unknown_variant` error, handed the same constant list. That's where
`expected one of `planar`, `golden`, …` comes from: you never wrote the list, so it can't disagree
with the enum. If you have `cargo expand` installed, run it on the crate and you'll see the generated
impls in full. They're long, and none of it is yours to maintain.

`#[derive(Serialize)]` is the mirror image: a `match` from each variant to its name, handed to the
serializer as a unit variant. `serde_json` writes that as a plain string.

So which names? By default serde uses the variant's Rust name, `Golden`. The species format wants
`golden`. One attribute fixes it for the whole enum:

```rust
#[serde(rename_all = "lowercase")]
```

`rename_all` applies one spelling rule to every variant, both ways: the name serde accepts and the
name it writes are the same lowercased word. `"lowercase"` rather than `"snake_case"` because every
variant here is one word, and the two only differ on names like `MixedLeaves`.

The match is exact. `"Golden"` is refused with the same message as `"spiral"`. That's a feature: a
species file has one spelling for each choice, and whatever reads it, a person or a tool, doesn't have
to normalise anything.

## Once it's a value

After parsing, there's no string left. A `Phyllo` is one of four values and nothing else. That's the
part a JavaScript reader will find most foreign. Here's the same choice in the JS generator:

**`src/core/tree.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/tree.js))

```js
const D=Math.max(1,P.depth|0),K=P.kids|0,planar=P.phyllo==='planar';
// …
      const roll=planar?0:q.roll+(P.phyllo==='golden'?GA:P.phyllo==='decussate'?Math.PI/2:kr()*2*Math.PI);
```

The phyllotaxis is a string, compared against string literals. The last arm of the conditional chain
is "anything else", which is meant to be `'random'` but also catches every typo. The JS checks names
against a list when it loads a species, so in practice the chain is safe; the safety just lives in a
different file from the code that relies on it.

In Rust the type carries it. A `match` on one of these enums has to name every variant, or say `_`
out loud, and the compiler checks. Here's the `match` over `Class` that turns a class into its rules
(Chapter 8 is about what's inside them):

**`crates/flora-core/src/species/classes.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/species/classes.rs))

```rust
impl Class {
    /// The class's defaults, natural ranges and kinds.
    pub fn rules(self) -> &'static ClassRules {
        match self {
            Class::Conifer => &CONIFER,
            Class::Broadleaf => &BROADLEAF,
            Class::Shrub => &SHRUB,
            Class::Herb => &HERB,
            Class::Experimental => &EXPERIMENTAL,
            Class::Reference => &REFERENCE,
        }
    }
}
```

Add a seventh class to the enum and this stops compiling until the new class has rules. There's no
"anything else" arm for a new variant to fall into by accident. The `match` is also an expression, so
`rules` is the `match` and nothing more: no variable assigned in six branches and returned at the end.

The other derives make the value easy to pass around. `Copy` is cheap for a fieldless enum (it's a
byte), and it's why `rules` takes `self` by value instead of `&self`. `PartialEq` and `Eq` let code
compare kinds and ask a slice whether it `contains` one. `Debug` is for tests and panics.
[Appendix C of the RPL](https://doc.rust-lang.org/book/appendix-03-derivable-traits.html) lists what
each derivable trait gives you.

## Every value, where something needs them

Two of the four enums also list their own values:

**`crates/flora-core/src/species/kinds.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/species/kinds.rs))

```rust
/// What grows at the tips.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FoliageKind {
    /// Pine needles.
    Needles,
    /// Broad leaves.
    Leaves,
    /// Needles and leaves (a chimera).
    Mixed,
    /// Bare wood.
    None,
}

impl FoliageKind {
    /// Every kind, in declaration order.
    pub const ALL: [FoliageKind; 4] = [Self::Needles, Self::Leaves, Self::Mixed, Self::None];
}
```

`ALL` is an associated constant: a fact about the type, read as `FoliageKind::ALL` without a value in
hand. It's an array, not a `Vec`, so it costs nothing at run time. `Class::ALL` is the same with six
entries. Only these two have one, because only these two have code that walks every value: a foliage
field in the wrong place looks through every kind for the one it belongs to (Chapter 6), and the
advice walks every class (Chapter 8). `Phyllo` doesn't need an `ALL`, so it doesn't have one.

One honest caveat. Nothing ties `ALL` to the enum. The `4` in the type fixes how many entries you
wrote, not that they're all the variants. Add a fifth foliage kind and forget `ALL`, and it compiles
fine. The `match` in `rules` is checked; this list isn't. It's small enough to keep in your head, and
it sits right under the enum it lists.

## A name for messages

Errors and advice need to say a kind's name: `foliage.years only exists for foliage kind needles or
mixed, and this one is leaves.` The tempting way is a `match` from each variant to its string. But
that's the name table again, written by hand, and it could drift from what serde accepts. The crate
already has the table, inside the derive. So it asks serde:

**`crates/flora-core/src/species/kinds.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/species/kinds.rs))

```rust
/// One of this module's enums: serde writes each as a bare name, which `name_of` relies on.
pub trait Choice: Serialize + Copy {}

impl Choice for Phyllo {}
impl Choice for Taper {}
impl Choice for FoliageKind {}
impl Choice for Class {}

/// A choice's name as the species format spells it: serde's, so it is written in one place.
///
/// - `choice`: any of this module's enums.
///
/// Returns the name, e.g. `needles`.
pub fn name_of<T: Choice>(choice: T) -> String {
    match serde_json::to_value(choice) {
        Ok(serde_json::Value::String(name)) => name,
        other => unreachable!("a kind serializes to its name, not {other:?}"),
    }
}
```

`serde_json::to_value` serializes into a `serde_json::Value` instead of into text. For one of these
enums that's always `Value::String` holding the name, so the first arm takes it out. Anything else
would mean a choice stopped being a plain name, which is a bug in the crate, not bad input.
`unreachable!` says that and panics with what it got.

It allocates a small `Value` on the way, which would matter in a hot loop. Messages aren't one.

`Choice` is a marker trait: no methods, only two supertraits and a list of who implements it. An
empty `impl` block is all it takes to join. What it buys is the bound on `name_of`.

> **Review lesson: a bound should promise what the body assumes**
>
> `name_of` accepted any `Serialize`. `name_of(8)` compiled, then hit the `unreachable!` at run time:
> the arm was only unreachable if every caller knew which types were meant.
>
> **Before:** **`crates/flora-core/src/species/kinds.rs`** at `part1-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-simplify/crates/flora-core/src/species/kinds.rs))
>
> ```rust
> pub fn name_of<T: Serialize>(choice: T) -> String {
> // …
> pub fn names_of<T: Serialize + Copy>(choices: &[T]) -> String {
> ```
>
> **After:** **`crates/flora-core/src/species/kinds.rs`** at `part1-review` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-review/crates/flora-core/src/species/kinds.rs))
>
> ```rust
> /// One of this module's enums: serde writes each as a bare name, which `name_of` relies on.
> pub trait Choice: Serialize + Copy {}
>
> impl Choice for Phyllo {}
> impl Choice for Taper {}
> impl Choice for FoliageKind {}
> impl Choice for Class {}
> // …
> pub fn name_of<T: Choice>(choice: T) -> String {
> // …
> pub fn names_of<T: Choice>(choices: &[T]) -> String {
> ```
>
> The assumption moved from a comment into the type system. `name_of(8)` is now a compile error that
> names the missing trait, and the list of types the `unreachable!` arm trusts sits in one place, under
> the doc line that says why.

The list is a record kept inside the crate, not a lock. `Choice` is `pub`, so another crate could
implement it for a type of its own and reach that panic. Closing the door takes the sealed-trait
pattern (a supertrait in a private module), which this crate doesn't use: so far every caller is
inside the crate.

A list of names is one call more:

**`crates/flora-core/src/species/kinds.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/species/kinds.rs))

```rust
/// Several choices' names, as a message lists them: `needles or mixed`.
///
/// - `choices`: any of this module's enums.
///
/// Returns the names joined with ` or `.
pub fn names_of<T: Choice>(choices: &[T]) -> String {
    let names: Vec<String> = choices.iter().map(|&choice| name_of(choice)).collect();
    names.join(KIND_SEP)
}
```

A pipeline, [like `sampler`'s](ch01-a-workspace-and-one-binary.md#data-out-a-pipeline-for-the-rest),
maps each choice to its name, `collect` builds the `Vec`, and `join` puts `KIND_SEP` between them.
`|&choice|` destructures the `&T` that `iter` hands out, which works because `Choice` requires `Copy`.

> **Review lesson: a phrase used in two places is a function**
>
> Two messages list kinds joined by ` or `: the misplaced-foliage error and the class advice. Each
> file had its own `KIND_SEP` and its own map-collect-join, so the two messages could drift apart one
> edit at a time.
>
> **Before:** **`crates/flora-core/src/species/classes.rs`** at `part1-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-impl/crates/flora-core/src/species/classes.rs))
>
> ```rust
> /// Joins the kinds a class expects.
> const KIND_SEP: &str = " or ";
> // …
>     (!expected.is_empty() && !expected.contains(&kind)).then(|| {
>         let names: Vec<String> = expected.iter().map(|&k| name_of(k)).collect();
>         format!(
>             "{module} “{}” is unusual for a {label} (expects {}).",
>             name_of(kind),
>             names.join(KIND_SEP)
>         )
>     })
> ```
>
> **After:** **`crates/flora-core/src/species/classes.rs`** at `part1-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-simplify/crates/flora-core/src/species/classes.rs))
>
> ```rust
>     (!expected.is_empty() && !expected.contains(&kind)).then(|| {
>         format!(
>             "{module} “{}” is unusual for a {label} (expects {}).",
>             name_of(kind),
>             names_of(expected)
>         )
>     })
> ```
>
> The join now lives once, in `kinds.rs`, beside `name_of`, and both messages call it. The closure
> passed to `then` shrinks to a single `format!` expression with no intermediate binding.

## Running it

A species that asks for a spiral:

```console
$ cat spiral.json
{
  "class": "herb",
  "form": { "phyllo": "spiral" }
}
$ cargo run -q --bin sampler -- spiral.json
unknown variant `spiral`, expected one of `planar`, `golden`, `decussate`, `random` at line 3 column 30
$ echo $?
1
```

Every word of that message came from the derive, and the position from `serde_json`, which knows
where it was in the text when the name failed. The `main` from
[Chapter 1](ch01-a-workspace-and-one-binary.md#one-exit-path) printed it on stderr and
exited 1, because the error came back from `load` as a value like any other.

Capitals don't sneak through either:

```console
$ cargo run -q --bin sampler -- caps.json
unknown variant `Golden`, expected one of `planar`, `golden`, `decussate`, `random` at line 3 column 30
```

The kind names in the library's own messages come from `name_of` and `names_of`. A herb that puts a
needle field on its leaves gets the error from the start of the last section:

```console
$ cat years.json
{ "class": "herb", "foliage": { "kind": "leaves", "years": 3 } }
$ cargo run -q --bin sampler -- years.json
foliage.years only exists for foliage kind needles or mixed, and this one is leaves.
$ echo $?
1
```

And a species whose choices are all real names, just an odd one for its class, gets through and
draws advice instead:

```console
$ cat odd.json
{ "class": "conifer", "foliage": { "kind": "leaves" } }
$ cargo run -q --bin sampler -- odd.json > /dev/null
warning: foliage “leaves” is unusual for a conifer (expects needles or none).
$ echo $?
0
```

A conifer in leaves is allowed. It's just not a conifer anyone has met.

A named choice is one kind of field. The next chapter gives every field, numbers included, one line
of its own: its name, its type, its default and its range.

---

Next: [Chapter 3, Say each field once](ch03-say-each-field-once.md) · [Contents](../TOC.md)
