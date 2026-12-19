# fractal-flora-rs

A Rust library that grows plants. You describe a species, it grows one plant of that species, and you
get a low-poly mesh back.

- **Repeatable.** A species carries a seed, and the same species gives the same plant. The maths behind
  the growth is the same Rust code on every platform, never the system's own maths library.
- **Plain output.** The wood is four arrays: positions, normals, a part id per vertex, and indices. The
  foliage is a list beside them, one 32-byte card per needle, leaf or bud. There are no colours, so your
  renderer picks them by part.
- **Checked input.** Every field has a hard range, and a refused value comes with a full sentence saying why.
- **Callable from C.** A small C API with one generated header covers building a species and getting its mesh.

**Status:** trunks, branches, forks, needles, leaves and buds grow today. The crates are
not on crates.io, and the Rust API can still change.

## The library

### From Rust

```toml
[dependencies]
flora-core = { git = "https://github.com/dynnamitt/fractal-flora-rs" }
```

Build a species field by field. Each call checks the value and returns a new species:

```rust
use flora_core::mesh::generate;
use flora_core::species::{FieldError, Species, kinds::Class};

fn main() -> Result<(), FieldError> {
    let oak = [("form.trunkLen", 20.0), ("seed", 42.0)]
        .into_iter()
        .try_fold(Species::new(Class::Broadleaf), |oak, (path, value)| {
            oak.with_number(path, value)
        })?;

    let mesh = generate(oak.resolved());
    println!("{} triangles", mesh.triangle_count());
    Ok(())
}
```

Or load the same species from JSON with `flora_core::species::load`:

```json
{ "id": "oak", "class": "broadleaf", "seed": 42, "form": { "trunkLen": 20 } }
```

A species says only what differs from its class: conifer, broadleaf, shrub, herb, experimental or
reference. Its fields sit in five modules:

| Module | What it sets |
|---|---|
| `form` | the branching: depth, angles, lengths, thickness |
| `world` | gravity, light and self-pruning |
| `noise` | how far each plant strays from the rule |
| `wood` | how branches taper and join |
| `foliage` | needles, leaves, both or none |

[`examples/every-field.json`](examples/every-field.json) shows all of them.

Meshes are `f32`, Y up, in centimetres, with counter-clockwise front faces. Tubes have six sides. A tree
stops growing at 24,000 branches and is marked as cut off, which is not an error.

A card is a line with a width: where a needle, leaf or bud starts and ends, what it is, and how old. It has no
triangles, so your renderer widens each one toward the camera, as the demo's
[`cards.vs`](client/src/shaders/cards.vs) does in one instanced draw. Without a shader,
`Mesh::with_flat_cards` turns them into flat kites, which is what `sampler` writes. A plant gets at most
160,000 cards.

### From C

`flora-ffi` is a static library with one header, [`flora.h`](crates/flora-ffi/include/flora.h):

```c
#include <stdio.h>
#include "flora.h"

int main(void) {
    FloraSpecies *oak = flora_species_init(FloraClass_BROADLEAF);
    flora_species_set_number(oak, FloraField_FORM_TRUNK_LEN, 20);
    if (flora_species_set_number(oak, FloraField_FORM_DEPTH, 14) != FloraStatus_OK)
        puts(flora_species_error(oak)); // form.depth = 14 is outside the hard range 1–12.

    FloraMesh mesh = flora_gen(oak);
    printf("%u triangles\n", mesh.index_count / 3);

    flora_mesh_unload(mesh);
    flora_species_fini(oak);
}
```

```sh
cargo build --release -p flora-ffi
cc oak.c -Icrates/flora-ffi/include target/release/libflora_ffi.a -o oak
```

The header only grows: signatures never change, and new ids and struct fields go at the end. Only number
fields can be set from C so far.

## The book

*Growing Trees in Rust* builds this library from an empty workspace, one failing test at a time. It is for
readers who have finished [The Rust Programming Language](https://doc.rust-lang.org/book/).

| Part | Chapters | |
|---|---|---|
| I. The input | [1](book/src/ch01-a-workspace-and-one-binary.md)–9 | a species, read and checked |
| II. A first mesh | [10](book/src/ch10-a-mesh-is-a-few-arrays.md)–13 | tubes, balls and an `.obj` file |
| III. A client | [14](book/src/ch14-one-field-at-a-time.md)–19 | a C API, and a window in Zig |
| IV. Numbers you can trust | [20](book/src/ch20-vec3-without-allocation.md)–23 | vectors, random streams, platform maths |
| V. Growing the tree | 24–31 | the code is here, the chapters are not written yet |
| VI. Foliage | 32–36 | the code is here, the chapters are not written yet |

Start with [chapter 1](book/src/ch01-a-workspace-and-one-binary.md), or see the
[full plan](book/TOC.md).

## The client demo

[`client/`](client) is a small Zig app that builds a sunflower and a pine through the C API and draws them with
[raylib](https://www.raylib.com), one at a time, turned by [flecs](https://www.flecs.dev).

```sh
cd client && zig build run
```

| Key | |
|---|---|
| Up / down | a longer or shorter trunk |
| Left / right | one generation of branches fewer or more |
| S | the next seed: another plant of the same species |
| P | the other plant |
| F | fullscreen on and off |

It needs Zig 0.17, Rust, and raylib's X11 and OpenGL headers. On Fedora those are `libX11-devel`,
`libXrandr-devel`, `libXinerama-devel`, `libXi-devel`, `libXcursor-devel` and `libglvnd-devel`. It runs as a
native app only, and has been run on Linux.

## The sampler

`sampler` is the one command-line tool. It reads a species file, prints it with every field filled in, and
writes the mesh as an `.obj` beside it:

```sh
cargo run --bin sampler -- examples/sunflower.json
```

A file with mistakes gets all its range and kind errors at once. Try `examples/mistakes.json`.

## Licence

[MIT](LICENSE). It is the one licence that every crate the library is built on offers. The client downloads
raylib and flecs, which keep their own licences.
