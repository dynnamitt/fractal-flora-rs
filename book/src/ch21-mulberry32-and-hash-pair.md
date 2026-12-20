# mulberry32 and `hash_pair`

*Code at [`ch21`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch21). · [Contents](../TOC.md)*

A grown tree is full of small choices: how far this shoot leans, whether that bud opens, how much a
twig wanders off its line. Make every choice the same way and you get a diagram, not a plant. Make
them with real randomness and you can never draw the same plant twice, or tell anyone which seed
gave you the one you liked.

What growth needs is randomness on a leash. Give it a seed and it hands back numbers that look
random, and the same seed hands back the same numbers, in every run, on every machine, in every
version of the crate. Rust's standard library has no random numbers at all. The usual crate, `rand`,
does, but its `StdRng` reserves the right to change algorithm between releases, and a species file
that grows a different plant after an upgrade is exactly what we don't want. So the crate writes its
own, and it turns out to be very little code: one random stream and one hash, both in
`maths/random.rs`.

"Done" meant the stream gave its known first draws for seed 0:

```rust
assert_eq!(first_five(0), [1144304738, 1416247, 958946056, 627933444, 2007157716]);
```

## Overflow is the recipe

The stream is mulberry32, a well-known generator with 32 bits of state. Each draw adds a fixed step
to the state, then scrambles a copy of it with shifts, xors and multiplies. The hash, `hash_pair`, is
built from the same moves. Here are the numbers both of them stand on:

**`crates/flora-core/src/maths/random.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch21/crates/flora-core/src/maths/random.rs))

```rust
//! Seeded randomness: the same seed gives the same numbers, on every machine. All of it is
//! wrapping `u32` maths, so overflow is part of the recipe rather than a mistake.

/// What mulberry32 adds to its state before each draw: an odd step, so the state visits every
/// `u32` before it repeats.
const MULBERRY_STEP: u32 = 0x6d2b_79f5;
/// 2³²: a `u32` over this lies in `[0, 1)`, exactly.
const TWO_TO_THE_32: f64 = 4_294_967_296.0;
/// [`hash_pair`]'s multiplier for its first input: the prime just below 2³² over the golden ratio
/// (Knuth's multiplicative hash).
const FIRST_MULTIPLIER: u32 = 0x9e37_79b1;
/// [`hash_pair`]'s offset for its second input, so a second input of 0 still stirs the bits.
const SECOND_OFFSET: u32 = 0x632b_e5ab;
/// [`hash_pair`]'s multiplier for its second input.
const SECOND_MULTIPLIER: u32 = 0x85eb_ca77;
/// [`hash_pair`]'s finish: multiply, then fold the high bits down by the shift, once per row.
const FINISH: [(u32, u32); 2] = [(0x7feb_352d, 15), (0x846c_a68b, 16)];
```

The module comment carries the point. Add `0x6d2b_79f5` to a state near the top of the `u32` range
and the sum doesn't fit. That's not a bug to guard against: the algorithm is defined as arithmetic
modulo 2³², where the carry out of bit 31 simply falls away.

Rust won't let that happen by accident. Plain `+` on a `u32` that overflows panics with "attempt to
add with overflow" in a debug build, and wraps without a word in a release build, as
[RPL 3.2](https://doc.rust-lang.org/book/ch03-02-data-types.html#integer-overflow) explains. Neither
is a recipe you can rely on. So every step here says what it means: `wrapping_add` and
`wrapping_mul` wrap in every build, and the name tells the reader that the overflow is intended.

Every multiplier is odd, and that's no coincidence. Multiplying by an odd number modulo 2³² can be
undone, so it never maps two inputs to one output. A multiply that throws bits away would make the
stream repeat sooner and the hash collide more. The odd step does the same job for the state: adding
it again and again walks through all 2³² values before coming back to the seed.

The underscores in `0x6d2b_79f5` are only digit separators, there for your eyes.

JavaScript has no `u32` at all. Every number is an `f64`, so the same generator has to coerce each
intermediate back into 32 bits by hand:

**`src/core/math.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/math.js))

```js
function mulberry(seed){let a=seed>>>0;return()=>{a=(a+0x6D2B79F5)|0;let t=Math.imul(a^(a>>>15),1|a);t=(t+Math.imul(t^(t>>>7),61|t))^t;return((t^(t>>>14))>>>0)/4294967296}}
```

`|0` truncates to a signed 32-bit integer, `>>>0` to an unsigned one, and `Math.imul` exists because
`a * b` on two 32-bit values can need 64 bits, which an `f64` can't hold: the low bits, the ones
this algorithm cares about, would quietly turn to zeros. Drop one `|0` and the code still runs, it
just stops being mulberry32. In Rust the type is `u32` from start to finish, so there's nothing to
coerce, and an overflow you didn't ask for is a panic in every test run.

## A stream is an `Iterator`

The JavaScript hands back a closure that hides its state in a captured `let`. Rust puts the state
in a struct, where you can see it, and implements the standard `Iterator` trait for it:

**`crates/flora-core/src/maths/random.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch21/crates/flora-core/src/maths/random.rs))

```rust
/// mulberry32: a tiny random stream with a 32-bit state. Each draw is a `f64` in `[0, 1)`, and
/// the stream never ends, so take what you need: `Mulberry32::new(7).take(3)`.
#[derive(Clone, Debug)]
pub struct Mulberry32 {
    /// Steps by [`MULBERRY_STEP`] before each draw.
    state: u32,
}

impl Mulberry32 {
    /// The stream that `seed` starts.
    pub const fn new(seed: u32) -> Mulberry32 {
        Mulberry32 { state: seed }
    }
}

impl Iterator for Mulberry32 {
    type Item = f64;

    /// The next draw: step the state, scramble a copy of it, and scale that to `[0, 1)`.
    fn next(&mut self) -> Option<f64> {
        self.state = self.state.wrapping_add(MULBERRY_STEP);
        Some(f64::from(scramble(self.state)) / TWO_TO_THE_32)
    }

    /// Never ends.
    fn size_hint(&self) -> (usize, Option<usize>) {
        (usize::MAX, None)
    }
}

/// mulberry32's output function: xor-shifts and multiplies that spread every bit of `state`
/// over the whole result.
fn scramble(state: u32) -> u32 {
    let mixed = (state ^ (state >> 15)).wrapping_mul(1 | state);
    let mixed = mixed.wrapping_add((mixed ^ (mixed >> 7)).wrapping_mul(61 | mixed)) ^ mixed;
    mixed ^ (mixed >> 14)
}
```

`next` is the only thing the trait demands, and
[RPL 13.2](https://doc.rust-lang.org/book/ch13-02-iterators.html) shows how little that is. Write it,
and every adaptor in the standard library comes along: `take`, `map`, `zip`, `collect`, `eq`. A
caller never writes a loop that pulls numbers one at a time. It writes `Mulberry32::new(7).take(3)`
and gets a pipeline like any other in the crate.

That's also where the one `&mut self` in this chapter lives. The rest of the crate hands back new
values instead of mutating, and a random stream is the honest exception: its whole job is to be in
a different state after every draw. The trait keeps the mutation in one spot, behind `next`.

The stream never returns `None`, so it never ends, and `size_hint` says so. A lower bound of
`usize::MAX` with no upper bound is how the standard library's own endless iterators, such as
`repeat`, describe themselves. It even makes a mistake loud: `collect` reserves space for the lower
bound up front, so collecting an endless stream panics at once with "capacity overflow" instead of
eating memory until the machine gives up.

`scramble` is mulberry32's output function, spelled out. The two `let mixed` lines shadow each other
rather than assign to a `let mut`, so each line is a new value made from the last. `1 | state` and
`61 | mixed` force the multipliers odd, for the reason above. Keeping it a free function, not a
method, makes the point that it reads nothing but its argument: the state steps in `next`, and only
a copy of it is scrambled.

The derives are a choice too. `Clone` lets you fork a stream: `stream.clone().take(3)` peeks at the
next three draws and leaves `stream` where it was. `Copy` would be cheap, a single `u32`, but an
iterator that copies itself silently is a trap. Pass it to a function by value, and that function
draws from a copy, while yours stays put and hands out the same numbers a second time. Without
`Copy`, the compiler makes you say `clone()` when you mean it.

## Draws you can check exactly

A draw is a `u32` divided by 2³². `f64::from` widens the `u32` without loss, the same lossless
`From` that [Chapter 20](ch20-vec3-without-allocation.md#a-type-the-size-of-three-numbers) used
instead of an `as` cast. Dividing by a power of two only changes the exponent of an `f64`, so that's
exact too. The largest draw is (2³² − 1) / 2³², just under 1, and the smallest is exactly 0, so every
draw lies in `[0, 1)` without a single comparison in the code.

Because both steps are exact, a draw can be multiplied back into the `u32` it came from. That's how
the tests pin the stream. They don't compare floats with a tolerance. They turn the first draws of
three seeds (0, 7 and `u32::MAX`) back into integers and compare those with known answers, digit for
digit. Change one constant, one shift or one `|` in `scramble`, and they fail.

Known answers are the right kind of test for this code. Statistical tests can tell you a stream
looks random. They can't tell you it's still *this* stream, and this stream's numbers are what a
species file's seed means.

The helper that turns draws back into integers changed shape once.

> **Review lesson: test with the code's own constants, not a copy**
>
> The test module declared its own `TWO_TO_THE_32`. A local item quietly wins over a glob import,
> so the tests checked the code against a second copy of its constant, free to drift from the first.
>
> **Before:** **`crates/flora-core/src/maths/random.rs`** at `part4-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part4-impl/crates/flora-core/src/maths/random.rs))
>
> ```rust
> #[cfg(test)]
> mod tests {
>     use super::*;
>
>     /// 2³²: a draw times this is the `u32` it came from.
>     const TWO_TO_THE_32: f64 = 4_294_967_296.0;
>
>     /// The first five draws from `seed`, as the `u32`s they were made from.
>     fn first_five(seed: u32) -> Vec<u32> {
>         Mulberry32::new(seed)
>             .take(5)
>             .map(|draw| (draw * TWO_TO_THE_32) as u32)
>             .collect()
>     }
> ```
>
> **After:** **`crates/flora-core/src/maths/random.rs`** at `part4-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part4-simplify/crates/flora-core/src/maths/random.rs))
>
> ```rust
> #[cfg(test)]
> pub(crate) mod tests {
>     use super::*;
>
>     /// The first `count` draws of `stream`, as the `u32`s they were made from.
>     pub(crate) fn as_u32s(stream: Mulberry32, count: usize) -> Vec<u32> {
>         stream
>             .take(count)
>             .map(|draw| (draw * TWO_TO_THE_32) as u32)
>             .collect()
>     }
>
>     /// The first five draws from `seed`, as `u32`s.
>     fn first_five(seed: u32) -> Vec<u32> {
>         as_u32s(Mulberry32::new(seed), 5)
>     }
> ```
>
> `use super::*` already brought in the private constant, so the tests now undo the division with
> the very one that did it.

`as_u32s` takes any stream and any count, and `pub(crate)` on a `#[cfg(test)]` module lets the
crate's other tests borrow it without it ever reaching a release build.

## Two numbers into one

A single stream isn't enough for a tree, for reasons the next chapter is about. The short version:
each branch will get a stream of its own, seeded from a key, and a child's key is made from its
parent's key and the child's number. That takes a function from two `u32`s to one that scrambles
well:

**`crates/flora-core/src/maths/random.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch21/crates/flora-core/src/maths/random.rs))

```rust
/// Two `u32`s hashed into one, order mattering: how a parent's key and a child's number make the
/// child's key.
///
/// - `a`, `b`: the inputs; any values.
///
/// Returns the hash; a change to either input changes about half its bits.
pub fn hash_pair(a: u32, b: u32) -> u32 {
    let joined = a.wrapping_mul(FIRST_MULTIPLIER)
        ^ b.wrapping_add(SECOND_OFFSET)
            .wrapping_mul(SECOND_MULTIPLIER);
    FINISH
        .iter()
        .fold(joined ^ (joined >> 16), |hash, &(multiplier, shift)| {
            let hash = hash.wrapping_mul(multiplier);
            hash ^ (hash >> shift)
        })
}
```

The first line joins the two inputs. Each gets its own treatment before the xor: `a` its own odd
multiplier, `b` an offset and a different one. That's what makes the order matter. Xor doesn't care
which side is which, so treat both inputs alike and `hash_pair(1, 2)` would equal
`hash_pair(2, 1)`. The offset also means a second input of 0 still stirs the bits, where a bare
multiply would leave it at 0. Then a xor-shift folds the high half down onto the low half.

The finish is two rounds of the same move: multiply, then xor the value with itself shifted right.
A multiply carries changes upward, from low bits to high ones. The shift brings the high bits back
down. A round of each is how a one-bit change in the input ends up flipping about half of the
output, which is what the doc comment promises.

Those two rounds could have been written out, four lines with four constants among them. Instead
the constants are a `const` table, one row per round, and a `fold` walks it: start from the joined
value, and let each row turn the hash into the next one. [Chapter 7](ch07-layers.md#folding-the-layers)
introduced `fold`. Here it buys something smaller but real: the round is written once, its
constants sit side by side at the top of the file, and a third round would be a third row. It's the
same trade [Chapter 11](ch11-six-sides.md#six-directions-written-down) made with its corner table:
data where there would otherwise be repeated code.

## Running it

Nothing in `sampler` draws a random number yet: a sunflower has one stem and one head, and no
choice to make. The tests are where this chapter runs:

```console
$ cargo test -p flora-core --lib maths::random
running 6 tests
test maths::random::tests::a_draw_is_exactly_its_u32_over_two_to_the_32 ... ok
test maths::random::tests::hash_pair_gives_its_known_answers ... ok
test maths::random::tests::mulberry32_gives_its_known_answers ... ok
test maths::random::tests::the_same_seed_gives_the_same_stream ... ok
test maths::random::tests::hash_pair_cares_about_order ... ok
test maths::random::tests::every_draw_lies_in_zero_to_one ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 71 filtered out; finished in 0.00s
```

The test names read as the chapter's claims. And since `cargo test` builds in debug, every
wrapping step behind them runs where a plain `+` would have panicked: the overflow is in the
recipe, not in a bug.

A stream and a hash are the parts. [Chapter 22](ch22-one-stream-per-branch.md) puts them together:
a key for every branch, built from its path through the tree, and a stream of its own for each kind
of decision a branch makes.

---

Next: [Chapter 22, One stream per branch](ch22-one-stream-per-branch.md) · [Contents](../TOC.md)
