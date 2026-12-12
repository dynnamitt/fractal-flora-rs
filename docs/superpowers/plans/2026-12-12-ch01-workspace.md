# Ch01 A workspace for a tree: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a cargo workspace with one crate and a `flora` binary that prints its version and the list of tools built so far.

**Architecture:** root workspace manifest plus `crates/flora-core` (lib + `src/bin/flora.rs`). `cli.rs` holds exit codes and the tool list; a test helper runs any binary and captures its exit code and output.

**Tech Stack:** Rust 1.94, std only.

**Spec:** `book/TOC.md` Part I ch 1, `CLAUDE.md`

## Global Constraints

Everything in `2026-12-12-part-1-index.md` § Global Constraints applies.

## Review Focus

- `flora` with no arguments: print help, exit 0 (not a usage error).
- Extra arguments after a flag (`flora --help extra`): usage error, exit 2.

---

### Task 1: Workspace, `flora --version`, `flora --help`

**Files:**
- Create: `Cargo.toml`, `.gitignore` (`/target`), `crates/flora-core/Cargo.toml`, `crates/flora-core/src/lib.rs`, `crates/flora-core/src/cli.rs`, `crates/flora-core/src/bin/flora.rs`
- Test: `crates/flora-core/tests/common/mod.rs`, `crates/flora-core/tests/ch01.rs`
- Modify: `book/TOC.md` ch 1 "First test" → "`--version` prints `flora 0.1.0`; `--help` lists every tool."

**Interfaces:**
- Produces (`flora_core::cli`): `pub const EXIT_OK: u8 = 0, EXIT_INVALID: u8 = 1, EXIT_USAGE: u8 = 2;` and `pub const TOOLS: &[(&str, &str)]`, as (binary, one-line purpose), starting with `("flora", "lists the tools")`.
- Produces (tests): `common::Ran { pub code: i32, pub out: String, pub err: String }`, `common::run(exe: &str, args: &[&str]) -> Ran`, `common::spec(name: &str) -> String` (absolute path to `tests/specs/<name>.json`, from `env!("CARGO_MANIFEST_DIR")`). `common/mod.rs` starts with `#![allow(dead_code)]`, because not every test file uses every helper.

- [ ] **Step 1: Write the failing tests** in `tests/ch01.rs`

```rust
mod common;
use common::run;
const FLORA: &str = env!("CARGO_BIN_EXE_flora");

#[test] fn version_names_the_crate() {
    let r = run(FLORA, &["--version"]);
    assert_eq!((r.code, r.out.trim()), (0, "flora 0.1.0"));
}
#[test] fn help_lists_every_tool() {
    let r = run(FLORA, &["--help"]);
    assert_eq!(r.code, 0);
    flora_core::cli::TOOLS.iter().for_each(|(name, _)| assert!(r.out.contains(name), "{name}"));
}
#[test] fn no_arguments_prints_help() { assert_eq!(run(FLORA, &[]).out, run(FLORA, &["--help"]).out); }
#[test] fn unknown_or_extra_arguments_are_usage_errors() {
    for args in [&["--nope"][..], &["--help", "extra"]] {
        let r = run(FLORA, args);
        assert_eq!(r.code, 2);
        assert!(r.err.contains("--help"));
    }
}
```

- [ ] **Step 2: Run, expect a build failure** (no crate yet): `cargo test --test ch01`

- [ ] **Step 3: Create the workspace and the crate**

Root `Cargo.toml`: `[workspace] members = ["crates/flora-core"]`, `resolver = "3"`, `[workspace.package] version = "0.1.0"`, `edition = "2024"`. Crate manifest inherits both (`version.workspace = true`). `lib.rs`: `pub mod cli;`. `flora.rs`: version text from `env!("CARGO_PKG_VERSION")`; `-h`/`--help`/no args → one line per `TOOLS` entry (`{name:<14}{purpose}`); anything else → `usage: flora [--help | --version]` on stderr, exit 2.

- [ ] **Step 4: Run, expect PASS:** `cargo test --test ch01`

- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch01: workspace and the flora binary"`

### Task 2: Simplify and open the PR

- [ ] Follow the index § PR flow with NN = 01, branch `ch01-workspace`.
