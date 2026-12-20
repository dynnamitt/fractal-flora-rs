# Platform maths

*Code at [`ch23`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch23). · [Contents](../TOC.md)*

[Chapter 22](ch22-one-stream-per-branch.md) left every branch with numbers of its own, the same on
every machine, because wrapping multiplies and xor-shifts have one right answer and every CPU
gives it.

Floating point is mostly like that too. IEEE 754 requires `+`, `-`, `*`, `/` and `sqrt` to be
correctly rounded: the exact result, rounded to the nearest `f64`. Two machines that agree on the
standard agree on the bits. Rust adds a promise of its own: it never turns `a * b + c` into a fused
multiply-add behind your back, the way a C compiler may, so the rounding you wrote is the rounding
you get.

`sin`, `exp` and `pow` have no such rule. The standard recommends correct rounding for them but
doesn't require it, because it's expensive. So every maths library makes its own trade between
speed and the last bit, and std's `f64::sin` calls whichever library the platform has: glibc on
Linux, Apple's on macOS, the C runtime on Windows, whatever the toolchain bundles on wasm. They
disagree, rarely, in the last bit.

That sounds like nothing, until you grow a tree. Part V will grow a branch as a chain of a few
hundred small steps, each one bending the direction through `sin` and `pow` and feeding the result
into the next. A last-bit difference near the trunk gets carried through every step after it. Most
of the time it stays invisible. Then one day a bud's survival draw sits right at its threshold, one
machine says yes and the other says no, and a whole limb exists on Linux and not on a Mac.

This chapter takes those functions away from the platform. "Done" meant five functions whose bits
are written down and checked:

```rust
insta::assert_snapshot!("portable", lines().collect::<Vec<_>>().join("\n"));
```

## One maths library, everywhere

The fix is to stop asking the platform. The [`libm`](https://crates.io/crates/libm) crate is musl's
maths library ported to Rust: `sin`, `exp`, `pow` and the rest, written out in plain Rust from
nothing but exact steps: IEEE 754's correctly rounded arithmetic and some bit twiddling. Compile
it for x86-64, for ARM or for wasm, and the same steps run in the same order and land on the same
bits. Whether those bits are the closest possible answer doesn't matter here, only that they're the
same everywhere.

The module that hands it to the crate is one line of code:

**`crates/flora-core/src/maths/portable.rs`**

```rust
//! Maths functions that give the same bits on every platform. std's `sin` or `exp` call whatever
//! maths library the platform has, and those disagree in the last bits; these come from `libm`,
//! one implementation in Rust that every target compiles the same way. Clippy refuses the std
//! versions (`clippy.toml`). Only the functions growth uses are passed on.

pub use libm::{acos, cos, exp, pow, sin};
```

`pub use` re-exports ([RPL 7.4](https://doc.rust-lang.org/book/ch07-04-bringing-paths-into-scope-with-the-use-keyword.html)):
`portable::sin` doesn't call `libm::sin`, it *is* `libm::sin`, under a path in this crate. Code that
grows a tree writes `portable::pow(base, exponent)`, and the name says why it isn't `base.powf(exponent)`.

The list is short on purpose. These five are what growth will use: `sin` and `cos` to turn a
direction around its axis, `acos` for the angle between two directions, `exp` to scatter a child's
length, and `pow` for how a bud's chance of dying grows with its generation. A new need gets added
here, where you can see it.

> **Review lesson: pass a function on, don't wrap it**
>
> Each of the five functions was a wrapper whose whole body called its `libm` twin, with a doc
> comment restating what `libm` already documents. Two dozen lines that could only ever drift.
>
> **Before:** **`crates/flora-core/src/maths/portable.rs`** at `part4-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part4-impl/crates/flora-core/src/maths/portable.rs))
>
> ```rust
> /// The sine of `x` radians.
> pub fn sin(x: f64) -> f64 {
>     libm::sin(x)
> }
>
> /// The cosine of `x` radians.
> pub fn cos(x: f64) -> f64 {
>     libm::cos(x)
> }
>
> // … acos, exp and pow the same way
> ```
>
> **After:** **`crates/flora-core/src/maths/portable.rs`** at `part4-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part4-simplify/crates/flora-core/src/maths/portable.rs))
>
> ```rust
> //! versions (`clippy.toml`). Only the functions growth uses are passed on.
>
> pub use libm::{acos, cos, exp, pow, sin};
> ```
>
> A wrapper earns its place when it adds something: a check, a narrower type, a better name. These
> added nothing, so `pub use` says what's really going on. The signatures and docs are `libm`'s own,
> with nothing in between to keep in step.

## Clippy keeps std out

A module nobody is forced to use is a suggestion. `f64::sin` is right there on every float, one dot
away, and it works perfectly on the machine you test on. Its only fault is on someone else's.

So the workspace tells Clippy to flag it:

**`clippy.toml`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch23/clippy.toml))

```toml
# Maths that reaches the mesh must give the same bits on every platform. std's transcendental
# functions call the platform's maths library, which differs between systems and wasm; take
# them from `flora_core::maths::portable` (libm) instead. `sqrt` and the four operations are
# exact in IEEE 754, so they stay.
disallowed-methods = [
    { path = "f64::sin", reason = "not the same bits on every platform: use flora_core::maths::portable" },
    { path = "f64::cos", reason = "not the same bits on every platform: use flora_core::maths::portable" },
    # … 43 more, every transcendental method on f64 and f32
    { path = "f32::hypot", reason = "not the same bits on every platform: use flora_core::maths::portable" },
]
```

[`disallowed-methods`](https://rust-lang.github.io/rust-clippy/master/index.html#disallowed_methods)
takes a path and a reason. The list is wider than `portable`: `tan`, `atan2`, `ln`, `cbrt` and the
rest are all in it, for `f32` as well as `f64`, though nothing in the crate exports them. A call that
isn't in `portable` yet should stop and ask for it, not slip through because nobody thought to ban
it. `sqrt` stays allowed, as the comment says: it's correctly rounded, so `Vec3::length` and the
`side_max` in `classes.rs` keep calling it.

The rule covers tests too. The corner-table test from
[Chapter 11](ch11-six-sides.md#six-directions-written-down) checks each row of `AROUND` against
`portable::cos` and `portable::sin` of its angle. Write `angle.cos()` there instead and run
`cargo clippy --all-targets`:

```console
warning: use of a disallowed method `f64::cos`
   --> crates/flora-core/src/mesh/shapes.rs:201:42
    |
201 |             assert_close(corner.x, angle.cos());
    |                                          ^^^
    |
    = note: not the same bits on every platform: use flora_core::maths::portable
```

It's a warning by default. `cargo clippy --all-targets -- -D warnings` turns it into a
failed build, which is what you'd run before a merge.

## Bits written down once

Using `libm` everywhere makes the bits the same on every machine. It doesn't say what they are, or
notice when they change. That takes a fixture: a file of known answers, written once and read by
every `cargo test` after that. It's bonsai's
[[P11]](https://github.com/Webstep/bonsai-gen-rs/blob/main/docs/rust-patterns.md#11-deterministic-output),
deterministic output: nothing that reaches the output depends on hash order, the clock or the
platform's maths.

The test describes each function as a row in a `const` table:

**`crates/flora-core/tests/portable.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch23/crates/flora-core/tests/portable.rs))

```rust
/// Inputs per function.
const CASES: usize = 32;

/// A function under test: its name, the range each input is drawn from, and how to call it.
struct Function {
    name: &'static str,
    ranges: &'static [(f64, f64)],
    apply: fn(&[f64]) -> f64,
}

/// Every function in `portable`, with inputs from the ranges growth uses.
const FUNCTIONS: [Function; 5] = [
    Function {
        name: "sin",
        ranges: &[(-10.0, 10.0)],
        apply: |x| portable::sin(x[0]),
    },
    // … cos, acos and exp the same way
    Function {
        name: "pow",
        ranges: &[(0.0, 4.0), (-3.0, 3.0)],
        apply: |x| portable::pow(x[0], x[1]),
    },
];

/// The snapshot's lines: [`CASES`] calls of each function, its inputs drawn from a stream of its own.
fn lines() -> impl Iterator<Item = String> {
    FUNCTIONS.iter().zip(0..).flat_map(|(function, seed)| {
        let arity = function.ranges.len();
        let draws: Vec<f64> = Mulberry32::new(seed).take(CASES * arity).collect();
        (0..CASES).map(move |case| line(function, &draws[case * arity..][..arity]))
    })
}
```

`apply` is a plain function pointer, like the ones in
[Chapter 14's table](ch14-one-field-at-a-time.md#finding-a-field-by-its-path), and the closures in
the table become function pointers because they capture nothing
([RPL 20.4](https://doc.rust-lang.org/book/ch20-04-advanced-functions-and-closures.html)). That's
what lets them sit in a `const`. One- and two-argument functions share a type by taking a slice,
and `ranges` says how many inputs each one wants. Adding a sixth function is a sixth row, not a
sixth test.

The inputs come from [Chapter 21's](ch21-mulberry32-and-hash-pair.md#a-stream-is-an-iterator)
`Mulberry32`, each function from a stream of its own seeded by its place in the table, so the inputs
can't change unless you reorder the rows. `lines` is one pipeline: `zip(0..)` numbers the
functions, `flat_map` turns each into its 32 lines, and nothing is collected until the test joins
them. `&draws[case * arity..][..arity]` reads as "skip to this case's draws, then take as many as
the function needs".

Getting the `collect` out of the middle of that pipeline is a lesson in ownership.

> **Review lesson: move the data in, and the iterator can leave**
>
> `chunks_exact` borrows `draws`, a local of the closure, so its iterator couldn't be returned:
> E0515. The compiler's help says "use `.collect()`", and the code did, building every line into a
> `Vec` just so `flat_map` could iterate it again.
>
> **Before:** **`crates/flora-core/tests/portable.rs`** at `part4-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part4-impl/crates/flora-core/tests/portable.rs))
>
> ```rust
>         let draws: Vec<f64> = Mulberry32::new(seed).take(CASES * arity).collect();
>         draws
>             .chunks_exact(arity)
>             .map(|chunk| line(function, chunk))
>             .collect::<Vec<_>>()
> ```
>
> **After:** **`crates/flora-core/tests/portable.rs`** at `part4-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part4-simplify/crates/flora-core/tests/portable.rs))
>
> ```rust
>         let draws: Vec<f64> = Mulberry32::new(seed).take(CASES * arity).collect();
>         (0..CASES).map(move |case| line(function, &draws[case * arity..][..arity]))
> ```
>
> The `move` closure takes ownership of `draws`
> ([Chapter 11](ch11-six-sides.md#the-tube) moved a copied `f32` the same way), so the iterator
> owns its data instead of borrowing it, and it can be returned. The lines stay lazy: `flat_map` pulls them one at a time, and the
> throwaway `Vec` of strings is gone.

In JavaScript the first version would simply have worked: the closure keeps `draws` alive and the
garbage collector cleans up later. Rust wants to know who owns `draws` once the closure returns.
`collect` answers "nobody, copy the results out". `move` answers "the iterator", and costs nothing.

Each call becomes one line. `line` writes the function's name, the bits of each input and of the
output in hex, then the same numbers in decimal after a `#`, for people:

```text
sin c01623638d800000 3fe5c7be2ad2956e # sin(-5.534559451043606) = 0.680632671010853
```

Why bits, when Rust's `{}` for an `f64` already prints the shortest decimal that reads back
exactly? Because a one-bit change in hex is one changed digit at the end, while in decimal it can
reshuffle the last few. (The inputs end in a run of zeros because a draw is a `u32` divided by 2³²,
so it fills only a little more than 32 of an `f64`'s 53 bits.)

## A snapshot, not a fixture of its own

The lines go to `insta`, the snapshot tool
[Chapter 13](ch13-out-to-a-file.md#a-snapshot-of-a-whole-mesh) introduced for the sunflower's
`.obj`. `INSTA_UPDATE=always cargo test -p flora-core --test portable` writes
`tests/snapshots/portable__portable.snap` once. It's committed, every `cargo test` after that
compares against it, and a deliberate change goes through the same reviewed rewrite as any other
snapshot.

The first version of the test kept its own file.

> **Review lesson: when a tool already does the job, don't write a second one**
>
> The test kept its own fixture behind a `FLORA_BLESS` switch and compared it line by line with a
> hand-written diff, twenty-odd lines that `insta` already does better. Its diff had a hole as well:
> a fixture with extra lines at the end failed with an empty list of differences.
>
> **Before:** **`crates/flora-core/tests/portable.rs`** at `part4-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part4-impl/crates/flora-core/tests/portable.rs))
>
> ```rust
> fn portable_maths_gives_the_bits_in_the_fixture() {
>     let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/portable.txt");
>     let written: String = lines().map(|line| line + "\n").collect();
>     match std::env::var_os(BLESS) {
>         Some(_) => std::fs::write(&path, &written)
>             .unwrap_or_else(|error| panic!("{} can't be written: {error}", path.display())),
>         None => {
>             let committed = std::fs::read_to_string(&path).unwrap_or_default();
>             let different: Vec<String> = written
>                 .lines()
>                 .zip(committed.lines().map(Some).chain(std::iter::repeat(None)))
>                 .filter(|&(now, then)| Some(now) != then)
>                 .map(|(now, then)| format!("now  {now}\nthen {}", then.unwrap_or("(missing)")))
>                 .collect();
>             assert!(
>                 different.is_empty() && written.lines().count() == committed.lines().count(),
>                 // …
>             );
>         }
>     }
> }
> ```
>
> **After:** **`crates/flora-core/tests/portable.rs`** at `part4-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part4-simplify/crates/flora-core/tests/portable.rs))
>
> ```rust
> fn portable_maths_gives_the_bits_in_its_snapshot() {
>     insta::assert_snapshot!("portable", lines().collect::<Vec<_>>().join("\n"));
> }
> ```
>
> The test now states only what it checks. Writing, comparing, the readable diff and the review step
> are `insta`'s, the same ones the mesh snapshot already uses, so the crate has one way to keep a
> golden file for a test.

[Chapter 17's header test](ch17-beginning-cbindgen.md#the-test-that-writes-the-header) keeps its own
`FLORA_BLESS` switch, and that's no contradiction: `flora.h` is a product that C and Zig include
from a fixed path. These 160 lines exist only so a test can remember them, which is what a snapshot
is for.

## What it catches

To see that the snapshot isn't a formality, point `portable` at std for a moment: five functions
calling `x.sin()`, `x.powf(e)` and so on. On Linux x86-64 with glibc 2.44, 13 of the 160 lines
change. `insta` shows them like this (trimmed to three):

```console
    3       │-sin c01623638d800000 3fe5c7be2ad2956e # sin(-5.534559451043606) = 0.680632671010853
          3 │+sin c01623638d800000 3fe5c7be2ad2956f # sin(-5.534559451043606) = 0.6806326710108531
   80       │-acos bfe6f9bf0a000000 4002f93ec2abac2e # acos(-0.7179866023361683) = 2.3717017372741998
         80 │+acos bfe6f9bf0a000000 4002f93ec2abac2f # acos(-0.7179866023361683) = 2.3717017372742
  136       │-pow 4000ebac7c000000 3ff75c79a2400000 4007e212bc93bb96 # pow(2.1150750815868378, 1.460076936520636) = 2.985387299784132
        136 │+pow 4000ebac7c000000 3ff75c79a2400000 4007e212bc93bb95 # pow(2.1150750815868378, 1.460076936520636) = 2.9853872997841315
```

One `sin`, one `cos`, four `acos`, three `exp` and four `pow`, each off by exactly one in the last
bit: `6e` against `6f`, `96` against `95`. Neither library is wrong. Both are within a hair of the
true value, which is all either promises, and they land on different neighbours. In decimal the
same one-bit change turns `2.3717017372741998` into `2.3717017372742`, which is why the hex comes
first.

That's one call in twelve disagreeing, on inputs from the ranges growth uses, and a branch makes
hundreds of such calls. Part V's golden trees would pass on one machine and fail on the next.

It guards the other direction too. `Cargo.lock` pins `libm` at `0.2.16`, and an upgrade that
changes a single result shows up as this same diff.

## Running it

```console
$ cargo test -p flora-core --test portable
running 1 test
test portable_maths_gives_the_bits_in_its_snapshot ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

The sampler is the one place you won't see a difference:

```console
$ cargo run -q --bin sampler -- examples/sunflower.json > /dev/null
wrote examples/sunflower.obj: 32 vertices, 48 triangles
```

The sunflower never calls a sine at all. Its corners and rings are the tables that
[Chapter 11](ch11-six-sides.md#six-directions-written-down) and
[Chapter 12](ch12-a-low-poly-ball.md#the-unit-sphere-comes-first) wrote out, and
[Chapter 20](ch20-vec3-without-allocation.md) moved to `f64`. Its only arithmetic is the four
operations IEEE pins down, so it already came out the same everywhere.

That's Part IV: vectors that live on the stack and round once, random streams that repeat and stay
out of each other's way, and maths that gives the same bits on every machine. Part V grows a real
tree on top of them, and every bend and branch it computes will be one you can reproduce anywhere
from its seed.

---

Next: [Chapter 24, An index arena](ch24-an-index-arena.md) · [Contents](../TOC.md)
