# CLAUDE.md

Guidance for Claude Code in this repository.

## What this is

A Rust tree generator (one recursive branch rule + world-space gravity/light + seeded noise), built
chapter by chapter alongside a tutorial book. It will link into `../zig-fatmile` through a C ABI
crate and build to wasm. Hosted at `github.com/dynnamitt/fractal-flora-rs`; `main` is the default branch.

- `../fract-tree-gen` (JS, `github.com/dynnamitt/fractal_flora-js`) is the **reference only**: read it, never edit it from here. Its design log `start-fractal-growth-lab.md` holds decisions that carry over.
- `book/TOC.md` is the plan: every chapter has a goal, one binary and a first test. Part I is fixed; Parts II–VII get adapted once Part I is written.
- Patterns: bonsai-gen-rs's [rust-patterns.md](https://github.com/Webstep/bonsai-gen-rs/blob/main/docs/rust-patterns.md), cited as `[P5]` etc.

## Decided

- Input is JSON through serde + serde_json. Allowed crates so far: serde, serde_json, insta (libm comes in Part II). Ask before adding one.
- Part I grows in **arcs** (table in `book/TOC.md`): each arc owns one module folder (`schema/`, `species/`, `layers/`) and one tool (`flora-schema`, `flora-species`, `flora-resolve`); its chapters extend both instead of adding new tools.
- `draft1/*` tags keep a first draft of ch02–04 and of book chapters 2–3. The book may reuse its review lessons, but never mentions the draft, the reset or any rename.
- Chapters 1–11 use the **seedling schema** (table in `book/TOC.md`); chapter 12 adds the full schema.
- Low-poly contract for meshes: tubes always have 6 rings around. Needles are kept. A hexa/low-poly leaf exists only here, not in the JS.
- The book never frames itself as a port. Checks against the JS reference are repo-only tests, not book material.
- The book explains things through what it has built so far (Part I: the crate's API and the CLI tools), not through a UI it hasn't built yet. A short JS snippet goes side by side with the Rust where the Rust pattern is most alien to a JS developer (ownership, enums and `match`, `Result`/`?`, traits, macros), one or two per chapter at most.

## Style

- Functional and immutable by default: iterator pipelines, `match` and `?` as expressions, `fold`/`try_fold` over a mutable accumulator, const tables over branching code.
- APIs return new values instead of mutating: `fn with(&self, field: &str, v: Value) -> Option<Self>` over `fn set(&mut self, …) -> bool`, from the start, so resolve (ch08) is a real `try_fold`.
- Names are spelled out. Short forms only where Rust or the domain already uses them (`id`, `Vec`); JSON names (`len`, `perTip`) are the species format and keep their spelling. A name says what the thing is: `InputField`, `ConfinedValueType`, not `Field`, `Ty`.
- `/simplify` and the final review check this style and name every imperative spot (loop, `let mut`, `&mut self` API) with its pipeline form.

## Workflow per chapter

1. Read the chapter's entry in `book/TOC.md`.
2. Write its first test, red: `crates/flora-core/tests/chNN.rs` runs the arc's tool through `env!("CARGO_BIN_EXE_<bin>")`.
3. Implement until green; the arc's tool lives in `crates/flora-core/src/bin/<tool>.rs` and grows a subcommand or flag.
4. Run `/simplify` on the chapter's code, then commit as `simplify(chNN): <what changed>`. Commit it even if nothing changed, with `--allow-empty`, so the gate below sees it.
5. After the PR is merged, tag and push (`git tag -a <tag> <commit> -m …`, then `git push origin --tags`): `chNN-impl` (the last commit before simplify), `chNN-simplify`, `chNN-review` (the review-fix commit, if any), and `chNN` (the merge commit on `main`). The book links these tags, never bare SHAs.
6. Run `/book-writer NN`: an author subagent writes the chapter, then a fresh editor subagent tightens it. It refuses a chapter that has no `simplify(chNN)` commit or no `chNN` tag. `/book-writer NN --edit` runs the editor alone on an existing chapter.

## Commands

```sh
cargo test                          # everything
cargo test -p flora-core --test ch05  # one chapter's tests
```

Binaries are `fn run(args) -> Result<String, (u8, String)>` ending in `cli::finish`; every arc adds its tool to `cli::TOOLS` once.
