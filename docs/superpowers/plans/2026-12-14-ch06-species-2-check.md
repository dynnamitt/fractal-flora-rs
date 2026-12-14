# Ch06 A species 2: parse, don't validate: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** type and hard-range checks happen once, report every error, and produce a `Checked` spec whose values are typed and known to be in range.

**Architecture:** `check(&SparseSpec)` walks each part. It looks up each key's `InputField` (`species::spec::field_of`), turns the JSON value into a `schema::fields::Value` against `InputField.allowed`, and collects errors without stopping at the first. Code after `check` never re-checks. `Value::to_json` writes whole numbers as JSON integers, so `55` survives a round trip as `55`.

**Tech Stack:** `serde_json`.

**Spec:** `book/TOC.md` Part I ch 6

## Carried from the schema arc

- A JSON integer becomes `Value::Num` for a `num` field (by its `ConfinedValueType`) before `with`; `ConfinedValueType::admits` does the range check.
- `ClassId` joins `schema::kinds::KINDS`.

## Global Constraints

Everything in `2026-12-14-part-1-index.md` § Global Constraints applies.

## Review Focus

- `depth: 8.0` is accepted as Int 8; `depth: 8.5` is a `BadType` int.
- The edges of a range are allowed: `angle: 120`, `gravity: -0.5`.
- `null` as a value is a `BadType` (not "unset").
- `class` must be a known class name; a missing class is not an error here (ch 7 decides).
- A hand-built `SparseSpec` with an unknown key: `check` reports `NotAField` and doesn't panic.

---

### Task 1: `ClassId`, `Value` ↔ JSON, `SpecError` variants, `check`

**Files:**
- Create: `crates/flora-core/src/check.rs`
- Modify: `schema/kinds.rs` (`ClassId`), `schema/fields.rs` (`Value::from_json`, `Value::to_json`), `species/spec.rs` (new `SpecError` variants), `lib.rs`
- Test: inline tests in `species/check.rs` and `schema/fields.rs`

**Interfaces:**
- Consumes: `species::spec::{SparseSpec, SpecError, field_of}`, `schema::fields::{Value, ConfinedValueType}`, `schema::kinds::{parse, FoliageKind}`
- Produces:
  - `kebab_enum! ClassId { Conifer => "conifer", Broadleaf => "broadleaf", Experimental => "experimental" }`, WHAT `"class"`
  - `impl Value { pub fn from_json(ty: &ConfinedValueType, v: &serde_json::Value) -> Option<Value>; pub fn to_json(&self) -> serde_json::Value }`. `from_json` returns `None` for a wrong type. A whole `Num` within ±2^53 is written as an integer.
  - New `SpecError` variants and their `Display` text (`got` is the JSON text of the value, from `serde_json::to_string`):
    - `BadType { path: String, got: String, ty: ConfinedValueType }` → `form.depth = "8" is not a valid int.`; for an enum: `form.phyllo = "spiral" is not a valid enum (planar, golden, decussate, random).`
    - `OutOfRange { path: String, got: String, ty: ConfinedValueType }` → `form.depth = 13 is outside the hard range 1–12.`
    - `UnknownKind { path: String, got: String, allowed: &'static [&'static str] }` → `foliage.kind "moss" is not one of needles, leaves, none.`
    - `UnknownClass { got: String }` → `Unknown class "oak".`
  - `#[derive(Clone, Debug, PartialEq)] pub struct Checked { pub id: Option<String>, pub name: Option<String>, pub class: Option<ClassId>, pub foliage_kind: Option<FoliageKind>, pub values: Vec<(&'static str, &'static str, Value)> }`, where `values` holds (module, field, value) in `parts()` order, then key order
  - `pub fn check(spec: &SparseSpec) -> Result<Checked, Vec<SpecError>>`

- [ ] **Step 1: Write the failing tests**

```rust
fn errs(json: &str) -> Vec<String> { check(&parse_spec(json).unwrap()).unwrap_err().iter().map(ToString::to_string).collect() }
#[test] fn reports_every_error() {
    assert_eq!(errs(r#"{"form":{"depth":13,"phyllo":"spiral"}}"#), [
        "form.depth = 13 is outside the hard range 1–12.",
        r#"form.phyllo = "spiral" is not a valid enum (planar, golden, decussate, random)."#]);
}
#[test] fn bad_type() { assert_eq!(errs(r#"{"form":{"depth":"8"}}"#), [r#"form.depth = "8" is not a valid int."#]); }
#[test] fn bad_kind_and_class() {
    assert_eq!(errs(r#"{"class":"oak","foliage":{"kind":"moss"}}"#), [r#"Unknown class "oak"."#, r#"foliage.kind "moss" is not one of needles, leaves, none."#]);
}
#[test] fn whole_floats_are_ints_and_edges_are_in() {
    let c = check(&parse_spec(r#"{"form":{"depth":8.0,"angle":120},"world":{"gravity":-0.5}}"#).unwrap()).unwrap();
    assert!(c.values.contains(&("form", "depth", Value::Int(8))));
}
#[test] fn half_int_and_null_are_bad_types() { assert_eq!(errs(r#"{"form":{"depth":8.5,"kids":null}}"#).len(), 2); }
#[test] fn whole_num_writes_as_integer() { assert_eq!(Value::Num(55.0).to_json(), serde_json::json!(55)); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --lib check`
- [ ] **Step 3: Implement.** Error order: `class`, then the parts in `parts()` order, `kind` first within `foliage`, then keys in map order.
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch06: check"`

### Task 2: `flora-species check`

**Files:**
- Create: `tests/specs/bad-values.json` (`{"form":{"depth":13,"phyllo":"spiral"}}`)
- Modify: `bin/flora-species.rs`
- Test: `crates/flora-core/tests/ch06.rs`

**Interfaces:**
- Usage: `flora-species check <file|->` → `ok` and exit 0; otherwise the parse or check errors, one per line on stderr, exit 1.

- [ ] **Step 1: Write the failing tests**

```rust
const SPECIES: &str = env!("CARGO_BIN_EXE_flora-species");
#[test] fn two_bad_fields_give_two_errors() { let r = run(SPECIES, &["check", &spec("bad-values")]); assert_eq!((r.code, r.err.lines().count()), (1, 2)); }
#[test] fn valid_is_ok() { let r = run(SPECIES, &["check", &spec("maple")]); assert_eq!((r.code, r.out.trim()), (0, "ok")); }
#[test] fn parse_errors_come_through() { assert!(run(SPECIES, &["check", &spec("two-typos")]).err.contains("form.dept is not a field.")); }
#[test] fn parse_still_works() { assert_eq!(run(SPECIES, &["parse", &spec("maple")]).code, 0); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --test ch06`
- [ ] **Step 3: Implement the `check` subcommand**
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch06: flora-species check"`

### Task 3: Simplify and open the PR

- [ ] Follow the index § PR flow with NN = 06, branch `ch06-species-2-check`.
