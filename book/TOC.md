# Growing Trees in Rust

*A course for readers who have finished [The Rust Programming Language](https://doc.rust-lang.org/book/) (RPL).*

A side task of `fractal-flora-rs`: this book builds a plant generator as a Rust library with one
binary, `sampler`, and a small Zig app that draws what the library makes. Now and then a chapter
shows a few lines of JavaScript next to the Rust, where the contrast teaches something.

The only command the reader types is `cargo run --bin sampler -- species.json`. Everything else is
the library's API, its tests, and from Part III the client window.

`[P5]` = pattern 5 in bonsai-gen-rs's [rust-patterns.md](https://github.com/Webstep/bonsai-gen-rs/blob/main/docs/rust-patterns.md).
*JS:* = a JavaScript snippet side by side with the Rust, where the Rust pattern is most alien to a JS developer.
**Learn more** entries are placeholders, written last.

---

## Front matter

- Preface: what grows, and what "the same plant" means (one species file, one seed, one mesh)
- How each chapter works: a failing test → code until green → simplify → review lessons → the RPL chapter to reread
- Phrasebook, JS → Rust: `Math.imul` → `wrapping_mul`, `>>>0` → `u32`, `Object.assign` → struct update, labelled blocks, closures that hold state → `Iterator`

## Part I: The input (a species, read and checked)

**Part goal:** a species written by hand as JSON goes into `sampler`; out comes the resolved species,
or every mistake in it, each said once and clearly.

The species format has five modules: `form`, `world`, `noise`, `wood`, and `foliage`, a variant picked
by `kind` (needles, leaves, mixed, none). Keys that don't change the mesh (`name`, `bark` and a few
more) are read and dropped. Every field has a
hard range and a default. Classes (conifer, broadleaf, shrub, herb, experimental, reference) add
defaults and natural ranges. Leaving a natural range is advice, never an error.

1. **[A workspace and one binary](src/ch01-a-workspace-and-one-binary.md).** *Goal:* a workspace, an allowed-crates list (serde, serde_json, insta), a named-const block, and a binary you can test.
   *First test:* `sampler` with no argument exits 2 with `usage: sampler <species.json>`.
   *Shows:* `fn main() -> ExitCode`, one exit path, `env!("CARGO_BIN_EXE_sampler")`.
   [RPL 7.2](https://doc.rust-lang.org/book/ch07-02-defining-modules-to-control-scope-and-privacy.html), [RPL 11.3](https://doc.rust-lang.org/book/ch11-03-test-organization.html), [RPL 14.3](https://doc.rust-lang.org/book/ch14-03-cargo-workspaces.html)
2. **[Named choices](src/ch02-named-choices.md).** *Goal:* every choice (`Phyllo`, `Taper`, `FoliageKind`, `Class`) is an enum that serde reads and writes by name.
   *First test:* `"spiral"` is refused with `unknown variant `spiral`, expected one of …`.
   *Shows:* `#[derive(Deserialize, Serialize)]`, `#[serde(rename_all = "lowercase")]`, what derive writes for you.
   [RPL 6.1](https://doc.rust-lang.org/book/ch06-01-defining-an-enum.html), [RPL 20.5](https://doc.rust-lang.org/book/ch20-05-macros.html) (derive)
3. **[Say each field once](src/ch03-say-each-field-once.md).** *Goal:* one line per field (Rust name, JSON name, type, default, hard range) makes both the resolved struct and its sparse twin.
   *First test:* `Form::default()` has depth 8, kids 2, golden phyllo, angle 55.
   *Shows:* `Form` vs `SparseForm` (all `Option`), the `fields!` macro [P15], `#[serde(rename = "lenSide")]` and `deny_unknown_fields`.
   [RPL 5.1](https://doc.rust-lang.org/book/ch05-01-defining-structs.html), [RPL 20.5](https://doc.rust-lang.org/book/ch20-05-macros.html)
4. **[Every error at once](src/ch04-every-error-at-once.md).** *Goal:* hard-range checks report every bad field, not just the first.
   *First test:* `{"depth":14,"angle":-1}` gives two lines, `form.depth = 14 is outside the hard range 1–12.` first.
   *Shows:* `fn with(&self, &SparseForm) -> Result<Form, Vec<String>>`; collecting errors vs `?` stopping at the first [P5].
   [RPL 9.2](https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html), [RPL 9.3](https://doc.rust-lang.org/book/ch09-03-to-panic-or-not-to-panic.html)
5. **[A species file](src/ch05-a-species-file.md).** *Goal:* parse the whole file; a shape mistake says where it is; range mistakes from every module come together.
   *First test:* `"dept"` on line 2 → `unknown field `dept` … line 2`.
   *Shows:* `SparseSpec` (keys it reads and drops as `IgnoredAny`), `enum SpecError { Json, Invalid }` with `Display`, parse (serde, stops at the first) vs validate (ours, collects all).
   [RPL 9.2](https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html)
6. **[Fields that depend on a kind](src/ch06-fields-that-depend-on-a-kind.md).** *Goal:* foliage carries only the fields of its kind; a field of another kind gets a message that names its home.
   *First test:* leaves with `years` → `foliage.years only exists for foliage kind needles or mixed, and this one is leaves.`
   *Shows:* `enum Foliage { Needles(Needles), Leaves(Leaves), Mixed { … }, None }`, `#[serde(tag = "kind")]`, why the sparse foliage keeps a `Map` until the kind is known.
   [RPL 6.2](https://doc.rust-lang.org/book/ch06-02-match.html), [RPL 19](https://doc.rust-lang.org/book/ch19-00-patterns.html)
7. **[Layers](src/ch07-layers.md).** *Goal:* core → class → species, each layer only saying what differs.
   *First test:* a herb with no fields of its own has domes and 3 leaves per tip; switching foliage to needles drops them.
   *Shows:* class defaults as JSON read by the same parser, resolving as a `try_fold` over the layers.
   [RPL 13.2](https://doc.rust-lang.org/book/ch13-02-iterators.html)
8. **[Advice](src/ch08-advice.md).** *Goal:* natural ranges warn, traits no natural class has are alien, and one rule reads two fields at once.
   *First test:* seeker is alien on `form.curl` and `world.light`.
   *Shows:* `ClassRules` as const data [P2], `advise(&Resolved) -> Advice`, the side-ratio cap from Leonardo's rule.
9. **[The sampler](src/ch09-the-sampler.md).** *Goal:* `sampler species.json` prints the resolved species on stdout, advice on stderr, and exits 0, 1 or 2.
   *First test:* the sunflower resolves with no advice; two bad fields give two lines and exit 1.
   *Shows:* stdout for data, stderr for people; `serde_json::to_string_pretty`.

- *Learn more (placeholder):* serde internals and zero-copy parsing · declarative vs procedural macros · error crates (thiserror, miette) and why not yet

## Part II: A first mesh (the sunflower)

**Part goal:** `sampler` also writes `species.obj`: a low-poly sunflower made from the species
(a stem and its head), before any growth exists. Every tube and ball has six sides around.

10. **[A mesh is a few arrays](src/ch10-a-mesh-is-a-few-arrays.md).** *Goal:* positions, normals, a part id per vertex and triangle indices, joined without copying the logic twice. Colour is the viewer's choice, by part.
    *First test:* two meshes joined: the second one's indices are offset by the first one's vertex count.
    *Shows:* `struct Mesh`, `Mesh::concat` as a `fold`, `enum Part` (every shape takes the part it makes), `[f32; 3]` helpers.
    [RPL 8.1](https://doc.rust-lang.org/book/ch08-01-vectors.html), [RPL 13.2](https://doc.rust-lang.org/book/ch13-02-iterators.html)
11. **[Six sides](src/ch11-six-sides.md).** *Goal:* a tube with six sides, normals pointing out, triangles wound counter-clockwise.
    *First test:* 12 vertices, 12 triangles, every face looks away from the axis.
12. **[A low-poly ball](src/ch12-a-low-poly-ball.md).** *Goal:* the head: six around, four bands, no triangle without area.
    *First test:* every vertex sits on the sphere; every face points outward.
13. **[Out to a file](src/ch13-out-to-a-file.md).** *Goal:* the sunflower, a stem and its head, as `.obj` text beside the input, never over it.
    *First test:* one triangle writes exactly nine known lines; an input named `plant.obj` is refused and left untouched.
    *Shows:* `sunflower(&Resolved) -> Mesh`, `to_obj(&Mesh) -> String` as a `fold` into one `String`, OBJ `g <part>` groups, `Path::with_extension`, `insta` snapshots for a whole mesh [P6].

- *Learn more (placeholder):* winding order and backface culling · glTF vs OBJ · meshoptimizer

## Part III: A client (the plant built in a window)

**Part goal:** a Zig app made from the zig-rayflecs template (raylib to draw, flecs for state) builds a
species in code through a C API shaped like raylib's and flecs', asks the library for its mesh and
draws it, with no JSON and no `.obj` in between.

14. **[One field at a time](src/ch14-one-field-at-a-time.md).** *Goal:* a species can be built in code, field by field, and every check from Part I still applies.
    *First test:* `Species::new(Class::Herb).with_number("form.depth", 14.0)` is refused with `form.depth = 14 is outside the hard range 1–12.`; `form.dept` is not a field; `foliage.years` on a herb's leaves gets ch06's kind message.
    *Shows:* `Species` keeping its layer as the same JSON tree a file gives, with the resolved species beside it; `fn with_field(&self, path, Value) -> Result<Species, FieldError>`; an error enum whose variants say why, so a caller can act on it.
    *JS:* `{ ...layer, form: { ...layer.form, depth: 14 } }` next to a method that returns a new `Species`.
    [RPL 5.3](https://doc.rust-lang.org/book/ch05-03-method-syntax.html), [RPL 9.2](https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html)
15. **[A handle across the C ABI](src/ch15-a-handle-across-the-c-abi.md).** *Goal:* `flora-ffi` gives C an opaque `FloraSpecies` with init and fini, a number setter that answers with a status and keeps the old value when it refuses, a getter, and the last error's text.
    *First test:* a herb set to depth 14 answers `FloraStatus::OUT_OF_RANGE`, its error text is the Part I message, and the depth reads back unchanged; an id past the last field answers `BAD_ID`; `wood.domes` answers `WRONG_TYPE`; finishing a null species is fine.
    *Shows:* `staticlib`, `#[unsafe(no_mangle)] extern "C"`, `Box::into_raw` / `from_raw`, ids as `#[repr(transparent)]` newtypes (any `u32` from C is safe to receive, and a `match` decides what it means), `CString` and how long its pointer lives, `&mut` only at the boundary, why a panic can't cross (edition 2024 aborts). A test keeps `FloraField` in step with the core's fields.
    [RPL 15.1](https://doc.rust-lang.org/book/ch15-01-box.html), [RPL 20.1](https://doc.rust-lang.org/book/ch20-01-unsafe-rust.html)
16. **[One generator](src/ch16-one-generator.md).** *Goal:* `flora_gen` is the only way a mesh leaves the library. For now it makes the sunflower; later parts change what grows, not the header.
    *First test:* `flora_gen` on a herb gives the same arrays as `mesh::generate(&resolved)`; every part id is a `FloraPart`; unloading a zeroed mesh is fine.
    *Shows:* a `#[repr(C)]` struct returned by value, as raylib's `GenMeshCube` does; an `owner` pointer that carries the `Box<Mesh>` back to Rust; `[f32; 3]` arrays read as flat floats; `sampler` calling `generate` too.
    [RPL 15.3](https://doc.rust-lang.org/book/ch15-03-drop.html)
17. **[Beginning cbindgen](src/ch17-beginning-cbindgen.md).** *Goal:* `include/flora.h` is generated from `flora-ffi`'s own declarations and committed, and it only grows.
    *First test:* the committed header equals what cbindgen writes now; a changed declaration fails until `FLORA_BLESS=1 cargo test` writes it again.
    *Shows:* `cbindgen.toml`, the `Builder` in a test, opaque types from structs without `repr(C)`, newtypes with associated consts as `typedef` and `#define`, what cbindgen can't see (macro output), and the rules that keep a header forward compatible: signatures never change, ids and struct fields are only appended, names say exactly what they cover.
    [RPL 11.3](https://doc.rust-lang.org/book/ch11-03-test-organization.html)
18. **[A Zig app from a template](src/ch18-a-zig-app-from-a-template.md).** *Goal:* copy zig-rayflecs, rename it, and let `build.zig` run cargo, translate `flora.h` and link the Rust library; a Zig wrapper turns statuses into errors.
    *First test (Zig):* a herb built in Zig reads back the stem length it was given; a refused set comes back as `error.OutOfRange` with its message.
    *Shows:* `addTranslateC`, an `opaque {}` wrapper with `init` / `deinit` and `defer`, error unions over status codes, the native libraries a Rust staticlib needs.
19. **[The plant in raylib and flecs](src/ch19-the-plant-in-raylib-and-flecs.md).** *Goal:* copy the mesh into raylib, spin it with one flecs system, and let the up and down arrows change `form.trunkLen` and grow the mesh again.
    *First test (Zig):* the spin system turns the plant 30° in a second and wraps at 360°.

- *Learn more (placeholder):* [Rustonomicon FFI](https://doc.rust-lang.org/nomicon/ffi.html) · [cbindgen docs](https://github.com/mozilla/cbindgen/blob/master/docs.md) · `repr(C)` structs vs byte buffers · safer_ffi and diplomat · Zig's C interop

## Part IV: Numbers you can trust

20. **[`Vec3` without allocation](src/ch20-vec3-without-allocation.md).** A `Copy` type with operator traits replaces Part II's `[f32; 3]` helpers; `f64` for growth, `f32` only in the mesh.
    [RPL 20.2](https://doc.rust-lang.org/book/ch20-02-advanced-traits.html)
21. **[mulberry32 and `hash_pair`](src/ch21-mulberry32-and-hash-pair.md).** Wrapping integer maths; mulberry as an `Iterator`; known-answer tests.
    [RPL 3.2](https://doc.rust-lang.org/book/ch03-02-data-types.html) (integer overflow), [RPL 13.2](https://doc.rust-lang.org/book/ch13-02-iterators.html)
22. **[One stream per branch](src/ch22-one-stream-per-branch.md).** Keys are paths; new randomness gets its own salted stream [P7]; `random` phyllotaxis gets its own stream.
23. **[Platform maths](src/ch23-platform-maths.md).** `libm` vs std `sin`/`pow`; fixtures written once, read by `cargo test` [P11]

- *Learn more (placeholder):* IEEE 754 and FMA contraction · counter-based RNGs (Salmon 2011) · SIMD

## Part V: Growing the tree (`build`)

**Part goal:** the sunflower's one stem becomes a grown tree; `sampler` and the client draw it through the same `Mesh`.
A species carries a `seed`, so one file is one plant.

24. **[An index arena](src/ch24-an-index-arena.md).** `Vec<Node>` with `NodeId`; a queue that is walked while it grows becomes an index loop under the borrow checker [P3]; siblings lie side by side, so a node's children are a slice.
    [RPL 4.1](https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html), [RPL 8.1](https://doc.rust-lang.org/book/ch08-01-vectors.html)
25. **[The `KIDS` table and Leonardo's rule](src/ch25-the-kids-table-and-leonardos-rule.md).** `side_max`, and the leader kept at `LEAD_MIN` (the rule Part I's advice already warns about)
26. **[World rules](src/ch26-world-rules.md).** The species' `seed` (and `FloraField_SEED` in C); gravity and light at each sub-step; the tangent and normal `Frame`, kept square
27. **[Relative rules](src/ch27-relative-rules.md).** Phyllotaxis as a `match`, jitter, bud death; `fn azimuths(…) -> impl Iterator<Item = f64>`, `impl Trait` in return position. The grown tree becomes the mesh: one swept tube per branch.
    [RPL 6.2](https://doc.rust-lang.org/book/ch06-02-match.html), [RPL 10.2](https://doc.rust-lang.org/book/ch10-02-traits.html)
28. **[Self-pruning stubs](src/ch28-self-pruning-stubs.md).** The salted stub stream
29. **[Strahler order and shoot age](src/ch29-strahler-order-and-shoot-age.md).** One reverse pass over the arena; BFS order doesn't give contiguous subtrees, so no [P13]
30. **[Caps and bounds](src/ch30-caps-and-bounds.md).** `MAX_NODES` sets a `capped` flag, not an `Err`: a tree cut off is still a plant
31. **[Golden trees](src/ch31-golden-trees.md).** `insta` snapshots of pine, white, maple, noisy and fractal [P6]; seed sweeps [P8]

- *Learn more (placeholder):* generational arenas (slotmap) · Horton–Strahler · Leonardo's rule (Eloy 2011) · L-systems and space colonisation

## Part VI: Foliage

**Part goal:** the bare tree gets its needles, leaves and buds. The library places each one as a card (a base
point, a tip point and a width), and the client's shader turns every card to the camera.

32. **[Needle fascicles](src/ch32-needle-fascicles.md).** Bundles at the golden angle round the youngest shoots, one generation a year; a
    function that returns no cards does the job of a flag. One random stream passed on by `&mut`, through closures that only borrow it.
    [RPL 4.2](https://doc.rust-lang.org/book/ch04-02-references-and-borrowing.html), [RPL 13.1](https://doc.rust-lang.org/book/ch13-01-closures.html)
33. **[Leaves and buds](src/ch33-leaves-and-buds.md).** Cards at the tips; `Mesh` carries a list of cards beside its triangles; the `.obj`, which
    can't hold a shader, gets each card as a flat kite that faces the sky.
34. **[An iterator that stops](src/ch34-an-iterator-that-stops.md).** At most 160,000 cards: `take` over a lazy `flat_map` never visits the branches past
    the cap; golden foliage [P6].
    [RPL 13.2](https://doc.rust-lang.org/book/ch13-02-iterators.html)
35. **[Cards across the C ABI](src/ch35-cards-across-the-c-abi.md).** `FloraCard` in 32 bytes, the same layout in Rust, C, Zig and GLSL; `FloraMesh` grows
    at its end; a `const` assertion beside the pointer cast.
    [RPL 20.1](https://doc.rust-lang.org/book/ch20-01-unsafe-rust.html)
36. **[The card shader](src/ch36-the-card-shader.md).** One instance buffer, six corners a card, and a vertex shader that widens every card on the
    screen; P switches between the sunflower and a pine.

- *Learn more (placeholder):* phyllotaxis (Vogel 1979) · alpha-to-coverage · impostors

## Appendices

- A. Index of Rust patterns: bonsai's list, plus where each is used here
- B. Decisions carried over from `start-fractal-growth-lab.md`
- C. Drawing it with raylib: shaders across 330 / ES2 / ES3, LOD by distance
- D. Completing the C interface and the client demo. *Goal:* C can set every field of a species, the bools, the named
  choices and `foliage.kind` too; the client opens a species file when you give it one, and gets a better key menu, with
  sliders for droop and for how much foliage grows.
