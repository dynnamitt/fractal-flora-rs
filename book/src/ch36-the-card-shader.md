# The card shader

*Code at [`ch36`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch36). · [Contents](../TOC.md)*

A pine has 7,309 [cards](ch33-leaves-and-buds.md#a-line-with-a-width). To be seen, each has to become a small flat
shape, turned toward you. The pine is spinning, so a moment later every one of them has to be turned again.

You could do that in Zig: walk the list, work out the corners, send them all over, sixty times a second. But the client
never turns a card. It hands the graphics card
[the library's own bytes](ch35-cards-across-the-c-abi.md) once, plus a small program that knows what to do with them.

There's no test to quote for "done" this time. `zig build test` opens no window, and what this chapter makes can only be
looked at. Done was a pine that's green from every side.

## Six corners, 7,309 times

All cards are drawn the same way: two triangles, six corners. So the corners are written down once, for all of them:

**`client/src/cards.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch36/client/src/cards.zig))

```zig
/// The six corners every card is drawn with: how far along, and which side. The shader moves the side
/// corners to where the card is widest. Counter-clockwise on the screen from wherever it's seen.
const corners = [_][2]f32{ .{ 0, 0 }, .{ 0, -1 }, .{ 1, 0 }, .{ 0, 0 }, .{ 1, 0 }, .{ 0, 1 } };
/// Where the shader reads `corner`; the fields of a card follow.
const corner_location = 0;

/// One input of the shader that moves on once per card.
const Attribute = struct { location: u32, components: i32, type: i32, offset: usize };
const card_attributes = [_]Attribute{
    .{ .location = 1, .components = 3, .type = gl.rl_float, .offset = @offsetOf(flora.Card, "base") },
    .{ .location = 2, .components = 3, .type = gl.rl_float, .offset = @offsetOf(flora.Card, "tip") },
    .{ .location = 3, .components = 1, .type = gl.rl_float, .offset = @offsetOf(flora.Card, "width") },
    // part, year, shade and fading, read as one.
    .{ .location = 4, .components = 4, .type = gl.rl_unsigned_byte, .offset = @offsetOf(flora.Card, "part") },
};
```

There isn't a centimetre in `corners`. It only says "at the base", "at the tip" and "out to this side": a recipe for a
card, with the numbers left out.

Drawing one shape many times, with one set of numbers for each copy, is called *instancing*. You give the graphics card
the shape, the list of numbers and a count, and it does the loop.

`card_attributes` is the shader's column of [Chapter 35's table](ch35-cards-across-the-c-abi.md#a-twin-for-c), as data. A
pipeline over it would have nothing to return, so a plain `for` hands each row to the driver:

**`client/src/cards.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch36/client/src/cards.zig))

```zig
        const card_buffer = gl.rlLoadVertexBuffer(cards.ptr, @intCast(cards.len * @sizeOf(flora.Card)), false);
        for (card_attributes) |attribute| {
            gl.rlSetVertexAttribute(attribute.location, attribute.components, attribute.type, false, @sizeOf(flora.Card), @intCast(attribute.offset));
            gl.rlEnableVertexAttribute(attribute.location);
            gl.rlSetVertexAttributeDivisor(attribute.location, 1);
        }
```

The first line is the whole upload: a pointer and a length. No loop, no conversion.

The last call is the one that makes these numbers belong to a card. An attribute normally moves on at every corner, as
`corner` does. A divisor of 1 says: move on once per copy, and let all six corners read the same 32 bytes. It's a single
digit, and nothing checks it. With a 0 there, the six corners read from the first six cards, and every copy does the same.
That's one scrap of a shape, drawn 7,309 times in one spot, and the pine in the window looks bare.

Then, for every frame:

**`client/src/cards.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch36/client/src/cards.zig))

```zig
        const projection = gl.rlGetMatrixProjection();
        const camera = rl.math.matrixMultiply(gl.rlGetMatrixModelview(), projection);
        const half_viewport = [2]f32{ halved(rl.getRenderWidth()), halved(rl.getRenderHeight()) };
        const pixels_per_unit = projection.m5 * half_viewport[1];
        // …
        gl.rlSetUniformMatrix(card_shader.mvp, rl.math.matrixMultiply(turn, camera));
        // …
        gl.rlDrawVertexArrayInstanced(0, corners.len, batch.count);
```

A *uniform* is an input that's the same for every corner of every card. There are three: where the plant and the camera are,
as one matrix; half the window's size; and how many pixels tall a centimetre is when it's one centimetre away.

That's 19 floats a frame, for a sunflower with 272 leaves or a tree with 160,000 cards.

## A program for one corner

A *vertex shader* is a function that the graphics card runs once per corner. It gets that corner's attributes, and has to
answer where on the screen the corner goes. It can't see the other corners, and it can't keep anything for the next
run. A pure function is the only kind you can write here, and that's why thousands of them can run side by side.

These are its inputs, and the part that does the work:

**`client/src/shaders/cards.vs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch36/client/src/shaders/cards.vs))

```glsl
layout(location = 0) in vec2 corner;     // same six for every card: along, side
layout(location = 1) in vec3 cardBase;   // from here down: one per card
layout(location = 2) in vec3 cardTip;
layout(location = 3) in float cardWidth;
layout(location = 4) in vec4 cardTraits; // part, year, shade, fading

uniform mat4 mvp;            // the plant's spin, then the camera
uniform vec2 halfViewport;   // in pixels
uniform float pixelsPerUnit; // how tall one centimetre is at distance 1
// …
void main() {
    // How far along the kite is widest: flora.h gives it with the part ids.
    float part = cardTraits.x;
    float widest = part == LEAF ? 0.4 : part == BUD ? 0.3 : 0.0;
    along = mix(corner.x, widest, abs(corner.y));

    // Both ends on the screen, and the way between them in pixels.
    vec4 base = mvp * vec4(cardBase, 1.0);
    vec4 tip = mvp * vec4(cardTip, 1.0);
    vec2 axis = (tip.xy / tip.w - base.xy / base.w) * halfViewport;

    // Sideways on the screen is toward nobody: so the kite faces the camera. A card that points
    // straight at it has no sideways, and any will do.
    float size = length(axis);
    vec2 across = size > 1e-4 ? vec2(-axis.y, axis.x) / size : vec2(1.0, 0.0);

    // Half its width, but half a pixel at least, so far needles don't flicker.
    vec4 position = mix(base, tip, along);
    float reach = max(0.5 * cardWidth * pixelsPerUnit / position.w, 0.5);
    position.xy += across * corner.y * reach / halfViewport * position.w;
    gl_Position = position;
    colour = colourOf(part, cardTraits.y, cardTraits.z / 255.0, cardTraits.w > 0.5);
}
```

`mix(a, b, t)` goes from `a` to `b` as `t` goes from 0 to 1. At the base and the tip, `corner.y` is 0, and `along` stays
what the recipe said. At the two side corners it's 1 or −1, and `along` becomes `widest`. That's how one recipe draws
three shapes: a leaf, a bud, and a needle that's widest where it grows out.

The middle of the function answers one question. Which way is sideways?

> **Geometry: sideways on the screen**
>
> Hold up a pencil. Which way is at right angles to it? There's a whole circle of answers. Now take a photo of the
> pencil. In the photo there are only two: to the left of it, and to the right. And whichever you pick, it runs flat across the
> picture, so a strip of paper that's widened that way shows you its full width.
>
> So take the photo first. `mvp` times a point gives an x, a y and a `w`, which is how far in front of the camera the
> point is. Divide by `w`, and what's twice as far away gets half as big. The photo now runs from −1 to 1 both ways,
> whatever shape the window has. `halfViewport` stretches it into pixels, or a quarter turn would come out skewed.
>
> A quarter turn swaps x and y, and flips one sign:
>
> ```text
> axis   = (tip.xy/tip.w − base.xy/base.w)·halfViewport
> across = (−axis.y, axis.x) / length(axis)
> ```
>
> Those are the lines with the same names above. For a card that points up the screen, `across` points left.
>
> *Read more:* [Perspective projection](https://en.wikipedia.org/wiki/3D_projection#Perspective_projection)

The two ends of the card stay where the library put them. Only the sides swing round, to wherever you're looking from.
Graphics people call this a *billboard*.

The line that steps `position` sideways by `reach` pixels also undoes the photo. `/ halfViewport` goes from pixels back to
−1 to 1. `* position.w` is there because the graphics card does its own division by `w`, after the shader is done.

In the library's [flat kites](ch33-leaves-and-buds.md#flat-enough-for-a-file), the corners went base, right, tip, left. They do here
too, so each triangle runs [counter-clockwise](ch11-six-sides.md#which-way-a-triangle-faces). raylib
skips triangles that run the other way. Swap the −1 and the 1 in `corners`, and you get the bare pine again. But a kite in
the `.obj` has a back, and you can walk round to it. These don't.

### Thinner than a pixel

A needle is 0.07 cm wide. In the 800 × 450 window, where the pine stands, a centimetre is about 6.5 pixels. So a needle is
less than half a pixel.

A graphics card only paints what covers one of its sample points. Something that thin slips between them along parts of its
length, and falls apart into dots. Hence the `max`: half a pixel to each side, however far away the card is. In the small
window that goes for nearly every needle on the pine, so you see them a little fatter than they are. Filling a 4K
screen, none of them needs it.

You get that check for free by working in pixels. A shader that widened its cards in centimetres would first have to find
out what a pixel is.

### The last four bytes

What's left is the colour. `cardTraits` is [the four bytes read as one](ch35-cards-across-the-c-abi.md#who-reads-the-last-four-bytes),
and they arrive as floats from 0 to 255. `colourOf` turns them into this year's light needles, older dark ones and
yellow ones about to drop, with `shade` to tell neighbours apart. The library
[sends parts, not colours](ch10-a-mesh-is-a-few-arrays.md#parts-not-colours), and this is where that ends.

`colour` and `along` aren't for the screen position. They go on to a second small program, the *fragment shader*, which
runs for each pixel and answers with its colour. Ours makes a card darker toward its base, where the foliage shades itself.

## When a shader fails quietly

Zig puts both shader files inside the program with `@embedFile`, its `include_str!`. But they're only text. The driver compiles
them once the window is open, on the user's machine, and that can go wrong in a way you wouldn't expect:

**`client/src/cards.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch36/client/src/cards.zig))

```zig
        // Stages that compile but don't link leave raylib's default shader here, without an error.
        if (card_shader.pixels_per_unit < 0) return error.CardShaderUnusable;
```

Suppose the vertex shader hands over `colour` as a `vec3`, and the fragment shader expects a `vec4`. Each compiles, but
they don't fit together. raylib prints a warning and gives you its own shader instead, and the `try` on the loading call is
perfectly happy with that. raylib's shader has no `pixelsPerUnit`, though, so asking where it is gives −1. One `if`, and a
quiet fallback becomes an error with a name.

## Another plant on P

The client used to hold one species. Now it holds two, each with the colour of its stems:

**`client/src/main.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch36/client/src/main.zig))

```zig
    // A conifer with nothing of its own is a pine.
    const pine = flora.Species.init(.conifer);
    defer pine.deinit();
    const exhibits = [_]Exhibit{
        .{ .species = herb, .stem_rgba = herb_stem_rgba },
        .{ .species = pine, .stem_rgba = pine_stem_rgba },
    };
    var on_show: usize = 0;
```

P moves `on_show` along by one, and round again at the end. Each species keeps what you did to it: shorten the pine,
look at the sunflower, come back, and the pine is still short.

What's on the graphics card for the plant on show lives in a struct of its own, `Drawing`.

> **Review lesson: keep the fact, not what one caller makes of it**
>
> Every drawing came with a camera that framed it. But only P took the new camera. After any other key there were two:
> the one in use, and a newer one in `drawing` that nobody should touch.
>
> **Before:** **`client/src/main.zig`** at `part6-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part6-impl/client/src/main.zig))
>
> ```zig
> const Drawing = struct {
>     wood: rl.Model,
>     foliage: cards.CardBatch,
>     camera: rl.Camera3D,
> // …
>             // Only another plant gets another view: one that grows should look bigger.
>             if (switched) camera = drawing.camera;
> // …
> fn cameraFor(mesh: flora.Mesh) rl.Camera3D {
> ```
>
> **After:** **`client/src/main.zig`** at `part6-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part6-simplify/client/src/main.zig))
>
> ```zig
> const Drawing = struct {
>     wood: rl.Model,
>     foliage: cards.CardBatch,
>     height: f32,
> // …
>         // Only another plant gets another view: one that grows should look bigger.
>         if (switched) camera = cameraFor(drawing.height);
> // …
> fn cameraFor(plant_height: f32) rl.Camera3D {
> ```
>
> A height is true of the plant whoever asks, and it can't be mistaken for the view. `cameraFor` needs one number now, not a
> whole mesh that's still in memory.

"Did you ask for another plant?" and "did this one grow?" are two questions, so
[each gets a name](ch19-the-plant-in-raylib-and-flecs.md#one-frame):

**`client/src/main.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch36/client/src/main.zig))

```zig
        if (switched or grew) {
            const next = try Drawing.of(shown);
            drawing.deinit();
            drawing = next;
        }
```

The new drawing is made before the old one goes. If making it fails, `drawing` is still whole when the `defer` frees it on
the way out. The other way round, it would be freed twice.

The left and right arrows take away or add a generation of branches. Six presses on right take the sunflower from 6 to 12,
and its wood to 87,526 vertices. [Chapter 19](ch19-the-plant-in-raylib-and-flecs.md#two-owners-one-copy) refused anything past 65,536,
because raylib's indices are 16-bit. `modelOf` no longer uses indices: every triangle gets three vertices of its own.
That's more memory, and one error less.

## Running it

```console
$ cd client && zig build run
```

The sunflower comes up first: a thin green stem that forks and forks again, with a tuft of leaves at every end. Follow one leaf as
the plant turns. It gets longer and shorter, but you never catch it edge-on.

Press P. The stem is brown and thick now, and the camera has moved in. The boughs bend over, and every shoot
ends in a light green brush: this year's needles. Further in they're dark, with a yellow one here and there.

Press S for another pine from the same species, and left for one with fewer branches. Every press grows a whole new
tree in Rust, hands it over as a few pointers, and puts it on the screen.

That's Part VI, and the whole way from a species to a tree in a window. Chapter 1 had a program that could tell you how to
call it. Now a species goes in and a tree comes out, with its gravity, its light and its dead wood, and nothing in between
remembers the last one. That's why the pine that came up on P ends in the same bud as
[the golden snapshot's](ch34-an-iterator-that-stops.md#golden-foliage).

There's room for more. The client only runs natively, C can only set numbers, and nobody has planted two trees side by side.
You know where everything is.

---

That was the last chapter. If the code moves on, a short appendix may follow: the [contents](../TOC.md) will list it.
