# A workspace and one binary

*Code at [`ch01`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch01). · [Contents](../TOC.md)*

This book grows plants. You write a species as JSON (how deep it branches, how its leaves sit, how
thick its stem starts) and the library turns it into a low-poly mesh, which is game-graphics talk for a
surface made of as few polygons as you can get away with. That's a long way off. First the code
needs somewhere to live and a way in from the outside.

The way in is one program, `sampler`. You hand it a species file. It hands back the species with
every default filled in, or every mistake in it. There are no subcommands and no flags, so the first
thing worth pinning down is what happens when you get even that one argument wrong:

```console
$ cargo run -q --bin sampler
usage: sampler <species.json>
```

That line on stderr, and exit code 2, is what "done" means for this chapter. Getting there takes a
workspace, a library crate with a binary attached, and a test that runs the binary the way you would.

## The workspace

Cargo can hold several crates in one workspace, sharing one `Cargo.lock` and one `target/`. Here
there's one crate so far. Part III brings a second, a thin wrapper that hands meshes to a Zig app
across the C ABI. That's short for *application binary interface*, and it is to compiled code what an
API is to source: the rules for where arguments and return values go, and how a struct is laid out in
memory ([RPL 20.1](https://doc.rust-lang.org/book/ch20-01-unsafe-rust.html#using-extern-functions-to-call-external-code)).
Both crates should build against exactly the same dependencies, and that's what a workspace guarantees
([RPL 14.3](https://doc.rust-lang.org/book/ch14-03-cargo-workspaces.html)).

**`Cargo.toml`**

```toml
[workspace]
members = ["crates/flora-core"]
resolver = "3"

[workspace.package]
version = "0.1.0"
edition = "2024"
```

This is a *virtual* manifest: it has a `[workspace]` but no `[package]`, so the root isn't a crate
itself. That's also why `resolver = "3"` is spelled out. A package would get the resolver from its
edition; a virtual manifest has no edition to read, and without the line Cargo falls back to the oldest
resolver and warns about it.

`[workspace.package]` holds what every member shares. The member opts in field by field:

**`crates/flora-core/Cargo.toml`**

```toml
[package]
name = "flora-core"
version.workspace = true
edition.workspace = true
publish = false

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"

[dev-dependencies]
insta = "1"
```

`version.workspace = true` reads "whatever the workspace says". Bump the version once at the root and
every crate follows. `publish = false` keeps a stray `cargo publish` from sending a book project to
crates.io.

The dependency list is short on purpose: every crate in it is one more thing to learn before you can
read the code. `serde` and `serde_json` earn their place on the first
day: reading JSON into typed structs, with errors that say which line went wrong, is a solved problem,
and solving it again would teach you nothing about plants. `insta` is a dev-dependency, so it's never
built into the library. It does snapshot testing, and it waits for Part II, where a whole mesh is too
big to check by hand.

## A library with a binary attached

The crate is a library first. Everything that knows about plants lives there, where tests and other
crates can reach it.

**`crates/flora-core/src/lib.rs`**

```rust
//! The flora core: species in, meshes out.
#![deny(missing_docs)]

pub mod species;
```

Three lines. `//!` documents the crate itself, and `#![deny(missing_docs)]` (the `!`
makes it an inner attribute, applying to the whole crate) turns every undocumented public item into a
compile error. A library that a book walks through had better explain its own API, and this way the
compiler keeps score. `pub mod species;` declares the one module, whose file is
`src/species/mod.rs`. It holds the species format, and it's what the next eight chapters are about
([RPL 7.2](https://doc.rust-lang.org/book/ch07-02-defining-modules-to-control-scope-and-privacy.html)
covers how `mod` maps to files).

The binary lives in `src/bin/sampler.rs`. There's no `[[bin]]` section in the manifest: Cargo treats
every file in `src/bin/` as a binary named after the file. Each one is its own crate that depends on
the library, so `sampler` reaches in through `flora_core::…` (the hyphen in the package name becomes
an underscore) and sees only what's `pub`, the same as any other user would.

## The sampler

Here's the whole binary. The calls into `species` belong to later chapters; this one is about the
shape around them.

**`crates/flora-core/src/bin/sampler.rs`**

```rust
//! `sampler`: reads one species file, prints it resolved, and says what is wrong with it.

use flora_core::species::classes::advise;
use flora_core::species::load;
use std::process::ExitCode;

/// Bad input: the messages go to stderr.
const EXIT_INVALID: u8 = 1;
/// Bad arguments: the usage line goes to stderr.
const EXIT_USAGE: u8 = 2;
const USAGE: &str = "usage: sampler <species.json>";

/// What a successful run prints: data on stdout, advice for people on stderr.
struct Sampled {
    out: String,
    err: String,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(Sampled { out, err }) => {
            print!("{out}");
            eprint!("{err}");
            ExitCode::SUCCESS
        }
        Err((code, message)) => {
            eprintln!("{message}");
            ExitCode::from(code)
        }
    }
}

fn run(args: &[String]) -> Result<Sampled, (u8, String)> {
    let [path] = args else {
        return Err((EXIT_USAGE, USAGE.to_owned()));
    };
    let json = std::fs::read_to_string(path)
        .map_err(|e| (EXIT_INVALID, format!("cannot read {path}: {e}.")))?;
    let resolved = load(&json).map_err(|e| (EXIT_INVALID, e.to_string()))?;
    let advice = advise(&resolved);
    let out =
        serde_json::to_string_pretty(&resolved).expect("a resolved species serializes") + "\n";
    let err = advice
        .warnings
        .iter()
        .map(|warning| format!("warning: {warning}\n"))
        .chain(
            advice
                .alien
                .iter()
                .map(|trait_| format!("alien: {trait_}\n")),
        )
        .collect();
    Ok(Sampled { out, err })
}
```

### Names at the top

The file opens with a block of named constants: the two failure codes and the usage line. They sit
after the imports, where you'd look for anything you might want to change. A bare `2` in the middle of
`run` would make you wonder whether it's a count, an index or an exit code; `EXIT_USAGE` doesn't. The
codes are `u8` because that's what `ExitCode::from` takes, and success doesn't need a name because
`ExitCode::SUCCESS` already has one.

> **Review lesson: a doc comment documents one item**
>
> Three exit codes shared one line and one doc comment. A `///` comment attaches to the item right
> after it, so `EXIT_INVALID` and `EXIT_USAGE` had no docs at all; the comment only looked as if it
> covered them.
>
> **Before:** **`crates/flora-core/src/cli.rs`**
>
> ```rust
> /// Exit codes: success, bad input (messages on stderr), bad arguments.
> pub const EXIT_OK: u8 = 0; pub const EXIT_INVALID: u8 = 1; pub const EXIT_USAGE: u8 = 2;
> ```
>
> **After:** **`crates/flora-core/src/cli.rs`**
>
> ```rust
> /// Success.
> pub const EXIT_OK: u8 = 0;
> /// Bad input; the messages go to stderr.
> pub const EXIT_INVALID: u8 = 1;
> /// Bad arguments; the usage line goes to stderr.
> pub const EXIT_USAGE: u8 = 2;
> ```
>
> Each code now says what it means where it's declared. With `#![deny(missing_docs)]` on the crate,
> the old line doesn't even compile: two of its three items are undocumented.

### One exit path

`main` returns `ExitCode`. That's the whole trick of this chapter.

The obvious alternative is `std::process::exit(2)` wherever something goes wrong. It works, but it
ends the process on the spot: no destructors run, and whoever reads the code has to hunt for every
place the program might stop. Here there's exactly one. Every outcome, good or bad, becomes a value
that `run` returns, and `main` turns that value into output and an exit code in one `match`.

`run` decides; it never prints. `main` prints; it never decides. When a later chapter adds a new way
to fail, it adds a `map_err` inside `run`, and `main` doesn't change.

The error type is a plain tuple, `(u8, String)`: the exit code and the message, paired at the moment
the failure happens. `map_err` does the pairing. A file that can't be read becomes
`(EXIT_INVALID, "cannot read nope.json: …")`, and `?` returns it straight out of `run`
([RPL 9.2](https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html)).

If you come from JavaScript, this is the part that looks most foreign. The same generator in JS
reports a bad species like this:

**`src/core/schema.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/schema.js))

```js
function grow(spec,seed,opts){
  const r=resolve(spec,opts&&opts.user);
  if(r.errors.length)throw new Error('Species “'+(spec.name||spec.id)+'” is invalid:\n'+r.errors.join('\n'));
  return Object.assign(build(toEngine(r.R,seed,opts&&opts.colour)),{resolved:r});
}
```

Nothing in `grow`'s signature says it can fail; the JSDoc's `@throws` is a promise, not a check. A
caller who forgets the `try` gets a stack trace instead of a message. In Rust the failure is part of
the return type. `main` can't reach the `Sampled` without unwrapping the `Result`, and unwrapping it
with `match` means writing the `Err` arm too. `?` keeps the happy path as short as the JS one, and the
error still can't slip past unseen.

### Exactly one argument

`run` starts with a `let … else`:

**`crates/flora-core/src/bin/sampler.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch01/crates/flora-core/src/bin/sampler.rs))

```rust
let [path] = args else {
    return Err((EXIT_USAGE, USAGE.to_owned()));
};
```

`[path]` is a slice pattern. It matches a slice of exactly one element and binds that element to
`path`. No arguments, or two, and the pattern fails, so the `else` block runs, and it has to leave the
function (the compiler checks). After that line, `path` is simply there, with no index and no
`unwrap`.

`main` collects the arguments into a `Vec<String>` and lends `run` a slice of it. Taking `&[String]`
instead of reading `std::env::args()` itself also keeps `run` free of the process around it.

### Data out, a pipeline for the rest

The last half of `run` hands the file to the library. `load` parses and resolves the species
(Chapters 5 and 7), `advise` compares it with what real plants do (Chapter 8), and
`serde_json::to_string_pretty` writes it back out (Chapter 9). The `expect` there is the one place a
failure would be a bug rather than bad input: a resolved species is built by this crate, and it always
serializes.

The advice becomes stderr text without a loop or a `let mut`:

**`crates/flora-core/src/bin/sampler.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch01/crates/flora-core/src/bin/sampler.rs))

```rust
let err = advice
    .warnings
    .iter()
    .map(|warning| format!("warning: {warning}\n"))
    .chain(
        advice
            .alien
            .iter()
            .map(|trait_| format!("alien: {trait_}\n")),
    )
    .collect();
```

Two lists turn into lines, `chain` puts one after the other, and `collect` gathers them into one
`String` (`String` implements `FromIterator<String>`, and `Sampled`'s field type tells `collect`
which one to build). The imperative version would start with `let mut err = String::new()` and
`push_str` into it from two loops. Here `err` is never half-built. That habit, values built in one go
rather than filled in step by step, runs through the whole crate.

## Testing a binary from the outside

Integration tests live in `tests/`, and each file there is a crate of its own that sees the library
like any user would ([RPL 11.3](https://doc.rust-lang.org/book/ch11-03-test-organization.html)). The
binary is another matter. Nothing in `src/bin/sampler.rs` can be imported, so the tests don't try. They
run `sampler` as a separate process, hand it arguments, and check what comes out: exit code, stdout,
stderr. That's the same contract you see from a shell, so it's the right thing to pin.

To run the binary, a test needs to know where Cargo put it:

**`crates/flora-core/tests/sampler.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch01/crates/flora-core/tests/sampler.rs))

```rust
const SAMPLER: &str = env!("CARGO_BIN_EXE_sampler");
```

When Cargo compiles integration tests, it builds the package's binaries first and sets
`CARGO_BIN_EXE_<name>` to the absolute path of each one. `env!` reads that variable at compile time,
which is why the result can be a `const`. No guessing at `target/debug` versus `target/release`, and no
stale binary: if you rename `sampler`, the test stops compiling instead of quietly running something
old.

The first test asks for the usage line with no arguments and with two, and checks
`assert_eq!(code, 2, "{args:?}");` for both.

Test helpers have a way of growing ahead of their callers.

> **Review lesson: don't silence a warning to keep a helper for later**
>
> Each test file that says `mod common;` compiles the whole module. A helper written for tests to come, `spec`, had no caller yet, so a blanket
> `allow(dead_code)` kept the build quiet.
>
> **Before:** **`crates/flora-core/tests/common/mod.rs`**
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
> **After:** **`crates/flora-core/tests/common/mod.rs`**
>
> ```rust
> use std::process::Command;
> // …
>         err: String::from_utf8(o.stderr).expect("utf-8 stderr"),
>     }
> }
> ```
>
> With the helper gone, the `allow` goes too, and the compiler is back to flagging any helper nobody
> calls. A helper earns its place when its first caller arrives, shaped by what that caller needs.

## Running it

From the repository root, with no argument:

```console
$ cargo run --bin sampler
   Compiling flora-core v0.1.0 (…/fractal-flora-rs/crates/flora-core)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.08s
     Running `target/debug/sampler`
usage: sampler <species.json>
$ echo $?
2
```

The first three lines are Cargo's; the last is `sampler`'s, on stderr. Hand it a file that isn't
there, and the error says which one:

```console
$ cargo run -q --bin sampler -- nope.json
cannot read nope.json: No such file or directory (os error 2).
$ echo $?
1
```

And hand it a real species. `examples/sunflower.json` is short, because it only says how a sunflower
differs from a generic herb. *Herb* is meant the botanist's way, a plant without a lasting woody stem,
and not only the kind you cook with. A sunflower can grow taller than you and still be one: the whole
stem dies at the end of the season.

**`examples/sunflower.json`**

```json
{
  "id": "sunflower",
  "name": "Sunflower",
  "class": "herb",
  "form": { "trunkLen": 40, "baseR": 1.2, "angle": 50 },
  "foliage": { "perTip": 8, "size": 5 }
}
```

`sampler` prints it back with everything filled in:

```console
$ cargo run -q --bin sampler -- examples/sunflower.json
{
  "id": "sunflower",
  "class": "herb",
  "form": {
    "depth": 6,
    "kids": 2,
    "phyllo": "golden",
    "angle": 50.0,
    "deflect": 0.15,
    "lenSide": 0.618,
    "lenLead": 0.82,
    "radSide": 0.618,
    "trunkLen": 40.0,
    "baseR": 1.2,
    "curl": 0.0,
    "minR": 0.02
  },
  "world": {
    "gravity": 0.15,
    "light": 0.8,
    "prune": 0.0
  },
  "noise": {
    "jitter": 9.0,
    "death": 0.3,
    "lenNoise": 0.15,
    "wobble": 0.12
  },
  "wood": {
    "domes": true,
    "taper": "continuous"
  },
  "foliage": {
    "kind": "leaves",
    "perTip": 8,
    "size": 5.0
  }
}
$ echo $?
0
```

Five numbers went in; over two dozen fields came out, and stderr stayed empty because a sunflower is a
perfectly ordinary herb. One line went missing on the way: `name`. The format reads it and drops it,
because a label for people has no say in the mesh.

Every one of those fields has a type, a default and a range, and the rest of Part I is about where
they come from. It starts with the words in that output that aren't numbers:
`herb`, `golden`, `continuous`, `leaves`. Each is a choice from a fixed list, and the next chapter
makes each list an enum.

---

Next: [Chapter 2, Named choices](ch02-named-choices.md) · [Contents](../TOC.md)
