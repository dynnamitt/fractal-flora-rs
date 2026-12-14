# Ch11 Out to the engine: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** one place turns a resolved species and a seed into the flat parameter set that Part III's `build` will take, and `prepare` is Part I's one public entry.

**Architecture:** `Engine::new(&Resolved, Seed)` copies the module fields into one flat struct. Foliage stays a `Foliage` value, because its fields depend on the kind, and an enum says that better than `Option`s. `Engine` derives `Serialize`, so the binary prints it as JSON. `prepare` is `resolve_specs` followed by `Engine::new`.

**Tech Stack:** Rust, `serde`, `serde_json`.

**Spec:** `book/TOC.md` Part I ch 11

## Global Constraints

Everything in `2026-12-14-part-1-index.md` § Global Constraints applies.

## Review Focus

- `--seed` that isn't a `u32` (`abc`, `-1`, `4294967296`): usage error, exit 2.
- `--seed` given twice, or with no value: usage error, exit 2.
- An invalid spec: exit 1 with the layer errors; no engine is printed.

---

### Task 1: `Seed`, `Engine`, `prepare`, `Serialize` for kinds and foliage

**Files:**
- Create: `crates/flora-core/src/engine.rs`
- Modify: `schema/kinds.rs` (`kebab_enum!` also generates `Serialize`, as the name string), `schema/fields.rs`/`schema/variant.rs` (`Serialize` on the module structs, with `per_tip` written as `perTip`; `Foliage` written as `{"kind": "...", ...fields}`), `lib.rs`
- Test: inline tests in `engine.rs`

**Interfaces:**
- Consumes: `layers::resolve::{Resolved, resolve_specs, LayerError}`, `species::spec::SparseSpec`, `species::library::species`, `schema::variant::Foliage`, `schema::kinds::Phyllo`
- Produces:
  - `#[derive(Clone, Copy, Debug, PartialEq)] pub struct Seed(pub u32);` and `pub const DEFAULT_SEED: Seed = Seed(7);`
  - `#[derive(Clone, Debug, PartialEq, Serialize)] pub struct Engine { pub seed: u32, pub depth: u8, pub kids: u8, pub phyllo: Phyllo, pub angle: f64, pub gravity: f64, pub light: f64, pub domes: bool, pub foliage: Foliage }`
  - `impl Engine { pub fn new(r: &Resolved, seed: Seed) -> Engine }`
  - `pub fn prepare(species: &SparseSpec, user: Option<&SparseSpec>, seed: Seed) -> Result<Engine, Vec<LayerError>>`

- [ ] **Step 1: Write the failing tests**

```rust
fn engine(id: &str, seed: u32) -> Engine { Engine::new(&resolve_specs(&species(id).unwrap(), None).unwrap().resolved, Seed(seed)) }
#[test] fn fields_arrive_flat() {
    let e = engine("seeker", 7);
    assert_eq!((e.depth, e.light, e.domes), (9, -0.8, false));
    assert_eq!(e.foliage.get("perTip"), Some(Value::Int(5)));
}
#[test] fn seed_changes_only_the_seed() { assert_eq!(Engine { seed: 7, ..engine("pine", 8) }, engine("pine", 7)); }
#[test] fn foliage_json_carries_its_kind() {
    assert_eq!(serde_json::to_value(engine("pine", 7)).unwrap()["foliage"], serde_json::json!({"kind": "needles", "years": 3, "len": 3.2}));
}
#[test] fn prepare_grows_or_refuses() {
    assert_eq!(prepare(&species("pine").unwrap(), None, Seed(7)).unwrap().depth, 8);
    let e = prepare(&parse_spec(r#"{"class":"conifer","form":{"depth":13}}"#).unwrap(), None, Seed(7)).unwrap_err();
    assert_eq!(e[0].to_string(), "species: form.depth = 13 is outside the hard range 1–12.");
}
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --lib engine`
- [ ] **Step 3: Implement**
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch11: Engine and prepare"`

### Task 2: `flora-engine`

**Files:**
- Create: `crates/flora-core/src/bin/flora-engine.rs`
- Modify: `cli.rs` (TOOLS += `("flora-engine", "the flat parameters a tree grows from")`)
- Test: `crates/flora-core/tests/ch11.rs`

**Interfaces:**
- Usage: `flora-engine <species|file|-> [--seed N] [--user <file>]` → pretty JSON of `Engine`, exit 0; the seed defaults to `DEFAULT_SEED`.

- [ ] **Step 1: Write the failing tests**

```rust
const ENGINE: &str = env!("CARGO_BIN_EXE_flora-engine");
#[test] fn pine_at_seed_7() {
    let v: serde_json::Value = serde_json::from_str(&run(ENGINE, &["pine", "--seed", "7"]).out).unwrap();
    assert_eq!((v["seed"].as_u64(), v["domes"].as_bool(), v["foliage"]["kind"].as_str()), (Some(7), Some(false), Some("needles")));
}
#[test] fn bad_seeds_are_usage_errors() {
    ["abc", "-1", "4294967296"].iter().for_each(|s| assert_eq!(run(ENGINE, &["pine", "--seed", s]).code, 2, "{s}"));
    assert_eq!(run(ENGINE, &["pine", "--seed"]).code, 2);
}
#[test] fn invalid_spec() { assert_eq!(run(ENGINE, &[&spec("bad-values")]).code, 1); }
#[test] fn help_lists_it() { assert!(run(env!("CARGO_BIN_EXE_flora"), &["--help"]).out.contains("flora-engine")); }
```

- [ ] **Step 2: Run, expect FAIL:** `cargo test -p flora-core --test ch11`
- [ ] **Step 3: Implement `flora-engine.rs`**
- [ ] **Step 4: Run, expect PASS**
- [ ] **Step 5: Commit:** `git add -A && git commit -m "ch11: flora-engine"`

### Task 3: Simplify and open the PR

- [ ] Follow the index § PR flow with NN = 11, branch `ch11-out-to-the-engine`.
