# Growing Trees in Rust: porting Fractal Growth Lab

*A course for readers who have finished [The Rust Programming Language](https://doc.rust-lang.org/book/) (RPL).*

A side task of `fractal-flora-rs`: this book follows the port of the Fractal Growth Lab core
(`../fract-tree-gen/src/core/`, JS, kept as the reference) to Rust. The crate links into
`../zig-fatmile` through a C ABI and also builds to wasm. The wasm build sits beside the JS lab
and does not replace it.

`[P5]` = pattern 5 in bonsai-gen-rs's [rust-patterns.md](https://github.com/Webstep/bonsai-gen-rs/blob/main/docs/rust-patterns.md).
*JS:* = the reference code a chapter ports.
**Learn more** entries are placeholders, written last.

---

## Front matter

- Preface: why port a 400-line JS core, and what "the same tree" means (seed-7 counts exact, bounds within a tolerance)
- How each chapter works: JS reference → Rust → test → the RPL chapter to reread
- Phrasebook, JS → Rust: `Math.imul` → `wrapping_mul`, `>>>0` → `u32`, `Object.assign` → struct update, labelled blocks, closures that hold state → `Iterator`

## Part I: The input (the species spec, parsed)

1. **The reference and the promise.** Reading `schema.js` and the golden signatures. *JS:* `src/core/schema.js`
2. **A workspace for a tree.** `flora-core`, `flora-ffi`, later `flora-wasm`; the named-const block; which crates are allowed.
   [RPL 7.2](https://doc.rust-lang.org/book/ch07-02-defining-modules-to-control-scope-and-privacy.html), [RPL 14.3](https://doc.rust-lang.org/book/ch14-03-cargo-workspaces.html)
3. **Field kinds as types.** int / num / enum / bool; `Phyllo`, `Taper` and the bark kinds through `kebab_enum!` [P1].
   [RPL 6.1](https://doc.rust-lang.org/book/ch06-01-defining-an-enum.html), [RPL 3.2](https://doc.rust-lang.org/book/ch03-02-data-types.html)
4. **One field list.** A `schema!` macro gives each field its hard range, default, tier and label, written once [P15]. *JS:* `F(type,hard,def,tier,label)`.
   [RPL 20.5](https://doc.rust-lang.org/book/ch20-05-macros.html)
5. **Variants: bark and foliage.** `Foliage::Needles(NeedleF)`, `Mixed(NeedleF, LeafF)`: once resolved, a field of the wrong kind can't be represented.
   [RPL 6.2](https://doc.rust-lang.org/book/ch06-02-match.html), [RPL 19](https://doc.rust-lang.org/book/ch19-00-patterns.html)
6. **Sparse specs.** `Option` on every field; the JSON boundary; unknown keys rejected with the JS messages ("only exists for foliage kind needles"). *Open: hand-written parser or serde + `deny_unknown_fields`.*
   [RPL 5.1](https://doc.rust-lang.org/book/ch05-01-defining-structs.html)
7. **Parse, don't validate.** Hard ranges checked once, at the boundary [P5].
   [RPL 9.2](https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html), [RPL 9.3](https://doc.rust-lang.org/book/ch09-03-to-panic-or-not-to-panic.html) (the `Guess` type)
8. **Layers and provenance.** core → class → species → you as a fold; a `Layer` enum records who set each value; switching kind halfway.
   [RPL 13.2](https://doc.rust-lang.org/book/ch13-02-iterators.html)
9. **Classes and advice.** Natural ranges, warnings and alien traits as tables of `fn` pointers [P16]; `CLASSES` as const presets [P2]
10. **The species library.** `const` species with `..BASE` [P2]; `SpeciesId` as a newtype, because ids are persistent [P4]
11. **`toEngine`, the only adapter.** `impl From<&Resolved> for Engine`.
    [RPL 10.2](https://doc.rust-lang.org/book/ch10-02-traits.html)
12. **Back to sparse.** `sparse(resolve(s)) == s` checked over every species and many seeds [P8].
    [RPL 11.3](https://doc.rust-lang.org/book/ch11-03-test-organization.html)

- *Learn more (placeholder):* serde internals and zero-copy parsing · declarative vs procedural macros · typestate builders

## Part II: Numbers you can trust

13. **`Vec3` without allocation.** A `Copy` type with operator traits; `f64` like JS, not glam's `f32`.
    [RPL 20.2](https://doc.rust-lang.org/book/ch20-02-advanced-traits.html)
14. **mulberry32 and `hk`.** Wrapping integer maths; mulberry as an `Iterator`; known-answer tests against values dumped from JS.
    [RPL 3.2](https://doc.rust-lang.org/book/ch03-02-data-types.html) (integer overflow), [RPL 13.2](https://doc.rust-lang.org/book/ch13-02-iterators.html)
15. **One stream per branch.** Keys are paths; new randomness gets its own salted stream [P7]
16. **Platform maths.** `libm` vs std `sin`/`pow`; a parity harness where Node writes fixtures and `cargo test` reads them [P11]

- *Learn more (placeholder):* IEEE 754 and FMA contraction · counter-based RNGs (Salmon 2011) · SIMD

## Part III: Growing the tree (`build`)

17. **An index arena.** `Vec<Node>` with `NodeId`; the JS loop walks `Q` while pushing to it, and the borrow checker makes that an index loop [P3].
    [RPL 4.1](https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html), [RPL 8.1](https://doc.rust-lang.org/book/ch08-01-vectors.html)
18. **The `KIDS` table and Leonardo's rule.** `sideMax`, and the leader kept at `LEAD_MIN`
19. **World rules.** Gravity and light at each sub-step; the `T`/`N` frame with `reorth`
20. **Relative rules.** Phyllotaxis as a `match`, jitter, bud death.
    [RPL 6.2](https://doc.rust-lang.org/book/ch06-02-match.html)
21. **Self-pruning stubs.** The salted stub stream
22. **Strahler order and shoot age.** One reverse pass over the arena; BFS order doesn't give contiguous subtrees, so no [P13]
23. **Caps and bounds.** `MAXN`: a `capped` flag or a `Result`?
24. **Golden trees.** `insta` snapshots of pine, white, maple, noisy and fractal [P6]; seed sweeps [P8]

- *Learn more (placeholder):* generational arenas (slotmap) · Horton–Strahler · Leonardo's rule (Eloy 2011) · L-systems and space colonisation

## Part IV: Foliage

25. **Needle fascicles.** Golden-angle spirals and needle years; JS `break needles` becomes a labelled block break.
    [RPL 3.5](https://doc.rust-lang.org/book/ch03-05-control-flow.html)
26. **Leaves, buds and colour modes**
27. **The hexa leaf (new).** A low-poly leaf that exists only in Rust: no JS reference, so its goldens are its own; wiring a new kind into `CLASSES`
28. **`MAXF` and iterators that stop.** `take`, and `scan` with `?` [P14]

- *Learn more (placeholder):* phyllotaxis (Vogel 1979) · alpha-to-coverage · impostors

## Part V: Meshes for a game (the low-poly contract)

29. **Six rings, always.** Hexagonal tubes, continuous taper, no seam, domes
30. **Needles as geometry.** Cards → triangles, or kept as instance data for close-ups
31. **Near and far.** Far mesh: segments dropped by Strahler order, foliage as hexa clumps. Near mesh: everything
32. **Foliage states and clearance.** Tagging foliage so fatmile's shovel can strip it; bounds per height band (fatmile issue #1)

- *Learn more (placeholder):* meshoptimizer simplification · octahedral impostors · vertex-cache order

## Part VI: Crossing into Zig (`flora-ffi`)

33. **A thin crate.** `staticlib`, `#[unsafe(no_mangle)] extern "C"`, apicult-ffi's rule 1 (no geometry in the wrapper).
    [RPL 20.1](https://doc.rust-lang.org/book/ch20-01-unsafe-rust.html)
34. **One buffer, one free.** A versioned little-endian format with magic and an FNV hash, like `HXCK`; `Box<[u8]>` `into_raw` / `from_raw`.
    [RPL 15.1](https://doc.rust-lang.org/book/ch15-01-box.html)
35. **No panics across the border.** `panic = "abort"`, status codes, error text
36. **The Zig side.** `build.zig` runs cargo; the buffer is read in place; a test fixture; then `wasm32-emscripten`

- *Learn more (placeholder):* [Rustonomicon FFI](https://doc.rust-lang.org/nomicon/ffi.html) · cbindgen · `repr(C)` structs vs byte buffers · Zig's C interop

## Part VII: The wasm lab (beside the JS, not replacing it)

37. **`wasm-bindgen` or raw exports.** The trade-offs.
    [RPL 14.2](https://doc.rust-lang.org/book/ch14-02-publishing-to-crates-io.html)
38. **A parity view.** The same seed grown by both cores, side by side

- *Learn more (placeholder):* the wasm component model · wgpu / WebGPU

## Appendices

- A. Index of Rust patterns: bonsai's list, plus where each is used here
- B. Decisions carried over from `start-fractal-growth-lab.md`
- C. Drawing it in fatmile with raylib: instancing, shaders across 330 / ES2 / ES3, LOD by distance
