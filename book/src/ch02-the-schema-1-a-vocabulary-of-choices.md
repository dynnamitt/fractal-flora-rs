# 2. The schema 1: a vocabulary of choices

*Code at [`ch02`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch02).*

A species makes some of its choices by name. Its branches turn around the stem `planar`, `golden`,
`decussate` or `random`. Its tips carry `needles`, `leaves` or `none`. In a species file those are
strings. Inside the program they should be enums, so a typo stops at the door and a `match` on them
has to handle every case.

That gives each choice two spellings, the variant `Phyllo::Golden` and the name `"golden"`, and
they have to agree both ways: every name parses to its variant, and every variant prints as a name
that parses back. A name that matches nothing is refused with a message that says what would have
worked.

This chapter opens the schema arc. Chapters 2 to 4 grow one module, `schema/`, and one tool,
`flora-schema`. Here the tool gets its first subcommand: `flora-schema kinds` lists every named
choice, and `flora-schema kinds <kind> <name>` checks one name.

## Why not just strings

Here's a choice as a plain string, in the JavaScript version of this generator:

**`src/core/tree.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/tree.js))

```js
const roll=planar?0:q.roll+(P.phyllo==='golden'?GA:P.phyllo==='decussate'?Math.PI/2:kr()*2*Math.PI);
```

Misspell `golden` and this line doesn't complain: the comparisons fall through, and the tree
quietly grows with random phyllotaxis. The JS guards against that somewhere else, with a list of
allowed names checked long before this line runs. The guard and the use are two pieces of code that
have to agree.

In Rust they can be one thing. Once `"golden"` has parsed into `Phyllo::Golden`, nothing downstream
can misspell it, and a `match` that forgets `Decussate` doesn't compile
([RPL 6.1](https://doc.rust-lang.org/book/ch06-01-defining-an-enum.html),
[RPL 6.2](https://doc.rust-lang.org/book/ch06-02-match.html)). Parsing is the one place a string
can fail, and this chapter builds it once, for every named choice.

## What a named choice knows

All these enums have the same few facts to offer:

**`crates/flora-core/src/schema/kinds.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/schema/kinds.rs))

```rust
/// A closed set of choices, each with exactly one name.
pub trait Named: Copy + Eq + fmt::Debug + 'static {
    /// What the choice is called, in messages and on the command line, e.g. `foliage-kind`.
    const WHAT: &'static str;
    /// Every variant, in declaration order.
    const ALL: &'static [Self];
    /// Every name, in the same order as `ALL`.
    const NAMES: &'static [&'static str];
    /// The variant's name.
    fn as_str(self) -> &'static str;
}
```

Most of the trait is associated constants: facts about the type, not about any one value, so
generic code reads `T::ALL` without a value in hand. `ALL` is a fixed list stored in the binary for
the whole run, and a type can only sit in a `'static` slice if it borrows nothing shorter-lived.
Hence the `'static` bound. `NAMES` looks redundant next to `as_str`; the registry below shows why
it isn't.

## One lookup behind every name

When a name doesn't match, the error is a value with fields, not a string:

**`crates/flora-core/src/schema/kinds.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/schema/kinds.rs))

```rust
/// A name that is not one of the allowed ones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownName {
    /// What was being named, e.g. `phyllo`.
    pub what: &'static str,
    /// The name as given.
    pub got: String,
    /// The names that would have been accepted.
    pub allowed: Vec<&'static str>,
}

impl fmt::Display for UnknownName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} \"{}\" is not one of {}.",
            self.what,
            self.got,
            self.allowed.join(LIST_SEP)
        )
    }
}

impl std::error::Error for UnknownName {}
```

Keeping the parts apart lets a caller do more than print it: a later chapter's spec checker can
hang a field path on it. The wording lives in one `Display` impl, so every refusal in the project
reads the same. (`LIST_SEP` is `", "`.)

One function finds a name, and everything else goes through it:

**`crates/flora-core/src/schema/kinds.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/schema/kinds.rs))

```rust
/// Finds the variant whose name is exactly `s`.
///
/// - `s`: the name, compared as is (no trimming, no case folding).
///
/// Returns the variant, or an [`UnknownName`] listing the allowed names.
pub fn parse<T: Named>(s: &str) -> Result<T, UnknownName> {
    lookup(T::WHAT, s, T::ALL, |v| v.as_str()).copied()
}

/// Finds the entry called `got`: the one lookup behind every name the schema accepts.
///
/// - `what`: what the entries are called in the message, e.g. `phyllo`.
/// - `got`: the name to look for, compared as is.
/// - `entries`: the entries to search.
/// - `name`: gives each entry's name.
///
/// Returns the first entry named `got`, or an [`UnknownName`] listing every name.
pub fn lookup<'a, T>(
    what: &'static str,
    got: &str,
    entries: &'a [T],
    name: impl Fn(&T) -> &'static str,
) -> Result<&'a T, UnknownName> {
    entries
        .iter()
        .find(|e| name(e) == got)
        .ok_or_else(|| UnknownName {
            what,
            got: got.to_owned(),
            allowed: entries.iter().map(&name).collect(),
        })
}
```

`lookup` is a pipeline, not a loop: find the first entry with the right name, and turn the
`Option` into a `Result`. No index, no early `return`, no `found` flag to forget. `ok_or_else` takes
a closure, so the error and its owned strings are built only when the lookup fails.

`lookup` doesn't know about `Named`. It takes any slice and a closure that reads a name off an entry
([RPL 13.1](https://doc.rust-lang.org/book/ch13-01-closures.html)). It uses that closure twice, so
the second use passes `&name`: a reference to a closure is itself a closure.

`parse` is then one line, and `copied` turns the `&T` it found into a `T`. The match is exact:
`"Golden"`, `" golden"` and `""` are all refused.

## One list, three impls: `kebab_enum!`

Each named choice needs the enum itself, `Named`, `FromStr` and `Display`. By hand that's the
variant list four times over, and the copies drift: add a variant, forget it in `ALL`, and the new
value can never be parsed.

So the list is written once and a macro ([RPL 20.5](https://doc.rust-lang.org/book/ch20-05-macros.html))
writes the rest. This is pattern [P1](https://github.com/Webstep/bonsai-gen-rs/blob/main/docs/rust-patterns.md):
a declarative macro that keeps parallel lists in step.

**`crates/flora-core/src/schema/kinds.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/schema/kinds.rs))

```rust
/// Declares an enum from one `Variant => "name"` list, with `Named`, `FromStr` and `Display`.
///
/// ```
/// flora_core::kebab_enum! {
///     /// A coin.
///     pub enum Coin: "coin" { Heads => "heads", Tails => "tails" }
/// }
/// assert_eq!("tails".parse::<Coin>().unwrap(), Coin::Tails);
/// ```
#[macro_export]
macro_rules! kebab_enum {
    (
        $(#[$meta:meta])*
        pub enum $name:ident: $what:literal { $($variant:ident => $text:literal),+ $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name {
            $(
                #[doc = concat!("`", $text, "`")]
                $variant,
            )+
        }

        impl $crate::schema::kinds::Named for $name {
            const WHAT: &'static str = $what;
            const ALL: &'static [Self] = &[$(Self::$variant),+];
            const NAMES: &'static [&'static str] = &[$($text),+];
            fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text,)+
                }
            }
        }

        impl ::core::str::FromStr for $name {
            type Err = $crate::schema::kinds::UnknownName;
            fn from_str(s: &str) -> ::core::result::Result<Self, Self::Err> {
                $crate::schema::kinds::parse(s)
            }
        }

        impl ::core::fmt::Display for $name {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.write_str($crate::schema::kinds::Named::as_str(*self))
            }
        }
    };
}
```

The input pattern reads almost like the enum it makes: attributes (so doc comments pass through),
`pub enum`, a name, a colon and the `WHAT` string, then the `Variant => "name"` pairs.

`ALL`, `NAMES` and the `as_str` match all come from the same `$( … )+` repetition, so they can't
disagree: there's only one list. Each variant also gets a doc comment `concat!`ed from its name,
which keeps the crate's [missing-docs lint](ch01-a-workspace-for-a-tree.md#one-library-many-binaries)
quiet without asking you to document `Golden` as "golden".

`FromStr` hands straight to `parse`, so `"golden".parse::<Phyllo>()` and
`kinds::parse::<Phyllo>("golden")` run the same code. The macro's doc comment is a doctest that
makes exactly that call.

Every outside name in the expansion is spelled from a root: `$crate::…` for this crate's items,
`::core::…` for the standard library's. `Display` even calls `Named::as_str` by its
full path, so the caller doesn't need the trait in scope.

> **Review lesson: a macro names everything by its full path**
>
> A bare `Result` in an expansion resolves where the macro is used. Beside a common
> `type Result<T> = …` alias it takes one type argument, and the caller gets an error in code they
> never wrote.
>
> **Before:** **`crates/flora-core/src/kinds.rs`**
>
> ```rust
> fn from_str(s: &str) -> Result<Self, Self::Err> { $crate::kinds::parse(s) }
> ```
>
> **After:** **`crates/flora-core/src/kinds.rs`**
>
> ```rust
> fn from_str(s: &str) -> ::core::result::Result<Self, Self::Err> { $crate::kinds::parse(s) }
> ```
>
> `macro_rules!` hygiene covers local variables, not paths. `::core::result::Result` starts from
> the root, so nothing in the caller can shadow it.

With the macro in place, each choice in the seedling schema is a short list:

**`crates/flora-core/src/schema/kinds.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/schema/kinds.rs))

```rust
kebab_enum! {
    /// How the children of a fork turn around their parent, fork after fork.
    pub enum Phyllo: "phyllo" {
        Planar => "planar",
        Golden => "golden",
        Decussate => "decussate",
        Random => "random",
    }
}

kebab_enum! {
    /// What grows at the tips: needles, leaves, or nothing.
    pub enum FoliageKind: "foliage-kind" {
        Needles => "needles",
        Leaves => "leaves",
        None => "none",
    }
}

kebab_enum! {
    /// How much a field matters: primary fields shape the tree, detail fields fine-tune it.
    pub enum Tier: "tier" {
        Primary => "primary",
        Detail => "detail",
    }
}
```

Plain fieldless enums with the derives you'd write by hand; `Hash` comes along so they can key a
map later. A variant called `None` is fine: it's `FoliageKind::None`, and the expansion never
mentions `Option`. `FoliageKind` grows fields of its own in chapter 4, and `Tier` gets its use in
the next chapter, when every field carries one.

## A registry, with the type erased

`flora-schema kinds` has to list every choice and find one by name. That means one collection
holding `Phyllo`, `FoliageKind` and `Tier`, three different types, and a slice holds one.

The tool doesn't need the values, though. It needs each choice's `WHAT` and `NAMES`, and both are
plain `&'static` data that doesn't mention `T`:

**`crates/flora-core/src/schema/kinds.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/schema/kinds.rs))

```rust
/// What every registry lookup calls a kind in its message.
const KIND_WHAT: &str = "kind";

/// One kind of named choice, with the enum type erased.
#[derive(Clone, Copy, Debug)]
pub struct Kind {
    /// What the choice is called, in messages and on the command line, e.g. `foliage-kind`.
    pub what: &'static str,
    /// Every allowed name.
    pub names: &'static [&'static str],
}

impl Kind {
    /// Checks one name against the kind's names.
    ///
    /// - `s`: the name, compared as is.
    ///
    /// Returns `Ok`, or an [`UnknownName`] listing the allowed names.
    pub fn check(&self, s: &str) -> Result<(), UnknownName> {
        lookup(self.what, s, self.names, |n| *n).map(drop)
    }
}

/// The registry entry for the named choice `T`.
///
/// Returns a [`Kind`] that lists and checks `T`'s names.
pub const fn kind<T: Named>() -> Kind {
    Kind {
        what: T::WHAT,
        names: T::NAMES,
    }
}

/// Every kind of named choice in the schema.
pub const KINDS: &[Kind] = &[kind::<Phyllo>(), kind::<FoliageKind>(), kind::<Tier>()];

/// Finds a kind in [`KINDS`] by name.
///
/// - `what`: the kind's name, e.g. `foliage-kind`.
///
/// Returns the kind, or an [`UnknownName`] listing every kind.
pub fn find(what: &str) -> Result<&'static Kind, UnknownName> {
    lookup(KIND_WHAT, what, KINDS, |k| k.what)
}
```

`kind::<T>()` is the only generic step: it reads `T`'s constants and returns a `Kind` with no type
parameter left. Because it's a `const fn`, `KINDS` is built at compile time: no `Box<dyn …>`, no
allocation, no start-up code. This is where `NAMES` earns its place: a `const fn` can read a
constant, but it can't call `as_str` over `ALL` to build the list.

`Kind` is plain data, and checking a name needs nothing but the names, so `check` runs the same
`lookup` over `names`. `.map(drop)` throws away the name it found and keeps the error. `find` is
that lookup once more, over `KINDS`, so an unknown kind gets the same sentence as an unknown name:
`kind "bark" is not one of phyllo, foliage-kind, tier.`

Adding a choice is one more `kebab_enum!` and one more entry in `KINDS`. No `match` grows an arm.

The `what` field does double duty: it's the word in a message and the word you type.

> **Review lesson: give a name one spelling**
>
> `WHAT` said `foliage kind`, with a space, for messages, while the command line wanted
> `foliage-kind`. Everything that printed or compared a kind had to remember to go through `arg`,
> and two constants existed only for that conversion.
>
> **Before:** **`crates/flora-core/src/schema/kinds.rs`** at `ch02-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02-impl/crates/flora-core/src/schema/kinds.rs))
>
> ```rust
> /// A kind's name has spaces where its command-line argument has dashes.
> const WORD_SEP: char = ' ';
> const ARG_SEP: &str = "-";
> // …
>     pub enum FoliageKind: "foliage kind" {
> // …
> impl Kind {
>     /// The kind as a command-line argument: `foliage kind` becomes `foliage-kind`.
>     ///
>     /// Returns the dashed spelling.
>     pub fn arg(&self) -> String {
>         self.what.replace(WORD_SEP, ARG_SEP)
>     }
> }
> ```
>
> **After:** **`crates/flora-core/src/schema/kinds.rs`** at `ch02-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02-simplify/crates/flora-core/src/schema/kinds.rs))
>
> ```rust
> /// Joins the allowed names in a message.
> const LIST_SEP: &str = ", ";
> // …
>     pub enum FoliageKind: "foliage-kind" {
> // …
> impl Kind {
>     /// Checks one name against the kind's names.
> ```
>
> The message now spells a kind exactly as you type it, so there's nothing to convert and nothing to
> forget. `arg` also built a fresh `String` for every comparison; `what` is a `&'static str` that
> compares for free.

## The tool: a pure `run` and one exit path

With the registry in the library, the binary is short:

**`crates/flora-core/src/bin/flora-schema.rs`**

```rust
//! `flora-schema`: the schema's named choices, listed and checked.

use flora_core::cli::{EXIT_INVALID, EXIT_USAGE, finish};
use flora_core::schema::kinds::{KINDS, find};
use std::process::ExitCode;

const USAGE: &str = "usage:
  flora-schema kinds                  lists every kind and its names
  flora-schema kinds <kind> <name>    checks one name";

fn main() -> ExitCode {
    finish(run(std::env::args().skip(1).collect()))
}

fn run(args: Vec<String>) -> Result<String, (u8, String)> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["kinds"] => Ok(list_kinds()),
        ["kinds", kind, name] => check_name(kind, name),
        _ => Err((EXIT_USAGE, USAGE.to_owned())),
    }
}

/// One line per kind, spelled as `kinds <kind> <name>` accepts it.
fn list_kinds() -> String {
    KINDS
        .iter()
        .map(|k| format!("{}: {}\n", k.what, k.names.join(" ")))
        .collect()
}

fn check_name(kind: &str, name: &str) -> Result<String, (u8, String)> {
    find(kind)
        .and_then(|k| k.check(name))
        .map(|()| format!("{name}\n"))
        .map_err(|e| (EXIT_INVALID, e.to_string()))
}
```

`run` prints nothing and exits nothing. It returns either the text for stdout or an exit code with
a message: the whole tool is a function from arguments to an answer.

The subcommands are slice patterns ([RPL 19](https://doc.rust-lang.org/book/ch19-00-patterns.html)),
and `["kinds", kind, name]` also binds the two words you gave. Patterns compare against string
literals, so `run` first borrows each `String` as a `&str`. Anything else, `kinds phyllo` included,
falls to the usage arm.

`list_kinds` is a pipeline: map each kind to a line, then `collect` straight into one `String`,
which implements `FromIterator<String>`, so there's no buffer to push to. Its doc line is a
promise: the first word of every line is something `kinds <kind> <name>` accepts.

`check_name` is one chain of `Result` methods: find the kind, `and_then` check the name, `map` a
success to its output line, `map_err` any `UnknownName` to the tool's error
([RPL 9.2](https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html)). Both
failures have the same type, so one `map_err` covers both. And because the tool never writes a
refusal of its own, it can't invent wording no other refusal uses.

`main` is one line: arguments into `run`, the result into `cli::finish`, new in the library this
chapter:

**`crates/flora-core/src/cli.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/cli.rs))

```rust
/// Ends a tool's run: prints what it produced and turns it into the exit code.
///
/// - `result`: `Ok` with the text for stdout, printed as is, or `Err` with an exit
///   code and a message for stderr.
///
/// Returns the process exit code.
pub fn finish(result: Result<String, (u8, String)>) -> ExitCode {
    match result {
        Ok(out) => {
            print!("{out}");
            ExitCode::from(EXIT_OK)
        }
        Err((code, message)) => {
            eprintln!("{message}");
            ExitCode::from(code)
        }
    }
}
```

This is the only place a tool touches stdout, stderr and the exit code, so no tool can get that rule
subtly wrong, and every `run` can be called and checked like any other function. `cli::TOOLS` gains
its second entry, `flora-schema`, which serves the whole arc.

Chapter 1's `flora` now ends the same way, with the same one-line `main`:

**`crates/flora-core/src/bin/flora.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/bin/flora.rs))

```rust
fn run(args: Vec<String>) -> Result<String, (u8, String)> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] | ["-h" | "--help"] => Ok(TOOLS
            .iter()
            .map(|(name, purpose)| format!("{name:<NAME_WIDTH$}{purpose}\n"))
            .collect()),
        ["-V" | "--version"] => Ok(format!("flora {}\n", env!("CARGO_PKG_VERSION"))),
        _ => Err((EXIT_USAGE, USAGE.to_owned())),
    }
}
```

The help, once a `for_each` that printed, is now a `map` and a `collect`: a value instead of an
effect. The arms produce answers and `finish` delivers them.

The tuple match from [chapter 1](ch01-a-workspace-for-a-tree.md#matching-on-two-arguments) is
gone, and with it the promise of no allocation. In exchange every tool in the book has one shape:
`main` calls `run`, `run` matches a slice, `finish` ends it. Two tiny vectors per process is the
price.

## What "done" meant

The chapter's first test asks for one thing above all: a name that isn't a choice is refused, and
the refusal lists the names that are.

**`crates/flora-core/tests/ch02.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/tests/ch02.rs))

```rust
.contains(r#"phyllo "spiral" is not one of planar, golden, decussate, random."#)
```

## What we have

The library has its first module about trees: `Named`, `kebab_enum!` writing each enum from one
list, one `lookup` with one `UnknownName`, and `KINDS` with the types erased. Every tool now decides
in a pure `run` and ends through `cli::finish`.

From the repository root:

```console
$ cargo run --bin flora-schema -- kinds
phyllo: planar golden decussate random
foliage-kind: needles leaves none
tier: primary detail
$ cargo run --bin flora-schema -- kinds phyllo spiral
phyllo "spiral" is not one of planar, golden, decussate, random.
$ echo $?
1
$ cargo run --bin flora-schema -- kinds foliage-kind needles
needles
$ cargo run --bin flora-schema -- kinds bark plates
kind "bark" is not one of phyllo, foliage-kind, tier.
$ cargo run --bin flora-schema -- kinds phyllo
usage:
  flora-schema kinds                  lists every kind and its names
  flora-schema kinds <kind> <name>    checks one name
$ echo $?
2
$ cargo run --bin flora -- --help
flora         lists the tools
flora-schema  the schema: named choices and fields
```

A named choice is only one shape a field can take. The next chapter declares the rest, numbers
with hard ranges and booleans, each with a default, a tier and a label, from one line per field.
