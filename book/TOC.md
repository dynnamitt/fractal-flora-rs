# Growing Trees in Rust

*A course for readers who have finished [The Rust Programming Language](https://doc.rust-lang.org/book/) (RPL).*

A side task of `fractal-flora-rs`: this book builds a tree generator as a Rust library with small
command-line tools around it. The library links into `../zig-fatmile` through a C ABI and also
builds to wasm, beside an existing JavaScript lab of the same generator. Now and then a chapter
shows a few lines of that JavaScript next to the Rust, where the contrast teaches something.

`[P5]` = pattern 5 in bonsai-gen-rs's [rust-patterns.md](https://github.com/Webstep/bonsai-gen-rs/blob/main/docs/rust-patterns.md).
*JS:* = a JavaScript snippet side by side with the Rust, where the Rust pattern is most alien to a JS developer.
**Learn more** entries are placeholders, written last.

---

## Front matter

- Preface: what grows, and what "the same tree" means (one seed, one tree: seed-7 counts exact, bounds within a tolerance)
- How each chapter works: a failing test → one small binary → simplify → review lessons → the RPL chapter to reread
- Phrasebook, JS → Rust: `Math.imul` → `wrapping_mul`, `>>>0` → `u32`, `Object.assign` → struct update, labelled blocks, closures that hold state → `Iterator`

## Part I: The input (a species, described and checked)

**Part goal:** a species written by hand as JSON goes in; checked, layered engine parameters come out.
Part I grows in arcs. Each arc grows one library module and one tool: a chapter adds to both, it
doesn't start a new one. Every chapter starts with a failing test that runs the arc's tool
(`env!("CARGO_BIN_EXE_…")`). Book samples show types, traits and one call; the implementation stays in `src/`.

**The seedling schema.** Chapters 1–11 use a small schema that still has every shape the full one has:

| module | fields |
|---|---|
| form | `depth` int 1–12 (8) · `kids` int 2–8 (2) · `phyllo` enum planar/golden/decussate/random (golden) · `angle` num 0–120° (55) |
| world | `gravity` num −0.5–1.5 (0.9) · `light` num −1–1.5 (0.7) |
| wood | `domes` bool (false) |
| foliage (variant) | `needles`: `years` int 1–5 (3), `len` num 0.5–8 cm (3.2) · `leaves`: `perTip` int 0–16 (7), `size` num 0.3–5 cm (2.2) · `none` |

Classes: conifer, broadleaf (natural), experimental. Species: pine, maple, seeker (alien).

| arc | chapters | module | tool |
|---|---|---|---|
| | 1 | `cli` | `flora` |
| The schema | 2–4 | `schema/` | `flora-schema` |
| A species | 5–7 | `species/` | `flora-species` |
| Layers | 8–10 | `layers/` | `flora-resolve` |
| Out to the engine | 11 | `engine` | `flora-engine` |

1. **A workspace for a tree.** *Goal:* a workspace, an allowed-crates list (serde, serde_json, insta), a named-const block, and a way to test binaries.
   Bin `flora --version` / `--help` lists the tools built so far. *First test:* `--version` prints `flora 0.1.0`; `--help` lists every tool.
   [RPL 7.2](https://doc.rust-lang.org/book/ch07-02-defining-modules-to-control-scope-and-privacy.html), [RPL 11.3](https://doc.rust-lang.org/book/ch11-03-test-organization.html), [RPL 14.3](https://doc.rust-lang.org/book/ch14-03-cargo-workspaces.html)
2. **The schema 1: a vocabulary of choices.** *Goal:* every named choice is an enum whose names parse and print the same way.
   Bin `flora-schema kinds` lists every choice; `flora-schema kinds phyllo spiral` → an error listing the allowed names. *First test:* every value in `ALL` round-trips; `spiral` is refused.
   *Shows:* `trait Named: Copy + Eq + Debug { const WHAT; const ALL: &'static [Self]; const NAMES; fn as_str(self) -> &'static str; }`, `kebab_enum!` [P1] (which also writes `FromStr` and `Display`), a pure `run` and one exit path.
   [RPL 6.1](https://doc.rust-lang.org/book/ch06-01-defining-an-enum.html), [RPL 3.2](https://doc.rust-lang.org/book/ch03-02-data-types.html)
3. **The schema 2: say it once.** *Goal:* each field is declared once, with what it allows, its default, tier, label and unit; everything else is made from that line.
   `flora-schema fields form` prints one row per field: type, range, default, tier and label. *First test:* `depth` reads `int 1–12 def 8`.
   *Shows:* `struct InputField { allowed: ConfinedValueType, default: Value, … }`, `trait Module { const NAME: &str; fn fields() -> &'static [InputField]; fn with(&self, …) -> Option<Self>; }`, the `schema!` macro [P15].
   [RPL 20.5](https://doc.rust-lang.org/book/ch20-05-macros.html)
4. **The schema 3: fields that depend on a kind.** *Goal:* foliage carries only the fields of its kind; a value can't hold the wrong ones.
   `flora-schema fields foliage leaves --field years` → "only exists for foliage kind needles". *First test:* that message.
   *Shows:* `enum Foliage { Needles(Needle), Leaves(Leaf), None }`, `trait Variant { type Kind: Named; fn kind(&self) -> Self::Kind; }`.
   [RPL 6.2](https://doc.rust-lang.org/book/ch06-02-match.html), [RPL 19](https://doc.rust-lang.org/book/ch19-00-patterns.html)
5. **A species 1: sparse specs.** *Goal:* read JSON that names only what differs; unknown keys are refused with a useful message.
   Bin `flora-species parse spec.json` echoes normalized JSON or the errors. *First test:* `{"form":{"dept":3}}` → `form.dept is not a field.`
   *Shows:* why the sparse shape is a flat bag of `Option`s (`kind` may come from below), `#[serde(deny_unknown_fields)]`.
   [RPL 5.1](https://doc.rust-lang.org/book/ch05-01-defining-structs.html)
6. **A species 2: parse, don't validate.** *Goal:* type and hard-range checks happen once and report every error, not just the first.
   `flora-species check spec.json` exits 0, or prints the errors and exits 1. *First test:* two bad fields give two errors.
   *Shows:* `fn check(&SparseSpec) -> Result<Checked, Vec<SpecError>>`; collecting all errors vs stopping at the first [P5].
   [RPL 9.2](https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html), [RPL 9.3](https://doc.rust-lang.org/book/ch09-03-to-panic-or-not-to-panic.html)
7. **A species 3: the library.** *Goal:* named presets ship inside the binary, with ids that never change, and an id works wherever a file does.
   `flora-species list` lists them; `show pine` prints its JSON; `check pine` works. *First test:* `show pine` parses back to the same spec.
   *Shows:* species as JSON compiled in with `include_str!`, the `SpeciesId` newtype [P4].
8. **Layers 1: layers and provenance.** *Goal:* core → class → species → you, each value remembering who set it.
   Bin `flora-resolve pine --user edits.json` prints `form.depth = 8 (core)`. *First test:* a user edit wins and says `(you)`.
   *Shows:* `enum Layer`, resolving as a `try_fold` over `[(Layer, &SparseSpec)]`.
   [RPL 13.2](https://doc.rust-lang.org/book/ch13-02-iterators.html)
9. **Layers 2: classes and advice.** *Goal:* classes add defaults and natural ranges; leaving them is advice, never an error.
   `flora-resolve seeker --advice` prints warnings and alien traits, always exits 0. *First test:* seeker is alien on `light`.
   *Shows:* `type Rule = fn(&Resolved, &Class) -> Vec<Advice>`, `const RULES: &[Rule]` [P16], const classes [P2].
10. **Layers 3: back to sparse.** *Goal:* store only what differs: the inverse of resolving.
    `flora-resolve pine --user edits.json --sparse` prints the smallest spec that resolves the same. *First test:* the round trip holds with every field at its min, max and default [P8].
11. **Out to the engine.** *Goal:* one place turns a resolved species into flat engine parameters, and `prepare(spec, user, seed) -> Result<Engine, Errors>` is the part's API.
    Bin `flora-engine pine --seed 7` prints them: the exact input of Part III. *First test:* `domes` and the foliage kind arrive flat.
    *Shows:* `Engine::new(&Resolved, Seed)` vs `impl From`, and why there is only one adapter.
    [RPL 10.2](https://doc.rust-lang.org/book/ch10-02-traits.html)
12. **The full schema** *(placeholder, written last).* The verbose part: all modules and fields (noise, bark with 7 kinds, taper, the rest of form),
    a `mixed` foliage kind whose fields are a union, every class and species, a rule across two fields (`radSide` vs `kids`),
    and the info message when a layer switches kind. The payoff: most of it is new declarations, not new code.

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
