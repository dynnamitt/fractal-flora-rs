# CLAUDE.md

Guidance for Claude Code in this repository.

## What this is

A Rust plant generator: a species described in JSON goes in, a low-poly mesh comes out. Built alongside
a tutorial book. Hosted at `github.com/dynnamitt/fractal-flora-rs`; `main` is the default branch,
`next-v2` carries the v2 restart until it merges.

- `crates/flora-core`: the library (`species/`, `mesh/`) and the one binary, `sampler`.
- `crates/flora-ffi`: a thin `staticlib` that hands a mesh across the C ABI.
- `client/`: a Zig app (raylib + flecs) copied from the template [zig-rayflecs](https://github.com/dynnamitt/zig-rayflecs); it draws the mesh straight from `flora-ffi`.
- [fractal_flora-js](https://github.com/dynnamitt/fractal_flora-js) is the **reference only**: read it, never edit it from here. `src/core/schema.js` is the source for every field, range, default, class and message; its design log `start-fractal-growth-lab.md` holds decisions that carry over.
- `docs/superpowers/plans/2026-12-15-next-v2-sampler-sunflower-client.md` is the current code plan. Older plans in that folder (ch01–ch12, part-1-index) belong to v1 and are superseded.
- `book/TOC.md` is the book plan: Parts I–III follow the code plan; Parts IV–VI get adapted once Part III is written.
- Patterns: bonsai-gen-rs's [rust-patterns.md](https://github.com/Webstep/bonsai-gen-rs/blob/main/docs/rust-patterns.md), cited as `[P5]` etc.

## Decided

- The only CLI is `cargo run --bin sampler -- species.json`. No other binaries, subcommands or flags. It prints the resolved species on stdout, advice on stderr, writes `species.obj` beside the input, and never overwrites its input.
- Input is JSON through serde + serde_json, in the JS schema minus what the mesh doesn't need: modules form, world, noise, wood and the foliage variant, with hard ranges, defaults, classes and natural ranges. `name`, `bark`, `lineage`, `view` and `bred` are read and silently dropped, so JS species still load; any other unknown key is refused. Labels, tiers, units and steps are UI metadata and are not copied.
- Errors: serde's shape errors keep their line and column; our range checks report every bad field at once. Messages are full sentences ending in `.`; ranges use an en dash (`1–12`).
- Allowed crates: serde, serde_json, insta (libm comes with Part IV). Ask before adding one.
- Low-poly contract: every tube and ball has 6 segments around; needles are kept. Part II's mesh has no leaves: leaves become cards that the client's shader turns toward the camera, as the JS draws them (which part, what the `.obj` carries for a leaf, and the `flora-ffi` ABI for cards are still open). Meshes are `f32`, Y up, centimetres, counter-clockwise front faces. No colours in the mesh: every vertex carries a part id (`Part`), the OBJ groups faces by part (`g stem`), and the client picks the colours.
- `flora-ffi` holds no geometry and no validation: one `#[repr(C)]` struct out, one free back.
- The client is native only until `flora-ffi` builds to wasm. It takes the mesh from the library, never from an `.obj`.
- The book never frames itself as a port, and never mentions v1, the reset, the `draft1/*` or `draft2/*` tags or any rename. Checks against the JS reference are repo-only tests (`tests/js_species.rs`), not book material.
- The book explains things through what it has built so far: the library's API, `sampler`, and from Part III the client. A short JS snippet goes side by side with the Rust where the Rust pattern is most alien to a JS developer (ownership, enums and `match`, `Result`/`?`, traits, macros), one or two per chapter at most.

## Style

- Functional and immutable by default: iterator pipelines, `match` and `?` as expressions, `fold`/`try_fold` over a mutable accumulator, const tables over branching code.
- APIs return new values instead of mutating: `fn with(&self, sparse: &SparseForm) -> Result<Form, Vec<String>>` over `fn set(&mut self, …)`, so resolving the layers is a real `try_fold`.
- Names are spelled out. Short forms only where Rust or the domain already uses them (`id`, `Vec`); JSON names (`lenSide`, `perTip`) are the species format and keep their spelling. A name says what the thing is: `SparseForm`, `FoliageKind`, not `Partial`, `Kind`.
- `/simplify` and the final review check this style and name every imperative spot (loop, `let mut`, `&mut self` API) with its pipeline form.

## Workflow

1. Work the current plan task by task: failing test, implement until green, commit.
2. At the end of each part run `/simplify` on that part's diff and commit `simplify(<scope>): <what changed>` (scopes `input`, `mesh`, `client`), with `--allow-empty` if nothing changed.
3. One fresh whole-branch review before the PR; fixes start with a red test.
4. After a part's PR merges, tag and push (`git tag -a <tag> <commit> -m …`, then `git push origin <tags>`): `partN-impl` (the last commit before simplify), `partN-simplify`, `partN-review` (the review-fix commit, if any), `partN` (the merge commit), and `chNN` at the merge commit for every chapter of the part. The book links these tags, never bare SHAs.
5. `/book-writer NN` then writes a chapter: an author subagent, then a fresh editor. It refuses a chapter whose `chNN`, `partN-impl` or `partN-simplify` tag is missing.

## Commands

```sh
cargo test                                         # everything in Rust
cargo test -p flora-core --test sampler            # the sampler's end-to-end tests
cargo run --bin sampler -- examples/sunflower.json # resolved JSON + examples/sunflower.obj
cd client && zig build test                        # Zig tests (runs cargo for flora-ffi first)
cd client && zig build run                         # the window
```
