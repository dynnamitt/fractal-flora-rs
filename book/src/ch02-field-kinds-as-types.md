# 2. Field kinds as types

*Code at [`ch02`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch02).*

A species makes a few choices by name. How are its branches arranged around the stem: `planar`,
`golden`, `decussate` or `random`? Does it carry `needles`, `leaves` or `none`? In a species file
these are strings. Inside the program they should be enums, so that a `match` on them is checked
for every case and a typo can't reach the tree builder.

That puts two spellings of each choice side by side: the Rust variant `Phyllo::Golden` and the
external name `"golden"`. They have to agree in both directions. Every name must parse to its
variant, and every variant must print as the name that parses back to it. A name that matches
nothing has to be refused with a message that says what *would* have worked.

This chapter builds that once, for every named choice. The tool is `flora-kinds`. With no
arguments it lists every choice and its names. Given a choice and a name, it checks the name.

## The trait: what every named choice knows

Start with what all these enums have in common. Each has a fixed set of values, each value has one
external name, and the set as a whole has a name to use in messages.

**`crates/flora-core/src/kinds.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/kinds.rs))

```rust
/// An enum with a fixed external name for each value.
pub trait Named: Copy + Eq + fmt::Debug + 'static {
    /// What a value of this enum is called in messages, e.g. `phyllo`.
    const WHAT: &'static str;
    /// Every value, in declaration order.
    const ALL: &'static [Self];
    /// Every external name, in the same order as `ALL`.
    const NAMES: &'static [&'static str];
    /// The external name of `self`.
    fn as_str(self) -> &'static str;
}
```

Most of the trait is associated constants, not methods. `WHAT`, `ALL` and `NAMES` are facts about
the type, not about any one value, so they belong to the type. Code that is generic over `T: Named`
reads them as `T::ALL` without needing a value in hand.

`ALL` is a `&'static [Self]`: a slice of the enum's own values, stored in the binary
([RPL 3.2](https://doc.rust-lang.org/book/ch03-02-data-types.html) covers arrays; a slice is a
borrowed view of one). That is why the trait needs `'static`. A type that borrowed something
couldn't live in a `'static` slice.

`NAMES` looks redundant. You could get it by calling `as_str` on each value of `ALL`. But that
needs a `Vec`, built at run time. `NAMES` is a constant, so an error message can borrow it without
allocating, and later in this chapter a `const` table can hold it.

`as_str` takes `self` by value. The enums have no fields, so they are `Copy` and cost nothing to
pass. `Eq` and `Debug` are there for the tests and for `find`, which compares values.

## Parsing, and the error that says what would work

There is one function that turns a name into a value, for every `Named` type:

**`crates/flora-core/src/kinds.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/kinds.rs))

```rust
/// Finds the value of `T` whose external name is exactly `s`.
///
/// `s`: the name to look up; case and spaces count.
/// Returns the value, or an `UnknownName` listing every accepted name.
pub fn parse<T: Named>(s: &str) -> Result<T, UnknownName> {
    T::ALL
        .iter()
        .copied()
        .find(|v| v.as_str() == s)
        .ok_or_else(|| UnknownName {
            what: T::WHAT,
            got: s.to_owned(),
            allowed: T::NAMES,
        })
}
```

This is a pipeline, not a loop. Walk the values, find the one whose name matches, and turn the
`Option` into a `Result`. There is no index, no early `return`, and no mutable "found" variable to
get wrong. `ok_or_else` takes a closure, so the error, and the one `String` it owns, is built only
when the lookup fails.

The match is exact. `"Golden"` and `" golden"` are both refused. A species file is written by a
person, but it is also read back by tools, and a name with one spelling is easier for both.

The error is a value with fields, not a string:

**`crates/flora-core/src/kinds.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/kinds.rs))

```rust
/// A name that isn't one of an enum's values.
#[derive(Clone, Debug, PartialEq)]
pub struct UnknownName {
    /// What kind of value was asked for (`Named::WHAT`).
    pub what: &'static str,
    /// The name that was given.
    pub got: String,
    /// The names that would have been accepted.
    pub allowed: &'static [&'static str],
}

impl fmt::Display for UnknownName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} \"{}\" is not one of {}.",
            self.what,
            self.got,
            self.allowed.join(", ")
        )
    }
}

impl std::error::Error for UnknownName {}
```

Keeping the parts separate means a later caller can do something other than print it: a spec
checker can collect it with the field's path, for example. The wording lives in one `Display` impl,
so every tool that reports an unknown name says it the same way. Only `got` is owned. `what` and
`allowed` borrow the type's constants.

## One list, three impls: `kebab_enum!`

Each named choice now needs the same four things: the enum itself, `Named`, `FromStr` and
`Display`. Written by hand, that is the variant list four times over, and the four copies can drift.
Add a variant to the enum and forget `ALL`, and the new value can never be parsed.

The fix is to write the list once and let a macro
([RPL 20.5](https://doc.rust-lang.org/book/ch20-05-macros.html)) write the rest. This is pattern
[P1](https://github.com/Webstep/bonsai-gen-rs/blob/main/docs/rust-patterns.md): a declarative macro
that keeps parallel lists in step.

**`crates/flora-core/src/kinds.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/kinds.rs))

```rust
/// Declares a fieldless enum from one `Variant => "name"` list, and implements `Named`,
/// `FromStr` and `Display` for it. `ALL` and `NAMES` come from the same list, so neither
/// can miss a variant.
#[macro_export]
macro_rules! kebab_enum {
    ($(#[$meta:meta])* $vis:vis enum $name:ident : $what:literal { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        $vis enum $name { $(#[doc = concat!("`", $text, "`")] $variant),+ }

        impl $crate::kinds::Named for $name {
            const WHAT: &'static str = $what;
            const ALL: &'static [Self] = &[$(Self::$variant),+];
            const NAMES: &'static [&'static str] = &[$($text),+];
            fn as_str(self) -> &'static str { match self { $(Self::$variant => $text),+ } }
        }

        impl ::std::str::FromStr for $name {
            type Err = $crate::kinds::UnknownName;
            fn from_str(s: &str) -> ::core::result::Result<Self, Self::Err> { $crate::kinds::parse(s) }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str($crate::kinds::Named::as_str(*self))
            }
        }
    };
}
```

The input pattern reads almost like the enum it makes: optional attributes (so doc comments pass
through), a visibility, `enum`, a name, a colon and the `WHAT` string, then the
`Variant => "name"` pairs.

Every output that lists the variants comes from the same `$(...)+` repetition. `ALL`, `NAMES` and
the `as_str` match can't disagree, because there is only one list for them to disagree about. The
`as_str` match is also exhaustive by construction, so the compiler checks it too.

Two smaller touches:

- Each variant gets a doc comment, `concat!`ed from its name. The crate denies missing docs
  (chapter 1), and this keeps that lint happy without asking the caller to document every variant.
- `Display` calls `Named::as_str` by its full path. A caller doesn't need the trait in scope for
  the macro's code to compile.

`FromStr` is a one-line delegation to `parse`. So `"golden".parse::<Phyllo>()` works, and so does
`kinds::parse::<Phyllo>("golden")`. Both are the same code.

That full path is not just tidiness. The first version of the macro missed it in one place.

> **Review lesson: a macro names everything by its full path**
>
> **Before:** **`crates/flora-core/src/kinds.rs`** at `ch02-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02-simplify/crates/flora-core/src/kinds.rs))
>
> ```rust
> fn from_str(s: &str) -> Result<Self, Self::Err> { $crate::kinds::parse(s) }
> ```
>
> **After:** **`crates/flora-core/src/kinds.rs`** at `ch02-review` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02-review/crates/flora-core/src/kinds.rs))
>
> ```rust
> fn from_str(s: &str) -> ::core::result::Result<Self, Self::Err> { $crate::kinds::parse(s) }
> ```
>
> `macro_rules!` hygiene protects local variables, not paths to items. A bare `Result` in the
> expansion is looked up where the macro is *used*. Plenty of crates declare their own
> `type Result<T> = std::result::Result<T, MyError>;`, and in such a module the bare `Result` takes
> one type argument, not two. The expansion would fail to compile, with an error pointing into code
> the caller never wrote.
>
> The fix spells the path from the root, `::core::result::Result`, which nothing in the caller can
> shadow. The rest of the macro already did this: `$crate::kinds::…` for this crate's items,
> `::std::fmt::Result` in `Display`. The review also added a unit test that declares its own
> `Result` alias and expands the macro next to it, so the mistake can't come back unnoticed.
>
> The rule is simple: inside an exported macro, every name that isn't a macro argument gets a full
> path.

Here are the three enums the seedling schema needs so far:

**`crates/flora-core/src/kinds.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/kinds.rs))

```rust
kebab_enum! {
    /// The azimuth step from one fork to the next.
    pub enum Phyllo: "phyllo" { Planar => "planar", Golden => "golden", Decussate => "decussate", Random => "random" }
}

kebab_enum! {
    /// Which foliage a plant carries.
    pub enum FoliageKind: "foliage kind" { Needles => "needles", Leaves => "leaves", None => "none" }
}

kebab_enum! {
    /// How prominent a field is in a panel.
    pub enum Tier: "tier" { Primary => "primary", Detail => "detail" }
}
```

Each is one line of real content. These are plain fieldless enums
([RPL 6.1](https://doc.rust-lang.org/book/ch06-01-defining-an-enum.html)), with the derives you'd
write by hand. `Hash` comes along so they can key a map later.

`FoliageKind` will grow into a *variant* in chapter 4, where each kind carries its own fields. For
now it is only the name of the kind.

## A registry of kinds, with the type erased

`flora-kinds` has to list every choice and look one up by name. That means one collection holding
`Phyllo`, `FoliageKind` and `Tier`. But those are three different types, and a slice holds one.

The tool doesn't need the values, though. It needs each kind's name, its list of names, and a way
to ask "is this name valid?". All three can be written without mentioning `T`:

**`crates/flora-core/src/kinds.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/kinds.rs))

```rust
/// One named choice, with its type erased: what it's called, its names, and a check for one name.
pub struct Kind {
    /// `Named::WHAT` of the enum.
    pub what: &'static str,
    /// `Named::NAMES` of the enum.
    pub names: &'static [&'static str],
    /// Parses one name, keeping only whether it was accepted.
    pub check: fn(&str) -> Result<(), UnknownName>,
}

impl Kind {
    /// The command-line spelling of this kind: spaces become dashes (`foliage-kind`).
    pub fn arg(&self) -> String {
        self.what.replace(' ', "-")
    }
}

/// The `Kind` entry for the enum `T`.
pub const fn kind<T: Named>() -> Kind {
    Kind {
        what: T::WHAT,
        names: T::NAMES,
        check: |s| parse::<T>(s).map(drop),
    }
}

/// Every named choice in the schema. A new `kebab_enum!` that users pick from belongs here.
pub const KINDS: &[Kind] = &[kind::<Phyllo>(), kind::<FoliageKind>(), kind::<Tier>()];
```

`Kind` is plain data plus one function pointer. The generic part happens once, in `kind::<T>()`,
and the result has no type parameter left.

The `check` field is a closure that captures nothing, so it coerces to a plain `fn` pointer
([RPL 20.4](https://doc.rust-lang.org/book/ch20-04-advanced-functions-and-closures.html)). That is
what lets `kind` be a `const fn` and `KINDS` a `const`: no `Box`, no `dyn`, no allocation. Inside,
`.map(drop)` throws the parsed value away and keeps the error. `Result<T, _>` becomes
`Result<(), _>`, which is all a type-erased caller can use.

`KINDS` is a table, not code. The tool will read it with iterator pipelines. Adding a choice is one
more entry in the slice; no `match` anywhere grows an arm.

`arg` turns `"foliage kind"`, the phrase used in messages, into `foliage-kind`, a single shell
word. More on that in a moment.

> **Review lesson: a registry belongs to the library, not to the first tool that needs it**
>
> In the first working version, `Kind`, `kind` and `KINDS` were all private to the binary, with the
> dash rule as a free function:
>
> **Before:** **`crates/flora-core/src/bin/flora-kinds.rs`** at `ch02-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02-impl/crates/flora-core/src/bin/flora-kinds.rs))
>
> ```rust
> /// One named choice: what it's called, its names, and a check for one name.
> struct Kind {
>     what: &'static str,
>     names: &'static [&'static str],
>     check: fn(&str) -> Result<(), UnknownName>,
> }
> // …
> const KINDS: [Kind; 3] = [kind::<Phyllo>(), kind::<FoliageKind>(), kind::<Tier>()];
>
> /// The command-line spelling of a kind: spaces become dashes (`foliage-kind`).
> fn arg_name(what: &str) -> String {
>     what.replace(' ', "-")
> }
> ```
>
> **After:** the public items shown above, in **`crates/flora-core/src/kinds.rs`** at `ch02-simplify`
> (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02-simplify/crates/flora-core/src/kinds.rs)).
>
> The list of every named choice in the schema is a fact about the schema, not about one tool. A
> binary is a separate crate, and nothing can import from it, so the next tool that needed the list
> would have had to copy it. Two copies of a registry is exactly the drift `kebab_enum!` exists to
> prevent.
>
> The move changed two small things on the way. The fixed-size `[Kind; 3]` became a slice,
> `&[Kind]`, so adding a kind no longer means editing a number too. And `arg_name(k.what)` became a
> method, `k.arg()`, which sits next to the field it reads.

## The binary

With the registry in the library, the binary is short. Here it is in full:

**`crates/flora-core/src/bin/flora-kinds.rs`**

```rust
//! `flora-kinds`: lists every named choice, or checks one name.

use flora_core::cli::{EXIT_INVALID, EXIT_USAGE, finish};
use flora_core::kinds::KINDS;
use std::process::ExitCode;

const USAGE: &str = "usage: flora-kinds [<kind> <name>]";

fn run(args: &[String]) -> Result<String, (u8, String)> {
    match args {
        [] => Ok(KINDS
            .iter()
            .map(|k| format!("{}: {}\n", k.arg(), k.names.join(" ")))
            .collect()),
        [what, name] => {
            let k = KINDS.iter().find(|k| k.arg() == *what).ok_or_else(|| {
                let known: Vec<String> = KINDS.iter().map(|k| k.arg()).collect();
                (
                    EXIT_INVALID,
                    format!("\"{what}\" is not a kind. Kinds are {}.", known.join(", ")),
                )
            })?;
            (k.check)(name).map_err(|e| (EXIT_INVALID, e.to_string()))?;
            Ok(format!("{name}\n"))
        }
        _ => Err((EXIT_USAGE, USAGE.into())),
    }
}

fn main() -> ExitCode {
    finish(run(&std::env::args().skip(1).collect::<Vec<_>>()))
}
```

The tool takes zero arguments or exactly two, so a slice pattern on `&[String]` fits. Chapter 1's
`flora` matched a tuple instead, because it only cared about the first argument. Here the tool
needs both, named, so it collects them once and matches the slice.

`run` does no printing. It returns the whole output as a `String`, or an exit code and a message.
Every step is an expression:

- The listing is a pipeline: map each kind to a line, then `collect` the lines straight into one
  `String`. `String` implements `FromIterator<String>`, so there is no buffer to push to.
- The lookup is `find` then `ok_or_else`, the same shape as `parse`. The `?` operator
  ([RPL 9.2](https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html)) returns
  the error early.
- The check calls the stored function pointer, `(k.check)(name)`, and `map_err` turns an
  `UnknownName` into the tool's error shape. The parentheses are needed: `k.check(name)` would look
  for a method named `check`.

`main` is one line. It hands the arguments to `run` and the result to `cli::finish`, which is new in
the library this chapter:

**`crates/flora-core/src/cli.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/src/cli.rs))

```rust
/// Ends a tool's run: prints the output, or the message on stderr, and returns the exit code.
///
/// `result`: the text for stdout, or an exit code with the message for stderr.
/// Returns `EXIT_OK` for output, otherwise the given code.
pub fn finish(result: Result<String, (u8, String)>) -> ExitCode {
    match result {
        Ok(out) => {
            print!("{out}");
            ExitCode::from(EXIT_OK)
        }
        Err((code, msg)) => {
            eprintln!("{msg}");
            ExitCode::from(code)
        }
    }
}
```

This is the only place a tool touches stdout, stderr and the exit code. That split was not there
at first.

> **Review lesson: decide in a pure function, print in one place**
>
> The first `flora-kinds` printed from inside its `match`. Every outcome had its own
> `println!` or `eprintln!` and its own `ExitCode`, and the lookup and the check were two nested
> `match`es:
>
> **Before:** **`crates/flora-core/src/bin/flora-kinds.rs`** at `ch02-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02-impl/crates/flora-core/src/bin/flora-kinds.rs))
>
> ```rust
> [what, name] => match KINDS.iter().find(|k| arg_name(k.what) == *what) {
>     Some(k) => match (k.check)(name) {
>         Ok(()) => {
>             println!("{name}");
>             ExitCode::from(EXIT_OK)
>         }
>         Err(e) => {
>             eprintln!("{e}");
>             ExitCode::from(EXIT_INVALID)
>         }
>     },
>     None => {
>         let known: Vec<String> = KINDS.iter().map(|k| arg_name(k.what)).collect();
>         eprintln!("\"{what}\" is not a kind. Kinds are {}.", known.join(", "));
>         ExitCode::from(EXIT_INVALID)
>     }
> },
> ```
>
> **After:** **`crates/flora-core/src/bin/flora-kinds.rs`** at `ch02-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02-simplify/crates/flora-core/src/bin/flora-kinds.rs))
>
> ```rust
> [what, name] => {
>     let k = KINDS.iter().find(|k| k.arg() == *what).ok_or_else(|| {
>         // …
>     })?;
>     (k.check)(name).map_err(|e| (EXIT_INVALID, e.to_string()))?;
>     Ok(format!("{name}\n"))
> }
> ```
>
> The new `run` returns a value instead of performing effects. The two nested `match`es flatten
> into a straight line, because `?` handles the failure branch of each step. The effects, printing
> and choosing an exit code, move to the edge, into `cli::finish`, and happen in exactly one place.
>
> That pays off three ways. The rule "output on stdout, messages on stderr, code from the error" is
> written once for every tool, so no tool can get it subtly wrong. A tool's `run` reads as a
> description of its answers. And when a tool's logic grows, `run` can be called and checked like
> any other function.
>
> The same pass moved chapter 1's `flora` onto `finish` too, so every binary in the book now ends
> the same way.

Here is `flora` after that change, in full:

**`crates/flora-core/src/bin/flora.rs`**

```rust
//! `flora`: the version, and the list of tools built so far.

use flora_core::cli::{EXIT_USAGE, TOOLS, finish};
use std::process::ExitCode;

const USAGE: &str = "usage: flora [--help | --version]";
const NAME_WIDTH: usize = 14;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    finish(match (args.next().as_deref(), args.next()) {
        (None | Some("-h" | "--help"), None) => Ok(TOOLS
            .iter()
            .map(|(name, purpose)| format!("{name:<NAME_WIDTH$}{purpose}\n"))
            .collect()),
        (Some("-V" | "--version"), None) => Ok(format!("flora {}\n", env!("CARGO_PKG_VERSION"))),
        _ => Err((EXIT_USAGE, USAGE.into())),
    })
}
```

The tuple match from chapter 1 is unchanged. What changed is what the arms produce: values, not
effects. The help text, which used to be a `for_each` that printed, is now a `map` that builds
lines and a `collect` that joins them. `cli::TOOLS` gained its second entry, `flora-kinds`.

## Print what the user can type back

One last fix came from reading the tool's output as a user would.

> **Review lesson: output you can paste back as input**
>
> **Before:** **`crates/flora-core/src/bin/flora-kinds.rs`** at `ch02-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02-simplify/crates/flora-core/src/bin/flora-kinds.rs))
>
> ```rust
> .map(|k| format!("{}: {}\n", k.what, k.names.join(" ")))
> ```
>
> **After:** **`crates/flora-core/src/bin/flora-kinds.rs`** at `ch02-review` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02-review/crates/flora-core/src/bin/flora-kinds.rs))
>
> ```rust
> .map(|k| format!("{}: {}\n", k.arg(), k.names.join(" ")))
> ```
>
> The listing used to print `foliage kind: needles leaves none`. But the tool only accepts
> `foliage-kind` as an argument. A user who copied the listing into a command got told that
> `"foliage"` was not a kind, or a usage error, depending on the quoting.
>
> A tool's listing is a menu. Everything on it should be something you can order. Now the listing
> and the lookup both go through `Kind::arg`, so they can't disagree. The test for the listing
> gained a line that pins `foliage-kind: needles leaves none`, so the two spellings stay apart: the
> phrase for messages, the dashed word for the command line.

## What "done" meant

The chapter's first test asks for one thing above all: a name that isn't a choice is refused, and
the refusal lists the names that are.

**`crates/flora-core/tests/ch02.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02/crates/flora-core/tests/ch02.rs))

```rust
r.err.contains(r#"phyllo "spiral" is not one of planar, golden, decussate, random."#)
```

The round trip, every value in `ALL` parsing back from its own name, is a unit test inside
`kinds.rs`. It runs over each enum through a generic helper, so a new `kebab_enum!` gets it for one
more line.

## What we have

The library now has its first module about trees. `Named` says what a named choice knows about
itself. `kebab_enum!` writes an enum and everything it needs from a single list. `parse` is the
one way to turn a name into a value, and `UnknownName` is the one way to say it failed. `KINDS`
lists every choice with the type erased, ready for any tool. And every tool now ends through
`cli::finish`.

From the repository root:

```console
$ cargo run --bin flora-kinds
phyllo: planar golden decussate random
foliage-kind: needles leaves none
tier: primary detail
$ cargo run --bin flora-kinds -- phyllo spiral
phyllo "spiral" is not one of planar, golden, decussate, random.
$ echo $?
1
$ cargo run --bin flora-kinds -- foliage-kind needles
needles
$ cargo run --bin flora-kinds -- colour red
"colour" is not a kind. Kinds are phyllo, foliage-kind, tier.
$ cargo run --bin flora-kinds -- phyllo
usage: flora-kinds [<kind> <name>]
$ echo $?
2
$ cargo run --bin flora -- --help
flora         lists the tools
flora-kinds   lists every named choice, or checks one
```

A named choice is only one shape a field can take. The next chapter declares the rest: whole
numbers and decimals with hard ranges, booleans, and these enums, each with a default, a tier and
a label. `Tier`, defined here without a use yet, is where it starts to matter.
