# Ch03 One field list: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** each seedling field is declared once, with its hard range, default, tier, label and unit. From that one list come a typed struct per module and a field table; `flora-fields` prints the table.

**Architecture:** a `schema!` declarative macro (bonsai-gen-rs pattern 15) turns one list per module into: the struct with typed fields, `Default` from the defaults, and `impl Module` (name, field table, get/set by name). The hard range lives in the field's type (`Ty::Int { min, max }`), so a range can't exist without its type.

**Tech Stack:** Rust; `insta` (dev) for the table snapshot.

**Spec:** `book/TOC.md` Part I ch 3 and the seedling table

## Global Constraints

Everything in `2026-12-12-part-1-index.md` § Global Constraints applies.

## Review Focus

- `set` with a value of the wrong type (`Value::Bool` into `depth`) returns `false` and changes nothing.
- `get`/`set` with an unknown field name return `None`/`false` and never panic.
- `Num` display: `55` prints as `55`, not `55.0`; `-0.5` prints as `-0.5`.

---

### Task 1: `Value`, `Ty`, `Field`, `Module`, and the `form`/`world`/`wood` modules

**Files:**
- Create: `crates/flora-core/src/schema.rs`
- Modify: `crates/flora-core/src/lib.rs` (`pub mod schema;`)
- Test: inline tests in `schema.rs`

**Interfaces:**
- Consumes: `kinds::{Named, Phyllo, Tier}`
- Produces:
  - `#[derive(Clone, Copy, Debug, PartialEq)] pub enum Value { Int(i64), Num(f64), Bool(bool), Name(&'static str) }`, with `Display` (f64's own `Display`, so `55` and `0.9`) and `pub fn as_f64(&self) -> Option<f64>` (Int and Num)
  - `#[derive(Clone, Copy, Debug, PartialEq)] pub enum Ty { Int { min: i64, max: i64 }, Num { min: f64, max: f64 }, Bool, Name(&'static [&'static str]) }`, with `pub fn label(&self) -> &'static str` (`int`, `num`, `bool`, `enum`) and `pub fn range_text(&self) -> String` (`1–12`, `0–120`, `planar/golden/decussate/random`, and `—` for bool)
  - `pub struct Field { pub name: &'static str, pub ty: Ty, pub def: Value, pub tier: Tier, pub label: &'static str, pub unit: Option<&'static str> }`
  - `pub trait Module: Default { const NAME: &'static str; fn fields() -> &'static [Field]; fn get(&self, field: &str) -> Option<Value>; fn set(&mut self, field: &str, v: Value) -> bool; }`
  - `pub struct Form { pub depth: u8, pub kids: u8, pub phyllo: Phyllo, pub angle: f64 }`, `pub struct World { pub gravity: f64, pub light: f64 }`, `pub struct Wood { pub domes: bool }`, all `#[derive(Clone, Debug, PartialEq)]`
  - `pub const FIXED: [&str; 3] = ["form", "world", "wood"];` and `pub fn fixed_fields(module: &str) -> Option<&'static [Field]>`
  - `pub fn row(f: &Field) -> String`: `{name:<8} {ty:<5} {range:<32} def {def:<6} {tier:<8} {label}`, followed by ` ({unit})` when there is a unit
- Values (name, ty, default, tier, label, unit):
  - form: `depth` Int 1–12, 8, primary, "Generations (max)" · `kids` Int 2–8, 2, primary, "Children per fork" · `phyllo` Name(Phyllo::NAMES), "golden", primary, "Azimuth from fork to fork" · `angle` Num 0–120, 55, primary, "Fork angle θ", unit "°"
  - world: `gravity` Num −0.5–1.5, 0.9, primary, "Gravity droop on old wood" · `light` Num −1–1.5, 0.7, primary, "Light lift on young tips"
  - wood: `domes` Bool, false, primary, "Joint domes (soft stems)"

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn defaults_come_from_the_table() {
    let f = Form::default();
    assert_eq!((f.depth, f.kids, f.phyllo, f.angle), (8, 2, Phyllo::Golden, 55.0));
    Form::fields().iter().for_each(|fd| assert_eq!(f.get(fd.name), Some(fd.def)));
}
#[test] fn set_checks_the_type_and_name() {
    let mut f = Form::default();
    assert!(f.set("depth", Value::Int(5)) && f.depth == 5);
    assert!(!f.set("depth", Value::Bool(true)) && f.depth == 5);
    assert!(!f.set("dept", Value::Int(5)) && f.get("dept").is_none());
}
#[test] fn depth_row() { let r = row(&Form::fields()[0]); assert!(r.contains("int") && r.contains("1–12") && r.contains("def 8")); }
#[test] fn num_displays_without_trailing_zero() { assert_eq!(Value::Num(55.0).to_string(), "55"); assert_eq!(Value::Num(-0.5).to_string(), "-0.5"); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --lib schema`
- [ ] **Step 3: Implement `schema.rs`.** The macro's grammar is your choice. It must generate the struct, `Default`, the field table and the `get`/`set` arms from one list, so a field can't be in one and missing from another. `set` on a `Name` field parses with `kinds::parse`.
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch03: schema! and the seedling modules"`

### Task 2: `flora-fields`

**Files:**
- Create: `crates/flora-core/src/bin/flora-fields.rs`
- Modify: `cli.rs` (TOOLS += `("flora-fields", "prints a module's fields")`), `crates/flora-core/Cargo.toml` (dev-dependency `insta`)
- Test: `crates/flora-core/tests/ch03.rs`, snapshots in `tests/snapshots/`

**Interfaces:**
- Usage: `flora-fields <module>` → one `schema::row` per field. An unknown module → exit 1: `"forms" is not a module. Modules are form, world, wood.` No argument → usage, exit 2.

- [ ] **Step 1: Write the failing tests**

```rust
const FIELDS: &str = env!("CARGO_BIN_EXE_flora-fields");
#[test] fn form_table() { let r = run(FIELDS, &["form"]); assert_eq!(r.code, 0); insta::assert_snapshot!(r.out); }
#[test] fn unknown_module() { let r = run(FIELDS, &["forms"]); assert_eq!(r.code, 1); assert!(r.err.contains(r#""forms" is not a module."#)); }
#[test] fn help_lists_it() { assert!(run(env!("CARGO_BIN_EXE_flora"), &["--help"]).out.contains("flora-fields")); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --test ch03`
- [ ] **Step 3: Implement `flora-fields.rs`**
- [ ] **Step 4: Run; review the new snapshot, accept it** (`cargo insta review`, or `INSTA_UPDATE=always cargo test`, then read the `.snap`), **expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch03: flora-fields"`

### Task 3: Simplify and open the PR

- [ ] Follow the index § PR flow with NN = 03, branch `ch03-field-list`.
