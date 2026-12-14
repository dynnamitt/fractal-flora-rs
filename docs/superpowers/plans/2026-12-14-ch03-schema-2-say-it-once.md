# Ch03 The schema 2: say it once: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** each seedling field is declared once, with what it allows, its default, tier, label and unit. From that one line come a typed struct per module, its `Default`, a field table and lookup by name; `flora-schema fields` prints the table.

**Architecture:** `schema/fields.rs`. A `schema!` macro [P15] turns one row per field into the struct, `Default`, and `impl Module` (name, field table, `get`, and `with`, which returns a changed copy). What a field allows lives in one value, `ConfinedValueType::Int { min, max }`, so a range can't exist without its type. `FieldValue` converts between Rust types and `Value`, with a blanket impl for every `Named` enum.

**Tech Stack:** Rust; `insta` (dev) for the table snapshot.

**Spec:** `book/TOC.md` Part I ch 3 and the seedling table

## Global Constraints

Everything in `2026-12-14-part-1-index.md` § Global Constraints applies.

## Review Focus

- `with` given a value of the wrong type (`Value::Bool` into `depth`) or an unknown name returns `None`; the original is untouched.
- Every default fits its own `ConfinedValueType` (type and range), for every module.
- `Num` display: `55` prints as `55`, `-0.5` as `-0.5`.
- `schema!` compiles where the caller has its own `Option`, `Some`, `None` or `Default` in scope (e.g. `use FoliageKind::*`).

---

### Task 1: `Value`, `ConfinedValueType`, `InputField`, `Module`, `FieldValue`, `schema!`, the fixed modules

**Files:**
- Create: `crates/flora-core/src/schema/fields.rs`
- Modify: `schema/mod.rs` (`pub mod fields;`), `crates/flora-core/Cargo.toml` (dev-dependency `insta`)
- Test: inline tests in `schema/fields.rs`

**Interfaces:**
- Consumes: `schema::kinds::{Named, Phyllo, Tier}`
- Produces:
  - `#[derive(Clone, Copy, Debug, PartialEq)] pub enum Value { Int(i64), Num(f64), Bool(bool), Name(&'static str) }`, `Display` (f64's own, so `55`), `pub fn as_f64(&self) -> Option<f64>`
  - `#[derive(Clone, Copy, Debug, PartialEq)] pub enum ConfinedValueType { Int { min: i64, max: i64 }, Num { min: f64, max: f64 }, Bool, Name(&'static [&'static str]) }` with `pub fn admits(&self, v: &Value) -> bool`, `pub fn type_name(&self) -> &'static str` (`int`, `num`, `bool`, `enum`), `pub fn range_text(&self) -> String` (`1–12`, `0–120`, `planar/golden/decussate/random`, `—` for bool)
  - `pub struct InputField { pub name: &'static str, pub allowed: ConfinedValueType, pub default: Value, pub tier: Tier, pub label: &'static str, pub unit: Option<&'static str> }`
  - `pub trait Module: Default + Clone { const NAME: &'static str; fn fields() -> &'static [InputField]; fn get(&self, field: &str) -> Option<Value>; fn with(&self, field: &str, v: Value) -> Option<Self>; }`
  - `pub trait FieldValue: Sized { fn to_value(&self) -> Value; fn from_value(v: Value) -> Option<Self>; }` for `u8`, `f64`, `bool`, and `impl<T: Named> FieldValue for T`
  - `#[macro_export] macro_rules! schema`: one row per field, `depth "depth": u8 = Value::Int(8), Int { min: 1, max: 12 }, Primary, "Generations (max)", None;`. Rows name `ConfinedValueType` and `Tier` variants bare; the label is also the field's doc.
  - `Form { depth: u8, kids: u8, phyllo: Phyllo, angle: f64 }` (NAME `"form"`), `World { gravity: f64, light: f64 }` (`"world"`), `Wood { domes: bool }` (`"wood"`), all `#[derive(Clone, Debug, PartialEq)]`
  - `pub type FieldTable = fn() -> &'static [InputField];`, `pub const FIXED: [(&str, FieldTable); 3]`, `pub fn fixed_fields(module: &str) -> Option<&'static [InputField]>`
  - `pub fn row(f: &InputField) -> String` (`{name:<8} {type:<5} {range:<32} def {default:<6} {tier:<8} {label}` plus ` ({unit})`), `pub fn rows(fields: &[InputField]) -> String`; widths in the const block
- Values (name, allowed, default, tier, label, unit):
  - form: `depth` Int 1–12, 8, primary, "Generations (max)" · `kids` Int 2–8, 2, primary, "Children per fork" · `phyllo` Name(Phyllo::NAMES), "golden", primary, "Azimuth from fork to fork" · `angle` Num 0–120, 55, primary, "Fork angle θ", "°"
  - world: `gravity` Num −0.5–1.5, 0.9, primary, "Gravity droop on old wood" · `light` Num −1–1.5, 0.7, primary, "Light lift on young tips"
  - wood: `domes` Bool, false, primary, "Joint domes (soft stems)"

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn defaults_come_from_the_table() {
    let f = Form::default();
    assert_eq!((f.depth, f.kids, f.phyllo, f.angle), (8, 2, Phyllo::Golden, 55.0));
}
#[test] fn every_default_fits_what_its_field_allows() {
    FIXED.iter().flat_map(|(_, t)| t()).for_each(|f| assert!(f.allowed.admits(&f.default), "{}", f.name));
}
#[test] fn with_returns_a_changed_copy_or_none() {
    let f = Form::default();
    assert_eq!(f.with("depth", Value::Int(5)).map(|g| g.depth), Some(5));
    assert_eq!(f.with("depth", Value::Bool(true)), None);
    assert_eq!(f.with("dept", Value::Int(5)), None);
    assert_eq!(f.depth, 8);
}
#[test] fn depth_row() { let r = row(&Form::fields()[0]); assert!(r.contains("int") && r.contains("1–12") && r.contains("def 8")); }
#[test] fn num_displays_without_trailing_zero() { assert_eq!((Value::Num(55.0).to_string(), Value::Num(-0.5).to_string()), ("55".into(), "-0.5".into())); }
```

Plus a `shadowed_none` probe module that declares its own `Option`/`None`/`Default` and expands `schema!` beside them.

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --lib schema::fields`
- [ ] **Step 3: Implement `schema/fields.rs`.** One row produces the struct field, the default, the table entry and the `get`/`with` arms, so none can be missing. `with` is `from_value(v).map(|x| Self { field: x, ..self.clone() })`.
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch03: InputField, ConfinedValueType, schema!"`

### Task 2: `flora-schema fields`

**Files:**
- Modify: `bin/flora-schema.rs`
- Test: `crates/flora-core/tests/ch03.rs`, snapshots in `tests/snapshots/`

**Interfaces:**
- Usage: `flora-schema fields <module>` → `rows`. An unknown module → exit 1: `"forms" is not a module. Modules are form, world, wood.` No module → usage, exit 2. `kinds` keeps working.

- [ ] **Step 1: Write the failing tests**

```rust
const SCHEMA: &str = env!("CARGO_BIN_EXE_flora-schema");
#[test] fn form_table() { let r = run(SCHEMA, &["fields", "form"]); assert_eq!(r.code, 0); insta::assert_snapshot!(r.out); }
#[test] fn unknown_module() { let r = run(SCHEMA, &["fields", "forms"]); assert_eq!(r.code, 1); assert!(r.err.contains(r#""forms" is not a module."#)); }
#[test] fn kinds_still_works() { assert_eq!(run(SCHEMA, &["kinds", "tier", "detail"]).code, 0); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --test ch03`
- [ ] **Step 3: Implement the `fields` subcommand**
- [ ] **Step 4: Run; review and accept the snapshot (read the `.snap`); expect PASS:** `cargo test`
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch03: flora-schema fields"`

### Task 3: Simplify, review and open the PR

- [ ] Follow the index § PR flow with NN = 03, branch `ch03-schema-2-say-it-once`.
