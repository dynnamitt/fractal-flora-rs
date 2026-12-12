# Ch08 Classes and advice: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** classes add natural ranges and expected kinds. Leaving them produces warnings; a value outside every natural class is an alien trait. Advice never blocks.

**Architecture:** `Class` grows `label`, `natural`, `ranges` and `kinds`, and stays const data; experimental is `..EMPTY` (pattern 2). Each advice rule is a plain `fn(&Resolved, &Class) -> Vec<Advice>` listed in a const table (pattern 16); `advise` runs the tables with `flat_map`.

**Tech Stack:** Rust, std only.

**Spec:** `book/TOC.md` Part I ch 8

## Global Constraints

Everything in `2026-12-12-part-1-index.md` § Global Constraints applies.

## Review Focus

- A value exactly on a natural bound (`kids: 3` in a conifer) gives no warning.
- Experimental has no ranges or kinds (an empty `kinds` means "any kind"), so it gets no warnings; it can still have alien traits.
- A path that only some natural classes have a range for (`form.angle`) can never be alien.
- An invalid spec: `flora-advise` exits 1 with the errors, the same as `flora-check`.

---

### Task 1: Full `Class`, `Advice`, rule tables, `advise`

**Files:**
- Create: `crates/flora-core/src/advice.rs`
- Modify: `crates/flora-core/src/class.rs`, `lib.rs`
- Test: inline tests in `advice.rs`

**Interfaces:**
- Consumes: `layer::{Resolved, resolve_specs}`, `class::{class, CLASSES}`, `kinds::{ClassId, FoliageKind, Named}`, `schema::Value::as_f64`
- Produces:
  - `pub struct Range { pub path: &'static str, pub min: f64, pub max: f64 }`
  - `pub struct Class { pub id: ClassId, pub label: &'static str, pub natural: bool, pub defaults: &'static str, pub ranges: &'static [Range], pub kinds: &'static [FoliageKind] }` and `const EMPTY: Class`
    - conifer, label `"Conifer"`, natural; ranges `form.kids` 2–3, `form.angle` 40–90, `world.gravity` 0.2–1.5, `world.light` 0–1.2, `form.depth` 4–10; kinds needles, none
    - broadleaf, label `"Broadleaf tree"`, natural; ranges `form.kids` 2–3, `form.angle` 20–70, `world.gravity` 0–1.2, `world.light` 0–1.2, `form.depth` 5–12; kinds leaves, none
    - experimental, label `"Experimental (alien)"`, `..EMPTY`
  - `#[derive(Debug, PartialEq)] pub struct Advice { pub path: String, pub msg: String }`
  - `pub struct Report { pub warnings: Vec<Advice>, pub alien: Vec<Advice> }`
  - `pub type Rule = fn(&Resolved, &Class) -> Vec<Advice>;`, `pub const WARNINGS: &[Rule] = &[outside_natural, unusual_kind];`, `pub const ALIEN: &[Rule] = &[outside_every_natural];`
  - `pub fn advise(r: &Resolved) -> Report`
- Messages (the class label in lower case):
  - `form.kids = 4 is outside the natural conifer range 2–3.`
  - `foliage leaves is unusual for a conifer (expects needles or none).`
  - `world.light = -0.8: no natural class goes there.` This applies to a path only when every natural class has a range for it and the value is outside all of them.

- [ ] **Step 1: Write the failing tests**

```rust
fn report(json: &str) -> Report { advise(&resolve_specs(&parse_spec(json).unwrap(), None).unwrap().resolved) }
#[test] fn outside_a_natural_range() { assert_eq!(report(r#"{"class":"conifer","form":{"kids":4}}"#).warnings[0].msg, "form.kids = 4 is outside the natural conifer range 2–3."); }
#[test] fn on_the_bound_is_fine() { assert!(report(r#"{"class":"conifer","form":{"kids":3}}"#).warnings.is_empty()); }
#[test] fn unusual_kind() { assert_eq!(report(r#"{"class":"conifer","foliage":{"kind":"leaves"}}"#).warnings[0].path, "foliage.kind"); }
#[test] fn seeker_is_alien_on_light() {
    let r = report(r#"{"class":"experimental","world":{"gravity":1.2,"light":-0.8}}"#);
    assert!(r.warnings.is_empty());
    assert_eq!(r.alien, vec![Advice { path: "world.light".into(), msg: "world.light = -0.8: no natural class goes there.".into() }]);
}
#[test] fn angle_is_never_alien() { assert!(report(r#"{"class":"experimental","form":{"angle":5}}"#).alien.is_empty()); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --lib advice`
- [ ] **Step 3: Implement**
- [ ] **Step 4: Run, expect PASS** (all of `cargo test`, since `Class` changed shape)
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch08: classes and advice"`

### Task 2: `flora-advise`

**Files:**
- Create: `crates/flora-core/src/bin/flora-advise.rs`, `tests/specs/seeker.json` (`{"id":"seeker","name":"Alien: ground-seeker","class":"experimental","form":{"depth":9,"angle":45},"world":{"gravity":1.2,"light":-0.8},"foliage":{"kind":"leaves","perTip":5,"size":1.4}}`)
- Modify: `cli.rs` (TOOLS += `("flora-advise", "warnings and alien traits; never blocks")`)
- Test: `crates/flora-core/tests/ch08.rs`

**Interfaces:**
- Usage: `flora-advise <file|-> [--user <file>]` → lines `warning: <msg>` then `alien: <msg>`, or `no advice`; exit 0. An invalid spec → errors, exit 1.

- [ ] **Step 1: Write the failing tests**

```rust
const ADVISE: &str = env!("CARGO_BIN_EXE_flora-advise");
#[test] fn seeker_is_alien() { let r = run(ADVISE, &[&spec("seeker")]); assert_eq!(r.code, 0); assert!(r.out.contains("alien: world.light = -0.8")); }
#[test] fn pine_needs_no_advice() { assert_eq!(run(ADVISE, &[&spec("pine")]).out.trim(), "no advice"); }
#[test] fn invalid_spec_still_fails() { assert_eq!(run(ADVISE, &[&spec("bad-values")]).code, 1); }
#[test] fn help_lists_it() { assert!(run(env!("CARGO_BIN_EXE_flora"), &["--help"]).out.contains("flora-advise")); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --test ch08`
- [ ] **Step 3: Implement `flora-advise.rs`**
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch08: flora-advise"`

### Task 3: Simplify and open the PR

- [ ] Follow the index § PR flow with NN = 08, branch `ch08-classes-advice`.
