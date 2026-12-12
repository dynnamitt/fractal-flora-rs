# Ch02 Field kinds as types: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** every named choice in the seedling schema is an enum whose names parse and print the same way, plus a `flora-kinds` binary to look them up.

**Architecture:** a `Named` trait, and a `kebab_enum!` declarative macro that writes the enum, `Named`, `FromStr` and `Display` from one `Variant => "name"` list (bonsai-gen-rs pattern 1). One generic `parse::<T>()` produces the error message.

**Tech Stack:** Rust, std only.

**Spec:** `book/TOC.md` Part I ch 2

## Global Constraints

Everything in `2026-12-12-part-1-index.md` § Global Constraints applies.

## Review Focus

- Case: `Golden` and ` golden` (with a space) are refused. Names are exact.
- An empty name `""` is refused with the same message as any other unknown name.

---

### Task 1: `Named`, `kebab_enum!`, `Phyllo`, `FoliageKind`, `Tier`

**Files:**
- Create: `crates/flora-core/src/kinds.rs`
- Modify: `crates/flora-core/src/lib.rs` (`pub mod kinds;`)
- Test: inline `#[cfg(test)] mod tests` in `kinds.rs`

**Interfaces:**
- Produces:
  - `pub trait Named: Copy + Eq + std::fmt::Debug + 'static { const WHAT: &'static str; const ALL: &'static [Self]; const NAMES: &'static [&'static str]; fn as_str(self) -> &'static str; }`
  - `pub struct UnknownName { pub what: &'static str, pub got: String, pub allowed: &'static [&'static str] }` with `Display`: `phyllo "spiral" is not one of planar, golden, decussate, random.`
  - `pub fn parse<T: Named>(s: &str) -> Result<T, UnknownName>`
  - `macro_rules! kebab_enum`, exported for later chapters (`Layer` in ch 7, `ClassId` in ch 6)
  - `Phyllo { Planar => "planar", Golden => "golden", Decussate => "decussate", Random => "random" }`, WHAT `"phyllo"`
  - `FoliageKind { Needles => "needles", Leaves => "leaves", None => "none" }`, WHAT `"foliage kind"`
  - `Tier { Primary => "primary", Detail => "detail" }`, WHAT `"tier"`

- [ ] **Step 1: Write the failing tests**

```rust
fn round_trips<T: Named + std::str::FromStr>() where T::Err: std::fmt::Debug {
    assert_eq!(T::ALL.len(), T::NAMES.len());
    T::ALL.iter().for_each(|&v| assert_eq!(v.as_str().parse::<T>().unwrap(), v));
}
#[test] fn every_kind_round_trips() { round_trips::<Phyllo>(); round_trips::<FoliageKind>(); round_trips::<Tier>(); }
#[test] fn unknown_name_lists_the_allowed_ones() {
    assert_eq!(parse::<Phyllo>("spiral").unwrap_err().to_string(),
        r#"phyllo "spiral" is not one of planar, golden, decussate, random."#);
}
#[test] fn names_are_exact() { ["Golden", " golden", ""].iter().for_each(|s| assert!(parse::<Phyllo>(s).is_err())); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --lib kinds`
- [ ] **Step 3: Implement `kinds.rs`.** The macro generates `ALL` and `NAMES` from the same list, so neither can miss a variant. `FromStr::Err = UnknownName` and delegates to `parse`.
- [ ] **Step 4: Run, expect PASS:** same command
- [ ] **Step 5: Commit:** `git commit -am "ch02: Named and kebab_enum"` (and `git add src/kinds.rs`)

### Task 2: `flora-kinds`

**Files:**
- Create: `crates/flora-core/src/bin/flora-kinds.rs`
- Modify: `crates/flora-core/src/cli.rs` (TOOLS += `("flora-kinds", "lists every named choice, or checks one")`)
- Test: `crates/flora-core/tests/ch02.rs`

**Interfaces:**
- Consumes: `kinds::{Named, parse, Phyllo, FoliageKind, Tier}`, `cli::*`
- Usage: `flora-kinds` → one line per kind: `phyllo: planar golden decussate random`. `flora-kinds <kind> <name>` → prints `<name>`, exit 0, or the `UnknownName` text on stderr, exit 1. `<kind>` is matched against each enum's `WHAT`; `foliage-kind` with a dash is accepted for `foliage kind`. An unknown `<kind>` → exit 1, listing the kinds.

- [ ] **Step 1: Write the failing tests**

```rust
const KINDS: &str = env!("CARGO_BIN_EXE_flora-kinds");
#[test] fn lists_every_kind() { let r = run(KINDS, &[]); assert!(r.out.contains("phyllo: planar golden decussate random")); }
#[test] fn refuses_an_unknown_name() {
    let r = run(KINDS, &["phyllo", "spiral"]);
    assert_eq!(r.code, 1);
    assert!(r.err.contains(r#"phyllo "spiral" is not one of planar, golden, decussate, random."#));
}
#[test] fn accepts_a_known_name() { assert_eq!(run(KINDS, &["foliage-kind", "needles"]).code, 0); }
#[test] fn help_lists_it() { assert!(run(env!("CARGO_BIN_EXE_flora"), &["--help"]).out.contains("flora-kinds")); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --test ch02`
- [ ] **Step 3: Implement `flora-kinds.rs`**
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch02: flora-kinds"`

### Task 3: Simplify and open the PR

- [ ] Follow the index § PR flow with NN = 02, branch `ch02-field-kinds`.
