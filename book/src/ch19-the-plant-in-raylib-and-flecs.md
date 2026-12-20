# The plant in raylib and flecs

*Code at [`ch19`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch19). · [Contents](../TOC.md)*

[Chapter 18](ch18-a-zig-app-from-a-template.md) left you with a Zig app that builds a species through
`flora.h` and gets errors back instead of status codes. It has never opened a window. This chapter
opens one: the sunflower stands in it, turning slowly, and the up and down arrows make its stem
longer or shorter.

That takes three decisions. Who frees the mesh's memory, when two libraries each think they own it.
Where the plant's one piece of moving state lives, so a test can check it without a GPU. And what
the window does when a key asks for a stem the species won't allow.

"Done" was a test with no window in it. Thirteen seconds of turning at 30° a second is 390°, and the
plant has to come out at 30°:

```zig
try std.testing.expectApproxEqAbs(30, ecs.get(scene.world, scene.plant, Plant).?.yaw, 1e-3);
```

## The species, in code

The client never reads a species file. It builds the sunflower on a herb, field by field:

**`client/src/main.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch19/client/src/main.zig))

```zig
/// The sunflower, set field by field on a herb.
const sunflower = [_]struct { flora.Field, f64 }{
    .{ .form_trunk_len, 40 },
    .{ .form_base_r, 1.2 },
    .{ .form_angle, 50 },
    .{ .foliage_per_tip, 8 },
    .{ .foliage_size, 5 },
};
```

These are the five numbers of `examples/sunflower.json`, and the herb class fills in the rest, as
the layers of [Chapter 7](ch07-layers.md) do for a file. It's a table, not five calls: the data sits
in one place and one line in `main` applies it,
`for (sunflower) |field| try species.setNumber(field[0], field[1]);`. Each entry is a tuple, an
anonymous struct whose fields are numbered. `.form_trunk_len` is a tag of the exhaustive `Field`
enum, so a typo doesn't compile
([Chapter 18](ch18-a-zig-app-from-a-template.md#send-exhaustive-receive-non-exhaustive)).

The `try` means a refused sunflower ends the program. That's the right call for a table in the
source: if the library refuses it, the table is wrong, and no user can fix that from the keyboard.

## A number that turns

The only thing in the scene that changes by itself is how far the plant has turned. It lives in
flecs, as a component on one entity, and one system moves it:

**`client/src/sim.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch19/client/src/sim.zig))

```zig
//! ECS state and systems. Knows nothing about rendering, so it runs under
//! `zig build test` without a window or GPU.
const std = @import("std");
const ecs = @import("zflecs");

/// How fast the plant turns, in degrees per second.
pub const spin_rate: f32 = 30;
/// A whole turn, in degrees.
const whole_turn: f32 = 360;

/// The plant on show: how far it has turned around +Y, in degrees, in [0, 360).
pub const Plant = struct { yaw: f32 };

// zflecs declares ecs_set_id as returning entity_t, but flecs 4.1 returns void.
// Native ABIs ignore the bogus return value; on wasm, wasm-ld replaces the call
// with a trap. So declare it correctly and avoid ecs.set.
extern fn ecs_set_id(world: *ecs.world_t, entity: ecs.entity_t, component: ecs.id_t, size: usize, ptr: ?*const anyopaque) void;

fn set(world: *ecs.world_t, entity: ecs.entity_t, comptime T: type, value: T) void {
    ecs_set_id(world, entity, ecs.id(T), @sizeOf(T), &value);
}

/// Registers components and systems on `world`.
pub fn register(world: *ecs.world_t) void {
    ecs.COMPONENT(world, Plant);
    addSystem(world, "spin", ecs.OnUpdate, spin);
}

/// zflecs' `ADD_SYSTEM`, plus `multi_threaded` (which it can't set).
fn addSystem(world: *ecs.world_t, name: [*:0]const u8, phase: ecs.entity_t, comptime f: anytype) void {
    var desc = ecs.SYSTEM_DESC(f);
    desc.phase = phase;
    desc.multi_threaded = true;
    _ = ecs.SYSTEM(world, name, &desc);
}

fn spin(it: *ecs.iter_t, plants: []Plant) void {
    for (plants) |*plant| plant.yaw = @mod(plant.yaw + spin_rate * it.delta_time, whole_turn);
}

/// Adds the plant on show, not yet turned.
pub fn spawnPlant(world: *ecs.world_t) ecs.entity_t {
    const plant = ecs.new_id(world);
    set(world, plant, Plant, .{ .yaw = 0 });
    return plant;
}
```

An entity system for one float looks like a lot of machinery. What it buys is the template's seam
([Chapter 18](ch18-a-zig-app-from-a-template.md#why-zig-and-why-a-template)): `sim.zig` imports
flecs and nothing else, so its tests run on a machine with no display. Everything that moves sits on
the side you can test; everything that draws sits on the other.

flecs calls `spin` each frame with a slice of every `Plant` there is. The new yaw is a plain
function of the old one and the time step, which is why one line is enough to test it. `@mod` keeps
the angle in [0, 360), and that's not just tidiness: after a day of running, a yaw that only grew
would be past two and a half million degrees, where neighbouring `f32` values sit a quarter of a
degree apart, and each frame's half-degree step would start to be rounded.

Time is an argument, too. `it.delta_time` is whatever the caller handed to `ecs.progress`: the window
passes `rl.getFrameTime()`, and the tests pass `0.5` twice or `13` once. There's no clock inside the
system, so the tests never sleep and never flake.

Two lines in the file are about the libraries, not the plant. `set` calls `ecs_set_id` through a
declaration of its own, because the binding's declaration has the wrong return type, which native
targets shrug off and wasm doesn't. And `multi_threaded` lets flecs split the system across worker
threads; this world never asks for any, so for now it changes nothing.

## Two owners, one copy

`flora_gen` hands back a `FloraMesh` whose arrays belong to the library: its `owner` pointer carries
the `Box<Mesh>` back to Rust when you call `flora_mesh_unload`
([Chapter 16](ch16-one-generator.md)). A raylib `Model` thinks it owns its mesh's arrays as well:
`unloadModel` calls raylib's own `free` on the vertices, normals, colours and indices. Hand raylib
the library's pointers and that `free` would release memory Rust's allocator gave out, and
`flora_mesh_unload` would then release it a second time.

The two don't agree on shapes either. raylib wants colours where the library gives parts, and its
indices are 16-bit where the library's are 32. So the client copies, and each side frees only what
it allocated:

**`client/src/main.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch19/client/src/main.zig))

```zig
/// Copies `mesh` into raylib's own memory, uploads it, and gives `mesh` back to the library.
fn modelOf(mesh: flora.Mesh) !rl.Model {
    defer mesh.deinit();
    const positions = mesh.positions();
    const parts = mesh.parts();
    const indices = mesh.indices();
    // raylib's indices are u16: a bigger mesh is an error in every build mode, never a truncation.
    if (parts.len > std.math.maxInt(u16) + 1) return error.TooManyVerticesForU16Indices;

    const vertices = raylibArray(f32, positions.len);
    @memcpy(vertices, positions);
    const normals = raylibArray(f32, positions.len);
    @memcpy(normals, mesh.normals());
    const colors = raylibArray(u8, parts.len * 4);
    for (parts, 0..) |part, vertex| std.mem.writeInt(u32, colors[vertex * 4 ..][0..4], partRgba(part), .big);
    const narrow = raylibArray(c_ushort, indices.len);
    for (narrow, indices) |*to, from| to.* = @intCast(from);

    var raylib_mesh = std.mem.zeroInit(rl.Mesh, .{
        .vertexCount = @as(c_int, @intCast(parts.len)),
        .triangleCount = @as(c_int, @intCast(indices.len / 3)),
        .vertices = vertices.ptr,
        .normals = normals.ptr,
        .colors = colors.ptr,
        .indices = narrow.ptr,
    });
    rl.uploadMesh(&raylib_mesh, false);
    return rl.loadModelFromMesh(raylib_mesh);
}

/// The colour of a part; a part this build doesn't know gets `unknown_part_rgba`.
fn partRgba(part: flora.Part) u32 {
    return switch (part) {
        .stem => stem_rgba,
        .head => head_rgba,
        _ => unknown_part_rgba,
    };
}

/// `count` items in memory raylib owns, so `unloadModel` frees them.
fn raylibArray(comptime T: type, count: usize) []T {
    const items: [*]T = @ptrCast(@alignCast(rl.memAlloc(@intCast(count * @sizeOf(T)))));
    return items[0..count];
}
```

`defer mesh.deinit()` is the first line, so the library's mesh goes back when `modelOf` returns,
model or error: Zig's hand-written stand-in for `Drop`
([Chapter 18](ch18-a-zig-app-from-a-template.md#a-species-as-an-opaque-type)). After that, only
raylib's copy exists.

`raylibArray` allocates with `rl.memAlloc`, raylib's allocator, which is what lets `unloadModel`
free the copy with a clear conscience. Positions and normals copy straight across with `@memcpy`:
the library's `[f32; 3]` arrays are flat floats in memory, and so are raylib's.

The colours are where [Chapter 10](ch10-a-mesh-is-a-few-arrays.md#parts-not-colours)'s promise
pays off: the mesh says *stem* or *head*, and the client decides that stems are green. The colour
constants are written `0xRRGGBBAA`, and `writeInt(…, .big)` puts their bytes down in that order, red
first, which is the order raylib reads, whatever the machine's own byte order is. `partRgba`'s `_`
arm is the non-exhaustive `Part` at work
([Chapter 18](ch18-a-zig-app-from-a-template.md#send-exhaustive-receive-non-exhaustive)): a newer
library's leaf part gets drawn in sand instead of crashing an older client.

The indices are narrowed one by one. `for (narrow, indices)` walks two slices of the same length
side by side, a zip that Zig checks for equal lengths, and `@intCast` checks each value in safe
builds. Everything else in raylib's `Mesh`, texture coordinates and GPU ids among them, starts at
zero thanks to `zeroInit`. `uploadMesh(…, false)` sends it to the GPU as a static buffer, and
`loadModelFromMesh` wraps it in a model with raylib's default material.

The size check above the copies used to be a different kind of statement.

> **Review lesson: a limit that only debug builds check isn't a limit**
>
> In ReleaseFast, Zig checks neither the assert nor the `@intCast` below it. A mesh past 65,536
> vertices would get its indices silently cut short, and triangles drawn between the wrong vertices.
>
> **Before:** **`client/src/main.zig`** at `part3-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-simplify/client/src/main.zig))
>
> ```zig
>     // raylib's indices are u16.
>     std.debug.assert(parts.len <= std.math.maxInt(u16) + 1);
> ```
>
> **After:** **`client/src/main.zig`** at `part3-review` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-review/client/src/main.zig))
>
> ```zig
>     // raylib's indices are u16: a bigger mesh is an error in every build mode, never a truncation.
>     if (parts.len > std.math.maxInt(u16) + 1) return error.TooManyVerticesForU16Indices;
> ```
>
> An assert states a belief; an error handles input. The mesh's size comes from the species, so it's
> input, and the error's name says which limit was hit.

The sunflower is 32 vertices, so nothing comes near that limit until a grown tree arrives.

## One frame

**`client/src/main.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch19/client/src/main.zig))

```zig
pub fn main() !void {
    rl.setConfigFlags(.{ .msaa_4x_hint = true });
    rl.initWindow(width, height, "flora-client");
    defer rl.closeWindow();
    rl.setTargetFPS(60);

    const species = flora.Species.init(.herb);
    defer species.deinit();
    for (sunflower) |field| try species.setNumber(field[0], field[1]);

    const first = species.generate();
    const camera = cameraFor(first);
    var model = try modelOf(first);
    defer rl.unloadModel(model);

    const world = ecs.init();
    defer _ = ecs.fini(world);
    sim.register(world);
    const plant = sim.spawnPlant(world);

    while (!rl.windowShouldClose()) {
        const step: f64 = if (pressed(.up)) trunk_step else if (pressed(.down)) -trunk_step else 0;
        if (step != 0 and grewTrunk(species, step)) {
            rl.unloadModel(model);
            model = try modelOf(species.generate());
        }
        _ = ecs.progress(world, rl.getFrameTime());

        rl.beginDrawing();
        defer rl.endDrawing();
        rl.clearBackground(rl.getColor(background));
        drawPlant(camera, model, ecs.get(world, plant, sim.Plant).?.yaw);
        drawText(species);
    }
}
```

Every resource's release sits on the line after it's made, and the `defer`s run in reverse on the way
out: the world, then the model, then the species, then the window. The camera is framed once, from
the first mesh's height, and never moves. Shrink the stem and you watch it shrink against a grid
that stays put, which is the point of the keys.

`drawPlant` hands the yaw to `drawModelEx` as a turn around +Y, the axis the mesh stands on. Nothing
in the client edits a mesh: a changed species gets a whole new one from `flora_gen`, the only way a
mesh leaves the library, and the old model is unloaded first.

The question "did the stem grow?" has a function of its own:

**`client/src/main.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch19/client/src/main.zig))

```zig
/// Whether `key` went down this frame, or repeats while held.
fn pressed(key: rl.KeyboardKey) bool {
    return rl.isKeyPressed(key) or rl.isKeyPressedRepeat(key);
}

/// Whether the species took `step` more centimetres of stem. A refused step leaves the species,
/// and so the plant, as it was; `errorText` says why.
fn grewTrunk(species: *flora.Species, step: f64) bool {
    species.setNumber(.form_trunk_len, species.getNumber(.form_trunk_len) + step) catch return false;
    return true;
}
```

The loop only cares whether to rebuild; why a step was refused is the species' business, and it
keeps the message.

> **Review lesson: when a branch only needs an answer, give the question a name**
>
> The loop asked whether the stem grew by branching on the error union in place: an `if` nested in an
> `if`, a payload capture, and an empty `else |_| {}` whose only job was to say "refused, do
> nothing". A comment had to explain what the shape meant.
>
> **Before:** **`client/src/main.zig`** at `part3-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-impl/client/src/main.zig))
>
> ```zig
>         // A refused step leaves the species, and so the plant, as it was; errorText says why.
>         if (step != 0) if (species.setNumber(.form_trunk_len, species.getNumber(.form_trunk_len) + step)) {
>             rl.unloadModel(model);
>             model = try modelOf(species.generate());
>         } else |_| {};
> ```
>
> **After:** **`client/src/main.zig`** at `part3-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-simplify/client/src/main.zig))
>
> ```zig
>         if (step != 0 and grewTrunk(species, step)) {
>             rl.unloadModel(model);
>             model = try modelOf(species.generate());
>         }
> // …
> /// Whether the species took `step` more centimetres of stem. A refused step leaves the species,
> /// and so the plant, as it was; `errorText` says why.
> fn grewTrunk(species: *flora.Species, step: f64) bool {
>     species.setNumber(.form_trunk_len, species.getNumber(.form_trunk_len) + step) catch return false;
>     return true;
> }
> ```
>
> The condition now reads as a sentence: a key was pressed and the stem grew. `catch return false`
> turns the error union into a value the `if` can use, and the comment became the doc of the function
> it describes.

How far one press goes matters too. The hard range of `form.trunkLen` is 2–40, and the sunflower
starts at the top of it.

> **Review lesson: a step size should reach both ends of the range**
>
> Steps of 4 from 40 go 36, 32, … 4, and the next asks for 0, which is refused. The shortest stem the
> species allows, 2 cm, was out of the keyboard's reach.
>
> **Before:** **`client/src/main.zig`** at `part3-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-simplify/client/src/main.zig))
>
> ```zig
> /// How far one press of up or down changes `form.trunkLen`, in centimetres.
> const trunk_step = 4;
> ```
>
> **After:** **`client/src/main.zig`** at `part3-review` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-review/client/src/main.zig))
>
> ```zig
> /// How far one press of up or down changes `form.trunkLen`, in centimetres: steps of 2 from the
> /// sunflower's 40 reach every even length down to the hard range's 2.
> const trunk_step = 2;
> ```
>
> 38 divides by 2, so every even length is a press away, and the doc comment says why, so nobody
> changes it back.

With smaller steps, walking the whole range means nineteen presses, which is why `pressed` also
counts the key repeating while you hold it down.

A refused step still shows up. `drawText` writes the stem's length in the top-left corner and, when
`errorText` has one, the last refusal's message along the bottom in red. That message is Part I's,
word for word: the client has no checks of its own, because the library already has all of them. It
stays on screen until a set is accepted, which clears it.

## Running it

The tests run anywhere, with no window:

```console
$ cd client && zig build test
```

It runs cargo for `flora-ffi` first, then the spin tests in `sim.zig` and the wrapper's tests in
`flora.zig`, and prints nothing when they pass.

The window needs raylib's X11 and OpenGL headers on the machine:

```console
$ cd client && zig build run
```

An 800 × 450 window opens on a near-black teal. The sunflower stands on a grid of 10 cm squares: a
green six-sided stem 40 cm tall with a faceted yellow ball on top, its wires drawn over it in a darker
line, turning once every twelve seconds. In the top-left corner it says
`form.trunkLen = 40 cm  (up / down)`.

Press up. Nothing grows, and the bottom of the window says
`form.trunkLen = 42 is outside the hard range 2–40.` in red. It's the same sentence `sampler` prints
for `tall.json`, a copy of `examples/sunflower.json` with `"trunkLen": 42`, because it's the same
check:

```console
$ cargo run -q --bin sampler -- tall.json
form.trunkLen = 42 is outside the hard range 2–40.
```

Press down and the message goes, the label says 38, and the stem is a little shorter. Hold it, and
the stem sinks two centimetres at a time. Below about ten centimetres the head starts to shrink with
it, held to half the stem's height by the cap from
[Chapter 13](ch13-out-to-a-file.md#a-stem-and-its-head), until at 2 cm a ball of radius 1 sits on a
stub. One more press, and the red line says `form.trunkLen = 0 is outside the hard range 2–40.`

Every frame of that came from the library's own checks and its own mesh, with no JSON and no `.obj`
anywhere. The plant is still only a stem and a head. Part IV makes the numbers behind it
something you can trust, and Part V grows a tree on top of them.

---

Next: [Chapter 20, `Vec3` without allocation](ch20-vec3-without-allocation.md) · [Contents](../TOC.md)
