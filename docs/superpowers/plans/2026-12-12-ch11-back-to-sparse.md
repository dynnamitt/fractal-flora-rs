# Ch11 Back to sparse: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** turn a resolved species back into the smallest spec that resolves to it, and offer `prepare` as Part I's one public entry.

**Architecture:** `sparse(r)` compares `r` with a reference: the resolution of `{"class": c}`, or of `{"class": c, "foliage": {"kind": k}}` when the foliage kind differs from the class's. It keeps only the values that differ, plus `kind` when it differs. `prepare` is `resolve_specs` followed by `Engine::new`. The tests sweep every field across its edges instead of picking cases by hand (pattern 8).

**Tech Stack:** Rust, `serde_json`.

**Spec:** `book/TOC.md` Part I ch 11

## Global Constraints

Everything in `2026-12-12-part-1-index.md` § Global Constraints applies.

## Review Focus

- A value set to the class default (`{"class":"conifer","world":{"gravity":0.9}}`) disappears: `{"class":"conifer"}`.
- Whole numbers come out as JSON integers (`angle: 55`, not `55.0`), so exact equality holds.
- `id` and `name` survive the round trip; a `--user` file is baked into the output.
- A foliage kind switched away from the class's kind keeps `kind` and only the fields that differ from that kind's defaults.

---

### Task 1: `sparse`, `prepare`

**Files:**
- Create: `crates/flora-core/src/sparse.rs`
- Modify: `lib.rs`
- Test: inline tests in `sparse.rs`

**Interfaces:**
- Consumes: `layer::{Resolved, resolve_specs, LayerError}`, `engine::{Engine, Seed}`, `spec::SparseSpec`, `schema::{FIXED, Value::to_json}`, `variant::{Foliage, Variant}`, `library::{LIBRARY, species}`
- Produces:
  - `pub fn sparse(r: &Resolved) -> SparseSpec`
  - `pub fn prepare(species: &SparseSpec, user: Option<&SparseSpec>, seed: Seed) -> Result<Engine, Vec<LayerError>>`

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
#[test] fn prepare_grows_or_refuses() {
    assert_eq!(prepare(&species("pine").unwrap(), None, Seed(7)).unwrap().depth, 8);
    let e = prepare(&parse_spec(r#"{"class":"conifer","form":{"depth":13}}"#).unwrap(), None, Seed(7)).unwrap_err();
    assert_eq!(e[0].to_string(), "species: form.depth = 13 is outside the hard range 1–12.");
}
```

`edge_specs() -> impl Iterator<Item = SparseSpec>` is a test helper in the same test module, built from `CLASSES`, `fixed_fields`, `Foliage::fields_of` over `FoliageKind::ALL`, and each `Field.ty`.

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --lib sparse`
- [ ] **Step 3: Implement.** Use `resolve_specs` for the reference resolution, so the class layering rules live in one place.
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch11: sparse and prepare"`

### Task 2: `flora-sparse`

**Files:**
- Create: `crates/flora-core/src/bin/flora-sparse.rs`, `tests/specs/gravity-default.json` (`{"class":"conifer","world":{"gravity":0.9}}`)
- Modify: `cli.rs` (TOOLS += `("flora-sparse", "strips a species down to what makes it itself")`)
- Test: `crates/flora-core/tests/ch11.rs`

**Interfaces:**
- Usage: `flora-sparse <species|file|-> [--user <file>]` → `to_json_pretty` of `sparse(resolved)`, exit 0; errors → exit 1.

- [ ] **Step 1: Write the failing tests**

```rust
const SPARSE: &str = env!("CARGO_BIN_EXE_flora-sparse");
use flora_core::spec::parse_spec;
#[test] fn strips_defaults() { assert_eq!(parse_spec(&run(SPARSE, &[&spec("gravity-default")]).out).unwrap(), parse_spec(r#"{"class":"conifer"}"#).unwrap()); }
#[test] fn bakes_user_edits() { assert!(run(SPARSE, &["pine", "--user", &spec("depth5")]).out.contains("\"depth\": 5")); }
#[test] fn help_lists_it() { assert!(run(env!("CARGO_BIN_EXE_flora"), &["--help"]).out.contains("flora-sparse")); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --test ch11`
- [ ] **Step 3: Implement `flora-sparse.rs`**
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch11: flora-sparse"`

### Task 3: Simplify and open the PR

- [ ] Follow the index § PR flow with NN = 11, branch `ch11-back-to-sparse`.
