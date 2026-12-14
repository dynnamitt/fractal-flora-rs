# Ch04 The schema 3: fields that depend on a kind: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** foliage carries only the fields of its kind, and the answer to "is this a field of that kind?" is decided once, in the library.

**Architecture:** `schema/variant.rs`. `Needle` and `Leaf` are ordinary `schema!` modules. `Foliage` is an enum holding one of them, or nothing. A `Variant` trait gives generic access by kind; `homes::<V>(field)` lists the kinds that own a field; `field_in::<V>(kind, name)` returns the field or a `FieldMiss` (the selector, not a field, or another kind's field). `flora-schema fields foliage <kind>` grows from it.

**Tech Stack:** Rust, std only.

**Spec:** `book/TOC.md` Part I ch 4 and the seedling table

## Global Constraints

Everything in `2026-12-14-part-1-index.md` § Global Constraints applies.

## Review Focus

- `Foliage::None` has no fields: `get` gives `None`, `with` gives `None`.
- `with` on a field of another kind (`years` on `Leaves`) returns `None`.
- `--field kind` asks for the selector: `foliage.kind is the selector, not a field.` (exit 1).
- `flora-schema fields foliage` without a kind: usage, exit 2; `fields foliage moss`: the `UnknownName` text, exit 1.

---

### Task 1: `Needle`, `Leaf`, `Foliage`, `Variant`, `homes`, `field_in`

**Files:**
- Create: `crates/flora-core/src/schema/variant.rs`
- Modify: `schema/mod.rs` (`pub mod variant;`)
- Test: inline tests in `schema/variant.rs`

**Interfaces:**
- Consumes: `schema!`, `schema::fields::{InputField, Module, Value}`, `schema::kinds::{Named, FoliageKind}`
- Produces:
  - `pub const SELECTOR: &str = "kind";` at the top
  - `Needle { years: u8, len: f64 }`, NAME `"needles"`: `years` Int 1–5, 3, primary, "Years of needles kept" · `len` Num 0.5–8, 3.2, primary, "Needle length", "cm"
  - `Leaf { per_tip: u8, size: f64 }`, NAME `"leaves"`: `perTip` Int 0–16, 7, primary, "Leaves per tip" · `size` Num 0.3–5, 2.2, primary, "Leaf length", "cm"
  - `#[derive(Clone, Debug, PartialEq, Default)] pub enum Foliage { Needles(Needle), Leaves(Leaf), #[default] None }`
  - `pub trait Variant: Sized { type Kind: Named; const NAME: &'static str; fn kind(&self) -> Self::Kind; fn with_defaults(kind: Self::Kind) -> Self; fn fields_of(kind: Self::Kind) -> &'static [InputField]; fn get(&self, field: &str) -> Option<Value>; fn with(&self, field: &str, v: Value) -> Option<Self>; }`, `impl Variant for Foliage` (NAME `"foliage"`)
  - `pub fn homes<V: Variant>(field: &str) -> Vec<V::Kind>`, in `ALL` order
  - `pub struct WrongKind { pub path: String, pub homes: Vec<&'static str>, pub kind: &'static str }`, `Display`: `foliage.years only exists for foliage kind needles, and this one is leaves.` (homes joined with ` or `)
  - `pub enum FieldMiss { Selector { path: String }, NotAField { path: String }, WrongKind(WrongKind) }`, `Display`: `foliage.kind is the selector, not a field.` / `foliage.leaf is not a field.` / the `WrongKind` text
  - `pub fn field_in<V: Variant>(kind: V::Kind, name: &str) -> Result<&'static InputField, FieldMiss>`

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn years_lives_in_needles() { assert_eq!(homes::<Foliage>("years"), vec![FoliageKind::Needles]); }
#[test] fn defaults_per_kind() {
    assert_eq!(Foliage::with_defaults(FoliageKind::Leaves).get("perTip"), Some(Value::Int(7)));
    assert_eq!(Foliage::default().kind(), FoliageKind::None);
}
#[test] fn a_field_of_another_kind_is_refused() { assert_eq!(Foliage::with_defaults(FoliageKind::Leaves).with("years", Value::Int(2)), None); }
#[test] fn field_in_decides_every_miss() {
    let miss = |n| field_in::<Foliage>(FoliageKind::Leaves, n).unwrap_err().to_string();
    assert_eq!(miss("years"), "foliage.years only exists for foliage kind needles, and this one is leaves.");
    assert_eq!(miss("kind"), "foliage.kind is the selector, not a field.");
    assert_eq!(miss("leaf"), "foliage.leaf is not a field.");
}
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --lib schema::variant`
- [ ] **Step 3: Implement `schema/variant.rs`**
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch04: Foliage variant, field_in"`

### Task 2: `flora-schema fields foliage <kind> [--field <name>]`

**Files:**
- Modify: `bin/flora-schema.rs`
- Test: `crates/flora-core/tests/ch04.rs`

**Interfaces:**
- Usage: `flora-schema fields foliage <kind>` → that kind's `rows`; `none` prints nothing, exit 0. `--field <name>` → that one row, or the `FieldMiss` text, exit 1. `fields form` and `kinds` keep working.

- [ ] **Step 1: Write the failing tests**

```rust
const SCHEMA: &str = env!("CARGO_BIN_EXE_flora-schema");
#[test] fn wrong_kind() {
    let r = run(SCHEMA, &["fields", "foliage", "leaves", "--field", "years"]);
    assert_eq!(r.code, 1);
    assert!(r.err.contains("foliage.years only exists for foliage kind needles, and this one is leaves."));
}
#[test] fn leaves_rows() { assert!(run(SCHEMA, &["fields", "foliage", "leaves"]).out.contains("perTip")); }
#[test] fn selector() { assert!(run(SCHEMA, &["fields", "foliage", "needles", "--field", "kind"]).err.contains("is the selector, not a field.")); }
#[test] fn missing_kind_is_usage() { assert_eq!(run(SCHEMA, &["fields", "foliage"]).code, 2); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --test ch04`
- [ ] **Step 3: Implement**
- [ ] **Step 4: Run, expect PASS:** `cargo test`
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch04: flora-schema fields foliage"`

### Task 3: Simplify, review and open the PR

- [ ] Follow the index § PR flow with NN = 04, branch `ch04-schema-3-variants`.
