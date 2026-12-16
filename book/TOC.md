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

1. **A workspace and one binary.** *Goal:* a workspace, an allowed-crates list (serde, serde_json, insta), a named-const block, and a binary you can test.
   *First test:* `sampler` with no argument exits 2 with `usage: sampler <species.json>`.
   *Shows:* `fn main() -> ExitCode`, one exit path, `env!("CARGO_BIN_EXE_sampler")`.
   [RPL 7.2](https://doc.rust-lang.org/book/ch07-02-defining-modules-to-control-scope-and-privacy.html), [RPL 11.3](https://doc.rust-lang.org/book/ch11-03-test-organization.html), [RPL 14.3](https://doc.rust-lang.org/book/ch14-03-cargo-workspaces.html)
2. **Named choices.** *Goal:* every choice (`Phyllo`, `Taper`, `FoliageKind`, `Class`) is an enum that serde reads and writes by name.
   *First test:* `"spiral"` is refused with `unknown variant `spiral`, expected one of …`.
   *Shows:* `#[derive(Deserialize, Serialize)]`, `#[serde(rename_all = "lowercase")]`, what derive writes for you.
   [RPL 6.1](https://doc.rust-lang.org/book/ch06-01-defining-an-enum.html), [RPL 20.5](https://doc.rust-lang.org/book/ch20-05-macros.html) (derive)
3. **Say each field once.** *Goal:* one line per field (Rust name, JSON name, type, default, hard range) makes both the resolved struct and its sparse twin.
   *First test:* `Form::default()` has depth 8, kids 2, golden phyllo, angle 55.
   *Shows:* `Form` vs `SparseForm` (all `Option`), the `fields!` macro [P15], `#[serde(rename = "lenSide")]` and `deny_unknown_fields`.
   [RPL 5.1](https://doc.rust-lang.org/book/ch05-01-defining-structs.html), [RPL 20.5](https://doc.rust-lang.org/book/ch20-05-macros.html)
4. **Every error at once.** *Goal:* hard-range checks report every bad field, not just the first.
   *First test:* `{"depth":14,"angle":-1}` gives two lines, `form.depth = 14 is outside the hard range 1–12.` first.
   *Shows:* `fn with(&self, &SparseForm) -> Result<Form, Vec<String>>`; collecting errors vs `?` stopping at the first [P5].
   [RPL 9.2](https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html), [RPL 9.3](https://doc.rust-lang.org/book/ch09-03-to-panic-or-not-to-panic.html)
5. **A species file.** *Goal:* parse the whole file; a shape mistake says where it is; range mistakes from every module come together.
   *First test:* `"dept"` on line 2 → `unknown field `dept` … line 2`.
   *Shows:* `SparseSpec` (keys it reads and drops as `IgnoredAny`), `enum SpecError { Json, Invalid }` with `Display`, parse (serde, stops at the first) vs validate (ours, collects all).
   [RPL 9.2](https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html)
6. **Fields that depend on a kind.** *Goal:* foliage carries only the fields of its kind; a field of another kind gets a message that names its home.
   *First test:* leaves with `years` → `foliage.years only exists for foliage kind needles or mixed, and this one is leaves.`
   *Shows:* `enum Foliage { Needles(Needles), Leaves(Leaves), Mixed { … }, None }`, `#[serde(tag = "kind")]`, why the sparse foliage keeps a `Map` until the kind is known.
   [RPL 6.2](https://doc.rust-lang.org/book/ch06-02-match.html), [RPL 19](https://doc.rust-lang.org/book/ch19-00-patterns.html)
7. **Layers.** *Goal:* core → class → species, each layer only saying what differs.
   *First test:* a herb with no fields of its own has domes and 3 leaves per tip; switching foliage to needles drops them.
   *Shows:* class defaults as JSON read by the same parser, resolving as a `try_fold` over the layers.
   [RPL 13.2](https://doc.rust-lang.org/book/ch13-02-iterators.html)
8. **Advice.** *Goal:* natural ranges warn, traits no natural class has are alien, and one rule reads two fields at once.
   *First test:* seeker is alien on `form.curl` and `world.light`.
   *Shows:* `ClassRules` as const data [P2], `advise(&Resolved) -> Advice`, the side-ratio cap from Leonardo's rule.
9. **The sampler.** *Goal:* `sampler species.json` prints the resolved species on stdout, advice on stderr, and exits 0, 1 or 2.
   *First test:* the sunflower resolves with no advice; two bad fields give two lines and exit 1.
   *Shows:* stdout for data, stderr for people; `serde_json::to_string_pretty`.

- *Learn more (placeholder):* serde internals and zero-copy parsing · declarative vs procedural macros · error crates (thiserror, miette) and why not yet

## Part II: A first mesh (the sunflower)

**Part goal:** `sampler` also writes `species.obj`: a low-poly sunflower made from the species
(stem, head, leaves), before any growth exists. Every tube has six sides; leaves are hexagons.

10. **A mesh is a few arrays.** *Goal:* positions, normals, a part id per vertex and triangle indices, joined without copying the logic twice. Colour is the viewer's choice, by part.
    *First test:* two meshes joined: the second one's indices are offset by the first one's vertex count.
    *Shows:* `struct Mesh`, `Mesh::concat` as a `fold`, `enum Part` (every shape takes the part it makes), `flipped(self) -> Mesh`, `[f32; 3]` helpers.
    [RPL 8.1](https://doc.rust-lang.org/book/ch08-01-vectors.html), [RPL 13.2](https://doc.rust-lang.org/book/ch13-02-iterators.html)
11. **Six sides.** *Goal:* a tube with six sides, normals pointing out, triangles wound counter-clockwise.
    *First test:* 12 vertices, 12 triangles, every face looks away from the axis.
12. **A low-poly ball.** *Goal:* the head: six around, four bands, no triangle without area.
    *First test:* every vertex sits on the sphere; every face points outward.
13. **The hexa leaf.** *Goal:* a six-sided leaf, seen from both sides.
    *First test:* 14 vertices, 12 triangles, the back's normals are the front's reversed.
14. **Leaves around a stem.** *Goal:* place leaves by phyllotaxis (planar, golden, decussate) and tilt them by the fork angle.
    *First test:* decussate turns 0°, 180°, 90°, 270°.
    *Shows:* `fn azimuths(Phyllo) -> impl Iterator<Item = f32>`, `impl Trait` in return position, `sunflower(&Resolved) -> Mesh`.
    [RPL 10.2](https://doc.rust-lang.org/book/ch10-02-traits.html), [RPL 13.2](https://doc.rust-lang.org/book/ch13-02-iterators.html)
15. **Out to a file.** *Goal:* `.obj` text beside the input, never over it.
    *First test:* one triangle writes exactly six known lines; an input named `plant.obj` is refused and left untouched.
    *Shows:* `to_obj(&Mesh) -> String`, `Path::with_extension`, `insta` snapshots for a whole mesh [P6].

- *Learn more (placeholder):* winding order and backface culling · glTF vs OBJ · meshoptimizer

## Part III: A client (the mesh in a window)

**Part goal:** a Zig app made from the zig-rayflecs template (raylib to draw, flecs for state)
asks the library for the sunflower and draws it, with no `.obj` in between.

16. **A thin crate for the C ABI.** *Goal:* `flora-ffi` hands one mesh across with one struct and one free; no geometry in the wrapper.
    *First test:* `{}` comes back as an error string, not a crash; freeing null is fine.
    *Shows:* `staticlib`, `#[repr(C)]`, `#[unsafe(no_mangle)] extern "C"`, `Box::into_raw` / `from_raw`, why a panic can't cross (edition 2024 aborts).
    [RPL 15.1](https://doc.rust-lang.org/book/ch15-01-box.html), [RPL 20.1](https://doc.rust-lang.org/book/ch20-01-unsafe-rust.html)
17. **A Zig app from a template.** *Goal:* copy zig-rayflecs, rename it, and let `build.zig` run cargo and link the Rust library.
    *First test (Zig):* the sunflower crosses the ABI with no error and whole triangles.
    *Shows:* `extern struct` mirroring `#[repr(C)]`, `addSystemCommand`, the native libraries a Rust staticlib needs.
18. **The mesh in raylib, the plant in flecs.** *Goal:* copy the mesh into raylib, spin it with one flecs system.
    *First test (Zig):* the spin system turns the plant 30° in a second and wraps at 360°.

- *Learn more (placeholder):* [Rustonomicon FFI](https://doc.rust-lang.org/nomicon/ffi.html) · cbindgen · `repr(C)` structs vs byte buffers · Zig's C interop

## Part IV: Numbers you can trust

19. **`Vec3` without allocation.** A `Copy` type with operator traits replaces Part II's `[f32; 3]` helpers; `f64` for growth, `f32` only in the mesh.
    [RPL 20.2](https://doc.rust-lang.org/book/ch20-02-advanced-traits.html)
20. **mulberry32 and `hk`.** Wrapping integer maths; mulberry as an `Iterator`; known-answer tests.
    [RPL 3.2](https://doc.rust-lang.org/book/ch03-02-data-types.html) (integer overflow), [RPL 13.2](https://doc.rust-lang.org/book/ch13-02-iterators.html)
21. **One stream per branch.** Keys are paths; new randomness gets its own salted stream [P7]; `random` phyllotaxis stops borrowing the golden angle.
22. **Platform maths.** `libm` vs std `sin`/`pow`; fixtures written once, read by `cargo test` [P11]

- *Learn more (placeholder):* IEEE 754 and FMA contraction · counter-based RNGs (Salmon 2011) · SIMD

## Part V: Growing the tree (`build`)

**Part goal:** the sunflower's one stem becomes a grown tree; `sampler` and the client draw it through the same `Mesh`.

23. **An index arena.** `Vec<Node>` with `NodeId`; a queue that is walked while it grows becomes an index loop under the borrow checker [P3].
    [RPL 4.1](https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html), [RPL 8.1](https://doc.rust-lang.org/book/ch08-01-vectors.html)
24. **The `KIDS` table and Leonardo's rule.** `side_max`, and the leader kept at `LEAD_MIN` (the rule Part I's advice already warns about)
25. **World rules.** Gravity and light at each sub-step; the `T`/`N` frame with `reorth`
26. **Relative rules.** Phyllotaxis as a `match`, jitter, bud death.
    [RPL 6.2](https://doc.rust-lang.org/book/ch06-02-match.html)
27. **Self-pruning stubs.** The salted stub stream
28. **Strahler order and shoot age.** One reverse pass over the arena; BFS order doesn't give contiguous subtrees, so no [P13]
29. **Caps and bounds.** `MAXN`: a `capped` flag or a `Result`?
30. **Golden trees.** `insta` snapshots of pine, white, maple, noisy and fractal [P6]; seed sweeps [P8]

- *Learn more (placeholder):* generational arenas (slotmap) · Horton–Strahler · Leonardo's rule (Eloy 2011) · L-systems and space colonisation

## Part VI: Foliage

31. **Needle fascicles.** Golden-angle spirals and needle years; a labelled block break where a loop would need a flag.
    [RPL 3.5](https://doc.rust-lang.org/book/ch03-05-control-flow.html)
32. **Leaves, buds and colour modes.** Part II's hexa leaf moves from the stem to the tips.
33. **`MAXF` and iterators that stop.** `take`, and `scan` with `?` [P14]

- *Learn more (placeholder):* phyllotaxis (Vogel 1979) · alpha-to-coverage · impostors

## Appendices

- A. Index of Rust patterns: bonsai's list, plus where each is used here
- B. Decisions carried over from `start-fractal-growth-lab.md`
- C. Drawing it with raylib: instancing, shaders across 330 / ES2 / ES3, LOD by distance
