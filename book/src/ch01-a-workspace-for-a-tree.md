# 1. A workspace for a tree

*Code at [`ch01`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch01).*

This book grows a tree generator one small piece at a time. In each chapter we add one idea to the
library and one command-line tool that uses it. The tool is how we know the chapter is finished: it
runs, it prints something real, and a test runs it the same way you would.

Before there is anything to grow, we need somewhere to put it. This chapter builds that place: a
Cargo workspace, a library crate with a single module, the first binary, and a way to test
binaries from the outside. The binary is called `flora`. It prints its version, and it lists the
tools built so far. Right now that list has one entry: `flora` itself.

That sounds like very little. But every later chapter depends on the decisions made here: where
the code lives, what a tool returns when it fails, how a test starts a binary, and how the tool
list grows without anyone forgetting to update it.

## A workspace with one member

The repository root holds a manifest with no package in it:

**`Cargo.toml`**

```toml
[workspace]
members = ["crates/flora-core"]
resolver = "3"

[workspace.package]
version = "0.1.0"
edition = "2024"
```

This is a *virtual* workspace ([RPL 14.3](https://doc.rust-lang.org/book/ch14-03-cargo-workspaces.html)).
There is one member today. Later in the book, a thin crate for a C interface joins it. The
crates will share one `Cargo.lock` and one `target/` directory, and each new one will depend on
the core crate by path. Starting with a workspace now means none of the existing paths
move when they arrive.

`resolver = "3"` is set by hand because a virtual manifest has no edition for Cargo to infer it
from. The `[workspace.package]` table holds the values every member should agree on. The member
inherits them instead of repeating them:

**`crates/flora-core/Cargo.toml`**

```toml
[package]
name = "flora-core"
version.workspace = true
edition.workspace = true
publish = false
```

`publish = false` says what this crate is: a project crate, not a crates.io library. It keeps a
stray `cargo publish` from doing anything.

There is no `[dependencies]` table. Chapter 1 uses only the standard library. The project keeps a
short list of crates it allows: `serde` and `serde_json` for reading species as JSON (from
chapter 5), and `insta` for snapshot tests (later, as a dev-dependency). Anything else needs a
reason. A small, fixed list keeps the build fast, and it keeps the reader's attention on the
design rather than on someone else's API.

## One library, many binaries

Inside `crates/flora-core` the layout is the one Cargo gives you for free:

**`crates/flora-core/`**

```
crates/flora-core/
├── Cargo.toml
├── src/
│   ├── lib.rs
│   ├── cli.rs
│   └── bin/
│       └── flora.rs
└── tests/
    ├── ch01.rs
    └── common/
        └── mod.rs
```

`src/lib.rs` is the library crate, `flora_core`. Every file in `src/bin/` is a separate binary
crate. Cargo names each binary after its file, so `src/bin/flora.rs` becomes `flora`, and next
chapter's `src/bin/flora-schema.rs` becomes `flora-schema`. No `[[bin]]` tables are needed.

A binary uses the library the way any outside user would: through `flora_core::` and only through
its public items. That is the module privacy of
[RPL 7.2](https://doc.rust-lang.org/book/ch07-02-defining-modules-to-control-scope-and-privacy.html)
doing real work. If a tool needs something, the library has to offer it on purpose. The tools
can't reach into private helpers, so every tool is also a small proof that the public API is
enough.

The library root is three lines:

**`crates/flora-core/src/lib.rs`**

```rust
//! The flora core: species in, engine parameters out.
#![deny(missing_docs)]

pub mod cli;
```

The first line states what the whole crate is for. A species goes in. Flat numbers that a tree
builder can use come out. Everything in Part I fills in that sentence.

`#![deny(missing_docs)]` turns a missing `///` comment on any public item into a compile error.
The library's public surface is small now. It will grow by a module or two per chapter, and it is
easier to keep every item documented from the start than to catch up later. The lint applies to
the library crate only. The binaries are separate crates, so they are not bound by it, although
each still opens with a `//!` line that says what it does.

## The first module: things every tool shares

`src/cli.rs` holds the few facts that all the command-line tools must agree on:

**`crates/flora-core/src/cli.rs`**

```rust
//! Shared pieces of the command-line tools.

/// Success.
pub const EXIT_OK: u8 = 0;
/// Bad input; the messages go to stderr.
pub const EXIT_INVALID: u8 = 1;
/// Bad arguments; the usage line goes to stderr.
pub const EXIT_USAGE: u8 = 2;

/// Every tool built so far, as (binary, one-line purpose). Each chapter adds its own.
pub const TOOLS: &[(&str, &str)] = &[("flora", "lists the tools")];
```

There are two ideas here.

The first is the exit codes. Every tool in this book says how it went the same way. `0` means it
worked. `1` means the input was wrong: a species file with a bad field, say. `2` means you called
the tool wrong. That split matters to a script. "Your file is invalid" and "you typed the wrong
flag" call for different fixes, so they deserve different codes.

`flora` never reads input, so it never uses `EXIT_INVALID`. The constant is declared anyway,
because it belongs to the contract shared by all the tools, not to this one binary. The tools that
read species files will return it.

The codes are `u8` rather than `i32` because that is what `std::process::ExitCode::from` takes.
Keeping the type the API wants means no casts at the call site.

The second idea is `TOOLS`. It's a `const` slice of pairs: the binary's name and one line about
what it does. Two parts of the project read it. The `flora` binary prints it as its help text, and
the tests check that the help really lists every entry. Each chapter adds one pair. The list of
tools therefore exists in exactly one place, and it can't drift away from what the help shows.

A `const` slice of tuples is the plainest shape that works. No struct, no trait, no registry
type. When a tool needs more than a name and a sentence, the shape can change. Until then, a pair
is enough.

These constants sit at the top of the file, each with its own doc line. This is a habit the whole
codebase follows: magic numbers and tunable values get a name and live in a block at the top,
after the imports, where a reader finds them first.

## The binary

**`crates/flora-core/src/bin/flora.rs`**

```rust
//! `flora`: the version, and the list of tools built so far.

use flora_core::cli::{EXIT_OK, EXIT_USAGE, TOOLS};
use std::process::ExitCode;

const USAGE: &str = "usage: flora [--help | --version]";
const NAME_WIDTH: usize = 14;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match (args.next().as_deref(), args.next()) {
        (None | Some("-h" | "--help"), None) => {
            TOOLS
                .iter()
                .for_each(|(name, purpose)| println!("{name:<NAME_WIDTH$}{purpose}"));
            ExitCode::from(EXIT_OK)
        }
        (Some("-V" | "--version"), None) => {
            println!("flora {}", env!("CARGO_PKG_VERSION"));
            ExitCode::from(EXIT_OK)
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(EXIT_USAGE)
        }
    }
}
```

`main` returns `ExitCode`. That is the standard library's way to choose a process exit status
without calling `std::process::exit`, which would skip destructors. Returning a value from `main`
also keeps every exit path visible as an arm of one `match`.

The version string comes from `env!("CARGO_PKG_VERSION")`, which Cargo fills in at compile time.
The crate inherits its version from the workspace, so the workspace manifest is the one place to
change it.

The help text pads each name to `NAME_WIDTH` columns. The format string reads the width from a
named constant (`{name:<NAME_WIDTH$}`), so the number 14 lives in the const block and nowhere else.

### Matching on two arguments

The interesting line is the `match`. The tool needs to know two things about its arguments: what
the first one is, and whether there is a second. It accepts at most one, so anything past the first
is an error, whatever it says.

- `args.next()` gives `Option<String>`. String literal patterns can't match a `String`, so
  `as_deref()` turns it into `Option<&str>`.
- The second element only needs to be `None` or not. It stays an `Option<String>`, and no arm ever
  looks inside it.
- Tuple elements are evaluated left to right, so the first `next()` really is the first argument.
- Or-patterns nest. `None | Some("-h" | "--help")` says "no argument, or a help flag" in one arm.

The `_` arm catches everything else: an unknown flag, or a valid flag followed by anything. It
prints the usage line to stderr and returns `EXIT_USAGE`. No arguments at all shows the help and
exits 0: asking a tool with nothing to do for help is normal, not a mistake.

> **Review lesson: match the shape of the data to the question**
>
> The first version collected the arguments twice, into a `Vec<String>` and then a `Vec<&str>`,
> just so a slice pattern had something to match. Two allocations to answer two small questions.
>
> **Before:** **`crates/flora-core/src/bin/flora.rs`** at `ch01-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch01-impl/crates/flora-core/src/bin/flora.rs))
>
> ```rust
> let args: Vec<String> = std::env::args().skip(1).collect();
> match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
>     [] | ["-h" | "--help"] => {
>     // …
>     ["-V" | "--version"] => {
> ```
>
> **After:** **`crates/flora-core/src/bin/flora.rs`** at `ch01-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch01-simplify/crates/flora-core/src/bin/flora.rs))
>
> ```rust
> let mut args = std::env::args().skip(1);
> match (args.next().as_deref(), args.next()) {
>     (None | Some("-h" | "--help"), None) => {
>     // …
>     (Some("-V" | "--version"), None) => {
> ```
>
> Both accept the same arguments. Pulling exactly two items off the iterator and matching a tuple
> says only what the tool needs to know, and it allocates nothing.

## Testing a binary from the outside

Each chapter ends with a binary that works. "Works" has to mean something a machine can check, so every chapter starts with a test that runs its binary as a separate process.

These are integration tests, in `tests/` ([RPL 11.3](https://doc.rust-lang.org/book/ch11-03-test-organization.html)).
Each file there is its own crate, and Cargo builds the package's binaries before it runs them. It
also tells the test where each binary ended up, through an environment variable read at compile
time:

**`crates/flora-core/tests/ch01.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch01/crates/flora-core/tests/ch01.rs))

```rust
const FLORA: &str = env!("CARGO_BIN_EXE_flora");
```

The path is absolute and always correct for the current profile and target. There's no guessing
at `target/debug/`, and no `cargo run` inside a test.

Starting a process and collecting its output takes a few lines, and every chapter needs them. They
live in `tests/common/mod.rs`. Putting them in a `common/` directory with a `mod.rs`, rather than in
`tests/common.rs`, is the RPL 11.3 trick that stops Cargo from treating the helpers as one more test
crate. Each test file pulls them in with `mod common;`.

The helper has one struct and one function:

**`crates/flora-core/tests/common/mod.rs`**

```rust
use std::process::Command;

/// What a finished binary run left behind.
pub struct Ran {
    pub code: i32,
    pub out: String,
    pub err: String,
}

/// Runs `exe` with `args` and captures its exit code, stdout and stderr.
pub fn run(exe: &str, args: &[&str]) -> Ran {
    let o = Command::new(exe)
        .args(args)
        .output()
        .expect("binary starts");
    Ran {
        code: o.status.code().expect("exited normally"),
        out: String::from_utf8(o.stdout).expect("utf-8 stdout"),
        err: String::from_utf8(o.stderr).expect("utf-8 stderr"),
    }
}
```

`Ran` holds exactly what a test looks at: the exit code and the two output streams, already turned
into `String`s. Most assertions compare a tuple of these, so one line checks both the code and the
text. Here is the line that defines "done" for `--version`:

**`crates/flora-core/tests/ch01.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch01/crates/flora-core/tests/ch01.rs))

```rust
assert_eq!((r.code, r.out.trim()), (0, "flora 0.1.0"));
```

The other tests check that the help lists every entry in `TOOLS`, that no arguments gives the same
output as `--help`, and that an unknown flag or an extra argument exits with 2 and prints the
usage line. They are in `tests/ch01.rs`.

> **Review lesson: a test that can't fail proves nothing**
>
> The help test first checked that each tool's name appeared somewhere in the output. Every tool in
> this book starts with `flora`, so once `flora-schema` is listed, the check for `flora` passes
> whatever the help says about it.
>
> **Before:** **`crates/flora-core/tests/ch01.rs`** at `ch01-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch01-impl/crates/flora-core/tests/ch01.rs))
>
> ```rust
> .for_each(|(name, _)| assert!(r.out.contains(name), "{name}"));
> ```
>
> **After:** **`crates/flora-core/tests/ch01.rs`** at `ch01-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch01-simplify/crates/flora-core/tests/ch01.rs))
>
> ```rust
> .for_each(|(name, _)| {
>     assert!(r.out.lines().any(|l| l.split_whitespace().next() == Some(name)), "{name}")
> });
> ```
>
> Comparing the first word of each line means every name has to start a line of its own.

> **Review lesson: don't write helpers for later**
>
> The first draft of `common/mod.rs` carried a `spec` helper for the chapters that will read species
> files, plus an `allow(dead_code)` to hush the warning, since nothing called it yet.
>
> **Before:** **`crates/flora-core/tests/common/mod.rs`** at `ch01-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch01-impl/crates/flora-core/tests/common/mod.rs))
>
> ```rust
> #![allow(dead_code)] // not every test file uses every helper
>
> use std::process::Command;
> // …
>
> /// Absolute path of the fixture `tests/specs/<name>.json`.
> pub fn spec(name: &str) -> String {
>     format!("{}/tests/specs/{name}.json", env!("CARGO_MANIFEST_DIR"))
> }
> ```
>
> **After:** **`crates/flora-core/tests/common/mod.rs`** at `ch01-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch01-simplify/crates/flora-core/tests/common/mod.rs))
>
> ```rust
> use std::process::Command;
> // …
>         err: String::from_utf8(o.stderr).expect("utf-8 stderr"),
>     }
> }
> ```
>
> An `allow` like that also hides the next real warning. The helper comes back in the chapter that
> first reads a file, shaped by what that chapter actually needs.

## What we have

One library crate with one public module, whose exit codes and tool list every tool will share. One
binary that prints that list, and one test helper that runs any binary. In the next chapter the
list gains `flora-schema`, the first tool that knows something about trees: its `kinds` subcommand
lists the named choices a species can make, such as how its branches are arranged around the stem.

From the repository root:

```console
$ cargo run --bin flora -- --version
flora 0.1.0
$ cargo run --bin flora -- --help
flora         lists the tools
$ cargo run --bin flora -- --help extra
usage: flora [--help | --version]
$ echo $?
2
```
