# Ch08 Layers 1: layers and provenance: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** resolve core → class → species → you into one typed `Resolved`, where each value remembers which layer set it.

**Architecture:** start from the core defaults (each module's `Default`, foliage `None`). Fold the checked layers over it in order. When a layer names a foliage kind other than the current one, foliage restarts from that kind's defaults and its provenance resets to core. A field that doesn't belong to the current kind is a `WrongKind` error. Errors are collected across all layers, each tagged with its layer. Class defaults are const JSON strings, run through the same parser and checker.

**Tech Stack:** Rust, `serde_json`.

**Spec:** `book/TOC.md` Part I ch 8

## Carried from the schema arc

- Resolve is a `try_fold` over the layers, using `Module::with` / `Variant::with`; no `&mut`, no `unreachable!`.
- Handle `kind` before calling `field_in`; map `FieldMiss::WrongKind(w)` to `SpecError::WrongKind(w)`.
- `Resolved.id` is `Option<SpeciesId>` (ch07).

## Global Constraints

Everything in `2026-12-14-part-1-index.md` § Global Constraints applies.

## Review Focus

- The kind is switched in the same layer that sets fields of the new kind (`{"foliage":{"kind":"leaves","perTip":3}}`): the fields apply to the new kind.
- The user layer sets `class`: the user's class wins over the species' class.
- Neither layer has `class`: the error is `species: No class: set "class" to one of conifer, broadleaf, experimental.`
- The same kind is named again: no reset, but `foliage.kind` provenance moves to that layer.
- Errors in both species and user: all are reported, each with its own prefix.

---

### Task 1: `Layer`, `Class` (defaults only), `Resolved`, `resolve`, `resolve_specs`

**Files:**
- Create: `crates/flora-core/src/class.rs`, `crates/flora-core/src/layer.rs`
- Modify: `schema/kinds.rs` (`Layer`), `species/spec.rs` (`SpecError::WrongKind`, `SpecError::NoClass`), `lib.rs`
- Test: inline tests in `layers/resolve.rs` and `layers/class.rs`

**Interfaces:**
- Consumes: `species::check::{check, Checked}`, `species::spec::{parse_spec, SparseSpec, SpecError}`, `schema::fields::{Form, World, Wood, Module, Value}`, `schema::variant::{Foliage, Variant, WrongKind, homes}`, `schema::kinds::ClassId`
- Produces:
  - `kebab_enum! Layer { Core => "core", Class => "class", Species => "species", You => "you" }`, WHAT `"layer"`
  - `SpecError::WrongKind(WrongKind)` and `SpecError::NoClass`, which displays as `No class: set "class" to one of conifer, broadleaf, experimental.`
  - `pub struct Class { pub id: ClassId, pub defaults: &'static str }`, `pub const CLASSES: &[Class]`, `pub fn class(id: ClassId) -> &'static Class`
    - conifer `{"world":{"gravity":0.9,"light":0.7},"foliage":{"kind":"needles"}}`
    - broadleaf `{"world":{"gravity":0.35,"light":0.55},"foliage":{"kind":"leaves"}}`
    - experimental `{}`
  - `#[derive(Clone, Debug, PartialEq)] pub struct Resolved { pub id: Option<SpeciesId>, pub name: Option<String>, pub class: ClassId, pub form: Form, pub world: World, pub wood: Wood, pub foliage: Foliage }`
  - `impl Resolved { pub fn get(&self, path: &str) -> Option<Value>; pub fn paths(&self) -> Vec<String> }`. `paths` lists every live path in table order, with `foliage.kind` first in foliage; `get("foliage.kind")` is `Value::Name`.
  - `pub type Prov = std::collections::BTreeMap<String, Layer>;`
  - `pub struct Resolution { pub resolved: Resolved, pub prov: Prov }`
  - `#[derive(Debug, PartialEq)] pub struct LayerError { pub layer: Layer, pub error: SpecError }`, displayed as `species: form.dept is not a field.`
  - `pub fn resolve(species: &Checked, user: Option<&Checked>) -> Result<Resolution, Vec<LayerError>>`
  - `pub fn resolve_specs(species: &SparseSpec, user: Option<&SparseSpec>) -> Result<Resolution, Vec<LayerError>>`: checks both, prefixing each error with its layer, then resolves
- `id` and `name` come from the species layer only.

- [ ] **Step 1: Write the failing tests**

```rust
fn res(species: &str, user: Option<&str>) -> Result<Resolution, Vec<LayerError>> {
    let u = user.map(|u| parse_spec(u).unwrap());
    resolve_specs(&parse_spec(species).unwrap(), u.as_ref())
}
#[test] fn each_value_knows_its_layer() {
    let r = res(r#"{"class":"conifer"}"#, Some(r#"{"form":{"depth":5}}"#)).unwrap();
    assert_eq!(r.prov["form.depth"], Layer::You);
    assert_eq!(r.prov["world.gravity"], Layer::Class);
    assert_eq!(r.prov["form.kids"], Layer::Core);
    assert_eq!(r.resolved.get("foliage.years"), Some(Value::Int(3)));
}
#[test] fn switching_kind_restarts_foliage() {
    let r = res(r#"{"class":"conifer","foliage":{"kind":"leaves","perTip":3}}"#, None).unwrap();
    assert_eq!((r.resolved.foliage.kind(), r.prov["foliage.kind"]), (FoliageKind::Leaves, Layer::Species));
    assert_eq!(r.resolved.get("foliage.perTip"), Some(Value::Int(3)));
    assert!(!r.prov.contains_key("foliage.years"));
}
#[test] fn wrong_kind_is_an_error() {
    let e = res(r#"{"class":"broadleaf","foliage":{"years":2}}"#, None).unwrap_err();
    assert_eq!(e[0].to_string(), "species: foliage.years only exists for foliage kind needles, and this one is leaves.");
}
#[test] fn user_class_wins() { assert_eq!(res(r#"{"class":"conifer"}"#, Some(r#"{"class":"broadleaf"}"#)).unwrap().resolved.class, ClassId::Broadleaf); }
#[test] fn no_class() { assert_eq!(res("{}", None).unwrap_err()[0].to_string(), r#"species: No class: set "class" to one of conifer, broadleaf, experimental."#); }
#[test] fn errors_from_both_layers() { assert_eq!(res(r#"{"class":"conifer","form":{"depth":13}}"#, Some(r#"{"form":{"kids":9}}"#)).unwrap_err().len(), 2); }
```

and in `layers/class.rs`: `#[test] fn class_defaults_are_valid()`: every `CLASSES[i].defaults` passes `parse_spec` and `check`.

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --lib`
- [ ] **Step 3: Implement.** Parse and check the class defaults with `.expect("class defaults are checked by tests")`.
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch08: resolve"`

### Task 2: `flora-resolve`

**Files:**
- Create: `crates/flora-core/src/bin/flora-resolve.rs`, `tests/specs/depth5.json` (`{"form":{"depth":5}}`)
- Modify: `cli.rs` (TOOLS += `("flora-resolve", "resolves a species: every value and who set it")`)
- Test: `crates/flora-core/tests/ch08.rs`

**Interfaces:**
- Usage: `flora-resolve <species|file|-> [--user <file>]` (through `cli::load_spec`) → one line per `paths()` entry: `form.depth = 8 (core)`. Errors → one `LayerError` per line on stderr, exit 1.

- [ ] **Step 1: Write the failing tests**

```rust
const RESOLVE: &str = env!("CARGO_BIN_EXE_flora-resolve");
#[test] fn shows_values_and_layers() {
    let r = run(RESOLVE, &["pine"]);
    ["form.depth = 8 (core)", "world.gravity = 0.9 (class)", "foliage.kind = needles (class)", "foliage.years = 3 (core)"]
        .iter().for_each(|l| assert!(r.out.lines().any(|x| x == *l), "{l}"));
}
#[test] fn a_user_edit_wins() { assert!(run(RESOLVE, &["pine", "--user", &spec("depth5")]).out.contains("form.depth = 5 (you)")); }
#[test] fn help_lists_it() { assert!(run(env!("CARGO_BIN_EXE_flora"), &["--help"]).out.contains("flora-resolve")); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --test ch08`
- [ ] **Step 3: Implement `flora-resolve.rs`**
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch08: flora-resolve"`

### Task 3: Simplify and open the PR

- [ ] Follow the index § PR flow with NN = 08, branch `ch08-layers-1-resolve`.
