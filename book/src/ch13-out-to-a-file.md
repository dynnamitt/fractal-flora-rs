# Out to a file

*Code at [`ch13`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch13). · [Contents](../TOC.md)*

Three chapters have made pieces: a mesh that joins, a six-sided stem, a ball. So far they've only
met inside tests. This chapter puts them together as a sunflower and writes it to a file any 3D
viewer opens. It's the first thing in the book you can look at.

Two questions get most of the care: how big the head is, and where the file goes. The file goes
beside the input and never over it, and keeping that rule takes more than checking a file name.

"Done" was two things. One triangle with the head's part writes exactly this text:

```rust
"# fractal-flora sampler\nv 0 0 0\nv 1 0 0\nv 0 1 0\nvn 0 0 1\nvn 0 0 1\nvn 0 0 1\ng head\nf 1//1 2//2 3//3\n"
```

And an input named `plant.obj` is refused and left untouched.

## A stem and its head

Here's the sunflower:

**`crates/flora-core/src/mesh/sunflower.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch13/crates/flora-core/src/mesh/sunflower.rs))

```rust
//! The sunflower: a species drawn before any growth exists, as one stem and its head.

use super::shapes::{ball, tube};
use super::{Mesh, Part};
use crate::species::Resolved;

/// The head's radius per unit of stem radius.
const HEAD_RADIUS_PER_BASE_R: f32 = 4.0;
/// The head's radius is at most this share of the stem's height, so the stem's lower half shows.
const HEAD_RADIUS_MAX_PER_TRUNK_LEN: f32 = 0.5;

/// The sunflower of a species: a stem `form.trunkLen` tall and `form.baseR` wide, with a head on
/// top: a ball of radius `4 × baseR` that never reaches below half the stem.
///
/// - `resolved`: the species.
///
/// Returns the stem (`Part::Stem`) and the head (`Part::Head`) as one mesh.
pub fn sunflower(resolved: &Resolved) -> Mesh {
    let form = &resolved.form;
    let (height, radius) = (form.trunk_len as f32, form.base_r as f32);
    Mesh::concat([
        tube(radius, height, Part::Stem),
        ball(
            [0.0, height, 0.0],
            (radius * HEAD_RADIUS_PER_BASE_R).min(height * HEAD_RADIUS_MAX_PER_TRUNK_LEN),
            Part::Head,
        ),
    ])
}
```

`sunflower` reads two fields: `trunkLen`, the stem's height, and `baseR`, its radius. The species
keeps them as `f64` and a mesh is `f32`; with hard ranges of 2–40 and 0.1–8, `as f32` loses nothing
a viewer could show.

The rest was built in the last three chapters: a tube, a ball centred on the stem's top, each
labelled with its part, and `concat` to join them
([Chapter 10](ch10-a-mesh-is-a-few-arrays.md#joining-without-copying)). After two `let`s the body is
one expression: a species in, a new mesh out.

The head is four times as wide as the stem: 4.8 cm on the sunflower's 1.2 cm stem, the ball
[Chapter 12](ch12-a-low-poly-ball.md#running-it) printed. That fits a sunflower, and not every
species.

> **Review lesson: a size scaled from one measure needs a cap from the others**
>
> The head's radius came from the stem's width alone. A herb with `trunkLen` 16 and `baseR` 4 got a
> head of radius 16 on a 16 cm stem: the ball reached the ground and swallowed nearly the whole stem.
>
> **Before:** **`crates/flora-core/src/mesh/sunflower.rs`** at `part2-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part2-simplify/crates/flora-core/src/mesh/sunflower.rs))
>
> ```rust
> /// The head's radius per unit of stem radius.
> const HEAD_RADIUS_PER_BASE_R: f32 = 4.0;
> // …
>         ball(
>             [0.0, height, 0.0],
>             radius * HEAD_RADIUS_PER_BASE_R,
>             Part::Head,
>         ),
> ```
>
> **After:** **`crates/flora-core/src/mesh/sunflower.rs`** at `part2-review` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part2-review/crates/flora-core/src/mesh/sunflower.rs))
>
> ```rust
> /// The head's radius per unit of stem radius.
> const HEAD_RADIUS_PER_BASE_R: f32 = 4.0;
> /// The head's radius is at most this share of the stem's height, so the stem's lower half shows.
> const HEAD_RADIUS_MAX_PER_TRUNK_LEN: f32 = 0.5;
> // …
>         ball(
>             [0.0, height, 0.0],
>             (radius * HEAD_RADIUS_PER_BASE_R).min(height * HEAD_RADIUS_MAX_PER_TRUNK_LEN),
>             Part::Head,
>         ),
> ```
>
> The radius is now the smaller of two limits, one from each of the stem's measures. Both are named
> consts, so the rule reads as a sentence: four times the width, at most half the height.

The head may still hide the stem's top half, which is what heads do. For the sunflower the cap is 20
and the head 4.8, so nothing changes there.

## OBJ in five words

Wavefront OBJ is plain text, one record per line, and the first word of a line says what it is.
`sampler` uses five of them: `#` for a comment, `v` for a position, `vn` for a normal, `g` to start a
group, and `f` for a face.

A face line looks like `f 1//1 2//2 3//3`. Each corner is `position/texture/normal`, as indices
counted from 1. There are no texture coordinates, so the middle is empty, and every vertex uses its
own normal, so the two numbers always match. Groups are how viewers split one file into objects you
can select, hide and colour on their own. That's where the part ids from
[Chapter 10](ch10-a-mesh-is-a-few-arrays.md#parts-not-colours) end up: `g stem`, `g head`.

**`crates/flora-core/src/mesh/obj.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch13/crates/flora-core/src/mesh/obj.rs))

```rust
//! Wavefront OBJ: the mesh as text any 3D viewer opens.

use super::Mesh;
use crate::species::kinds::name_of;
use std::fmt::Write;

/// The first line of every file `to_obj` writes.
const HEADER: &str = "# fractal-flora sampler";
/// A guess at one line's length in bytes, to size the text once.
const LINE_BYTES: usize = 32;

/// The mesh as OBJ text: `v` lines, `vn` lines, then the faces, with a `g <part>` line wherever
/// the part changes. A face's part is its first vertex's; indices are 1-based, each vertex
/// using its own normal.
///
/// - `mesh`: the mesh.
///
/// Returns the text, ending in a newline.
pub fn to_obj(mesh: &Mesh) -> String {
    let faces = mesh.indices.chunks_exact(3);
    let face_part = |t: &[u32]| mesh.parts[t[0] as usize];
    let previous_parts = std::iter::once(None).chain(faces.clone().map(|t| Some(face_part(t))));
    let lines = 1 + mesh.positions.len() + mesh.normals.len() + 2 * mesh.triangle_count();
    let header = with_line(
        String::with_capacity(lines * LINE_BYTES),
        format_args!("{HEADER}"),
    );
    let coordinates = mesh
        .positions
        .iter()
        .map(|position| ("v", position))
        .chain(mesh.normals.iter().map(|normal| ("vn", normal)));
    let text = coordinates.fold(header, |text, (kind, [x, y, z])| {
        with_line(text, format_args!("{kind} {x} {y} {z}"))
    });
    previous_parts.zip(faces).fold(text, |text, (previous, t)| {
        let part = face_part(t);
        let text = match previous == Some(part) {
            true => text,
            false => with_line(text, format_args!("g {}", name_of(part))),
        };
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| i + 1);
        with_line(text, format_args!("f {a}//{a} {b}//{b} {c}//{c}"))
    })
}

/// `text` with `line` and a newline appended: the owned accumulator of `to_obj`'s folds.
fn with_line(mut text: String, line: std::fmt::Arguments) -> String {
    writeln!(text, "{line}").expect("writing to a String cannot fail");
    text
}
```

It's two folds over one accumulator. The header line seeds the first fold, which appends every `v`
and `vn` line; what it returns seeds the second, which appends the faces. There's no `let mut` in
`to_obj` at all. The first fold's input is the positions chained with the normals, each paired with
its keyword, so one closure writes both kinds of line.

`chunks_exact(3)` views the indices as one slice of three per face, copying nothing. A face's part
is its first vertex's; all three agree, since `concat` never builds a triangle across two meshes.
The group lines come from looking one face back: `previous_parts` is the faces' parts shifted one
place, with `None` in front, so zipping it with the faces hands each face the part of the one before.
When they differ, a `g` line goes out first, and since `None` is never `Some(part)`, every file opens
its first group. `faces.clone()` copies the iterator, not the indices.

`with_line` takes the `String` by value and hands it back one line longer, the owned accumulator of
`extended` in [Chapter 10](ch10-a-mesh-is-a-few-arrays.md#ownership-does-the-bookkeeping). Nobody
else can hold the buffer while it grows, so you get the cost of mutation and the reasoning of values.
`writeln!` formats into it through the `std::fmt::Write` trait. That returns a `fmt::Result`,
because the trait also serves writers that can fail; a `String` never does, so `expect` says so.
`format_args!` packs a format string and its values into a `fmt::Arguments` without formatting
anything, so each line is formatted once, straight into the text.

`lines` allows two lines per face, the most one can need: its `f`, plus a `g` if every face started a
group. Times a guessed `LINE_BYTES`, that reserves 5,152 bytes for the sunflower's 2,575. A wrong
guess costs memory or a reallocation, never a byte of the text.

> **Review lesson: text bound for one `String` is written into one `String`**
>
> Every line of the file was a `String` of its own, made by `format!`: 115 small allocations for the
> sunflower. A `Vec<Part>` was collected only so each face could look at the one before it, and
> every face that started no group carried an empty `String`. Then `collect` copied all the pieces
> into the final text, growing it as it went.
>
> **Before:** **`crates/flora-core/src/mesh/obj.rs`** at `part2-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part2-impl/crates/flora-core/src/mesh/obj.rs))
>
> ```rust
> pub fn to_obj(mesh: &Mesh) -> String {
>     let vertices = mesh
>         .positions
>         .iter()
>         .map(|[x, y, z]| format!("v {x} {y} {z}\n"));
>     // …
>     let parts: Vec<Part> = faces.clone().map(|t| mesh.parts[t[0] as usize]).collect();
>     let groups = std::iter::once(None)
>         .chain(parts.iter().map(Some))
>         .zip(&parts)
>         .map(|(previous, part)| match previous == Some(part) {
>             true => String::new(),
>             false => format!("g {}\n", name_of(*part)),
>         });
>     // …
>     std::iter::once(format!("{HEADER}\n"))
>         .chain(vertices)
>         .chain(normals)
>         .chain(faces)
>         .collect()
> }
> ```
>
> **After:** **`crates/flora-core/src/mesh/obj.rs`** at `part2-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part2-simplify/crates/flora-core/src/mesh/obj.rs))
>
> ```rust
> pub fn to_obj(mesh: &Mesh) -> String {
>     let faces = mesh.indices.chunks_exact(3);
>     let face_part = |t: &[u32]| mesh.parts[t[0] as usize];
>     let previous_parts = std::iter::once(None).chain(faces.clone().map(|t| Some(face_part(t))));
>     let lines = 1 + mesh.positions.len() + mesh.normals.len() + 2 * mesh.triangle_count();
>     let header = with_line(
>         String::with_capacity(lines * LINE_BYTES),
>         format_args!("{HEADER}"),
>     );
>     // …
>     let text = coordinates.fold(header, |text, (kind, [x, y, z])| {
>         with_line(text, format_args!("{kind} {x} {y} {z}"))
>     });
>     // …
> }
>
> fn with_line(mut text: String, line: std::fmt::Arguments) -> String {
>     writeln!(text, "{line}").expect("writing to a String cannot fail");
>     text
> }
> ```
>
> Now there's one buffer, sized once from the mesh's counts, and the parts list is a lazy iterator,
> so nothing is collected only to be read once. It's still a pipeline: the `map`s and the `collect`
> became two `fold`s over the text itself.

## A snapshot of a whole mesh

The one-triangle test pins the format down to the byte. The sunflower's file is 115 lines, and
nobody would read 115 hand-written assertions. So its test is one line that hands
`to_obj(&sunflower(&species))` to `insta::assert_snapshot!`, which compares the output with a copy
someone has already read and accepted. The copy lives beside the module:

**`crates/flora-core/src/mesh/snapshots/flora_core__mesh__obj__tests__sunflower_obj_snapshot.snap`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch13/crates/flora-core/src/mesh/snapshots/flora_core__mesh__obj__tests__sunflower_obj_snapshot.snap))

```text
---
source: crates/flora-core/src/mesh/obj.rs
expression: to_obj(&sunflower(&species))
---
# fractal-flora sampler
v 1.2 0 0
v 0.6 0 1.0392305
v -0.6 0 1.0392305
```

The first run has nothing to compare with: `insta` writes the output as a `.snap.new` file and
fails, and once you've read and accepted it, it becomes the `.snap`. From then on, any change to any
line of the sunflower fails the test and shows a diff.

That's pattern [P6](https://github.com/Webstep/bonsai-gen-rs/blob/main/docs/rust-patterns.md#6-golden-snapshot-tests),
golden tests. In testing, the golden copy (the golden file, or just the golden) is the accepted,
known-good one that later output is compared with: here, the `.snap`. It has nothing to do with
`"phyllo": "golden"`, where the word names [an angle](ch02-named-choices.md#four-enums).

The pattern's rule is the part that matters: a changed snapshot gets reviewed, never just accepted.
A face wound the wrong way is saved as faithfully as a good one; whether faces point out is for the
shape tests of [Chapter 11](ch11-six-sides.md) and [Chapter 12](ch12-a-low-poly-ball.md). The
snapshot only makes sure nothing changes without someone looking.

## Beside the input, never over it

The mesh goes next to the species, with the same name and `.obj` for an extension:

**`crates/flora-core/src/bin/sampler.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch13/crates/flora-core/src/bin/sampler.rs))

```rust
/// Where the mesh of the species at `input` goes: beside it, extension `obj`.
///
/// - `input`: the species file's path.
///
/// Returns the mesh's path, or `None` when that is the input itself (its extension is already
/// `obj`, in any case), so the input is never overwritten.
fn mesh_path_for(input: &Path) -> Option<PathBuf> {
    match input.extension() {
        Some(extension) if extension.eq_ignore_ascii_case(MESH_EXTENSION) => None,
        _ => Some(input.with_extension(MESH_EXTENSION)),
    }
}
```

`Path::with_extension` replaces the last extension, or adds one if there isn't any:
`examples/sunflower.json` becomes `examples/sunflower.obj`, and `species` becomes `species.obj`. It
returns a new `PathBuf` and leaves the input's path alone.

`with_extension` alone gets one input wrong: a species named `plant.obj` would be overwritten by its
own mesh, so that case is `None`. The check ignores case, because on the default file systems of
macOS and Windows `PLANT.OBJ` and `plant.obj` are one file. `extension()` returns an `&OsStr`, not a
`&str`, because a file name needn't be valid UTF-8, and `OsStr` has its own `eq_ignore_ascii_case`.
`run` turns the `None` into a message with `ok_or_else` and stops with `?` before it reads the file,
through the [single exit path](ch01-a-workspace-and-one-binary.md#one-exit-path) of Chapter 1.

A name only says so much, though. `plant.obj` may already exist as a symbolic link to `plant.json`,
or as a hard link, a second name for the same file. `std::fs::write` opens whatever is at the path,
so a link would send the mesh straight into the species. The mesh goes through this instead:

**`crates/flora-core/src/bin/sampler.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch13/crates/flora-core/src/bin/sampler.rs))

```rust
/// Puts `text` at `path` by writing a new file beside it and renaming that over `path`. A link
/// already at `path` is replaced, never written through, so the file it points to (perhaps the
/// input) is left as it was.
///
/// - `path`: where the text goes.
/// - `text`: the file's contents.
///
/// Returns `Ok`, or the error that stopped it; the unfinished file is then removed. An
/// unfinished file that is already there is an error and is left alone.
fn write_in_place(path: &Path, text: &str) -> std::io::Result<()> {
    let unfinished = path.with_extension(UNFINISHED_EXTENSION);
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&unfinished)?;
    (&file)
        .write_all(text.as_bytes())
        .and_then(|()| std::fs::rename(&unfinished, path))
        .inspect_err(|_| {
            std::fs::remove_file(&unfinished).ok();
        })
}
```

The mesh is written to a new file, `sunflower.obj.unfinished`, then renamed over `sunflower.obj`. A
rename doesn't open the target; it changes which file the name points to. Whatever was at `path`, a
file or either kind of link, the name now means the new file, and the file a link pointed to keeps
every byte. The rename stays within one directory, so one file system, and there it's atomic on
Unix: a viewer that opens the mesh mid-run gets the old mesh or the new one, never half of one.

`create_new(true)` refuses a file that's already there. An unfinished file may belong to another
`sampler` run halfway through, and taking it over would let two runs write over each other.

The body is a chain of `Result`s, not a sequence of statements. `Write` is implemented for `&File`
too, because writing goes through the operating system and needs no exclusive borrow, so `file`
needs no `let mut`. `and_then` renames only after a write that succeeded. `inspect_err` removes the
unfinished file on either failure and passes the error on unchanged. The removal's own error is
dropped with `.ok()`: the first error is the one that explains what went wrong.

## When the write fails

Writing can fail for reasons that have nothing to do with the species: a full disk, a read-only
folder, a directory squatting on the mesh's name.

> **Review lesson: one failed step shouldn't throw away the steps that worked**
>
> The write ended in `?`, so a mesh that couldn't be written returned from `run` on the spot. The
> species had already been read, checked and advised on, and all of it was dropped: stdout stayed
> empty, as if the species were broken.
>
> **Before:** **`crates/flora-core/src/bin/sampler.rs`** at `part2-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part2-simplify/crates/flora-core/src/bin/sampler.rs))
>
> ```rust
>     let mesh = sunflower(&resolved);
>     std::fs::write(&mesh_path, to_obj(&mesh)).map_err(|e| {
>         (
>             EXIT_INVALID,
>             format!("cannot write {}: {e}.", mesh_path.display()),
>         )
>     })?;
>     // …
>     Ok(Sampled { out, err })
> ```
>
> **After:** **`crates/flora-core/src/bin/sampler.rs`** at `part2-review` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part2-review/crates/flora-core/src/bin/sampler.rs))
>
> ```rust
>     let mesh = sunflower(&resolved);
>     let (code, wrote) = match write_in_place(&mesh_path, &to_obj(&mesh)) {
>         Ok(()) => (
>             EXIT_OK,
>             format!(
>                 "wrote {}: {} vertices, {} triangles\n",
>                 mesh_path.display(),
>                 mesh.positions.len(),
>                 mesh.triangle_count()
>             ),
>         ),
>         Err(e) => (
>             EXIT_INVALID,
>             format!("cannot write {}: {e}.\n", mesh_path.display()),
>         ),
>     };
>     // …
>     Ok(Sampled { out, err, code })
> ```
>
> `?` says that nothing after this line can go on. That was true of reading and parsing, and not of
> the write: the species stands without its mesh. A `match` turns the write's outcome into two
> plain values, an exit code and a line for stderr, and the run carries on with them.

`Sampled` now carries the code to `main`, so a run that printed a species can still end in exit 1.
The `wrote` line, whichever one it is, comes last on stderr, after any advice, and
[Chapter 9's table](ch09-the-sampler.md#three-outcomes) gets a fourth row:

| exit | stdout | stderr | when |
|---|---|---|---|
| 1 | the resolved species | advice, then `cannot write …` | the species resolved, but the mesh couldn't be written |

A script that checks only `$?` still learns that something didn't happen; stdout tells it which
thing, since empty means the species itself was refused. Here's the directory case:

```console
$ mkdir examples/sunflower.obj
$ cargo run -q --bin sampler -- examples/sunflower.json | head -3
cannot write examples/sunflower.obj: Is a directory (os error 21).
{
  "id": "sunflower",
  "class": "herb",
```

The rename failed, `inspect_err` removed the unfinished file, and the species still came out.

## Running it

With the directory gone:

```console
$ cargo run -q --bin sampler -- examples/sunflower.json > /dev/null
wrote examples/sunflower.obj: 32 vertices, 48 triangles
$ head -3 examples/sunflower.obj
# fractal-flora sampler
v 1.2 0 0
v 0.6 0 1.0392305
$ grep -n '^g' examples/sunflower.obj
66:g stem
79:g head
$ wc -l < examples/sunflower.obj
115
```

One header, 32 `v` lines, 32 `vn` lines, then from line 66 the stem's twelve faces under `g stem`
and the head's 36 under `g head`.

Now the stubby herb from the first lesson:

```console
$ cat stubby.json
{
  "class": "herb",
  "form": { "trunkLen": 16, "baseR": 4 }
}
$ cargo run -q --bin sampler -- stubby.json > /dev/null
warning: form.baseR = 4 is outside the natural herb or flower range 0.1–1.5.
wrote stubby.obj: 32 vertices, 48 triangles
$ sed -n '14p;33p' stubby.obj
v 0 24 0
v 0 8 0
```

Lines 14 and 33 are the head's poles. Four times `baseR` would be 16; the cap of half the stem wins,
so the head is a ball of radius 8 centred at 16, reaching from 8 to 24, and the stem's lower half
stands in the open. The species is odd, and the advice says so, but it's allowed.

Last, the two ways the input could be lost:

```console
$ cp stubby.json stubby-copy.obj
$ cargo run -q --bin sampler -- stubby-copy.obj
stubby-copy.obj would be overwritten by its own mesh; rename it.
$ cp stubby.json linked.json
$ ln -s linked.json linked.obj
$ cargo run -q --bin sampler -- linked.json > /dev/null
warning: form.baseR = 4 is outside the natural herb or flower range 0.1–1.5.
wrote linked.obj: 32 vertices, 48 triangles
$ test -L linked.obj || echo "linked.obj is not a link"
linked.obj is not a link
$ wc -c linked.*
  64 linked.json
2526 linked.obj
2590 total
```

The first run exits 1. In the second, a real file took the link's place, and `linked.json` still holds
its 64 bytes of species.

Open `examples/sunflower.obj` in any 3D viewer. You'll find two objects, `stem` and `head`: a
hexagonal stalk 40 cm tall with a faceted ball on top, shaded smooth by the normals from the last two
chapters, in whatever colours the viewer picks. A species goes in, and a plant you can turn around
comes out. Part III draws the same mesh in a window of its own, straight from the library, with no
file in between.

---

Next: [Chapter 14, One field at a time](ch14-one-field-at-a-time.md) · [Contents](../TOC.md)
