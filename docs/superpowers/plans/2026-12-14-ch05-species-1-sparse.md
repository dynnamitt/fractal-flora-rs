# Ch05 A species 1: sparse specs: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** read species JSON that names only what differs. Unknown modules and fields are refused with useful messages, and every unknown field is reported.

**Architecture:** serde checks the structure: the known top-level keys (`deny_unknown_fields`), and that each module is an object. Each module's contents stay a JSON map (`Part`), because `foliage.kind` may come from a layer below and values are checked in ch 6. Our own walk checks field names against the schema tables.

**Tech Stack:** `serde` (derive), `serde_json`.

**Spec:** `book/TOC.md` Part I ch 5

## Carried from the schema arc

- `field_of` takes no kind: build it from `schema::variant::{SELECTOR, homes}`, not `field_in`.
- `SpecError::NotAField` reuses `FieldMiss`'s text, so "X is not a field." is written once.
- Re-add `tests/common::spec(name)` (path to `tests/specs/<name>.json`) with `#![allow(dead_code)]` on `common`.

## Global Constraints

Everything in `2026-12-14-part-1-index.md` § Global Constraints applies. This chapter adds `serde = { version = "1", features = ["derive"] }` and `serde_json = "1"`.

## Review Focus

- A module that isn't an object (`{"form": 3}`): exit 1 with serde's message, no panic.
- An empty file, or invalid JSON: exit 1 with serde's message, which includes the line and column.
- `-` reads stdin.
- InputField order: `serde_json::Map` is sorted, so the echo and the error order are alphabetical within a module. The tests depend on that.
- A foliage field of any kind (`{"foliage":{"years":2}}`) parses; whether it fits the kind is decided in ch 7.

---

### Task 1: `SparseSpec`, `parse_spec`, `field_of`

**Files:**
- Create: `crates/flora-core/src/spec.rs`
- Modify: `lib.rs`, `crates/flora-core/Cargo.toml`
- Test: inline tests in `species/spec.rs`

**Interfaces:**
- Consumes: `schema::fields::{fixed_fields, InputField}`, `schema::variant::{homes, Foliage, Variant}`
- Produces:
  - `pub type Part = serde_json::Map<String, serde_json::Value>;`
  - `#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)] #[serde(deny_unknown_fields)] pub struct SparseSpec { pub id: Option<String>, pub name: Option<String>, pub class: Option<String>, pub form: Option<Part>, pub world: Option<Part>, pub wood: Option<Part>, pub foliage: Option<Part> }`, with every field `#[serde(default, skip_serializing_if = "Option::is_none")]`
  - `impl SparseSpec { pub fn parts(&self) -> impl Iterator<Item = (&'static str, &Part)>; pub fn to_json_pretty(&self) -> String }`. `parts` goes in the order form, world, wood, foliage.
  - `pub fn field_of(module: &str, key: &str) -> Option<&'static InputField>`: the fixed tables, or for `foliage` the field from the first kind in `homes`. `kind` is not a field.
  - `#[derive(Debug, PartialEq)] pub enum SpecError { Json(String), NotAField { path: String } }`, with `Display`: `Json` prints serde's text, `NotAField` prints `form.dept is not a field.`
  - `pub fn parse_spec(json: &str) -> Result<SparseSpec, Vec<SpecError>>`: serde first (one `Json` error), then one `NotAField` for every unknown key (`kind` is allowed in `foliage`)

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn every_unknown_field_is_reported() {
    let e = parse_spec(r#"{"form":{"dept":3},"world":{"lite":1}}"#).unwrap_err();
    assert_eq!(e, vec![SpecError::NotAField { path: "form.dept".into() }, SpecError::NotAField { path: "world.lite".into() }]);
}
#[test] fn unknown_module_is_a_json_error() { assert!(matches!(parse_spec(r#"{"forms":{}}"#).unwrap_err().as_slice(), [SpecError::Json(_)])); }
#[test] fn foliage_field_of_any_kind_parses() { assert!(parse_spec(r#"{"foliage":{"years":2}}"#).is_ok()); }
#[test] fn echo_parses_back() {
    let s = parse_spec(r#"{"id":"maple","class":"broadleaf","form":{"depth":9,"phyllo":"decussate","angle":38}}"#).unwrap();
    assert_eq!(parse_spec(&s.to_json_pretty()).unwrap(), s);
}
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --lib spec`
- [ ] **Step 3: Implement `species/spec.rs`**
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch05: SparseSpec and parse_spec"`

### Task 2: `cli::read_input`, `flora-species parse`

**Files:**
- Create: `crates/flora-core/src/bin/flora-species.rs`, `tests/specs/maple.json`, `tests/specs/two-typos.json`, `tests/specs/not-object.json`
- Modify: `cli.rs` (TOOLS += `("flora-species", "reads, checks and lists species")`, plus `read_input`)
- Test: `crates/flora-core/tests/ch05.rs`

**Interfaces:**
- Produces: `pub fn read_input(arg: &str) -> Result<String, String>` in `cli`: `-` means stdin, anything else is a file path; the error is `cannot read <arg>: <io error>.`
- Usage: `flora-species parse <file|->` → `to_json_pretty` on stdout, exit 0; or one error per line on stderr, exit 1. No file, or no or unknown subcommand → usage, exit 2.
- Fixtures: `maple.json` = `{"id":"maple","name":"Ancient broadleaf bonsai (maple)","class":"broadleaf","form":{"depth":9,"phyllo":"decussate","angle":38}}`; `two-typos.json` = `{"form":{"dept":3},"world":{"lite":1}}`; `not-object.json` = `{"form":3}`

- [ ] **Step 1: Write the failing tests**

```rust
const SPECIES: &str = env!("CARGO_BIN_EXE_flora-species");
#[test] fn echoes_a_valid_spec() {
    let r = run(SPECIES, &["parse", &spec("maple")]);
    assert_eq!(r.code, 0);
    assert_eq!(flora_core::species::spec::parse_spec(&r.out), flora_core::species::spec::parse_spec(&std::fs::read_to_string(spec("maple")).unwrap()));
}
#[test] fn names_every_unknown_field() {
    let r = run(SPECIES, &["parse", &spec("two-typos")]);
    assert_eq!(r.code, 1);
    assert!(r.err.contains("form.dept is not a field.") && r.err.contains("world.lite is not a field."));
}
#[test] fn non_object_module_is_refused() { assert_eq!(run(SPECIES, &["parse", &spec("not-object")]).code, 1); }
#[test] fn missing_file_is_invalid_input() { assert_eq!(run(SPECIES, &["parse", "/nope.json"]).code, 1); }
#[test] fn help_lists_it() { assert!(run(env!("CARGO_BIN_EXE_flora"), &["--help"]).out.contains("flora-species")); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --test ch05`
- [ ] **Step 3: Implement `read_input` and `flora-species.rs` (`run` dispatches on the subcommand)**
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch05: flora-species parse"`

### Task 3: Simplify and open the PR

- [ ] Follow the index § PR flow with NN = 05, branch `ch05-species-1-sparse`.
