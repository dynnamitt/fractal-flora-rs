# A Zig app from a template

*Code at [`ch18`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch18). · [Contents](../TOC.md)*

The library now speaks C. A species is an opaque pointer, a set answers with a status, and
`flora_gen` hands a mesh back as plain arrays ([Chapter 15](ch15-a-handle-across-the-c-abi.md),
[Chapter 16](ch16-one-generator.md)). `include/flora.h` says all of that in one generated file
([Chapter 17](ch17-beginning-cbindgen.md)). What nothing has done yet is call it from the other side.

This chapter builds that other side: a small Zig app that compiles the Rust library, reads its
header and wraps it in a few lines of Zig that feel native. No window yet; that's the next chapter.
The goal here is a species built in Zig, through the header, with every refusal from Part I
arriving as a Zig error.

"Done" was a herb that reads back what it was given, and a refused depth that comes back as an error
carrying Part I's sentence. The first of those checks:

```zig
try std.testing.expectEqual(30, herb.getNumber(.form_trunk_len));
```

## Why Zig, and why a template

Zig reads C headers itself. There's no binding generator to run, no second list of declarations to
keep in step: point the build at `flora.h` and the functions are there to call. For a library whose
whole public face is a header, that's the shortest path from Rust to a window.

The window comes from [zig-rayflecs](https://github.com/dynnamitt/zig-rayflecs), a template that
already wires up raylib for drawing and flecs for state. flecs is an ECS, an entity component system,
which is a pattern from game programming. An entity is a plain id, components are the data attached
to it, and a system is a function that runs over every entity with the components it asks for. The
template keeps its ECS code in a module of its own that tests without a screen. The client is a copy
of it in `client/`, renamed:

**`client/build.zig.zon`**

```zig
.{
    .name = .flora_client,
    .version = "0.1.0",
    .fingerprint = 0xa797235b9996310e,
    .minimum_zig_version = "0.17.0",
    .dependencies = .{
        .raylib_zig = .{
            .url = "git+https://github.com/raylib-zig/raylib-zig#28bbe30112f605da918db00eff53a75ce1aa9180",
            .hash = "raylib_zig-6.2.0-KE8RELGmBQDX1v1DqBN57pNxJ-b-MIa1S-M7NXT9Eplr",
        },
        .zflecs = .{
            .url = "git+https://github.com/zig-gamedev/zflecs#d753086b63d9e6bffa717281e8e20545d97c8fc9",
            .hash = "zflecs-0.2.0-dev-1PN3ylsRQQCt-UP1m3L4u7so5UNbnaCCgz4OGyudqe_u",
        },
    },
    .paths = .{ "build.zig", "build.zig.zon", "src" },
}
```

A Zig package is a name, a fingerprint and pinned dependencies; the name and a fresh fingerprint are
all the rename takes in this file. The two dependencies stay pinned to the template's commits, hashes
included, so a build next year fetches the same raylib and flecs as today.

The template also builds for the web. The client doesn't, because the Rust library doesn't build to
wasm yet, and the build says so instead of failing on a missing C header deep in a dependency:

**`client/build.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch18/client/build.zig))

```zig
pub fn build(b: *std.Build) !void {
    const target = b.standardTargetOptions(.{});
    const optimize = b.standardOptimizeOption(.{});
    // shortcut: no wasm build of flora-ffi yet; add one when the web client is wanted.
    if (target.result.os.tag == .emscripten) return error.WebNeedsFloraWasm;
    // …
}
```

## Three steps to a library

The rest of `build.zig` is the template's raylib and flecs set-up, and one new module, `flora`, for
the library:

**`client/build.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch18/client/build.zig))

```zig
    // The flora library: cargo builds flora-ffi, translate-c reads the header it ships.
    // No raylib here either, so it tests headless too.
    const flora_c = b.addTranslateC(.{
        .root_source_file = b.path("../crates/flora-ffi/include/flora.h"),
        .target = target,
        .optimize = optimize,
    });
    const flora_module = b.createModule(.{
        .root_source_file = b.path("src/flora.zig"),
        .target = target,
        .optimize = optimize,
        .link_libc = true,
    });
    flora_module.addImport("flora_c", flora_c.createModule());
    flora_module.addObjectFile(addFloraFfi(b));
    // Rust's std calls the _Unwind_* API even with panic=abort; this is
    // Zig's bundled LLVM libunwind, linked statically.
    flora_module.linkSystemLibrary("unwind", .{});
    // …
    for ([_]*std.Build.Module{ sim_module, flora_module }) |module| {
        const tests = b.addTest(.{ .root_module = module, .filters = test_filters });
        test_step.dependOn(&b.addRunArtifact(tests).step);
    }
```

Three things meet in that module. `addTranslateC` turns the header into a Zig module, imported as
`flora_c`. `addFloraFfi` builds the Rust side and hands back the static library. The rest are the
native libraries the Rust code expects to find at link time.

`build.zig` doesn't run any of this. It describes a graph of steps, and `zig build` runs the ones a
target needs, in order, skipping what's cached. That's why `addFloraFfi` returns a `LazyPath`, a
path to something that doesn't exist yet, rather than a file:

**`client/build.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch18/client/build.zig))

```zig
/// Builds flora-ffi with cargo as a static library and returns a copy of the `.a`.
/// cargo runs on every build in the repo's own `target/` (shared with `cargo test`),
/// so cargo decides what to rebuild; a no-op takes a moment.
fn addFloraFfi(b: *std.Build) std.Build.LazyPath {
    // Both paths are relative to client/, wherever `zig build` was started; the explicit
    // target dir keeps a CARGO_TARGET_DIR in the environment from building somewhere the
    // copy below doesn't read.
    const cargo = b.addSystemCommand(&.{ "cargo", "build", "-q", "--release", "--locked", "-p", "flora-ffi", "--manifest-path=../Cargo.toml", "--target-dir=../target" });
    cargo.setCwd(b.path("."));
    cargo.has_side_effects = true; // cargo decides what is stale
    const copy = b.addWriteFiles();
    copy.step.dependOn(&cargo.step);
    return copy.addCopyFile(b.path("../target/release/libflora_ffi.a"), "libflora_ffi.a");
}
```

Zig can't know which Rust files the library depends on, so it doesn't try. `has_side_effects` tells
it to run cargo every time, and cargo, which does know, decides whether anything needs rebuilding.
On a warm build that costs a fraction of a second. The workspace's own `target/` is shared with
`cargo test`, but the compiled library isn't: the tests build the debug profile, and this is a
release build.

The copy is how the graph learns the order. A plain path to `target/release/libflora_ffi.a` would be
a file with no step behind it. Nothing would depend on cargo, so `zig build` would never run it, and
would link whatever old `.a` was lying there, or find none. The path `addCopyFile` returns belongs
to the `WriteFiles` step, which depends on cargo, so anything that uses the library waits for cargo
first.

> **Review lesson: a relative path is relative to something, so say what**
>
> cargo ran wherever `zig build` was started, so `--manifest-path=../Cargo.toml` only found the
> workspace from `client/`. From the repository's root, with `--build-file client/build.zig`, it
> pointed above the repository. And a `CARGO_TARGET_DIR` in the environment sent the library
> elsewhere while the copy still read `target/`, and found an old `.a` or none.
>
> **Before:** **`client/build.zig`** at `part3-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-simplify/client/build.zig))
>
> ```zig
> fn addFloraFfi(b: *std.Build) std.Build.LazyPath {
>     const cargo = b.addSystemCommand(&.{ "cargo", "build", "-q", "--release", "--locked", "-p", "flora-ffi", "--manifest-path=../Cargo.toml" });
>     cargo.has_side_effects = true; // cargo decides what is stale
> ```
>
> **After:** **`client/build.zig`** at `part3-review` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-review/client/build.zig))
>
> ```zig
> fn addFloraFfi(b: *std.Build) std.Build.LazyPath {
>     // Both paths are relative to client/, wherever `zig build` was started; the explicit
>     // target dir keeps a CARGO_TARGET_DIR in the environment from building somewhere the
>     // copy below doesn't read.
>     const cargo = b.addSystemCommand(&.{ "cargo", "build", "-q", "--release", "--locked", "-p", "flora-ffi", "--manifest-path=../Cargo.toml", "--target-dir=../target" });
>     cargo.setCwd(b.path("."));
>     cargo.has_side_effects = true; // cargo decides what is stale
> ```
>
> `setCwd(b.path("."))` pins cargo to the build file's directory, so both `../` paths mean the same
> thing from anywhere. `--target-dir` names where the library is written, so writer and reader agree
> on one path instead of on an assumption.

### What a Rust staticlib needs

A `staticlib` [bundles all the Rust](ch15-a-handle-across-the-c-abi.md#a-second-crate), and nothing
else. `std` itself calls into the platform, and rustc will tell you what it expects to be linked:

```console
$ cargo rustc -q -p flora-ffi --release --crate-type staticlib -- --print native-static-libs
note: link against the following native artifacts when linking against this static library. The order and any duplication can be significant on some platforms.

note: native-static-libs: -lgcc_s -lutil -lrt -lpthread -lm -ldl -lc
```

Most of that list is libc. `link_libc = true` brings it in, and on a current glibc `pthread`, `dl`,
`rt` and `util` live inside `libc.so` anyway. The odd one out is `gcc_s`, which is there for one
reason: the `_Unwind_*` functions that walk the stack.

The workspace builds its release profile with `panic = "abort"`, so a panic never unwinds
([Chapter 15](ch15-a-handle-across-the-c-abi.md#panics-stay-home)). `std` is
precompiled, though, with unwinding and backtraces built in, so it still refers to the `_Unwind_*`
functions whatever your profile says. Instead of GCC's shared runtime, the module links `unwind`,
which Zig answers with the LLVM libunwind it ships, built from source and linked in statically. The
test binary that comes out depends on glibc (`libc.so.6`, `libm.so.6` and the loader) and nothing
else; the `_Unwind_*` functions are inside it.

## What translate-c makes of the header

`addTranslateC` turns every declaration in `flora.h` into Zig. The functions come out as you'd
expect, with C's pointer rules made explicit:

```zig
pub extern fn flora_species_set_number(species: ?*FloraSpecies, field: FloraField, value: f64) FloraStatus;
```

The ids come out flatter. `typedef uint32_t FloraStatus;` becomes `pub const FloraStatus = u32;`,
and each `#define FloraStatus_OUT_OF_RANGE 1` becomes a loose constant,
`pub const FloraStatus_OUT_OF_RANGE = @as(c_int, 1);`. That's faithful to C, and it's a step back
from the Rust side, where each id is a `#[repr(transparent)]` newtype with its values as associated
consts ([Chapter 15](ch15-a-handle-across-the-c-abi.md#ids-c-cant-get-wrong)). In Zig, as in C, a field id and a class id
are both `u32`, and nothing stops you passing one for the other.

translate-c even tries to help, and adds method aliases to the opaque species by trimming prefixes
off the function names. The setter becomes `number`. It's a guess, and a wrapper that names its own
methods reads better than one that inherits guesses.

## The header is the one list

The Zig layer is `client/src/flora.zig`, and the first thing it does is turn those loose constants
back into types:

**`client/src/flora.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch18/client/src/flora.zig))

```zig
/// A class of plant: `.herb` for `FloraClass_HERB`.
pub const Class = Ids(c.FloraClass, "FloraClass_", .exhaustive);
/// A field, named after its path: `.form_trunk_len` for `form.trunkLen`.
pub const Field = Ids(c.FloraField, "FloraField_", .exhaustive);
/// What a set did. Non-exhaustive: a newer library may answer with a status this build doesn't know.
pub const Status = Ids(c.FloraStatus, "FloraStatus_", .nonexhaustive);
/// What a vertex belongs to. Non-exhaustive: later parts of the library add parts.
pub const Part = Ids(c.FloraPart, "FloraPart_", .nonexhaustive);
```

There are 29 fields. Nobody types them out a third time. `Ids` reads them from the translated header
while the client compiles:

**`client/src/flora.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch18/client/src/flora.zig))

```zig
/// An enum over the header's `<prefix>NAME` constants, named in lower case: `.form_depth` for
/// `FloraField_FORM_DEPTH`. The header is the one list; this reads it at compile time.
fn Ids(comptime Int: type, comptime prefix: []const u8, comptime mode: std.lang.Type.Enum.Mode) type {
    comptime {
        @setEvalBranchQuota(100_000);
        var names: []const [:0]const u8 = &.{};
        var values: []const Int = &.{};
        for (@typeInfo(c).@"struct".decl_names) |decl| {
            if (!std.mem.startsWith(u8, decl, prefix)) continue;
            const upper = decl[prefix.len..];
            var lower: [upper.len:0]u8 = undefined;
            _ = std.ascii.lowerString(&lower, upper);
            const name = lower;
            names = names ++ .{&name};
            values = values ++ .{@as(Int, @field(c, decl))};
        }
        return @Enum(Int, mode, names, values);
    }
}
```

`Ids` is a function that returns a type, Zig's answer to generics. Everything in it runs in the
compiler. `@typeInfo(c)` lists every declaration of the translated module, the system headers'
included; the prefix picks out one family, the name is lowered, `@field` reads each value, and
`@Enum` builds an enum from the two lists. A field added in Rust reaches the header through cbindgen
and reaches Zig on the next build, as `.form_whatever`, with no Zig edited.

It isn't a pipeline. There's no `map` or `filter` for declarations at compile time, so the lists
grow by `++`, which makes a new slice each time rather than writing into one. Close enough to
building values instead of mutating them, and it all happens before the program exists.

> **Review lesson: a loop the standard library already wrote is a call**
>
> Lowering a name took a hand-written loop over its characters, indexing into the buffer one byte at
> a time.
>
> **Before:** **`client/src/flora.zig`** at `part3-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-impl/client/src/flora.zig))
>
> ```zig
>             var lower: [upper.len:0]u8 = undefined;
>             for (upper, 0..) |char, i| lower[i] = std.ascii.toLower(char);
>             const name = lower;
> ```
>
> **After:** **`client/src/flora.zig`** at `part3-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-simplify/client/src/flora.zig))
>
> ```zig
>             var lower: [upper.len:0]u8 = undefined;
>             _ = std.ascii.lowerString(&lower, upper);
>             const name = lower;
> ```
>
> `lowerString` says what happens to the whole name in one call, with no index to get wrong.

### Send exhaustive, receive non-exhaustive

The `mode` argument is the interesting choice. `Class` and `Field` are exhaustive: they are what Zig
*sends*, and a value of either can only be one the header declares. You can't write `.form_dept`;
it doesn't compile. Inside `Species`, `@backingInt` turns the enum back into the `u32` C expects.

`Status` and `Part` are what Zig *receives*. Ids are only ever appended
([Chapter 17](ch17-beginning-cbindgen.md#a-header-that-only-grows)), so the library may one day
answer with a number this client has never heard of. A non-exhaustive enum accepts any value of its
integer type, and a `switch` on one has to say what happens to the rest. It's the same promise the
Rust side makes with its newtypes: any number that crosses is safe to receive, and what it means is
decided afterwards.

## A species as an opaque type

Here's the species, the part a Zig caller actually touches:

**`client/src/flora.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch18/client/src/flora.zig))

```zig
/// A species being built. Its pointer is the library's `FloraSpecies`.
pub const Species = opaque {
    /// A species of `class` that sets nothing of its own. Give it back with `deinit`.
    pub fn init(class: Class) *Species {
        // NULL only for an id that names no class, and a `Class` always names one.
        return @ptrCast(c.flora_species_init(@backingInt(class)).?);
    }

    /// Gives the species back to the library.
    pub fn deinit(species: *Species) void {
        c.flora_species_fini(@ptrCast(species));
    }

    /// Sets a number field; a refused value leaves the species as it was.
    pub fn setNumber(species: *Species, field: Field, value: f64) Error!void {
        return check(c.flora_species_set_number(@ptrCast(species), @backingInt(field), value));
    }

    /// A number field, with the class's values under the species' own; NaN for a field that isn't a number.
    pub fn getNumber(species: *const Species, field: Field) f64 {
        return c.flora_species_get_number(@ptrCast(species), @backingInt(field));
    }

    /// The last refused set's message, valid until the next call on this species; null after a set that was accepted.
    pub fn errorText(species: *const Species) ?[:0]const u8 {
        const message: ?[*:0]const u8 = c.flora_species_error(@ptrCast(species));
        return if (message) |text| std.mem.span(text) else null;
    }

    /// The species' mesh. Give it back with `Mesh.deinit`.
    pub fn generate(species: *const Species) Mesh {
        return .{ .raw = c.flora_gen(@ptrCast(species)) };
    }
};
```

`opaque {}` is a type with no size and no fields. You can't make one, only hold a pointer to one,
which is exactly what C holds. It can still declare functions, so `herb.setNumber(...)` works on a
`*Species` the way a method does. `Species` is the wrapper's own opaque, separate from translate-c's,
and `@ptrCast` crosses between the two: the same address, typed for each side.

The types rule out what the C functions have to check for. Every one that takes a species accepts
NULL; a `*Species` can't be NULL, so the wrapper never sends one. `init` can return NULL only for a
class id that names no class, and a `Class` can't hold one, so `.?` unwraps it; in a safe build it
would stop the program rather than carry a NULL any further. The functions that only read take a
`*const Species`.

There's no destructor. Zig doesn't run code when a value leaves scope; you write `defer`, and it runs
when the block ends, however it ends:

**`client/src/flora.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch18/client/src/flora.zig))

```zig
    const herb = Species.init(.herb);
    defer herb.deinit();
```

A Rust reader will miss `Drop`. On the Rust side, `flora_species_fini` turns the pointer back into a
`Box` and lets it drop ([Chapter 15](ch15-a-handle-across-the-c-abi.md#an-opaque-handle)). On this
side the pairing is spelled out, with the `defer` on the line right under the `init`, where it's
hard to forget and easy to see.

## Statuses become errors

A set answers with a number. Zig has error unions, `Error!void`, "nothing, or one of these errors",
which is the job Rust gives `Result`. `check` turns one into the other:

**`client/src/flora.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch18/client/src/flora.zig))

```zig
/// Why a set was refused; `Species.errorText` says it in a full sentence.
pub const Error = error{ OutOfRange, NotInKind, WrongType, BadId, UnknownStatus };
// …
/// The error for a status, or nothing for `ok`.
fn check(status: c.FloraStatus) Error!void {
    return switch (@as(Status, @fromBackingInt(status))) {
        .ok => {},
        .out_of_range => error.OutOfRange,
        .not_in_kind => error.NotInKind,
        .wrong_type => error.WrongType,
        .bad_id => error.BadId,
        _ => error.UnknownStatus,
    };
}
```

The `switch` is an expression, one arm per status, and the `_` arm is what `Status` being
non-exhaustive demands: a status this build doesn't know is `error.UnknownStatus`, not a crash. Zig's
`try` is Rust's `?`, so a caller writes `try herb.setNumber(.form_depth, 14)` and the error goes up.

Zig errors are names and nothing more; they carry no data. That fits the C boundary well. The Rust
library's `FieldError` from [Chapter 14](ch14-one-field-at-a-time.md) knows its message, but only a
status number crosses C, so the sentence stays in the library and `errorText` asks for it. The
error says what kind of refusal it was, so a caller can act on it; the text says it to a person.
Set a herb's depth to 14 through Zig and you get `error.OutOfRange`, and `errorText` returns
`form.depth = 14 is outside the hard range 1–12.`, Part I's message unchanged, en dash and all. The
depth reads back as it was.

`errorText` returns a `[:0]const u8`, a slice that knows its length and still ends in the zero C
wants. `std.mem.span` measures the C string once.

## The mesh as slices

`generate` wraps the `FloraMesh` that `flora_gen` returns by value. The struct is C's: pointers and
counts. The wrapper turns each pointer and its count into a Zig slice:

**`client/src/flora.zig`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch18/client/src/flora.zig))

```zig
    /// One part per vertex.
    pub fn parts(mesh: Mesh) []const Part {
        // `Part` is an enum over the header's `uint8_t`: the same bytes.
        return items(Part, @ptrCast(mesh.raw.parts), mesh.raw.vertex_count);
    }
    // …
/// `count` items from a C pointer; with none, the pointer may be NULL and is never read.
fn items(comptime T: type, pointer: [*c]const T, count: u32) []const T {
    return if (count == 0) &.{} else pointer[0..count];
}
```

`items` exists for the empty mesh of [Chapter 16](ch16-one-generator.md#out-and-back), whose
pointers are NULL. Zero items give the empty slice, so a NULL pointer is never sliced, let alone
read. Parts come out as `Part` values directly: the enum's backing type is the header's `uint8_t`,
so the bytes are already right. The slices borrow the library's arrays, and once `Mesh.deinit` hands
them back through `flora_mesh_unload`, nothing may read them. The next chapter copies them into
raylib first.

## Running it

`zig build test` runs both test modules, the template's ECS module and `flora`. The graph from
earlier shows up in the summary:

```console
$ cd client && zig build test --summary all
Build Summary: 11/11 steps succeeded; 6/6 tests passed
test success
+- run test 2 pass (2 total) 42ms MaxRSS:9M
|  +- compile test debug native success 1s MaxRSS:216M
|     +- WriteFile success
|     +- compile lib flecs debug native success 1s MaxRSS:216M
|     |  +- options success
|     +- compile lib flecs debug native (+1 more reused dependencies)
|     +- options (reused)
+- run test 4 pass (4 total) 6ms MaxRSS:7M
   +- compile test debug native success 342ms MaxRSS:189M
      +- WriteFile libflora_ffi.a success
      |  +- run cargo success 2s
      +- translate-c success 24ms MaxRSS:59M
```

The bottom branch is this chapter: cargo, the copy that waits for it, the translated header, and the
four `flora` tests compiled against both. They cover the stem length read back, the refused depth
with its message, the mesh crossing whole, and a status from the future that became
`error.UnknownStatus`.

With cargo's paths pinned to `client/`, the same works from the repository's root:

```console
$ zig build test --build-file client/build.zig && echo passed
passed
```

There's no window in any of it: neither test module imports raylib, so this runs on a machine
without a screen. A species was built in Zig, refused in Rust and explained in Part I's
words, through a header nobody wrote by hand. The next chapter puts its mesh on screen and turns it.

---

Next: [Chapter 19, The plant in raylib and flecs](ch19-the-plant-in-raylib-and-flecs.md) · [Contents](../TOC.md)
