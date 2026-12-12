# 2. Field kinds as types

A species makes a few choices that are names, not numbers. How do the branches step around the
stem? `planar`, `golden`, `decussate` or `random`. What grows at the tips? `needles`, `leaves` or
`none`. In a species file these arrive as strings. Inside the program they should not stay
strings.

A string can hold anything. If the arrangement of branches were a `String`, every piece of code
that used it would have to ask "is this one of the four?" and decide what to do when it isn't. A
typo like `"golden "` would travel deep into the tree builder before anyone noticed. The fix is old
and simple: check the name once, at the edge, and turn it into a value that can only be one of the
four.

This chapter does that for every named choice. Each one becomes an enum. Its names parse and print
the same way, and there is one list of them, so parsing and printing can't drift apart. The binary
is `flora-kinds`. With no arguments it lists every choice and its names. Given a choice and a name,
it either echoes the name back or tells you which names it would have taken.

## An enum is the type

The first step is no surprise to a reader of [RPL 6.1](https://doc.rust-lang.org/book/ch06-01-defining-an-enum.html):
an enum `Phyllo` with four fieldless variants, `Planar`, `Golden`, `Decussate` and `Random`.
`Phyllo` is short for phyllotaxis, the way a plant arranges what grows from its stem. A
`Phyllo` can't be `"spiral"`. The compiler checks every `match` on it for all four cases, and it
costs one byte.

The trouble starts at the edges. A species file says `"golden"`, so something must turn that text
into `Phyllo::Golden`. An error message, or a JSON file written back out, needs the reverse. A help
line or a panel's drop-down needs the full list. Written by hand, that is three places that each
spell out the same four names:

- a `FromStr` impl with a `match` from text to variant,
- a `Display` impl with a `match` from variant to text,
- a list of every variant, for help text and error messages.

Add a fifth variant and forget one of the three, and the program still compiles. It just can't
parse the new name, or can't print it, or leaves it out of the help. The rest of the chapter is
about making that mistake impossible.

## What every named choice has in common

The shared shape goes in a trait, in `src/kinds.rs`:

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

Most of the trait is associated constants, not methods. That fits the data. The list of values and
the list of names don't depend on any particular value, and they never change while the program
runs. Like the arrays of [RPL 3.2](https://doc.rust-lang.org/book/ch03-02-data-types.html), they
have a fixed length known at compile time. Here they are borrowed as `'static` slices, so a function
can take any `Named` type and walk its values without allocating.

`WHAT` is the name of the choice itself. It exists for messages: an error should say *which*
choice was wrong, not just which name.

`as_str` takes `self` by value and returns `&'static str`. The names are string literals baked into
the binary, so there is nothing to borrow from `self` and no need for an owned `String`.

The supertraits each pay for something:

- `Copy`, because these are small fieldless enums, and `as_str(self)` should not consume anything
  a caller still wants.
- `Eq`, because a round trip is checked by comparing values.
- `Debug`, so test failures can print the values.
- `'static`, because `ALL` is a `&'static [Self]`, and a slice that lives forever can only hold a
  type that does too.

`FromStr` and `Display` are not supertraits. Every enum gets both, as you'll see, but the trait
doesn't need them to do its own job.

## One parser for all of them

Given `ALL` and `as_str`, parsing is the same for every enum: find the value whose name matches.
So it is written once, as a generic function:

```rust
pub fn parse<T: Named>(s: &str) -> Result<T, UnknownName> {
    // …
}
```

The body is a short iterator chain over `T::ALL`. It is in `src/kinds.rs`.

The error type carries what a person needs to fix the input:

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
```

Only `got` is owned. It came from the input, so it must be copied out. `what` and `allowed` point
straight at the trait's constants. `UnknownName` implements `Display` and `std::error::Error`, and
its message reads:

```
phyllo "spiral" is not one of planar, golden, decussate, random.
```

An error message that lists the right answers saves a trip to the documentation. Since the list is
`T::NAMES`, it is always the current list.

Names are matched exactly. `"Golden"`, `" golden"` and `""` are all refused, and a unit test in
`src/kinds.rs` pins that down. Folding case or trimming spaces would make the parser friendlier,
but it would also mean that a species file could spell the same choice several ways. Printing
would then no longer give back what was read, and the round trip this chapter is built on would
break.

## One list, generated: `kebab_enum!`

The trait says what every named enum must provide. It doesn't stop the three hand-written lists
from drifting apart: `ALL`, `NAMES` and the `match` in `as_str` would still be typed separately.
The cure is to write the list once and generate the rest from it. That is pattern [P1] in the
project's [patterns list](https://github.com/Webstep/bonsai-gen-rs/blob/main/docs/rust-patterns.md).

Here are both enums the seedling schema needs, as they appear in `src/kinds.rs`:

```rust
kebab_enum! {
    /// The azimuth step from one fork to the next.
    pub enum Phyllo: "phyllo" { Planar => "planar", Golden => "golden", Decussate => "decussate", Random => "random" }
}

kebab_enum! {
    /// Which foliage a plant carries.
    pub enum FoliageKind: "foliage kind" { Needles => "needles", Leaves => "leaves", None => "none" }
}
```

Each line pairs a variant with its external name. The string after the colon is `WHAT`. From that
one list, the macro writes:

- the enum, with `Clone, Copy, Debug, PartialEq, Eq, Hash` derived, and a doc line on each variant
  that shows its name (the crate denies missing docs, so the variants need one);
- `impl Named`, with `ALL` and `NAMES` built from the same list, in the same order;
- `impl FromStr`, which calls `kinds::parse`;
- `impl Display`, which writes `as_str()`.

Its matcher is a single rule:

```rust
#[macro_export]
macro_rules! kebab_enum {
    ($(#[$meta:meta])* $vis:vis enum $name:ident : $what:literal { $($variant:ident => $text:literal),+ $(,)? }) => {
        // …
    };
}
```

`$(#[$meta:meta])*` passes doc comments and other attributes through to the enum. `$vis:vis` lets
the caller choose `pub` or not. `$(,)?` accepts a trailing comma. Every variant appears once in
the input, and the expansion repeats the `$variant => $text` pairs wherever a list is needed. The
lists can't disagree, because there is only one of them.

Why a declarative macro and not a derive? A `#[derive(Named)]` would need a procedural macro, and
that means its own crate plus `syn` and `quote`. The project keeps a short list of allowed crates,
and neither is on it. `macro_rules!` ([RPL 20.5](https://doc.rust-lang.org/book/ch20-05-macros.html))
is in the language, and for "repeat this list in four places" it is enough.

### A macro runs in someone else's scope

A `macro_rules!` macro expands at the call site, and the names in its expansion are looked up
there. So the body of `kebab_enum!` never says `Named` or `parse` on its own. It says
`$crate::kinds::Named` and `$crate::kinds::parse`, and `$crate` always means the crate that
defines the macro, wherever it is used.

The first version still had one bare name. `FromStr::from_str` was declared to return
`Result<Self, Self::Err>`. That works until the macro is called in a module with its own `Result`
alias in scope, such as the common `type Result<T> = std::result::Result<T, MyError>;`. Then
`Result` means the caller's alias, which takes one type parameter, and the expansion fails to
compile. The review pass changed it to the full path:

```rust
fn from_str(s: &str) -> ::core::result::Result<Self, Self::Err> { $crate::kinds::parse(s) }
```

It also added a test module that declares exactly such an alias and then calls the macro. That
test has no assertions. It passes by compiling.

One more name deserves a look. `FoliageKind` has a variant called `None`. Inside the generated
code every variant is written `Self::None`, so it never clashes with `Option::None`. A caller who
writes `use FoliageKind::*` would shadow `None` in their own module, so don't do that.

## Erasing the type for the tool

`flora-kinds` lists every choice and can check a name against any of them. That means walking a
list of *different* enum types. `Phyllo` and `FoliageKind` share a trait, but a `&[&dyn Named]`
isn't possible: `Named` has associated constants, and its supertrait `Copy` requires `Sized`.
Either one is enough to keep it from being used as a trait object.

The answer is to erase the type by hand, into a plain struct:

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
```

The two string fields are copied straight from the trait. The interesting one is `check`. It is
a function pointer that runs the real, typed `parse::<T>` and throws away the value, keeping only
"accepted" or the error. A `Kind` is built by a generic `const fn`:

```rust
pub const fn kind<T: Named>() -> Kind {
    Kind {
        what: T::WHAT,
        names: T::NAMES,
        check: |s| parse::<T>(s).map(drop),
    }
}
```

The closure captures nothing, so Rust can coerce it to a plain `fn` pointer, even inside a
`const fn`. `.map(drop)` turns `Result<T, _>` into `Result<(), _>`. One generic function produces
one `Kind` per enum, and because it is `const`, the whole registry can be a constant:

```rust
/// Every named choice in the schema. A new `kebab_enum!` that users pick from belongs here.
pub const KINDS: &[Kind] = &[kind::<Phyllo>(), kind::<FoliageKind>(), kind::<Tier>()];
```

The third entry, `Tier`, is a third `kebab_enum!` with the names `primary` and `detail`. It says
how prominent a field is in a panel, and the field list of the next chapter uses it.

`Kind` also has one method, `arg()`, which turns `what` into its command-line spelling by
replacing spaces with dashes. So `"foliage kind"` is typed as `foliage-kind`.

### The registry moved into the library

In the first working version, `Kind`, `kind` and `KINDS` lived in the binary, as private items of
`flora-kinds.rs`. The dash-spelling was a free function there too, called `arg_name`.

The simplify pass moved all of it into `src/kinds.rs` and made `arg_name` the `arg()` method. The
reason is ownership of a fact. "These are the named choices in the schema" is a fact about the
schema, not about one tool. If it lived in the binary, the next tool that needed it would have to
copy it, and the two copies could drift, which is the same problem `kebab_enum!` solves one level
down. In the library it is public and documented like everything else, so the crate's
`#![deny(missing_docs)]` covers it too.

## One exit path for every tool

The same simplify pass fixed a pattern that chapter 1 started. Here is the old shape of one arm of
`flora-kinds`:

```rust
Some(k) => match (k.check)(name) {
    Ok(()) => {
        println!("{name}");
        ExitCode::from(EXIT_OK)
    }
    Err(e) => {
        eprintln!("{e}");
        ExitCode::from(EXIT_INVALID)
    }
},
```

Every arm of every tool repeated the pair "print to the right stream, return the right code".
That pairing is part of the contract chapter 1 set up: output goes to stdout with `0`, and
messages go to stderr with `1` or `2`. A contract repeated by hand in each arm is a contract
someone will break. So it became one function in `src/cli.rs`:

```rust
/// Ends a tool's run: prints the output, or the message on stderr, and returns the exit code.
pub fn finish(result: Result<String, (u8, String)>) -> ExitCode {
    // …
}
```

A tool now builds a `Result`: the text for stdout, or an exit code paired with the message for
stderr. `finish` does the printing and picks the `ExitCode`, and nothing else does. The `flora`
binary from chapter 1 was rewritten the same way. Its `match` now produces a `Result` for each arm,
and the whole `match` is passed to `finish`.

The error side is a tuple, `(u8, String)`, not a new error type. It holds exactly what `finish`
needs: which code, and what to say. When a tool needs richer errors, the shape can grow. For now
two fields are enough.

## The binary

With the registry in the library and the exit path in `cli`, `flora-kinds` is a `run` function
plus a one-line `main`:

```rust
const USAGE: &str = "usage: flora-kinds [<kind> <name>]";

fn run(args: &[String]) -> Result<String, (u8, String)> {
    match args {
        [] => Ok(KINDS
            .iter()
            .map(|k| format!("{}: {}\n", k.arg(), k.names.join(" ")))
            .collect()),
        [what, name] => {
            let k = KINDS.iter().find(|k| k.arg() == *what).ok_or_else(|| {
                // … the "is not a kind" message, with EXIT_INVALID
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

Chapter 1 went out of its way *not* to collect the arguments into a `Vec`. Here the code does
collect them, and that is the right call for this tool. `flora` only needed to know what its first
argument was and whether a second one existed. `flora-kinds` needs both of its arguments, by name.
A slice pattern like `[what, name]` binds them in one step, and it rejects one argument or three in
the `_` arm without any counting. Taking `&[String]` also keeps `run` apart from the process
environment, so it is a plain function from arguments to a result.

Inside the two-argument arm, `?` does the work. Each step returns early with the error tuple if it
fails: first finding the kind, then checking the name. The happy path reads straight down. A name
that passes is echoed back, which makes the tool usable from a script: it prints the name or it
fails.

The listing prints `k.arg()` and not `k.what`. That came from the review pass: the list should
show what you type, so you can copy `foliage-kind` straight from it.

`TOOLS` in `src/cli.rs` gained its second entry, so `flora --help` now lists the new tool. The
test for "done" was the error a user sees when they ask for a name that isn't there:

```rust
assert!(r.err.contains(r#"phyllo "spiral" is not one of planar, golden, decussate, random."#));
```

The other tests in `tests/ch02.rs` cover the listing, an accepted name, an unknown kind and the
help line. The round trip of every value through `as_str` and `parse` is a unit test in
`src/kinds.rs`, since it tests the library rather than the binary.

## What we have

Every named choice is an enum declared once with `kebab_enum!`. Its names parse and print the same
way because they come from the same list. One generic `parse` refuses anything else with a message
that lists the right answers. A const registry, `KINDS`, erases the types so a tool can walk them
all. And every tool now ends through `cli::finish`.

From the repository root:

```console
$ cargo run --bin flora-kinds
phyllo: planar golden decussate random
foliage-kind: needles leaves none
tier: primary detail
$ cargo run --bin flora-kinds -- phyllo golden
golden
$ cargo run --bin flora-kinds -- phyllo spiral
phyllo "spiral" is not one of planar, golden, decussate, random.
$ echo $?
1
$ cargo run --bin flora-kinds -- foliage-kind cones
foliage kind "cones" is not one of needles, leaves, none.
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

A named choice is one kind of field. The next chapter declares all the fields of the schema, each
with its type, hard range, default, label and the `Tier` from this chapter, so that one
declaration can feed a parser, a checker and a panel alike.
