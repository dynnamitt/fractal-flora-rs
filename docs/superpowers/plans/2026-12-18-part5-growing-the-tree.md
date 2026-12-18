# Part V: growing the tree — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** the sunflower's one stem becomes a grown tree. `generate(&Resolved)` grows the species branch
by branch and draws every branch as a six-sided tube; `sampler`, `flora_gen` and the client get the
tree through the same `Mesh`. A species carries a seed, so one file is one plant.

**Architecture:** a new module `crates/flora-core/src/growth/`: `mod.rs` (the arena, ch24, and its cap,
ch30), `fork.rs` (the children of a fork: radii ch25, angles ch27), `world.rs` (a branch's path through
the world, ch26), `prune.rs` (ch28), `rank.rs` (Strahler order and shoot age, ch29), `bounds.rs` (ch30).
`mesh/tree.rs` turns a `Tree` into a `Mesh` and replaces `mesh/sunflower.rs`.

**Spec:** `book/TOC.md` Part V (ch24–31); `build` in `src/core/tree.js`, `rot`, `reorth` and `gs` in
`src/core/math.js` of [fractal_flora-js](https://github.com/dynnamitt/fractal_flora-js); its design log
for pruning, taper and domes; bonsai-gen-rs patterns [P3] (index loop), [P6] (snapshots), [P8] (sweeps).

## Global Constraints

- Branch `pV-code`, cut from `next-v2`. One commit per chapter, `growth(chNN): …`, then
  `simplify(growth): …`, then the whole-branch review's `review: …`. One PR into `next-v2`.
- No new crates. `f64` for growth, `f32` only in the `Mesh`. Every `sin`, `cos`, `exp`, `pow` and `acos`
  comes from `maths::portable`.
- `flora.h` only grows: this part appends one id, `FloraField_SEED`, and changes nothing else.
- The bits that choose a tree match the JS: the same species and seed give the same branches.
- Every commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`;
  `cd client && zig build test` whenever `client/` or the ABI changes.

## Decisions

- **The seed is a key of the species** (decided 2026-12-18): optional top-level `"seed"`, a whole number
  0–4294967295, default 7 (the JS app's). C sets it with `flora_species_set_number` and
  `FloraField_SEED`. JS species still load; the JS refuses a species that has a seed.
- **An index loop over two arrays:** `shoots` (what is about to grow) and `nodes` (what grew). A node's
  id is its place in both, so `shoots.get(nodes.len())` is the next one. A `Shoot` is `Copy`: taking it
  out ends the borrow before its children are pushed.
- **A node's children are a range, not a list:** breadth-first growth pushes siblings together, so
  `Tree::kids(id)` is a slice of the arena. (A whole *subtree* is not contiguous, so ch29 is a reverse pass.)
- **The cap is a flag, not an error:** a tree cut off at `MAX_NODES` (24,000) is still a plant to look at.
  `Tree::capped` says so and `sampler` warns.
- **`random` phyllotaxis differs from the JS on purpose:** it draws from its own stream (ch22). No JS
  species uses it, so every one still grows the same tree.
- **No head:** a species has no field for a flower head, and the sunflower now grows branches.
  `Part::Head` and `FloraPart_HEAD` keep their id, since the header never shrinks, but nothing makes one.
- **Every branch's end is closed.** Soft stems get a ball (`wood.domes`), as in the JS. Other wood gets
  a flat cap, which the JS doesn't draw, and its tubes reach 0.45 radii past each fork, as the JS's do.
- Left out because nothing here uses them: the JS's bark coordinates (`s0`), trunk flag (`main`), fork
  angle (`ang`) and count of dead buds.

## Tasks

### Task 1 (ch24): an index arena

- [ ] Red: depth 2 with 3 kids has 13 nodes in generations 1, 3, 9; a parent always comes before its
      children; `tree.kids(id)` all name `id` as their parent, and every node but the root is in exactly
      one such slice; the leader is `lenLead` of its parent's length, a side branch `lenSide`.
- [ ] `NodeId(usize)`, `Node { parent: Option<NodeId>, generation, length, kids }`, `Tree { nodes }`,
      `Index<NodeId>`, `grow(&Resolved) -> Tree` as the index loop.

### Task 2 (ch25): the children of a fork and Leonardo's rule

- [ ] Red: for 2–8 kids the leader's and sides' squared ratios sum to 1 and the leader keeps at least
      `LEAD_MIN`; continuous taper ends each branch at its leader's start radius; stepped taper ends it at
      0.94 of its start; a branch that ends thinner than `form.minR` has no children.
- [ ] `fork.rs`: `LEAD_MIN` and `side_max` move here from `species/classes.rs` (the advice uses them);
      `struct Kid { leads, lean, length, radius }`, `kids_of(&Form) -> Vec<Kid>`. `Node` gains
      `start_radius` and `end_radius`.

### Task 3 (ch26): the seed and the world rules

- [ ] Red (seed): absent is 7; `seed = -1 is outside the hard range 0–4294967295.` together with the other
      range errors; `1.5` is not whole; `Species::with_number("seed", 9.0)` works; `sampler` prints it;
      `FloraField::SEED` sets and reads it.
- [ ] Red (world): without gravity, light and wobble the trunk is straight up, `trunkLen` long, in six
      equal steps; gravity lowers a leaning branch of old wood; light lifts a young one, and neither moves
      a vertical trunk sideways; a planar tree stays in its plane; every step's frame is orthonormal.
- [ ] `Vec3::normalized`; `random::near_gaussian`; `world.rs`: `Frame { tangent, normal }`,
      `Joint { position, frame }`, `path(…) -> Vec<Joint>` as a `scan`. `Node` gains `joints` and its key.
- [ ] `FLORA_BLESS=1` writes the header; only `FloraField_SEED` is new.

### Task 4 (ch27): relative rules, and the tree as a mesh

- [ ] Red (growth): azimuths of 3 sides are a third of a turn apart; golden forks turn 137.5°, decussate
      90°, planar 0; without noise the fork angles are `angle` and `deflect × angle`; `noise.death` 0 kills
      no bud; more jitter moves the same tree without changing its number of branches; `random` differs
      between branches.
- [ ] `Vec3::rotated`; `turn(Phyllo, BranchKey)`, `azimuths(…) -> impl Iterator<Item = f64>` (returning
      `impl Trait`), `KidDraws` (the four draws of a child).
- [ ] Red (mesh): a swept tube has a ring per joint, every corner its radius from the axis, faces out; a
      species with domes has a ball per branch; a one-fork plant's `.obj` is an `insta` snapshot.
- [ ] `shapes::sweep` replaces `shapes::tube`; `mesh/tree.rs` `of_tree(&Tree, &Wood)`; `generate` grows;
      `mesh/sunflower.rs` and its snapshot go. Client: S grows the next seed.

### Task 5 (ch28): self-pruning stubs

- [ ] Red: `world.prune` 0 gives no stub; the wild pine at seeds 7, 11 and 23 has 31, 7 and 6; a stub
      never leads, never forks and is at most 2.5 start radii long; branches above the shade are untouched.
- [ ] `prune.rs`: `estimated_height(&Form)`, `shade_height`, the draw from the child's `Stub` stream.

### Task 6 (ch29): Strahler order and shoot age

- [ ] Red: a lone branch has order 1; two children of equal order make one higher, an unequal pair the
      larger; a whole binary tree of depth 3 has order 4; shoot age is 0 at living tips and one more per
      fork; a stub has none, nor has a branch that carries only stubs.
- [ ] `rank.rs`: `Rank { order: u32, shoot_age: Option<u32> }`, `Tree::ranks() -> Vec<Rank>` as one
      reverse `fold`.

### Task 7 (ch30): caps and bounds

- [ ] Red: kids 8, depth 12 stops at exactly 24,000 nodes with `capped` set, every `kids` slice inside the
      arena; an ordinary tree isn't capped; `sampler` warns
      `The tree was cut off at 24000 branches; a lower form.depth or form.kids lets it finish.`;
      bounds hold every joint and touch one on each side.
- [ ] `MAX_NODES`, `Tree::capped`, `Bounds { low, high }`, `Tree::bounds()`.

### Task 8 (ch31): golden trees

- [ ] `tests/golden_trees.rs`: `insta` snapshots of pine, white, maple, noisy and fractal at seed 7
      (branches per generation, steps, stubs, orders, bounds, vertices and triangles).
- [ ] Seed sweep: every species × 32 seeds is finite, inside `MAX_NODES`, parents first, radii never
      growing, frames orthonormal, mesh well formed; the same seed grows the same tree twice.
- [ ] `tests/js_trees.rs` (repo-only): branches, steps, stubs, root order, newest shoots and bounds equal
      the JS for all 11 species at seeds 7, 11 and 23 (`tests/js_trees.json`, written by the JS).

### Task 9: simplify, review, PR

- [ ] `/simplify` on `next-v2...pV-code`; commit `simplify(growth): …` (`--allow-empty` if nothing).
- [ ] Whole-branch code review; each fix starts with a red test; commit `review: …`.
- [ ] `cargo test`, clippy, `zig build test`, `zig build`; push, open the PR into `next-v2`.

## Review Focus

- Extremes of the hard ranges: depth 1, kids 8, angle 0 and 120, `minR` above `baseR`, `lenLead` 1
  (the height estimate's series divides by zero there), seed 0 and 4294967295.
- A capped arena: child ranges, ranks and the mesh when some children never grew.
- Vectors with no length in `normalized` and `reorth` (a tangent straight along the normal).
