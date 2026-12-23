<p align="center">
  <img src="docs/logo.png" width="360" alt="A pine bonsai with a trunk that winds like a snake, grown from examples/odd-snake.json">
</p>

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
| `form` | the branching: depth, angles, lengths, thickness, and how the trunk leans and bends |
| `world` | gravity, light and self-pruning |
| `noise` | how far each plant strays from the rule |
| `wood` | how branches taper and end |
| `foliage` | needles, leaves, both or none |

[`examples/every-field.json`](examples/every-field.json) shows all of them.

Meshes are `f32`, Y up, in centimetres, with counter-clockwise front faces. Each stem is one
tube from its start to its tip, six sides around, or three for thin twigs. A tree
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

The header can still change in any way until the first tagged release. Every field can be
set from C, with `flora_species_set_number`, `flora_species_set_bool` or `flora_species_set_choice`, and
`flora_species_unset` takes one out again.

## The book

*[Growing Trees in Rust](book/TOC.md)* builds this library from an empty workspace, one failing test at a time. It is for
readers who have finished [The Rust Programming Language](https://doc.rust-lang.org/book/).

| Part | Chapters | |
|---|---|---|
| I. The input | [1](book/src/ch01-a-workspace-and-one-binary.md) [2](book/src/ch02-named-choices.md) [3](book/src/ch03-say-each-field-once.md) [4](book/src/ch04-every-error-at-once.md) [5](book/src/ch05-a-species-file.md) [6](book/src/ch06-fields-that-depend-on-a-kind.md) [7](book/src/ch07-layers.md) [8](book/src/ch08-advice.md) [9](book/src/ch09-the-sampler.md) | a species, read and checked |
| II. A first mesh | [10](book/src/ch10-a-mesh-is-a-few-arrays.md) [11](book/src/ch11-six-sides.md) [12](book/src/ch12-a-low-poly-ball.md) [13](book/src/ch13-out-to-a-file.md) | tubes, balls and an `.obj` file |
| III. A client | [14](book/src/ch14-one-field-at-a-time.md) [15](book/src/ch15-a-handle-across-the-c-abi.md) [16](book/src/ch16-one-generator.md) [17](book/src/ch17-beginning-cbindgen.md) [18](book/src/ch18-a-zig-app-from-a-template.md) [19](book/src/ch19-the-plant-in-raylib-and-flecs.md) | a C API, and a window in Zig |
| IV. Numbers you can trust | [20](book/src/ch20-vec3-without-allocation.md) [21](book/src/ch21-mulberry32-and-hash-pair.md) [22](book/src/ch22-one-stream-per-branch.md) [23](book/src/ch23-platform-maths.md) | vectors, random streams, platform maths |
| V. Growing the tree | [24](book/src/ch24-an-index-arena.md) [25](book/src/ch25-the-kids-table-and-leonardos-rule.md) [26](book/src/ch26-world-rules.md) [27](book/src/ch27-relative-rules.md) [28](book/src/ch28-self-pruning-stubs.md) [29](book/src/ch29-strahler-order-and-shoot-age.md) [30](book/src/ch30-caps-and-bounds.md) [31](book/src/ch31-golden-trees.md) | a whole tree from one seed: forks, gravity, light and shade |
| VI. Foliage | [32](book/src/ch32-needle-fascicles.md) [33](book/src/ch33-leaves-and-buds.md) [34](book/src/ch34-an-iterator-that-stops.md) [35](book/src/ch35-cards-across-the-c-abi.md) [36](book/src/ch36-the-card-shader.md) | needles, leaves and buds, and a shader that turns each one to you |

Start with [chapter 1](book/src/ch01-a-workspace-and-one-binary.md); each chapter links to the next. The
[contents](book/TOC.md) say what every chapter covers.

## The client demo

[`client/`](client) is a small Zig app that builds a sunflower and a pine through the C API and draws them with
[raylib](https://www.raylib.com), one at a time, turned by [flecs](https://www.flecs.dev). Give it a species
file and it shows that species first. A file with mistakes gets all of them on stderr, and no window.

```sh
cd client && zig build run
cd client && zig build run -- ../examples/every-field.json
```

| Key | |
|---|---|
| Up / down | a longer or shorter trunk |
| Left / right | one generation of branches fewer or more |
| S | the next seed: another plant of the same species |
| P | the next plant |
| F | fullscreen on and off |
| H | hide or show the key menu |
| Esc | quit |

Sliders set the droop (`world.gravity`) and how much foliage grows: `foliage.density` for needles,
`foliage.perTip` for leaves.

It also takes pictures without opening a window, one PNG per species with a row of side views:

```sh
cd client && zig build run -- --snapshots /tmp 24 256 ../examples/sunflower.json   # 24 views, 256 pixels each
cd client && zig build run -- --snapshots /tmp 24 256 --cards 4 3 ../examples/cherry.json # one card in 4, 3 times as wide
```

In [Claude Code](https://claude.com/claude-code), `/botanist photo.jpg` uses those to grow a species toward a
profile photo of a plant: it traces the photo, tunes seeds and fields until the gain falls off, and says what
the library lacks to get closer.

It needs Zig 0.17, Rust, and raylib's X11 and OpenGL headers. On Fedora those are `libX11-devel`,
`libXrandr-devel`, `libXinerama-devel`, `libXi-devel`, `libXcursor-devel` and `libglvnd-devel`. It runs as a
native app only, and has been run on Linux.

## The sampler

`sampler` is the one command-line tool. It reads a species file, prints it with every field filled in, and
writes the mesh as an `.obj` beside it:

```sh
cargo run --bin sampler -- examples/sunflower.json
```

It warns when a value is unusual for the species' class, or when the plant was cut off at a cap, and still
writes the mesh. A file with mistakes gets all its range and kind errors at once, and no mesh. Try
`examples/mistakes.json`.

## Tests

```sh
cargo test                                # the library, the C API and the sampler
cargo clippy --all-targets -- -D warnings
cd client && zig build test               # the client, without opening a window
```

## Licence

[MIT](LICENSE). It is the one licence that every crate the library is built on offers. The client downloads
raylib and flecs, which keep their own licences.
