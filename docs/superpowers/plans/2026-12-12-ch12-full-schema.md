# Ch12 The full schema: placeholder plan

**Status:** placeholder. Write the real plan (tasks, tests, exact values) after ch 11 is merged, using what Part I taught. Values come from `../fract-tree-gen/src/core/schema.js` and `species.js`.

**Goal:** grow the seedling schema into the full one. Most of the work should be new declarations, not new code. If a step needs new code, that's worth a note for the book.

**Scope (each line becomes one or more tasks):**

- Form: `deflect`, `lenSide`, `lenLead`, `radSide`, `trunkLen`, `baseR`, `curl`, `minR` (units, steps, `scale` for blending).
- World: `prune`. A new `noise` module: `jitter`, `death`, `lenNoise`, `wobble`.
- Wood: `taper` enum (continuous/stepped).
- Bark as a second variant: 7 kinds, none with fields yet. The core kind is `smooth`.
- Foliage: extra needle fields `fascicle`, `density`, `spread`, `buds`. `mixed` = needles ∪ leaves, so `homes` returns two kinds and the `WrongKind` text joins them with "or".
- Classes: shrub, herb, reference. `curl` gets a natural range in every natural class, with a test that enforces the alien-lever rule: every path a natural class ranges over must be ranged by all of them, or is flagged.
- A rule across two fields: `radSide` capped by `sideMax(kids)` with `LEAD_MIN = 0.4`.
- Info messages when a layer switches kind: `species switched foliage to leaves, so foliage.years from below no longer apply.`
- An `alien_kind` rule (a kind that no natural class has, e.g. `mixed`).
- Spec keys `lineage`, `view`, `bred`.
- All 11 species. `Engine` grows the new fields; `toEngine`'s bark names map `plates→pine` and `smooth→grey`.
- Repo-only, not book material: a parity suite. `tools/dump-fixtures.mjs` loads the JS core the way `../fract-tree-gen/tests/run-tests.mjs` does, and writes `fixtures/*.json` (resolve results, errors, sparse, engine sets). `tests/parity.rs` compares them.

**PR:** branch `ch12-full-schema`, same PR flow as the index.
