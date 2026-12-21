# The book

*Growing Trees in Rust*. **The 1st edition is complete:** chapters 1–36, listed in `TOC.md`. The book follows the code
and never steers it; GitHub issues do that.

## Rules

- Finished chapters get only typo and link fixes. They describe the code at their own `chNN` tag, so a later code change never makes them wrong.
- A code change may get a short prose appendix. It's optional and small: what changed, why, and what the reader gains. Never rewrite a chapter instead.
- The book never frames itself as a port, and never mentions v1, the reset, the `draft1/*`, `draft2/*` or `draft3/*` tags or any rename. Checks against the JS reference are repo-only tests (`tests/js_species.rs`, `tests/js_trees.rs`), not book material.
- It explains things through what it has built: the library's API, `sampler`, and from Part III the client. A short JS snippet goes beside the Rust only where the Rust pattern is most alien to a JS developer, one or two per chapter at most.
- Voice, code labels and lessons: "How to write" in `.claude/skills/book-writer/author.md`.

## Adding an appendix

1. Write `src/appendix-<letter>-<slug>.md`, with the next free letter, and link it under Appendices in `TOC.md`.
2. Link code at the revision tag it will ship under (`blob/book-1stEd-revN/<path>`), never at a branch or a bare SHA. The code must be merged before the appendix, or with it.
3. After the merge, tag the merge commit with the next N and push the tag: `git tag -a book-1stEd-revN <commit> -m …`.

## Tags

Tags never move or go away: a hook refuses it here, and a ruleset on GitHub.

- `book-1stEd-rev0` is the finished 1st edition; each appendix that lands adds one to the revision.
- `chNN`, `partN`, `partN-impl`, `partN-simplify` and `partN-review` pin the 1st edition's code. New code doesn't get them.
- `chNN-2ndEd`, `chNN-3rdEd` or another `chNN-*` is free for a later edition. `/book-writer` wrote the 1st edition and reads `chNN`, so point it at the new tags first.

## Backlog

Ideas, not a plan. One is taken up when a GitHub issue asks for it.

- An index of Rust patterns: bonsai's list, plus where each is used here.
- Decisions carried over from `start-fractal-growth-lab.md`.
- Drawing it with raylib: shaders across 330 / ES2 / ES3, LOD by distance.
- Completing the C interface (#34) and the client demo: every field settable from C, a species file as the client's argument, a better key menu, sliders for droop and for how much foliage grows.
- The front matter (preface, how a chapter works, phrasebook) and the "Learn more" placeholders in `TOC.md`.
