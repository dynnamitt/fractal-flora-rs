# Ch07 A species 3: the library: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** named presets ship inside the binary, with ids that never change, and every tool accepts a species id wherever it accepts a file.

**Architecture:** each species is a JSON file compiled in with `include_str!`. They can't be `const` structs, because a `Part` is a map. `SpeciesId` is a `#[serde(transparent)]` newtype (pattern 4) used for `SparseSpec.id` and `Resolved.id`. `cli::load_spec` tries the library first, then a file.

**Tech Stack:** Rust, `serde`.

**Spec:** `book/TOC.md` Part I ch 7. 

## Global Constraints

Everything in `2026-12-14-part-1-index.md` § Global Constraints applies.

## Review Focus

- A file in the working directory named like an id (`./pine`): the library wins. Say so in `load_spec`'s doc comment.
- A library file whose `id` differs from its table key: caught by a test, not at run time.
- `flora-species show nope`: exit 1, listing the known ids.

---

### Task 1: `SpeciesId`, the library, `load_spec`, bins accept ids

**Files:**
- Create: `crates/flora-core/species/pine.json`, `maple.json`, `seeker.json`, `crates/flora-core/src/library.rs`
- Modify: `species/spec.rs` (`id: Option<SpeciesId>`), `species/check.rs` (its `id` field), `cli.rs` (`load_spec`), `bin/flora-species.rs` (`parse` and `check` take their argument through `load_spec`), `lib.rs`
- Test: inline tests in `species/library.rs`

**Interfaces:**
- Produces:
  - `#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)] #[serde(transparent)] pub struct SpeciesId(String);` with `From<&str>`, `Display` and `pub fn as_str(&self) -> &str`
  - `pub const LIBRARY: &[(&str, &str)] = &[("pine", include_str!("../species/pine.json")), ("maple", …), ("seeker", …)];`
  - `pub fn species(id: &str) -> Option<SparseSpec>` (parses; `expect` is safe because tests cover every entry)
  - `pub fn load_spec(arg: &str) -> Result<SparseSpec, Vec<String>>` in `cli`: a library id, else `read_input` then `parse_spec`; errors come back as display strings
- Files: `pine.json` = `{"id":"pine","name":"Bonsai pine, needles","class":"conifer"}`; `maple.json` = `tests/specs/maple.json`; `seeker.json` = `{"id":"seeker","name":"Alien: ground-seeker","class":"experimental","form":{"depth":9,"angle":45},"world":{"gravity":1.2,"light":-0.8},"foliage":{"kind":"leaves","perTip":5,"size":1.4}}`. Later chapters use these ids instead of fixture files.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn every_entry_checks_and_matches_its_key() {
    LIBRARY.iter().for_each(|(key, _)| {
        let s = species(key).unwrap();
        assert_eq!(s.id.as_ref().map(SpeciesId::as_str), Some(*key));
        assert!(check(&s).is_ok(), "{key}");
    });
}
#[test] fn ids_in_order() { assert_eq!(LIBRARY.iter().map(|(k, _)| *k).collect::<Vec<_>>(), ["pine", "maple", "seeker"]); }
#[test] fn unknown_id_falls_through_to_a_file() { assert!(load_spec("no-such-species").is_err()); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --lib species::library`
- [ ] **Step 3: Implement, and route `parse` and `check` through `load_spec`.**
- [ ] **Step 4: Run, expect PASS:** `cargo test` (the earlier chapters' tests must stay green)
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch07: species library, ids accepted by parse and check"`

### Task 2: `flora-species list`, `show`

**Files:**
- Modify: `bin/flora-species.rs`
- Test: `crates/flora-core/tests/ch07.rs`

**Interfaces:**
- Usage: `flora-species list` → `{id:<8}{class:<14}{name}` per entry, in library order. `flora-species show <id>` → `to_json_pretty`. An unknown id → `no species "nope". Known: pine, maple, seeker.`, exit 1.

- [ ] **Step 1: Write the failing tests**

```rust
const SPECIES: &str = env!("CARGO_BIN_EXE_flora-species");
#[test] fn show_parses_back() {
    let r = run(SPECIES, &["show", "pine"]);
    assert_eq!(flora_core::species::spec::parse_spec(&r.out).unwrap(), flora_core::species::library::species("pine").unwrap());
}
#[test] fn lists_in_order() { let ids: Vec<_> = run(SPECIES, &["list"]).out.lines().map(|l| l.split_whitespace().next().unwrap().to_string()).collect(); assert_eq!(ids, ["pine", "maple", "seeker"]); }
#[test] fn unknown_id() { let r = run(SPECIES, &["show", "nope"]); assert_eq!(r.code, 1); assert!(r.err.contains("Known: pine, maple, seeker.")); }
#[test] fn check_takes_an_id() { assert_eq!(run(SPECIES, &["check", "maple"]).out.trim(), "ok"); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --test ch07`
- [ ] **Step 3: Implement `list` and `show`**
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch07: flora-species list, show"`

### Task 3: Simplify and open the PR

- [ ] Follow the index § PR flow with NN = 07, branch `ch07-species-3-library`.
