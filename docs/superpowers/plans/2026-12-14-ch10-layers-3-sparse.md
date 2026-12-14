# Ch10 Layers 3: back to sparse: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** turn a resolved species back into the smallest spec that resolves to it.

**Architecture:** `sparse(r)` compares `r` with a reference: the resolution of `{"class": c}`, or of `{"class": c, "foliage": {"kind": k}}` when the foliage kind differs from the class's. It keeps only the values that differ, plus `kind` when it differs. The tests sweep every field across its edges instead of picking cases by hand (pattern 8).

**Tech Stack:** Rust, `serde_json`.

**Spec:** `book/TOC.md` Part I ch 10

## Global Constraints

Everything in `2026-12-14-part-1-index.md` § Global Constraints applies.

## Review Focus

- A value set to the class default (`{"class":"conifer","world":{"gravity":0.9}}`) disappears: `{"class":"conifer"}`.
- Whole numbers come out as JSON integers (`angle: 55`, not `55.0`), so exact equality holds.
- `id` and `name` survive the round trip; a `--user` file is baked into the output.
- A foliage kind switched away from the class's kind keeps `kind` and only the fields that differ from that kind's defaults.

---

### Task 1: `sparse`

**Files:**
- Create: `crates/flora-core/src/sparse.rs`
- Modify: `lib.rs`
- Test: inline tests in `layers/sparse.rs`

**Interfaces:**
- Consumes: `layers::resolve::{Resolved, resolve_specs, LayerError}`, `species::spec::SparseSpec`, `schema::fields::{FIXED, Value::to_json}`, `schema::variant::{Foliage, Variant}`, `species::library::{LIBRARY, species}`
- Produces:
  - `pub fn sparse(r: &Resolved) -> SparseSpec`

- [ ] **Step 1: Write the failing tests**

```rust
fn resolved(s: &SparseSpec) -> Resolved { resolve_specs(s, None).unwrap().resolved }
#[test] fn library_round_trips_exactly() {
    LIBRARY.iter().for_each(|(id, _)| { let s = species(id).unwrap(); assert_eq!(sparse(&resolved(&s)), s, "{id}"); });
}
#[test] fn class_default_disappears() {
    assert_eq!(sparse(&resolved(&parse_spec(r#"{"class":"conifer","world":{"gravity":0.9}}"#).unwrap())), parse_spec(r#"{"class":"conifer"}"#).unwrap());
}
#[test] fn every_field_at_its_edges_round_trips() {
    // For each class × each field of the fixed modules and of every foliage kind × each edge value
    // (Int min/def/max, Num min/def/max, Bool both, Name every entry): build {class, module: {field: v}}
    // (with "kind" for foliage fields), then check:
    //   resolve(sparse(r)) == r   and   sparse(resolve(sparse(r))) == sparse(r)
    edge_specs().for_each(|s| {
        let r = resolved(&s);
        assert_eq!(resolved(&sparse(&r)), r, "{}", s.to_json_pretty());
        assert_eq!(sparse(&resolved(&sparse(&r))), sparse(&r));
    });
}
```

`edge_specs() -> impl Iterator<Item = SparseSpec>` is a test helper in the same test module, built from `CLASSES`, `fixed_fields`, `Foliage::fields_of` over `FoliageKind::ALL`, and each `InputField.allowed`.

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --lib layers::sparse`
- [ ] **Step 3: Implement.** Use `resolve_specs` for the reference resolution, so the class layering rules live in one place.
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch10: sparse"`

### Task 2: `flora-resolve --sparse`

**Files:**
- Create: `tests/specs/gravity-default.json` (`{"class":"conifer","world":{"gravity":0.9}}`)
- Modify: `bin/flora-resolve.rs`
- Test: `crates/flora-core/tests/ch10.rs`

**Interfaces:**
- Usage: `flora-resolve <species|file|-> [--user <file>] --sparse` → `to_json_pretty` of `sparse(resolved)`, exit 0; errors → exit 1.

- [ ] **Step 1: Write the failing tests**

```rust
const RESOLVE: &str = env!("CARGO_BIN_EXE_flora-resolve");
use flora_core::species::spec::parse_spec;
#[test] fn strips_defaults() { assert_eq!(parse_spec(&run(RESOLVE, &[&spec("gravity-default"), "--sparse"]).out).unwrap(), parse_spec(r#"{"class":"conifer"}"#).unwrap()); }
#[test] fn bakes_user_edits() { assert!(run(RESOLVE, &["pine", "--user", &spec("depth5"), "--sparse"]).out.contains("\"depth\": 5")); }
#[test] fn advice_still_works() { assert_eq!(run(RESOLVE, &["seeker", "--advice"]).code, 0); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --test ch10`
- [ ] **Step 3: Implement `--sparse`**
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch10: flora-resolve --sparse"`

### Task 3: Simplify and open the PR

- [ ] Follow the index § PR flow with NN = 10, branch `ch10-layers-3-sparse`.
