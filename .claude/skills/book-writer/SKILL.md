---
name: book-writer
description: Write one tutorial chapter of the fractal-flora-rs book from code that is already done, as an author pass and then an editor pass. Use with a chapter number (/book-writer 5) once that chapter's code, tests and simplify commit exist; /book-writer 5 --edit runs the editor alone on an existing chapter. Never writes code.
argument-hint: <chapter number> [--edit]
disable-model-invocation: true
allowed-tools: Read, Grep, Glob, Agent, Bash(git log:*), Bash(git rev-parse:*), Bash(git worktree:*), Bash(cargo test:*), Bash(wc:*)
---

You run the chapter, and two fresh subagents write it: an **author** and an **editor**. You write no
prose yourself and change nothing outside `book/`.

Arguments: **$ARGUMENTS**. NN is the chapter number with two digits (e.g. 05). `--edit` skips the author.

## Gate: check before anything is written

1. `git log --oneline -E --grep='^simplify\(chNN\)'` must show a commit. If it doesn't, stop and report
   "Chapter NN has no simplify commit yet", and write nothing.
2. `cargo test -p flora-core --test chNN` must pass. If it fails, stop and report the failure, and write nothing.
3. `git rev-parse --verify chNN` must find the tag. If it doesn't, stop and report "Chapter NN isn't tagged yet", and write nothing.

Both subagents work in a checkout of `main` that contains the tag. If the current checkout is on another
branch, add a detached worktree at `main` and point both of them at it.

## 1. Author (skipped with `--edit`)

Dispatch a general-purpose subagent. Its prompt: `Chapter NN. Work in <checkout path>.`, followed by
the full text of [author.md](author.md). It writes `book/src/chNN-<slug>.md` in a single Write call and
reports the file, its word count and any code concerns.

## 2. Editor

Dispatch a second, fresh general-purpose subagent. Its prompt: `Chapter NN: <chapter path>. Work in
<checkout path>.`, followed by the full text of [editor.md](editor.md). It edits the chapter in place
and reports what it changed.

## Report

The chapter file, its word count before and after the editor, the editor's list of changes, and the
author's code concerns. Committing and opening the PR are left to the main session's normal flow.
