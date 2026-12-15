# Review lessons

A review lesson shows one change from a simplify or review commit: what the code was, what it became,
and why the second is better. It is a blockquote with exactly five parts, in this order.

1. **Title:** `> **Review lesson: <the rule>**`. The rule is something the reader can reuse elsewhere
   ("a listing should be valid input"), not the name of the change ("use `arg()`").
2. **Problem:** one or two sentences. What went wrong, or what it cost.
3. **Before:** the old lines, from the older tag.
4. **After:** the new lines, from the newer tag.
5. **Why:** what After gains. Name the functional choice if there is one (a pipeline, a fold, a new
   value instead of a mutation).

## Rules

- **Before comes first, and both blocks are always there.** Never "the version above" or "the public
  items shown earlier": repeat the changed lines inside the lesson, even if the chapter shows them
  elsewhere. When the change deletes code, After shows the same spot without it (a line or two of
  what remains around it).
- **Tags run old to new:** `partN-impl` → `partN-simplify`, or `partN-simplify` → `partN-review`. Check
  that each block's lines really exist at the tag in its label: `git show <tag>:<path>`.
- **Labels:** `> **Before:** **`<path>`** at `<tag>` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/<tag>/<path>))`,
  and the same for After.
- **Code blocks show the changed lines** plus the least context needed to read them; trimmed parts are `// …`.
- **Prose matches the size of the change.** Count the changed lines of the hunk the lesson is about
  (`git diff <old-tag> <new-tag> -- <path>`), then keep the problem and why, together, within:

  | changed lines | words of prose |
  |---|---|
  | 1–3 | 60 |
  | 4–10 | 120 |
  | more | 200 |

- **One idea per lesson, and nothing else inside the quote.** How the After code works in general,
  edge cases and how the binary behaves go in the chapter body, outside the lesson.
- **No process talk.** The why is about the code. What else the review or simplify pass did ("it also added a test…") doesn't belong in the lesson or next to it.
- **At most three lessons per chapter,** draft and new together. Keep the ones that teach the most; a dropped one may live on as one sentence in the body.
- **Draft lessons** (from `draft1/*`, see author.md) keep their snippets as they are. Label each block with its path; link it at its `draft1/…` tag only if that path still exists in this chapter's code, otherwise no tag and no link. The prose never mentions the draft, a reset or a rename.
- **Not twice in the book.** If an earlier chapter already has a lesson with the same rule, don't
  write another: one sentence in the body that links back to it is enough.

## Example

A two-line change, so the problem and why together stay under 60 words.

````markdown
> **Review lesson: a listing should be valid input**
>
> The listing printed `foliage kind`, but the tool only accepts `foliage-kind`. Copy a line from the
> menu, and the tool refused it.
>
> **Before:** **`crates/flora-core/src/bin/flora-kinds.rs`** at `ch02-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02-simplify/crates/flora-core/src/bin/flora-kinds.rs))
>
> ```rust
> .map(|k| format!("{}: {}\n", k.what, k.names.join(" ")))
> ```
>
> **After:** **`crates/flora-core/src/bin/flora-kinds.rs`** at `ch02-review` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch02-review/crates/flora-core/src/bin/flora-kinds.rs))
>
> ```rust
> .map(|k| format!("{}: {}\n", k.arg(), k.names.join(" ")))
> ```
>
> The listing and the lookup now share `Kind::arg`, so they can't drift apart.
````
