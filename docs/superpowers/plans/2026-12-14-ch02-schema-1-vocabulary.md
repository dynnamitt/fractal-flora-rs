# Ch02 The schema 1: a vocabulary of choices: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** every named choice in the seedling schema is an enum whose names parse and print the same way; the schema arc's tool `flora-schema` starts with `kinds`.

**Architecture:** the `schema` module folder starts here (`schema/mod.rs`, `schema/kinds.rs`). A `Named` trait and a `kebab_enum!` macro write the enum, `Named`, `FromStr` and `Display` from one `Variant => "name"` list [P1]. A type-erased `Kind` registry (`KINDS`) lets the tool list and check every choice without knowing the enums. `cli::finish` gives every binary one exit path; `flora` moves onto it.

**Tech Stack:** Rust, std only.

**Spec:** `book/TOC.md` Part I ch 2

## Global Constraints

Everything in `2026-12-14-part-1-index.md` § Global Constraints applies.

## Review Focus

- Names are exact: `Golden`, ` golden` and `""` are refused with the same message as any unknown name.
- The listing is valid input: every line `flora-schema kinds` prints starts with a word that `flora-schema kinds <word> <name>` accepts (`foliage-kind`, not `foliage kind`).
- `kebab_enum!` still compiles where the caller has its own `Result`, `Option` or `Default` in scope.

---

### Task 1: `Named`, `kebab_enum!`, the enums, `Kind` and `KINDS`

**Files:**
- Create: `crates/flora-core/src/schema/mod.rs` (`pub mod kinds;`), `crates/flora-core/src/schema/kinds.rs`
- Modify: `lib.rs` (`pub mod schema;`)
- Test: inline tests in `schema/kinds.rs`

**Interfaces:**
- Produces:
  - `pub trait Named: Copy + Eq + std::fmt::Debug + 'static { const WHAT: &'static str; const ALL: &'static [Self]; const NAMES: &'static [&'static str]; fn as_str(self) -> &'static str; }`
  - `pub struct UnknownName { pub what: &'static str, pub got: String, pub allowed: &'static [&'static str] }`, `Display`: `phyllo "spiral" is not one of planar, golden, decussate, random.`
  - `pub fn parse<T: Named>(s: &str) -> Result<T, UnknownName>`
  - `#[macro_export] macro_rules! kebab_enum`, grammar `$(#[$m])* pub enum Name: "what" { V => "v", … }`; a `///` doc per variant naming its string
  - `Phyllo` (planar, golden, decussate, random; WHAT `"phyllo"`), `FoliageKind` (needles, leaves, none; WHAT `"foliage kind"`), `Tier` (primary, detail; WHAT `"tier"`, doc: primary fields shape the tree, detail fields fine-tune it)
  - `pub struct Kind { pub what: &'static str, pub names: &'static [&'static str], pub check: fn(&str) -> Result<(), UnknownName> }` with `pub fn arg(&self) -> String` (spaces → dashes), `pub const fn kind<T: Named>() -> Kind`, `pub const KINDS: &[Kind]` (phyllo, foliage kind, tier)

- [ ] **Step 1: Write the failing tests**

```rust
fn round_trips<T: Named + std::str::FromStr>() where T::Err: std::fmt::Debug {
    assert_eq!(T::ALL.len(), T::NAMES.len());
    T::ALL.iter().for_each(|&v| assert_eq!(v.as_str().parse::<T>().unwrap(), v));
}
#[test] fn every_kind_round_trips() { round_trips::<Phyllo>(); round_trips::<FoliageKind>(); round_trips::<Tier>(); }
#[test] fn unknown_name_lists_the_allowed_ones() {
    assert_eq!(parse::<Phyllo>("spiral").unwrap_err().to_string(), r#"phyllo "spiral" is not one of planar, golden, decussate, random."#);
}
#[test] fn names_are_exact() { ["Golden", " golden", ""].iter().for_each(|s| assert!(parse::<Phyllo>(s).is_err())); }
#[test] fn registry_args_are_dashed() { assert_eq!(KINDS.iter().map(Kind::arg).collect::<Vec<_>>(), ["phyllo", "foliage-kind", "tier"]); }
mod shadowed_result { type Result = (); crate::kebab_enum! { /// probe
    pub enum Probe: "probe" { A => "a" } } }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --lib schema::kinds`
- [ ] **Step 3: Implement `schema/kinds.rs`.** `ALL` and `NAMES` come from the same macro list. `FromStr::Err = UnknownName`, delegating to `parse`.
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch02: Named, kebab_enum!, the kinds registry"`

### Task 2: `cli::finish`, `flora-schema kinds`

**Files:**
- Create: `crates/flora-core/src/bin/flora-schema.rs`
- Modify: `cli.rs` (`finish`; TOOLS += `("flora-schema", "the schema: named choices and fields")`), `bin/flora.rs` (onto `run` + `finish`)
- Test: `crates/flora-core/tests/ch02.rs`

**Interfaces:**
- Produces: `pub fn finish(result: Result<String, (u8, String)>) -> std::process::ExitCode` in `cli`: `Ok` text to stdout as is, `Err` message to stderr, with its code.
- Usage: `flora-schema kinds` → one line per kind, `phyllo: planar golden decussate random` (the kind as `Kind::arg`). `flora-schema kinds <kind> <name>` → prints `<name>`, exit 0, or the `UnknownName` text, exit 1. An unknown `<kind>` → exit 1, listing the kinds. No or unknown subcommand → usage, exit 2.

- [ ] **Step 1: Write the failing tests**

```rust
const SCHEMA: &str = env!("CARGO_BIN_EXE_flora-schema");
#[test] fn lists_every_kind_as_input() {
    let out = run(SCHEMA, &["kinds"]).out;
    assert!(out.contains("phyllo: planar golden decussate random") && out.contains("foliage-kind: needles leaves none"));
}
#[test] fn refuses_an_unknown_name() {
    let r = run(SCHEMA, &["kinds", "phyllo", "spiral"]);
    assert_eq!(r.code, 1);
    assert!(r.err.contains(r#"phyllo "spiral" is not one of planar, golden, decussate, random."#));
}
#[test] fn accepts_a_known_name() { assert_eq!(run(SCHEMA, &["kinds", "foliage-kind", "needles"]).code, 0); }
#[test] fn no_subcommand_is_usage() { assert_eq!(run(SCHEMA, &[]).code, 2); }
#[test] fn help_lists_it() { assert!(run(env!("CARGO_BIN_EXE_flora"), &["--help"]).out.contains("flora-schema")); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --test ch02`
- [ ] **Step 3: Implement.** `run` matches `(subcommand, rest)`; each subcommand is a pure function returning the `Result`. ch01's tests stay green.
- [ ] **Step 4: Run, expect PASS:** `cargo test`
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch02: flora-schema kinds"`

### Task 3: Simplify, review and open the PR

- [ ] Follow the index § PR flow with NN = 02, branch `ch02-schema-1-vocabulary`.
