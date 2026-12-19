---
name: book-writer
description: Write one tutorial chapter of the fractal-flora-rs book from code that is already done, as an author pass and then an editor pass. Use with a chapter number (/book-writer 5) once the code of that chapter's part is merged and tagged; /book-writer 5 --edit runs the editor alone on an existing chapter. Never writes code.
argument-hint: <chapter number> [--edit]
disable-model-invocation: true
allowed-tools: Read, Grep, Glob, Agent, Bash(git log:*), Bash(git show:*), Bash(git rev-parse:*), Bash(git worktree:*), Bash(cargo test:*), Bash(wc:*)
---

You run the chapter, and two fresh subagents write it: an **author** and an **editor**. You write no
prose yourself, and nothing outside `book/` changes but the chapter links in `README.md`.

Arguments: **$ARGUMENTS**. NN is the chapter number with two digits (e.g. 05). `--edit` skips the author.

## Gate: check before anything is written

Find the chapter's part (N) in `book/TOC.md`. The code is written a part at a time, so a part's tags
serve all of its chapters.

1. `git rev-parse --verify chNN`, `partN-impl` and `partN-simplify` must all find their tags. If one
   doesn't, stop and report "Chapter NN isn't tagged yet", and write nothing.
2. `git show --no-patch --format=%s partN-simplify` must start with `simplify(`. If it doesn't, stop and
   report "Part N has no simplify commit tagged", and write nothing.
3. In the checkout below, `cargo test -p flora-core` must pass. If it fails, stop and report the
   failure, and write nothing.

Both subagents work in a detached worktree at the tag `chNN` (`git worktree add --detach <path> chNN`);
point both of them at it. The chapter file itself is written in the current checkout's `book/src/`.
Pass the part number N in both prompts.

## 1. Author (skipped with `--edit`)

Dispatch a general-purpose subagent. Its prompt: `Chapter NN, part N. Read code in <worktree path>; write the chapter in <current checkout>/book/src/.`, followed by
the full text of [author.md](author.md). It writes `book/src/chNN-<slug>.md` in a single Write call, links
it from the chapter before it, `book/TOC.md` and `README.md`, and reports the file, its word count and any code concerns.

## 2. Editor

Dispatch a second, fresh general-purpose subagent. Its prompt: `Chapter NN, part N: <chapter path>.
Read code in <worktree path>.`, followed by the full text of [editor.md](editor.md). It edits the chapter in place
and reports what it changed.

## Report

The chapter file, its word count before and after the editor, the editor's list of changes, and the
author's code concerns. Committing and opening the PR are left to the main session's normal flow.
