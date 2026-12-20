# Cards across the C ABI

*Code at [`ch35`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch35). · [Contents](../TOC.md)*

A [card](ch33-leaves-and-buds.md#a-line-with-a-width) is 32 bytes: seven floats and four small facts. So far only Rust
has seen one. Before a pine can be green on the screen, the same 32 bytes have to make sense to Rust, to C, to Zig and to
a program on the graphics card. None of the four can look over another's shoulder.

Nothing gets converted on the way. Rust hands out a pointer, and everybody else believes what they've been told about the
bytes behind it. This chapter is about making sure they've been told the truth.

"Done" meant that all of the pine's cards come out at the far end, in Zig:

```zig
try std.testing.expectEqual(7309, needled.cards().len);
```

## A twin for C

The core's `Card` is already `#[repr(C)]`. You'd think `flora-ffi` could put a `*const Card` in `FloraMesh` and go home.
Try it, and the Rust compiles. The header doesn't:

```console
crates/flora-ffi/include/flora.h:134:9: error: unknown type name ‘Card’
```

As it's set up here, cbindgen reads the source of this one crate, and `Card` lives in the other. So it writes down the
name and has nothing to say about it. The card gets a twin instead, next to the other types C can see:

**`crates/flora-ffi/src/lib.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch35/crates/flora-ffi/src/lib.rs))

```rust
/// One needle, leaf or bud: a line with a width, 32 bytes without padding, so an array of them can
/// be a vertex buffer as it is. Widen each one toward the camera; none knows which way its flat side
/// faces.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloraCard {
    /// Where it grows from: x, y, z.
    pub base: [f32; 3],
    /// Where it ends.
    pub tip: [f32; 3],
    /// How wide it is at its widest.
    pub width: f32,
    /// What it is.
    pub part: FloraPart,
    /// A needle's age in years; 0 for the rest.
    pub year: u8,
    /// A random number of its own, to tell neighbours apart by; 128 for buds.
    pub shade: u8,
    /// 1 for an old needle about to drop, which yellows first; else 0.
    pub fading: u8,
}
```

(A *vertex buffer* is a block of memory on the graphics card that a shader reads its input from.)

They aren't quite identical twins. `part` is a `FloraPart`, which
[any byte can be](ch15-a-handle-across-the-c-abi.md#ids-c-cant-get-wrong), where the core has an enum. And `fading` is a
`u8`, where the core has a `bool`. A `bool` in Rust is one byte that's 0 or 1, so you can always read it as a number. With
a `bool` here, cbindgen would write `bool` in the header too, and before C23 that word means nothing without
`<stdbool.h>`.

Here's the whole agreement, with everyone's own spelling of it:

| bytes | `Card` in Rust | `FloraCard` in C | in Zig | in the shader |
|---|---|---|---|---|
| 0–11 | `base: [f32; 3]` | `float base[3]` | `base: [3]f32` | `vec3 cardBase` |
| 12–23 | `tip: [f32; 3]` | `float tip[3]` | `tip: [3]f32` | `vec3 cardTip` |
| 24–27 | `width: f32` | `float width` | `width: f32` | `float cardWidth` |
| 28 | `part: Part` | `FloraPart part` | `part: FloraPart` | `cardTraits.x` |
| 29 | `year: u8` | `uint8_t year` | `year: u8` | `cardTraits.y` |
| 30 | `shade: u8` | `uint8_t shade` | `shade: u8` | `cardTraits.z` |
| 31 | `fading: bool` | `uint8_t fading` | `fading: u8` | `cardTraits.w` |

The C column is generated from `FloraCard`, and the Zig column from the C one. That leaves two that can go their own way:
the core on the left, and the shader on the right.

## What a cast doesn't ask

The left side first. This is where the core's cards become C's:

**`crates/flora-ffi/src/lib.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch35/crates/flora-ffi/src/lib.rs))

```rust
            // `FloraCard` lies in memory as `Card` does: asserted under its declaration.
            cards: mesh.cards.as_ptr().cast(),
            card_count: length(mesh.cards.len()),
```

`as_ptr` gives a `*const Card`, and `cast` makes it a `*const FloraCard`. It would as happily make it a pointer to
anything else. There's no `unsafe` on that line, because
[only following a raw pointer is unsafe](https://doc.rust-lang.org/book/ch20-01-unsafe-rust.html), and here that
happens in somebody else's language. So the most trusting line in the file is also one of the quietest.

The positions were cast the same way, and got by with
[a comment](ch16-one-generator.md#lending-the-arrays-keeping-the-box). But a `[f32; 3]` can't change behind your back. `Card`
is a struct in another crate, with seven fields that someone may want to tidy one day. So this claim gets checked, right
under the twin:

**`crates/flora-ffi/src/lib.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch35/crates/flora-ffi/src/lib.rs))

```rust
/// `flora_gen` hands out the core's cards as these, so the two must lie alike in memory.
const _: () = {
    assert!(size_of::<FloraCard>() == size_of::<Card>());
    assert!(align_of::<FloraCard>() == align_of::<Card>());
    assert!(offset_of!(FloraCard, base) == offset_of!(Card, base));
    assert!(offset_of!(FloraCard, tip) == offset_of!(Card, tip));
    assert!(offset_of!(FloraCard, width) == offset_of!(Card, width));
    assert!(offset_of!(FloraCard, part) == offset_of!(Card, part));
    assert!(offset_of!(FloraCard, year) == offset_of!(Card, year));
    assert!(offset_of!(FloraCard, shade) == offset_of!(Card, shade));
    assert!(offset_of!(FloraCard, fading) == offset_of!(Card, fading));
};
```

It's a constant with no name and nothing in it. The compiler has to work it out all the same, and a panic while it does
is a compile error. `offset_of!` says how many bytes into a struct a field starts. Once the crate has compiled, there's
nothing left of any of this in the library.

Swap `year` and `shade` in the core's `Card`, and the core still builds; only its tests mind. But `flora-ffi` won't build:

```console
error[E0080]: evaluation panicked: assertion failed: offset_of!(FloraCard, year) == offset_of!(Card, year)
   --> crates/flora-ffi/src/lib.rs:238:5
```

(It's `assert!` with `==`, because `assert_eq!` doesn't work in a constant: the function it calls to report the two values isn't
`const`.)

Why nine lines, when the size would be one? Take `#[repr(C)]` off `Card`, so that Rust may order the fields as it likes.
With this compiler it moves three of them, and the size is still 32.

Why not a test? There is one, and it reads every card back through the pointer. But `zig build` runs `cargo build`, and no
Rust tests. If the check were only a test, you could swap the two fields, build the client, and get a window full of wrong
needles. A constant is checked by whoever compiles the crate.

What it can't see is types. Make the twin's `width` a `u32`, and it's still four bytes at byte 24, so the library builds.
That one is left to the test: it compares the two field by field, and stops compiling.

## Two fields at the end

A mesh now carries its cards out:

**`crates/flora-ffi/src/lib.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch35/crates/flora-ffi/src/lib.rs))

```rust
pub struct FloraMesh {
    // …
    /// The number of indices: three per triangle.
    pub index_count: u32,
    /// Private: what `flora_mesh_unload` gives back.
    pub owner: *mut c_void,
    /// The foliage, beside the triangles: no triangle above belongs to it.
    pub cards: *const FloraCard,
    /// The number of cards.
    pub card_count: u32,
}
```

It isn't pretty. `owner` is private housekeeping, and it ought to come last. But
[new fields go after `owner`](ch17-beginning-cbindgen.md#a-header-that-only-grows), so that everything above stays where it
was. It's tempting to slip `card_count` into [the four-byte hole](ch16-one-generator.md#a-struct-c-can-read) after
`index_count`. On a 32-bit machine there is no hole, and `owner` would have to budge. The rule spares you from thinking
about it.

The part ids grow the same way: `NEEDLE`, `LEAF` and `BUD` are 2, 3 and 4. And you can see the promise being kept. Compare
the header with Part V's, and lines have only been added:

```console
$ git diff --shortstat part5 ch35 -- crates/flora-ffi/include/flora.h
 1 file changed, 30 insertions(+)
```

You can't forget to fill in the new fields, either. `owning`
[names every field](ch16-one-generator.md#lending-the-arrays-keeping-the-box), so it doesn't compile without them. And
there's nothing new to give back. The cards are a fifth `Vec` in the same box, and `flora_mesh_unload` frees them with the
rest.

## The number that wasn't there

A header can get every byte right and still leave something out.

> **Review lesson: what both sides must know belongs in the contract**
>
> A card says how wide it is, but not where. In the library's own [flat kites](ch33-leaves-and-buds.md#flat-enough-for-a-file),
> a leaf is widest 0.4 of the way up. Someone with only the header had to guess, or go and read the Rust.
>
> **Before:** **`crates/flora-ffi/src/lib.rs`** at `part6-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part6-impl/crates/flora-ffi/src/lib.rs))
>
> ```rust
>     /// A needle.
>     pub const NEEDLE: FloraPart = FloraPart(2);
>     /// A leaf.
>     pub const LEAF: FloraPart = FloraPart(3);
>     /// A resting bud at a needle shoot's tip.
>     pub const BUD: FloraPart = FloraPart(4);
> ```
>
> **After:** **`crates/flora-ffi/src/lib.rs`** at `part6-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part6-simplify/crates/flora-ffi/src/lib.rs))
>
> ```rust
>     /// A needle: a card that is widest at its base.
>     pub const NEEDLE: FloraPart = FloraPart(2);
>     /// A leaf: a card that is widest 0.4 of the way to its tip.
>     pub const LEAF: FloraPart = FloraPart(3);
>     /// A resting bud at a needle shoot's tip: a card that is widest 0.3 of the way along.
>     pub const BUD: FloraPart = FloraPart(4);
> ```
>
> cbindgen copies doc comments, so each card's number now sits in `flora.h`, right above the id it belongs to.

It's still only a comment. The client's shader has its own 0.4 and 0.3, typed by hand, and if the core's `widest` changed
tomorrow, no compiler would object. The plant on the screen would just have slightly different leaves from the one in the
`.obj`. Sending the number with each card would fix that, at four more bytes a card, to say the same three things up to
160,000 times. A sentence in the right place will do.

## The same bytes in Zig

On the Zig side there's very little to show:

**`client/src/flora.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch35/client/src/flora.zig))

```zig
/// One needle, leaf or bud: a line with a width, for a shader to turn toward the camera.
/// Its array is a vertex buffer as it is; `part` holds the byte of a `Part`.
pub const Card = c.FloraCard;
// …
    /// The needles, leaves and buds, which no triangle belongs to.
    pub fn cards(mesh: Mesh) []const Card {
        return items(Card, mesh.raw.cards, mesh.raw.card_count);
    }
```

`Card` is a new name for the struct that translate-c made from the header. No field is typed again, so there's nothing to get
wrong. It has a price: `part` is a bare `u8`, where `Mesh.parts()` gives you `Part` values. To get an enum in there, Zig
would need a card struct of its own, and that's one more layout to keep in step. Whoever wants the enum converts the byte.

`items` is [the helper the other arrays use](ch18-a-zig-app-from-a-template.md#the-mesh-as-slices), so a plant with no
cards gives an empty slice.

### Who reads the last four bytes

That leaves the right-hand side of the table. The shader takes `base`, `tip` and `width` one by one, each at an offset that Zig
asks the struct for. Those can move freely. But the last four bytes go over as a single input, or *attribute*, starting
at `part`, and the shader calls them `x`, `y`, `z` and `w`. [Chapter 36](ch36-the-card-shader.md#six-corners-7309-times) has the details. What matters here is
that nothing but their order says which is which.

> **Review lesson: test the part that someone relies on blindly**
>
> The test pinned where `part` starts, but not what comes after it. Swap `year` and `shade` in both Rust structs, rewrite the
> header, and it still passed. All but 7 of the pine's 2,746 new needles would have been painted as old ones.
>
> **Before:** **`client/src/flora.zig`** at `part6-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part6-impl/client/src/flora.zig))
>
> ```zig
>     const offsets = [_]usize{ @offsetOf(Card, "base"), @offsetOf(Card, "tip"), @offsetOf(Card, "width"), @offsetOf(Card, "part") };
>     try std.testing.expectEqualSlices(usize, &.{ 0, 12, 24, 28 }, &offsets);
> ```
>
> **After:** **`client/src/flora.zig`** at `part6-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part6-simplify/client/src/flora.zig))
>
> ```zig
>     // `cards.zig` reads the four bytes from `part` on as one attribute, so their order counts.
>     const bytes = [_]usize{ @offsetOf(Card, "part"), @offsetOf(Card, "year"), @offsetOf(Card, "shade"), @offsetOf(Card, "fading") };
>     try std.testing.expectEqualSlices(usize, &.{ 28, 29, 30, 31 }, &bytes);
> ```
>
> The three offsets that went are looked up by name wherever they're used. The four bytes it pins now are told apart by their order alone.

The core pins all seven offsets in a test of its own, and that one does fail after the swap. But it can't tell you why
the order matters. This one can, and it sits in the client, next to the code that cares.

## Running it

You don't need a window to look at a card. You don't even need Zig. Save this as `cards.c` in the root of the repository:

```c
#include <stdio.h>
#include "flora.h"

int main(void) {
  FloraSpecies *pine = flora_species_init(FloraClass_CONIFER);
  FloraMesh mesh = flora_gen(pine);
  fwrite(mesh.cards, sizeof(FloraCard), mesh.card_count, stdout);
  flora_mesh_unload(mesh);
  flora_species_fini(pine);
}
```

It grows a pine and pours its cards out as they lie in memory. No loop, no formatting:

```console
$ cargo build -q --release -p flora-ffi
$ cc cards.c -I crates/flora-ffi/include target/release/libflora_ffi.a -lm -o cards
$ ./cards > cards.bin
$ wc -c cards.bin
233888 cards.bin
```

That's 7,309 times 32. Now read it with `od`, a tool that prints raw bytes as whatever you ask for. It has never heard of a
card, so you do the shader's job and tell it what's where. The first 28 bytes are floats, and the next 4 are small numbers:

```console
$ od -An -w28 -N 28 -t f4 cards.bin
      -26.896275         27.5378       2.3612335       -27.25039       27.667727       -0.716864            0.07
$ od -An -j 28 -N 4 -t u1 cards.bin
   2   2  90   1
```

From left to right, that's where it grows from, where it ends, and how wide it is: 0.07 cm. Then comes part 2, a needle, in its third
year (they count from 0), with 90 for its shade. The last 1 says it's about to drop.

And the last card in the file:

```console
$ tail -c 32 cards.bin | od -An -w28 -N 28 -t f4
       14.933662       32.320084        5.182847       14.984204        32.75007       5.3310313           0.196
$ tail -c 4 cards.bin | od -An -t u1
   4   0 128   0
```

Part 4 is a bud, with no age and the middle shade. You've seen its tip before: 14.984204, 32.75007, 5.3310313 is the bud at
the end of [Chapter 34's golden snapshot](ch34-an-iterator-that-stops.md#golden-foliage). There, Rust printed it field by
field. Here it went through a pointer, a C program and a file, and nobody converted a thing.

Four columns in a table, and `od` makes five. The one that matters most is still waiting, though. A graphics card gets these same
233,888 bytes, and has to turn every card to face you, sixty times a second.

---

Next: [Chapter 36, The card shader](ch36-the-card-shader.md) · [Contents](../TOC.md)
