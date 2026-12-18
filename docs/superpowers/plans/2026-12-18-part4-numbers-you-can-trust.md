# Part IV: numbers you can trust — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** the maths that Part V's growth stands on, each piece pinned by tests: a `Copy` vector type,
a seeded random stream with known answers, one stream per branch keyed by its path, and maths
functions that give the same bits on every platform. `sampler` and the client still grow the
sunflower; nothing a user sees changes, except that the mesh is now computed in `f64`.

**Architecture:** a new module `crates/flora-core/src/maths/`: `vector.rs` (ch20), `random.rs` (ch21),
`streams.rs` (ch22), `portable.rs` (ch23). `mesh/` uses `Vec3` and still stores `f32`.

**Spec:** `book/TOC.md` Part IV (ch20–23); `src/core/math.js` and `src/core/tree.js` in
[fractal_flora-js](https://github.com/dynnamitt/fractal_flora-js) for `mulberry`, `hk` and the stream
salts; bonsai-gen-rs patterns [P7] (a stream per node) and [P11] (deterministic output).

## Global Constraints

- Branch `pIV-code`, cut from `next-v2`. One commit per chapter, `maths(chNN): …`, then
  `simplify(maths): …`, then the whole-branch review's `review: …`. One PR into `next-v2`.
- Crates: `libm` joins in ch23 (CLAUDE.md allows it from Part IV). No others.
- `f64` for everything computed; `f32` only where a value is stored in a `Mesh`.
- The FFI header doesn't change in this part (no `flora_gen` change, no seed yet).
- Every commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`;
  `cd client && zig build test` before the PR.

## Decisions

- Function names are spelled out: the JS `hk` is `hash_pair`, its child-key use is `BranchKey::child`.
- Bits match the JS reference: `Mulberry32` and `hash_pair` give the JS outputs for the same `u32`
  input (known answers below, from running `math.js`). The salts are the JS ones (`0x5eed` root,
  `0x51ed27` world, `0x2c1b3c6d` kids, `0x5ab1e` stub, `0x3d1e5a` foliage), plus a new phyllotaxis
  salt: TOC ch22 gives `random` phyllotaxis its own stream.
- Children are numbered from 0 in Rust; `BranchKey::child(index)` hashes `index + 1`, as the JS does.
- The seed's way in (species field, `sampler`, `flora.h`) is left to Part V, where growth first uses it.

## Tasks

### Task 1 (ch20): `Vec3` without allocation

- [ ] Red: `maths::vector` tests: `a + b`, `a - b`, `a * s`, `dot`, `cross` (x × y = z), `length`,
      `Sum` over three vectors, `to_f32` rounds each coordinate once.
- [ ] `#[derive(Clone, Copy, Debug, Default, PartialEq)] pub struct Vec3 { x, y, z: f64 }` with
      `Add`, `Sub`, `Mul<f64>`, `Sum`, `dot`, `cross`, `length`, `to_f32`, `From<[f32; 3]>`.
- [ ] `mesh/` drops `add`/`scale` and the test-only `sub`/`dot`/`cross`; `shapes` tables and maths
      in `f64`; `tube`, `ball` and `sunflower` take `f64`. Review the OBJ snapshot: any change is
      the last digit of an `f32`.

### Task 2 (ch21): mulberry32 and `hash_pair`

- [ ] Red: known answers. `Mulberry32::new(0)` gives `1144304738, 1416247, 958946056, 627933444,
      2007157716` (÷ 2³²); seed 7 gives `50271532, 266108690, 4195786334, …`; `u32::MAX` gives
      `3850105811, …`. `hash_pair(0, 0) = 923832146`, `hash_pair(7, 0x5eed) = 2735883342`,
      `hash_pair(u32::MAX, u32::MAX) = 3552306438`. Every draw lies in `[0, 1)`.
- [ ] `pub struct Mulberry32 { state: u32 }`, `impl Iterator<Item = f64>` (never ends), wrapping maths;
      `pub fn hash_pair(a: u32, b: u32) -> u32`.

### Task 3 (ch22): one stream per branch

- [ ] Red: `BranchKey::root(7)` is `2735883342`; its first two children are `4047463411` and
      `3728804080`; its world stream starts `1378176997, 3735878958`, kids `62579766, 3911185486`,
      foliage `3475967853, 3057240808`; child 0's stub stream starts `1672566554, 3329233519`.
      Every key of a tree 6 deep with 4 children (5461 keys) is distinct. Drawing from one stream
      leaves another's draws unchanged.
- [ ] `pub struct BranchKey(u32)` (`root`, `child`, `stream`); `#[repr(u32)] pub enum Stream
      { World, Kids, Phyllotaxis, Stub, Foliage }` whose discriminants are the salts.

### Task 4 (ch23): platform maths

- [ ] Add `libm`. `maths::portable::{sin, cos, exp, pow, acos}` forward to it.
- [ ] `clippy.toml` `disallowed-methods`: std's `sin`, `cos`, `tan`, `sin_cos`, `exp`, `powf`,
      `powi`, `acos`, `asin`, `atan`, `atan2`, `ln` and `log*` on `f64` and `f32`, each pointing at `portable`.
- [ ] Red: `tests/portable.rs` reads `tests/fixtures/portable.txt` (written once with
      `FLORA_BLESS=1`, then committed): inputs drawn from `Mulberry32`, each function's output as
      exact bits. A missing or different line fails, naming the function and the input.

### Task 5: simplify, review, PR

- [ ] `/simplify` on `next-v2...pIV-code`; commit `simplify(maths): …` (`--allow-empty` if nothing).
- [ ] Whole-branch code review; each fix starts with a red test; commit `review: …`.
- [ ] Push, open the PR into `next-v2`.
