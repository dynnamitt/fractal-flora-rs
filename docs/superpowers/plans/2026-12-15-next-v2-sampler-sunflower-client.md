# next-v2: sampler, sunflower, zig client — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `cargo run --bin sampler -- species.json` reads a species in the full JS schema, reports every error well, writes a low-poly sunflower (stem tube + head ball + hexa leaves) as `.obj`; a Zig/raylib/flecs client draws the same mesh straight from the Rust lib through a C ABI.

**Architecture:** `flora-core` (lib + the one binary `sampler`) owns species parsing/resolving/advice (`species/`) and geometry (`mesh/`). `flora-ffi` is a thin `staticlib` that hands a `Mesh` across the C ABI with one free. `client/` is a copy of `../zig-rayflecs` whose `build.zig` runs cargo, links the staticlib and embeds `examples/sunflower.json`.

**Tech Stack:** Rust 1.94 / edition 2024, serde + serde_json, insta (dev). Zig 0.17.1, raylib-zig 6.2, zflecs (pins copied from zig-rayflecs).

**Spec:** the user's request of 2026-12-15 (this branch: `next-v2`) and, for every field, range, default, class and message, `../fract-tree-gen/src/core/schema.js` (read-only reference) plus `LEAD_MIN`/`sideMax` in `../fract-tree-gen/src/core/tree.js:4`.

## Global Constraints

- Branch `next-v2`, cut from `main`. One PR at the end.
- The only CLI is `cargo run --bin sampler -- <species.json>`. No other binaries, subcommands or flags. This plan replaces the `cli::finish`/`cli::TOOLS`/`chNN.rs` conventions in `CLAUDE.md`.
- The lib starts fresh: Task 1 deletes everything under `crates/flora-core/src` and `crates/flora-core/tests`.
- Crates: `serde` (derive), `serde_json`, `insta` (dev only). Ask before adding any other (no `libm`, no `cbindgen`, no `thiserror`).
- Schema is copied from `schema.js`, minus what the mesh doesn't need: `name`, `bark`, `lineage`, `view` and `bred` are read as `IgnoredAny` and dropped, so JS species still load (any other unknown key is still refused). Was: modules form, world, noise, wood, bark (variant, 7 kinds, no fields), foliage (variant: needles, leaves, mixed = union, none); every hard range and default; classes conifer, broadleaf, shrub, herb, experimental, reference with their defaults, natural ranges and kinds; `CORE_KIND` bark smooth / foliage none. JSON names keep their JS spelling (`lenSide`, `perTip`). Labels, tiers, units, steps and `scale` are UI metadata: not copied.
- JS `int` → `u32`, `num` → `f64`, `bool` → `bool`, `enum` → a Rust enum with `#[serde(rename_all = "lowercase")]`.
- Not built here: the user layer, provenance, `sparse()`, the kind-switch info message, `toEngine`, species presets as a library.
- Messages are full sentences ending in `.`; numbers print with Rust `{}` (`0.9`, `2`, `-0.8`); ranges use an en dash `1–12`; names in kind messages use `“ ”` as the JS does.
- Style (`CLAUDE.md` § Style): iterator pipelines, `fold`/`try_fold`, `fn with(&self, …) -> Result<Self, …>` instead of `&mut self` setters, names spelled out. Tunables in a named-const block at the top of each file; public items get `///` docs (summary, params, returns).
- Low-poly contract: every tube and the ball have exactly 6 segments around (`SIDES = 6`). Leaves are hexagons.
- Meshes: `f32`, Y up, centimetres, counter-clockwise front faces. No colours: every vertex carries a `Part` id, and the client picks the colours; the OBJ writes one `g <part>` group per run of faces.
- Simplify gates: after Tasks 4, 6 and 8 run `/simplify` on that part's diff and commit `simplify(<scope>): <what changed>` (`--allow-empty` if nothing changed). Scopes: `input`, `mesh`, `client`.
- Every commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` pass; from Task 8 also `zig build test` and `zig fmt --check build.zig src` in `client/`.

## Review Focus

1. **Input named `*.obj`** — `sampler plant.obj` would write its output over its input. Expect a refusal, exit 1, file untouched. Test in Task 6.
2. **Not-an-object input** (`[]`, `""`, empty file, `null`) — expect serde's message on stderr and exit 1, never a panic. Test in Task 4.
3. **A layer switches foliage kind** — herb class sets leaves `perTip: 3`; a species saying `"foliage": {"kind": "needles"}` must get needle defaults and no leaf fields. Test in Task 2.
4. **No leaves** (`foliage.kind` none or needles, or `perTip: 0`) — still a valid sunflower: stem and head only. Test in Task 6.
5. **Bad bytes across the C ABI** (invalid UTF-8, `len` 0 with a null pointer) — expect an error string, never a crash. Test in Task 7.

---

## File map

```
Cargo.toml                                  members += crates/flora-ffi
examples/sunflower.json                     the sample species (Task 4)
crates/flora-core/Cargo.toml                deps serde, serde_json; dev insta
crates/flora-core/src/lib.rs                pub mod species; pub mod mesh;
crates/flora-core/src/species/mod.rs        SparseSpec, Resolved, Foliage, SpecError, parse, load
crates/flora-core/src/species/kinds.rs      Phyllo, Taper, FoliageKind, Class, Choice
crates/flora-core/src/species/fields.rs     fields! macro; Form, World, Noise, Wood, Needles, Leaves (+ Sparse*)
crates/flora-core/src/species/classes.rs    ClassRules, Class::rules, Advice, advise
crates/flora-core/src/mesh/mod.rs           Part, Mesh, vector helpers
crates/flora-core/src/mesh/shapes.rs        tube, ball, hexa_leaf
crates/flora-core/src/mesh/sunflower.rs     sunflower, azimuths
crates/flora-core/src/mesh/obj.rs           to_obj
crates/flora-core/src/bin/sampler.rs        the CLI
crates/flora-core/tests/sampler.rs          runs env!("CARGO_BIN_EXE_sampler")
crates/flora-core/tests/js_species.rs       repo-only parity with species.js
crates/flora-core/tests/inputs/*.json       bad/edge inputs
crates/flora-core/tests/species/*.json      the 11 JS species as JSON
crates/flora-ffi/{Cargo.toml,src/lib.rs}    staticlib: flora_sample, flora_mesh_free
client/{build.zig,build.zig.zon,src/*.zig}  from ../zig-rayflecs
```

---

### Task 1: Fresh crate, kinds and field modules

**Files:**
- Delete: `crates/flora-core/src/**`, `crates/flora-core/tests/**`
- Modify: `crates/flora-core/Cargo.toml` (serde with `derive`, serde_json; `[dev-dependencies] insta`)
- Create: `crates/flora-core/src/lib.rs`, `src/species/mod.rs` (only `pub mod kinds; pub mod fields;` for now), `src/species/kinds.rs`, `src/species/fields.rs`

**Interfaces:**
- Produces (`kinds.rs`), each `#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]`, lowercase serde names, variants in `schema.js` order:
  `Phyllo {Planar, Golden, Decussate, Random}`, `Taper {Continuous, Stepped}`, `BarkKind {Plates, Smooth, Birch, Oak, Beech, Cherry, Plane}`, `FoliageKind {Needles, Leaves, Mixed, None}`, `Class {Conifer, Broadleaf, Shrub, Herb, Experimental, Reference}`.
- Produces (`fields.rs`): `macro_rules! fields` (crate-private) and, per module, two structs plus an impl:
  - `pub struct Form { pub depth: u32, … }` — `Clone, Copy, Debug, PartialEq, Serialize`, serde names = JSON names; `impl Default` from the JS defaults.
  - `pub struct SparseForm { pub depth: Option<u32>, … }` — `Clone, Debug, Default, PartialEq, Deserialize`, `#[serde(deny_unknown_fields)]`, same JSON names.
  - `impl Form { pub const MODULE: &str = "form"; pub const FIELD_NAMES: &[&str]; pub fn with(&self, sparse: &SparseForm) -> Result<Form, Vec<String>>; pub fn number(&self, json_name: &str) -> Option<f64> }`
  - Same for `World` (`"world"`), `Noise` (`"noise"`), `Wood` (`"wood"`), `Needles` and `Leaves` (both `MODULE = "foliage"`).
  - `with` checks every given value against its hard range and returns **all** failures; `number` returns numeric fields (u32 and f64) as `f64`, `None` for bool/enum/unknown names.

Macro input: one line per field, the Rust name, the JSON name, the type, the default and, for numbers, the hard range. Copy every field from `schema.js:9-66`:

```rust
fields! {
    /// Relative rules, measured in the parent branch's own frame.
    Form, SparseForm, "form" {
        depth "depth": u32 = 8, 1..=12;
        phyllo "phyllo": Phyllo = Phyllo::Golden;
        len_side "lenSide": f64 = 0.618, 0.3..=1.0;
        // … every field of form
    }
}
```

- [ ] **Step 1: Write the failing tests** (in `fields.rs` `#[cfg(test)]`)

```rust
#[test] fn defaults_match_the_js() {
    let f = Form::default();
    assert_eq!((f.depth, f.kids, f.phyllo, f.angle, f.rad_side), (8, 2, Phyllo::Golden, 55.0, 0.618));
    assert_eq!(Needles::default().years, 3);
    assert_eq!(Leaves::default().per_tip, 7);
    assert!(!Wood::default().domes);
}
#[test] fn with_reports_every_range_error() {
    let sparse: SparseForm = serde_json::from_str(r#"{"depth":14,"angle":-1,"kids":3}"#).unwrap();
    assert_eq!(Form::default().with(&sparse).unwrap_err(), [
        "form.depth = 14 is outside the hard range 1–12.",
        "form.angle = -1 is outside the hard range 0–120.",
    ]);
}
#[test] fn with_applies_only_given_fields() {
    let sparse: SparseForm = serde_json::from_str(r#"{"kids":3}"#).unwrap();
    assert_eq!(Form::default().with(&sparse).unwrap(), Form { kids: 3, ..Form::default() });
}
#[test] fn json_names_keep_their_js_spelling() {
    assert!(Form::FIELD_NAMES.contains(&"lenSide"));
    assert!(Leaves::FIELD_NAMES.contains(&"perTip"));
    let e = serde_json::from_str::<SparseForm>(r#"{"len_side":0.5}"#).unwrap_err().to_string();
    assert!(e.contains("unknown field `len_side`"), "{e}");
}
#[test] fn number_reads_ints_and_floats() {
    assert_eq!(Form::default().number("kids"), Some(2.0));
    assert_eq!(Form::default().number("phyllo"), None);
}
```

Error order = field declaration order.

- [ ] **Step 2:** `cargo test -p flora-core --lib` — FAIL (types missing).
- [ ] **Step 3:** Implement `kinds.rs`, the `fields!` macro and the six invocations.
- [ ] **Step 4:** `cargo test -p flora-core --lib` — PASS.
- [ ] **Step 5: Commit** `input: fresh crate; kinds and field modules from the JS schema`

---

### Task 2: Parse and resolve a species

**Files:**
- Modify: `crates/flora-core/src/species/mod.rs`
- Test: `#[cfg(test)]` in `species/mod.rs`

**Interfaces:**
- Consumes: Task 1 types.
- Produces:
  - `pub struct SparseSpec { pub id: Option<String>, pub name: Option<String>, pub class: Class, pub form: Option<SparseForm>, pub world: Option<SparseWorld>, pub noise: Option<SparseNoise>, pub wood: Option<SparseWood>, pub bark: Option<SparseBark>, pub foliage: Option<SparseFoliage> }` — `Deserialize`, `deny_unknown_fields`. `class` is required.
  - `pub struct SparseBark { pub kind: Option<BarkKind> }` — `deny_unknown_fields`.
  - `pub struct SparseFoliage { pub kind: Option<FoliageKind>, #[serde(flatten)] pub fields: serde_json::Map<String, serde_json::Value> }` — the fields are checked against the resolved kind, so they stay untyped here.
  - `pub enum Foliage { Needles(Needles), Leaves(Leaves), Mixed { needles: Needles, leaves: Leaves }, None }` — serializes as `{"kind":"leaves","perTip":7,"size":2.2}` (internally tagged; `Mixed` flattens both).
  - `impl Foliage { pub fn kind(&self) -> FoliageKind; pub fn leaves(&self) -> Option<&Leaves>; pub fn with(&self, sparse: &SparseFoliage) -> Result<Foliage, Vec<String>> }`
  - `pub struct Resolved { pub id: Option<String>, pub name: Option<String>, pub class: Class, pub form: Form, pub world: World, pub noise: Noise, pub wood: Wood, pub bark: BarkKind, pub foliage: Foliage }` — `Clone, Debug, PartialEq, Serialize`.
  - `impl Resolved { pub fn core(class: Class) -> Resolved; pub fn with(&self, layer: &SparseSpec) -> Result<Resolved, Vec<String>>; pub fn number(&self, path: &str) -> Option<f64> }` — `core` uses defaults, bark `Smooth`, foliage `None`; `with` collects errors from **all** modules before failing; `number("form.kids")` dispatches by module.
  - `pub enum SpecError { Json(serde_json::Error), Invalid(Vec<String>) }` with `Display` (`Json`: serde's text; `Invalid`: messages joined by `\n`) and `std::error::Error`.
  - `pub fn parse(json: &str) -> Result<SparseSpec, SpecError>` — `serde_json::from_str`; keeps serde's line/column.
  - `pub fn load(json: &str) -> Result<Resolved, SpecError>` — `parse`, then `[class layer, spec].try_fold(Resolved::core(class), …)`. The class layer comes from `Class::rules().defaults` (Task 3); until Task 3 lands, use an empty layer.
  - `id`/`name` are taken from the species layer only.

Foliage `with`: a `kind` that differs from the current one restarts from that kind's defaults. Then each key of `fields`: belongs to the current kind (`Needles::FIELD_NAMES`, `Leaves::FIELD_NAMES`, both for mixed) → deserialize those keys with `serde_json::from_value` into `SparseNeedles`/`SparseLeaves` (prefix serde errors with `foliage: `) and apply `with`; belongs to another kind → `foliage.years only exists for foliage kind needles or mixed, and this one is leaves.`; otherwise `foliage.colour is not a field.`

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn an_empty_species_is_the_core() {
    assert_eq!(load(r#"{"class":"experimental"}"#).unwrap(), Resolved::core(Class::Experimental));
}
#[test] fn errors_from_every_module_come_together() {
    let e = load(r#"{"class":"experimental","form":{"depth":0},"world":{"light":9}}"#).unwrap_err();
    assert_eq!(e.to_string(), "form.depth = 0 is outside the hard range 1–12.\nworld.light = 9 is outside the hard range -1–1.5.");
}
#[test] fn shape_errors_say_where() {
    let e = load("{\"class\":\"experimental\",\n\"form\":{\"dept\":3}}").unwrap_err().to_string();
    assert!(e.contains("unknown field `dept`") && e.contains("line 2"), "{e}");
}
#[test] fn class_is_required_and_named() {
    assert!(load("{}").unwrap_err().to_string().contains("missing field `class`"));
    assert!(load(r#"{"class":"tree"}"#).unwrap_err().to_string().contains("unknown variant `tree`"));
}
#[test] fn foliage_fields_belong_to_their_kind() {
    let e = load(r#"{"class":"experimental","foliage":{"kind":"leaves","years":2,"colour":1}}"#).unwrap_err();
    assert_eq!(e.to_string(), "foliage.years only exists for foliage kind needles or mixed, and this one is leaves.\nfoliage.colour is not a field.");
}
#[test] fn mixed_takes_both_field_sets() {
    let r = load(r#"{"class":"experimental","foliage":{"kind":"mixed","years":2,"perTip":3}}"#).unwrap();
    assert_eq!(r.foliage, Foliage::Mixed { needles: Needles { years: 2, ..Needles::default() }, leaves: Leaves { per_tip: 3, ..Leaves::default() } });
}
#[test] fn foliage_serializes_flat_with_its_kind() {
    let json = serde_json::to_value(Foliage::Leaves(Leaves::default())).unwrap();
    assert_eq!(json, serde_json::json!({"kind":"leaves","perTip":7,"size":2.2}));
}
```

- [ ] **Step 2:** `cargo test -p flora-core --lib species` — FAIL.
- [ ] **Step 3:** Implement as above.
- [ ] **Step 4:** `cargo test -p flora-core --lib` — PASS.
- [ ] **Step 5: Commit** `input: parse and resolve a species, every error at once`

---

### Task 3: Classes and advice

**Files:**
- Create: `crates/flora-core/src/species/classes.rs`; `crates/flora-core/tests/js_species.rs`; `crates/flora-core/tests/species/*.json` (11 files)
- Modify: `species/mod.rs` (`load` uses the class layer)

**Interfaces:**
- Produces:
  - `pub struct ClassRules { pub label: &'static str, pub natural: bool, pub defaults: &'static str, pub ranges: &'static [(&'static str, f64, f64)], pub bark_kinds: &'static [BarkKind], pub foliage_kinds: &'static [FoliageKind] }`
  - `impl Class { pub const ALL: [Class; 6]; pub fn rules(self) -> &'static ClassRules }` — copy `schema.js:72-101` exactly; `defaults` is that class's JS `defaults` as a JSON string **including** `"class":"<itself>"`, so it parses as a `SparseSpec`.
  - `pub struct Advice { pub warnings: Vec<String>, pub alien: Vec<String> }`
  - `pub fn advise(resolved: &Resolved) -> Advice` — port of `schema.js:142-152`; `LEAD_MIN = 0.4`, `side_max(kids) = sqrt((1 - LEAD_MIN²) / (kids - 1))`; alien paths in first-seen order over the natural classes' `ranges` (conifer, broadleaf, shrub, herb), then bark, then foliage.
- Messages (exact):
  - `form.kids = 5 is outside the natural conifer range 2–3.` (label lowercased)
  - `foliage “needles” is unusual for a herb or flower (expects leaves or none).`
  - `form.curl = 20 (no natural class goes there)` / `bark birch (no natural class has it)` (alien lines: no full stop, as the JS)
  - `With 3 children per fork, the side ratio is capped at 0.648 so the leader keeps 40% of the radius.` (`{:.3}`)

Fixtures: write each entry of `../fract-tree-gen/src/core/species.js` as `tests/species/<id>.json`, dropping `view`.

- [ ] **Step 1: Write the failing tests**

`classes.rs`:
```rust
#[test] fn every_class_layer_parses_and_resolves() {
    Class::ALL.iter().for_each(|&c| {
        let layer = parse(c.rules().defaults).unwrap();
        assert_eq!(layer.class, c);
        assert!(Resolved::core(c).with(&layer).is_ok(), "{c:?}");
    });
}
#[test] fn herb_defaults_reach_the_species() {
    let r = load(r#"{"class":"herb"}"#).unwrap();
    assert!(r.wood.domes);
    assert_eq!(r.foliage, Foliage::Leaves(Leaves { per_tip: 3, size: 1.2 }));
}
#[test] fn switching_kind_drops_the_class_fields() {
    let r = load(r#"{"class":"herb","foliage":{"kind":"needles"}}"#).unwrap();
    assert_eq!(r.foliage, Foliage::Needles(Needles::default()));
}
#[test] fn natural_ranges_warn() {
    let a = advise(&load(r#"{"class":"conifer","form":{"kids":5}}"#).unwrap());
    assert!(a.warnings.contains(&"form.kids = 5 is outside the natural conifer range 2–3.".into()));
}
#[test] fn side_ratio_is_capped() {
    let a = advise(&load(r#"{"class":"experimental","form":{"kids":3,"radSide":0.7}}"#).unwrap());
    assert_eq!(a.warnings, ["With 3 children per fork, the side ratio is capped at 0.648 so the leader keeps 40% of the radius."]);
}
```

`tests/js_species.rs` (repo-only parity):
```rust
#[test] fn every_js_species_loads_cleanly() { /* each tests/species/*.json: load(..).is_ok() */ }
#[test] fn seeker_is_alien_on_curl_and_light() {
    assert_eq!(advise(&load(SEEKER).unwrap()).alien, [
        "form.curl = 20 (no natural class goes there)",
        "world.light = -0.8 (no natural class goes there)",
    ]);
}
```

- [ ] **Step 2:** `cargo test -p flora-core` — FAIL.
- [ ] **Step 3:** Implement `classes.rs`; `load` folds `[class layer, spec]`.
- [ ] **Step 4:** `cargo test -p flora-core` — PASS.
- [ ] **Step 5: Commit** `input: classes, natural ranges and advice; the JS species as fixtures`

---

### Task 4: `sampler`, part one (species in, resolved out)

**Files:**
- Create: `crates/flora-core/src/bin/sampler.rs`, `crates/flora-core/tests/sampler.rs`, `crates/flora-core/tests/inputs/{not-object.json,empty.json,two-errors.json}`, `examples/sunflower.json`

**Interfaces:**
- Consumes: `species::{load, advise, SpecError}`.
- Produces the CLI contract later tasks extend:
  - `sampler <file>` → exit 0, stdout = `serde_json::to_string_pretty(&resolved)` + `\n`; stderr = one `warning: …` line per warning, then one `alien: …` line per alien trait.
  - Invalid species → exit 1, stderr = the `SpecError` text. Unreadable file → exit 1, `cannot read <file>: <io error>.`
  - Not exactly one argument → exit 2, stderr `usage: sampler <species.json>`.
- `main` is `fn main() -> ExitCode`; logic in `fn run(args: &[String]) -> Result<Sampled, (u8, String)>` so the exit paths stay in one place. Exit codes are named consts.

`examples/sunflower.json`:
```json
{
  "id": "sunflower",
  "name": "Sunflower",
  "class": "herb",
  "form": { "trunkLen": 40, "baseR": 1.2, "angle": 50 },
  "foliage": { "perTip": 8, "size": 5 }
}
```

- [ ] **Step 1: Write the failing tests** (`tests/sampler.rs`, a local `run(args) -> (i32, String, String)` helper over `std::process::Command::new(env!("CARGO_BIN_EXE_sampler"))`; paths via `env!("CARGO_MANIFEST_DIR")`)

```rust
#[test] fn sunflower_resolves_without_advice() {
    let (code, out, err) = run(&[SUNFLOWER]);
    assert_eq!((code, err.as_str()), (0, ""));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!((v["form"]["trunkLen"].as_f64(), v["foliage"]["perTip"].as_u64()), (Some(40.0), Some(8)));
}
#[test] fn two_bad_fields_give_two_lines() { /* two-errors.json → code 1, err has 2 lines */ }
#[test] fn not_an_object_is_an_error_not_a_panic() { /* not-object.json (`[]`) and empty.json → code 1, err non-empty, no "panicked" */ }
#[test] fn advice_goes_to_stderr() { /* tests/species/seeker.json → code 0, err has 2 lines starting "alien: " */ }
#[test] fn missing_file_names_it() { /* "nope.json" → code 1, err contains "cannot read nope.json" */ }
#[test] fn wrong_argument_count_is_usage() { /* [] and [a, b] → code 2, err contains "usage: sampler" */ }
```

- [ ] **Step 2:** `cargo test -p flora-core --test sampler` — FAIL.
- [ ] **Step 3:** Implement `sampler.rs`.
- [ ] **Step 4:** `cargo test` — PASS. Then by hand: `cargo run --bin sampler -- examples/sunflower.json` prints the resolved JSON.
- [ ] **Step 5: Commit** `input: sampler reads a species and prints it resolved`
- [ ] **Step 6: Simplify gate.** `/simplify` on `git diff main...HEAD`; apply; `cargo test`; commit `simplify(input): <what changed>`.

---

### Task 5: Mesh, shapes and OBJ

**Files:**
- Create: `crates/flora-core/src/mesh/{mod.rs,shapes.rs,obj.rs}`; `lib.rs` gets `pub mod mesh;`

**Interfaces:**
- Produces:
  - `#[repr(u8)] pub enum Part { Stem, Head, Leaf }` — `Clone, Copy, Debug, PartialEq, Eq, Serialize`, `rename_all = "lowercase"`, a `Choice`, so `name_of(Part::Leaf)` is `leaf`. Later parts add variants (needle, joint, bud) when they build them.
  - `pub struct Mesh { pub positions: Vec<[f32; 3]>, pub normals: Vec<[f32; 3]>, pub parts: Vec<Part>, pub indices: Vec<u32> }` — `Clone, Debug, Default, PartialEq`. Invariant: `positions`, `normals`, `parts` have equal length; `indices.len() % 3 == 0`; every index < vertex count.
  - `impl Mesh { pub fn concat(meshes: impl IntoIterator<Item = Mesh>) -> Mesh; pub fn as_part(self, part: Part) -> Mesh; pub fn triangle_count(&self) -> usize }` — `concat` is a `fold` that offsets indices.
  - `shapes::SIDES: usize = 6`, `shapes::BANDS: usize = 4`, `shapes::LEAF_WIDTH: f32 = 0.5` (width / length).
  - `pub fn tube(radius: f32, height: f32) -> Mesh` — axis on +Y from `y = 0`, open ends, 2 rings × `SIDES`, radial normals.
  - `pub fn ball(center: [f32; 3], radius: f32) -> Mesh` — `SIDES` around × `BANDS` from pole to pole, normals `(p - center) / radius`, no zero-area triangles.
  - `pub fn hexa_leaf(base: [f32; 3], direction: [f32; 3], across: [f32; 3], length: f32) -> Mesh` — hexagon from `base` to `base + direction·length`, widest (`LEAF_WIDTH·length`) at ¼ and ¾ of its length, fanned from its centre: 7 vertices, 6 triangles, then the same flipped for the back (14 vertices, 12 triangles). `direction` and `across` are unit and perpendicular.
  - `pub fn to_obj(mesh: &Mesh) -> String` — first line `# fractal-flora sampler`; `v x y z`, `vn x y z`, then the faces: `g <part>` (the part of a triangle's first vertex) whenever it changes, `f a//a b//b c//c` 1-based; all numbers with `{}`.
  - Shapes return `parts` filled with `Part::Stem`; `as_part` replaces them.

- [ ] **Step 1: Write the failing tests** (shared checker in `mesh/mod.rs` tests: `fn assert_well_formed(m: &Mesh)` — invariant above, every normal of length 1 ± 1e-5)

```rust
#[test] fn tube_has_six_sides_and_faces_out() {
    let m = tube(2.0, 10.0);
    assert_well_formed(&m);
    assert_eq!((m.positions.len(), m.triangle_count()), (12, 12));
    // every triangle's geometric normal points away from the axis
}
#[test] fn ball_sits_on_its_sphere_and_faces_out() {
    let m = ball([0.0, 5.0, 0.0], 3.0);
    assert_well_formed(&m);
    // every |p - c| == 3 ± 1e-5; every triangle: cross(b-a, c-a) · (centroid - c) > 0; area > 0
}
#[test] fn hexa_leaf_is_double_sided() {
    let m = hexa_leaf([0.0; 3], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 4.0);
    assert_well_formed(&m);
    assert_eq!((m.positions.len(), m.triangle_count()), (14, 12));
    // max |x| == 1.0 (LEAF_WIDTH·length / 2), max y == 4.0; front normals == -back normals
}
#[test] fn concat_offsets_indices() {
    let m = Mesh::concat([tube(1.0, 1.0), tube(1.0, 1.0)]);
    assert_eq!(m.indices[m.indices.len() / 2], tube(1.0, 1.0).indices[0] + 12);
}
#[test] fn obj_of_one_triangle() {
    let m = Mesh { positions: vec![[0.0,0.0,0.0],[1.0,0.0,0.0],[0.0,1.0,0.0]], normals: vec![[0.0,0.0,1.0]; 3], parts: vec![Part::Leaf; 3], indices: vec![0,1,2] };
    assert_eq!(to_obj(&m), "# fractal-flora sampler\nv 0 0 0\nv 1 0 0\nv 0 1 0\nvn 0 0 1\nvn 0 0 1\nvn 0 0 1\ng leaf\nf 1//1 2//2 3//3\n");
}
```

- [ ] **Step 2:** `cargo test -p flora-core --lib mesh` — FAIL.
- [ ] **Step 3:** Implement; private `[f32; 3]` helpers (`add`, `sub`, `scale`, `cross`, `dot`, `normalize`) live in `mesh/mod.rs`.
- [ ] **Step 4:** `cargo test -p flora-core --lib` — PASS.
- [ ] **Step 5: Commit** `mesh: tube, ball, hexa leaf and an OBJ writer`

---

### Task 6: The sunflower, written by `sampler`

**Files:**
- Create: `crates/flora-core/src/mesh/sunflower.rs` (+ insta snapshot under `src/mesh/snapshots/`)
- Modify: `src/bin/sampler.rs`, `tests/sampler.rs` (`sunflower_resolves_without_advice` now expects stderr to be only the `wrote …` line, and runs on the temp copy)

**Interfaces:**
- Consumes: `Resolved`, `Foliage::leaves`, `Phyllo`, Task 5 shapes.
- Produces:
  - `pub fn sunflower(resolved: &Resolved) -> Mesh` — `Mesh::concat` of stem, head, leaves.
  - `pub fn azimuths(phyllo: Phyllo) -> impl Iterator<Item = f32>` — radians: planar `i·π`; golden `i·137.50776°`; decussate `(i / 2)·90° + (i % 2)·180°`; random → golden with `// shortcut: random needs the seeded streams; golden until they exist.`
- Consts (top of `sunflower.rs`): `HEAD_RADIUS_PER_BASE_R = 4.0`, `LEAF_LOW = 0.15`, `LEAF_HIGH = 0.75` (shares of stem height).
- Geometry, with `h = form.trunk_len`, `r = form.base_r`, `θ = form.angle`:
  - stem: `tube(r, h)` as `Part::Stem`; head: `ball([0, h, 0], r·HEAD_RADIUS_PER_BASE_R)` as `Part::Head`.
  - leaf `i` of `n = leaves.per_tip` (0 when `foliage.leaves()` is `None`), azimuth `φ` from `azimuths`: height `h·(LEAF_LOW + (LEAF_HIGH − LEAF_LOW)·(i + 0.5)/n)`, base `(r·cos φ, height, r·sin φ)`, direction `(sin θ·cos φ, cos θ, sin θ·sin φ)`, across `(−sin φ, 0, cos φ)`, length `leaves.size`; as `Part::Leaf`.
- `sampler` additionally writes `to_obj(&sunflower(&resolved))` to the input path with extension `obj` and prints `wrote <path>: <v> vertices, <t> triangles` on stderr after the advice lines. If that path equals the input path → exit 1, `<file> would be overwritten by its own mesh; rename it.`, nothing written.

- [ ] **Step 1: Write the failing tests**

`sunflower.rs`:
```rust
#[test] fn azimuths_follow_the_phyllotaxis() {
    // decussate first four: 0, π, π/2, 3π/2; golden second: 137.50776° in radians; planar second: π
}
#[test] fn sunflower_is_stem_head_and_eight_leaves() {
    let m = sunflower(&load(include_str!("../../../../examples/sunflower.json")).unwrap());
    let ball_vertices = ball([0.0; 3], 1.0).positions.len();
    assert_eq!(m.positions.len(), 12 + ball_vertices + 8 * 14);
    // the highest vertex is the head's top: 40 + 4.8
}
#[test] fn no_leaves_is_still_a_sunflower() {
    ["none", "needles"].iter().for_each(|k| { /* foliage.kind k → 12 + ball_vertices vertices */ });
    // and {"foliage":{"perTip":0}} → same
}
#[test] fn sunflower_obj_snapshot() {
    insta::assert_snapshot!(to_obj(&sunflower(&load(SUNFLOWER).unwrap())));
}
```

`tests/sampler.rs` (copy the input into `env!("CARGO_TARGET_TMPDIR")` first, so the repo stays clean):
```rust
#[test] fn sampler_writes_the_obj_beside_the_input() { /* code 0; <tmp>/sunflower.obj exists, starts with "# fractal-flora sampler"; err ends with "triangles\n" */ }
#[test] fn an_obj_input_is_never_overwritten() { /* copy sunflower.json to <tmp>/plant.obj; code 1; file bytes unchanged */ }
```

- [ ] **Step 2:** `cargo test -p flora-core` — FAIL.
- [ ] **Step 3:** Implement; accept the snapshot only after opening `examples/sunflower.obj` (`cargo run --bin sampler -- examples/sunflower.json`) in a viewer (Blender: File → Import → Wavefront) and seeing stem, head and leaves at the right angles. Add `examples/*.obj` to `.gitignore`.
- [ ] **Step 4:** `cargo test` — PASS.
- [ ] **Step 5: Commit** `mesh: sampler writes a low-poly sunflower as .obj`
- [ ] **Step 6: Simplify gate.** `/simplify` on the diff since `simplify(input)`; apply; `cargo test`; commit `simplify(mesh): <what changed>`.

---

### Task 7: `flora-ffi`, the C ABI

**Files:**
- Create: `crates/flora-ffi/Cargo.toml` (`crate-type = ["staticlib", "rlib"]`; rlib so `cargo test` runs its tests; depends on `flora-core` by path), `crates/flora-ffi/src/lib.rs`
- Modify: root `Cargo.toml`: members, and `[profile.release] panic = "abort"` (workspace root: cargo ignores profiles in member crates)

**Interfaces:**
- Consumes: `flora_core::species::load`, `flora_core::mesh::{sunflower, Mesh}`.
- Produces (the Zig side mirrors this exactly):

```rust
#[repr(C)]
pub struct FloraMesh {
    pub positions: *const f32,   // 3 per vertex
    pub normals: *const f32,     // 3 per vertex
    pub parts: *const u8,        // 1 per vertex: Part as u8
    pub vertex_count: u32,
    pub indices: *const u32,
    pub index_count: u32,
    pub error: *const c_char,    // null on success; NUL-terminated message otherwise, counts 0
}
#[unsafe(no_mangle)] pub unsafe extern "C" fn flora_sample(json: *const u8, len: usize) -> *mut FloraMesh;
#[unsafe(no_mangle)] pub unsafe extern "C" fn flora_mesh_free(mesh: *mut FloraMesh);
```

- Ownership: a private `#[repr(C)] struct Owned { header: FloraMesh, mesh: Mesh, error: Option<CString> }`, boxed; `header` is the first field, so `Box::into_raw(owned).cast::<FloraMesh>()` is what the caller gets and `flora_mesh_free` casts back. Never returns null. `flora_mesh_free(null)` is a no-op. A null `json` with `len == 0` reads as `""`. Non-UTF-8 → error `species JSON is not UTF-8.`
- No geometry or validation in this crate. No `catch_unwind`: in edition 2024 a panic leaving an `extern "C"` fn aborts, and the release build is `panic = "abort"` anyway (as zig-fatmile's `apicult-ffi/Cargo.toml`).

- [ ] **Step 1: Write the failing tests** (`#[cfg(test)]` in `flora-ffi/src/lib.rs`)

```rust
#[test] fn sunflower_crosses_whole() { /* flora_sample(sunflower bytes) → error null, vertex_count > 0, index_count % 3 == 0, every index < vertex_count; free */ }
#[test] fn bad_species_returns_its_message() { /* b"{}" → counts 0, CStr(error) contains "missing field `class`"; free */ }
#[test] fn bad_bytes_are_an_error() { /* [0xFF] → "species JSON is not UTF-8."; (null, 0) → an error, no crash */ }
#[test] fn freeing_null_is_fine() { unsafe { flora_mesh_free(std::ptr::null_mut()) } }
```

- [ ] **Step 2:** `cargo test -p flora-ffi` — FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test` — PASS; `cargo build -p flora-ffi --release` leaves `target/release/libflora_ffi.a`.
- [ ] **Step 5: Commit** `ffi: flora_sample hands the sunflower mesh across the C ABI`

---

### Task 8: `client/`, a minimal zig-rayflecs app

**Files:**
- Create from the template: `git -C ../zig-rayflecs archive HEAD build.zig build.zig.zon src | tar -x -C client`
- Modify: `client/build.zig`, `client/build.zig.zon`, `client/src/main.zig`, `client/src/sim.zig`
- Create: `client/src/flora.zig`
- Modify: root `.gitignore` (`client/.zig-cache/`, `client/zig-out/`, `client/zig-pkg/`)

**Interfaces:**
- Consumes: the `FloraMesh` ABI from Task 7; `examples/sunflower.json`.
- Produces:
  - `build.zig.zon`: `.name = .flora_client`, fresh `.fingerprint` (the `perl -MCompress::Zlib` line from `../zig-rayflecs/runme1st.sh` with `flora_client`), the `raylib_zig` and `zflecs` pins unchanged, `emsdk` removed.
  - `build.zig`: keeps the template's raylib/zflecs/`flecs_checks` wiring and the `sim` test module; drops `addWebBuild`, `findStep`, `useEmccBat`, `newcomers`, `threads`. A `wasm32-emscripten` target fails with `error.WebNeedsFloraWasm` (`// shortcut: no wasm build of flora-ffi yet; add one when the web client is wanted.`). A system-command step runs `cargo build -p flora-ffi --release --manifest-path <repo>/Cargo.toml` (`has_side_effects = true`); the exe and the test modules depend on it, add `<repo>/target/release/libflora_ffi.a` as an object file, set `link_libc`, and `linkSystemLibrary("unwind", .{})` with zig-fatmile's comment: Rust's std calls the `_Unwind_*` API even with `panic=abort`; this is Zig's bundled LLVM libunwind (see `addApicult` and the native branch in `../zig-fatmile/build.zig`). `<repo>` is `b.pathFromRoot("..")`. `species.json` is an anonymous import of `<repo>/examples/sunflower.json` for both `main` and `flora` tests. Executable name `flora-client`.
  - `src/flora.zig` (no raylib): `pub const FloraMesh = extern struct { … }` field-for-field as Task 7; `pub extern fn flora_sample(json: ?[*]const u8, len: usize) *FloraMesh;` `pub extern fn flora_mesh_free(mesh: ?*FloraMesh) void;` `pub fn errorText(mesh: *const FloraMesh) ?[:0]const u8`.
  - `src/sim.zig` (no raylib): keeps the template's `ecs_set_id` workaround and `addSystem`; everything else replaced by `pub const Plant = struct { yaw: f32 };`, `pub const spin_rate: f32 = 30; // degrees per second`, `pub fn register(world: *ecs.world_t) void` (component + `spin` system on `OnUpdate`: `yaw = @mod(yaw + spin_rate·dt, 360)`), `pub fn spawnPlant(world: *ecs.world_t) ecs.entity_t`.
  - `src/main.zig`: 800×450 window titled `flora-client`; `flora_sample(@embedFile("species.json"))`; on error print it and exit 1; copy into an `rl.Mesh` with `rl.memAlloc` buffers (`vertices`, `normals`, and `colors` filled from a `PART_RGBA` table indexed by part id, a named-const block at the top of `main.zig`; `indices` narrowed to `u16` after `std.debug.assert(vertex_count <= std.math.maxInt(u16))`), `flora_mesh_free`, `rl.uploadMesh`, `rl.loadModelFromMesh`. One flecs world with one `Plant`. Fixed `Camera3D` looking at half the mesh height from `(H, 0.6·H, H)`, `H` = highest vertex. Per frame: `ecs.progress(world, rl.getFrameTime())`, `drawModelEx` around +Y by `Plant.yaw`, then `drawModelWiresEx` in a dark tint, `drawGrid`. Native only; keep the template's background colour.
  - `zig build test` runs the `sim` and `flora` test modules.

- [ ] **Step 1: Copy and rename.** Archive, rename, new fingerprint, drop web pieces. `cd client && zig build` — builds the template demo under the new name (proves deps resolve before any change).
- [ ] **Step 2: Write the failing tests**

`flora.zig`:
```zig
test "sunflower crosses the ABI" {
    const m = flora_sample(json.ptr, json.len); // json = @embedFile("species.json")
    defer flora_mesh_free(m);
    try std.testing.expect(errorText(m) == null);
    try std.testing.expect(m.vertex_count > 0 and m.index_count % 3 == 0);
}
test "a bad species comes back as text" {
    const m = flora_sample("{}", 2);
    defer flora_mesh_free(m);
    try std.testing.expect(std.mem.indexOf(u8, errorText(m).?, "class") != null);
}
```
`sim.zig`:
```zig
test "spin turns the plant at spin_rate" { // progress 0.5 twice → yaw == 30 ± 1e-4
}
test "yaw wraps at 360" { // progress 13 s → yaw == 30 ± 1e-3
}
```
- [ ] **Step 3:** `cd client && zig build test` — FAIL.
- [ ] **Step 4:** Implement `build.zig`, `flora.zig`, `sim.zig`, `main.zig`.
- [ ] **Step 5:** `zig build test` — PASS; `zig fmt --check build.zig build.zig.zon src` — clean.
- [ ] **Step 6:** `zig build run` — a window shows the green stem, yellow head and leaves turning slowly. Screenshot it for the PR.
- [ ] **Step 7: Commit** `client: zig-rayflecs app draws the sunflower straight from flora-ffi`
- [ ] **Step 8: Simplify gate.** `/simplify` on the diff since `simplify(mesh)` (Rust and Zig); apply; `cargo test && (cd client && zig build test)`; commit `simplify(client): <what changed>`.

---

### Task 9: Branch review and PR

- [ ] **Step 1:** `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && (cd client && zig fmt --check build.zig build.zig.zon src && zig build test)` — all clean.
- [ ] **Step 2:** One fresh whole-branch review (most capable model) against this plan and its Review Focus; fix Critical/Important with a red test first; commit `review: <what changed>`.
- [ ] **Step 3:** `git push -u origin next-v2`; `gh pr create --base main` — terse body: one-line summary, bullets with `file:line` refs (sampler, species, mesh, ffi, client), verification line, the client screenshot.
