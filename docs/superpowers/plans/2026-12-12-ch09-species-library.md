# Ch09 The species library: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** named presets ship inside the binary, with ids that never change, and every tool accepts a species id wherever it accepts a file.

**Architecture:** each species is a JSON file compiled in with `include_str!`. They can't be `const` structs, because a `Part` is a map. `SpeciesId` is a `#[serde(transparent)]` newtype (pattern 4) used for `SparseSpec.id` and `Resolved.id`. `cli::load_spec` tries the library first, then a file.

**Tech Stack:** Rust, `serde`.

**Spec:** `book/TOC.md` Part I ch 9. This PR also changes the TOC's "Shows" line for ch 9 (see Task 1).

## Global Constraints

Everything in `2026-12-12-part-1-index.md` § Global Constraints applies.

## Review Focus

- A file in the working directory named like an id (`./pine`): the library wins. Say so in `load_spec`'s doc comment.
- A library file whose `id` differs from its table key: caught by a test, not at run time.
- `flora-species show nope`: exit 1, listing the known ids.

---

### Task 1: `SpeciesId`, the library, `load_spec`, bins accept ids

**Files:**
- Create: `crates/flora-core/species/pine.json`, `maple.json`, `seeker.json`, `crates/flora-core/src/library.rs`
- Modify: `spec.rs` (`id: Option<SpeciesId>`), `check.rs` and `layer.rs` (their `id` fields), `cli.rs` (`load_spec`), bins `flora-parse`, `flora-check`, `flora-resolve`, `flora-advise` (positional argument through `load_spec`), `lib.rs`, `book/TOC.md` ch 9 "Shows" → "species as JSON compiled in with `include_str!`, the `SpeciesId` newtype [P4]."
- Test: inline tests in `library.rs`

**Interfaces:**
- Produces:
  - `#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)] #[serde(transparent)] pub struct SpeciesId(String);` with `From<&str>`, `Display` and `pub fn as_str(&self) -> &str`
  - `pub const LIBRARY: &[(&str, &str)] = &[("pine", include_str!("../species/pine.json")), ("maple", …), ("seeker", …)];`
  - `pub fn species(id: &str) -> Option<SparseSpec>` (parses; `expect` is safe because tests cover every entry)
  - `pub fn load_spec(arg: &str) -> Result<SparseSpec, Vec<String>>` in `cli`: a library id, else `read_input` then `parse_spec`; errors come back as display strings
- Files: `pine.json` and `seeker.json` hold the same JSON as `tests/specs/` of the same name. `maple.json` is `tests/specs/maple.json`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn every_entry_parses_resolves_and_matches_its_key() {
    LIBRARY.iter().for_each(|(key, _)| {
        let s = species(key).unwrap();
        assert_eq!(s.id.as_ref().map(SpeciesId::as_str), Some(*key));
        assert!(resolve_specs(&s, None).is_ok(), "{key}");
    });
}
#[test] fn ids_in_order() { assert_eq!(LIBRARY.iter().map(|(k, _)| *k).collect::<Vec<_>>(), ["pine", "maple", "seeker"]); }
#[test] fn unknown_id_falls_through_to_a_file() { assert!(load_spec("no-such-species").is_err()); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --lib library`
- [ ] **Step 3: Implement, and switch the four bins to `load_spec`.** `--user` stays a file.
- [ ] **Step 4: Run, expect PASS:** `cargo test` (the earlier chapters' tests must stay green)
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch09: species library, ids accepted everywhere"`

### Task 2: `flora-species`

**Files:**
- Create: `crates/flora-core/src/bin/flora-species.rs`
- Modify: `cli.rs` (TOOLS += `("flora-species", "lists the species library, or shows one")`)
- Test: `crates/flora-core/tests/ch09.rs`

**Interfaces:**
- Usage: `flora-species` → `{id:<8}{class:<14}{name}` per entry, in library order. `flora-species show <id>` → `to_json_pretty`. An unknown id → `no species "nope". Known: pine, maple, seeker.`, exit 1.

- [ ] **Step 1: Write the failing tests**

```rust
const SPECIES: &str = env!("CARGO_BIN_EXE_flora-species");
#[test] fn show_parses_back() {
    let r = run(SPECIES, &["show", "pine"]);
    assert_eq!(flora_core::spec::parse_spec(&r.out).unwrap(), flora_core::library::species("pine").unwrap());
}
#[test] fn lists_in_order() { let ids: Vec<_> = run(SPECIES, &[]).out.lines().map(|l| l.split_whitespace().next().unwrap().to_string()).collect(); assert_eq!(ids, ["pine", "maple", "seeker"]); }
#[test] fn unknown_id() { let r = run(SPECIES, &["show", "nope"]); assert_eq!(r.code, 1); assert!(r.err.contains("Known: pine, maple, seeker.")); }
#[test] fn resolve_takes_an_id() { assert!(run(env!("CARGO_BIN_EXE_flora-resolve"), &["maple"]).out.contains("form.phyllo = decussate (species)")); }
#[test] fn help_lists_it() { assert!(run(env!("CARGO_BIN_EXE_flora"), &["--help"]).out.contains("flora-species")); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --test ch09`
- [ ] **Step 3: Implement `flora-species.rs`**
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch09: flora-species"`

### Task 3: Simplify and open the PR

- [ ] Follow the index § PR flow with NN = 09, branch `ch09-species-library`.
