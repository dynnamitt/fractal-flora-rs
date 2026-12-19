# Part VI: foliage — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Status:** draft, 2026-12-19. Three decisions marked **(proposed)** wait for approval; nothing is built.

**Goal:** the bare tree gets its needles, leaves and buds. The library places each one as a *card* (a base
point, a tip point, a width); `flora_gen` hands the cards over beside the wood's mesh; the client's shader
widens them toward the camera; `sampler` bakes them flat into the `.obj`.

**Architecture:** a new module `crates/flora-core/src/foliage/` decides where cards go (`needles.rs` ch32,
`leaves.rs` ch33, the cap in `mod.rs` ch34). `mesh/card.rs` holds the `Card` itself and its flat kite.
`FloraMesh` gains a `cards` array after `owner` (ch35). The client uploads that array as it is, once, and
draws it with a GLSL 330 shader through `rlgl` instancing (ch36).

**Spec:** `book/TOC.md` Part VI, reshaped below; `foliage` in `src/core/tree.js`, `FOL_VS` and `FOL_FS` in
`src/render/shaders.js` of [fractal_flora-js](https://github.com/dynnamitt/fractal_flora-js). The explainer
[Needles from mesh to shader](https://claude.ai/artifact/5FUmTShSjBGPPFZaAzdnxP) shows the whole path and
runs the shader below.

## Global Constraints

- Branch `pVI-code`, cut from `next-v2`. One commit per chapter, `foliage(chNN): …` (`client(ch36): …`),
  then `simplify(foliage): …`, then `review: …`. One PR into `next-v2`.
- No new crates and no new Zig dependencies. `f64` for placing, `f32` only in the `Card`. Every `sin`, `cos`
  and `exp` comes from `maths::portable`.
- `flora.h` only grows: one struct, two fields after `owner`, three part ids. No signature changes.
- No colours in the library: a card carries ids and numbers, the shader picks the colours.
- The bits that place a card match the JS: same species and seed, same cards in the same order.
- Every commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`;
  `cd client && zig build test` whenever `client/` or the ABI changes.

## Approaches

How foliage crosses to the client, for white pine at seed 7 (17,004 vertices of wood, 34,074 cards):

| | Vertices | Foliage data | What it costs |
|---|---|---|---|
| **A. Cards beside the mesh, shader widens them** | 17,004 | 1.1 MB | a custom shader and its `rlgl` setup in the client |
| B. Every card baked flat into the mesh | 153,300 | 4.2 MB | needles vanish edge-on; past raylib's 65,536 (`u16` indices), so the client must split meshes |
| C. Needles as thin prisms, leaves as cards | about 219,000 | more | both paths at once |

## Decisions

- **(proposed) A: cards beside the mesh.** The array Rust builds is the array the GPU reads, 32 bytes a card,
  with no conversion between. B survives as what the `.obj` gets.
- **(proposed) The `.obj` gets flat kites.** A file can't hold a shader, so `sampler` bakes each card as four
  vertices and two triangles that face the sky. They are single-sided.
- **(proposed) The shader belongs to this part**, as ch36, so the part ends with needles on screen. Part VI
  becomes ch32–36.
- **The library places, the shader only turns.** Base, tip and width are fixed when the plant grows and turn
  with it; which way the flat side faces is worked out per frame. So no card stores an angle.
- **A card is a kite of two triangles.** Only its widest point differs: needle 0 (the base), bud 0.3,
  leaf 0.4 of the way to the tip.
- **`fading` is a flag, not a colour:** the oldest year's needles yellow before they drop. The JS draws a
  random number for it, so we must draw it too; passing the answer on costs the card's last spare byte.
- **The JS's colour modes stay out:** they belong to its viewer. `shade` and `year` let any client vary colours.
- **The cap cuts, and says so:** 160,000 cards, as in the JS; `sampler` warns, as for `MAX_NODES`.
- **No setter for `foliage.kind`:** the client gets needles by choosing the conifer class. Issue #34 stays open.
- **One known difference from the JS:** in a tree cut off at `MAX_NODES`, a branch whose children never grew
  counts as a tip here and so gets leaves. None of the 11 JS species reaches the cap.

## Names shared between tasks

```rust
// mesh/mod.rs: Part gains Needle = 2, Leaf = 3, Bud = 4; Mesh gains `pub cards: Vec<Card>`.

// mesh/card.rs
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub base: [f32; 3],  // bytes 0–11, centimetres
    pub tip: [f32; 3],   // 12–23
    pub width: f32,      // 24–27, at its widest
    pub part: Part,      // 28
    pub year: u8,        // 29: forks between its shoot and the nearest living tip; 0 for leaves and buds
    pub shade: u8,       // 30: a random number of its own; 128 for buds
    pub fading: bool,    // 31
}

// foliage/mod.rs
pub const MAX_CARDS: usize = 160_000;
pub fn cards_of(tree: &Tree, species: &Resolved) -> Vec<Card>;
// foliage/needles.rs; `draws` is the branch's one `Stream::Foliage`, passed on in this order
fn needles_on(node: &Node, year: u32, needles: &Needles, draws: &mut Mulberry32) -> Vec<Card>;
fn buds_on(node: &Node, needles: &Needles, draws: &mut Mulberry32) -> Vec<Card>;
// foliage/leaves.rs
fn leaves_on(node: &Node, leaves: &Leaves, phyllo: Phyllo, draws: &mut Mulberry32) -> Vec<Card>;
```

## Tasks

### Task 0: the documents

- [ ] `book/TOC.md`, Part VI: a part goal, and ch32 needle fascicles, ch33 leaves and buds (and the flat
      kite), ch34 the cap (`take` over a lazy `flat_map`; golden foliage), ch35 cards across the C ABI, ch36
      the card shader. Drop "colour modes" and ch32's labelled block: a function that returns no cards does
      its job. Appendix C keeps only ES2/ES3 and LOD.
- [ ] `CLAUDE.md`: name this plan as the current one; replace the low-poly bullet's "still open" text with
      the decisions above; add the simplify scope `foliage`. `README.md`'s status and "Plain output" lines
      change in Task 6, when they become true.
- [ ] Commit `plan, TOC, CLAUDE.md: Part VI foliage (ch32–36) [skip ci]`.

### Task 1 (ch32): needle fascicles

**Files:** create `foliage/mod.rs`, `foliage/needles.rs`, `mesh/card.rs`; modify `lib.rs`, `mesh/mod.rs`,
`growth/mod.rs` (`Node` gains `pub(crate) key: BranchKey`), `growth/fork.rs` (`GOLDEN_ANGLE` becomes `pub(crate)`).

- [ ] Red: `size_of::<Card>() == 32`, with offsets 0, 12, 24, 28, 29, 30, 31.
- [ ] Red: a shoot of length 9 at density 4 has 36 bundles of `fascicle` needles; a very short one still has 1;
      every needle of a bundle shares its base; all bases lie on the axis between 10% and 100% of its length.
- [ ] Red: a shoot of age `years` and older is bare, and so are a stub and a branch that carries only stubs
      (`shoot_age` is `None`); nothing fades when `years` is under 3, and only year `years - 1` does otherwise.
- [ ] Red: conifer defaults at seed 7 give 6,868 needles.
- [ ] Implement. The JS's values, each a named const, with `s` the share along the shoot and `g` a
      `near_gaussian`:
  - first an azimuth `draw × TAU`, then bundle `i` of `n = max(1, round(length × density))` at
    `s = 0.1 + 0.9 (i + 0.5) / n`, turned `i × GOLDEN_ANGLE` on round the shoot, measured from
    `Frame::along(tangent, UP)`. The position runs along the joint's chord, whose direction is
    `joints[k + 1].frame.tangent`.
  - opening angle: `0.55 × spread` in year 0, else `spread × (1 + 0.1 (year − 1))`; times `1 + 0.12 g`.
    Then add `(0, 0.22 − 0.08 year, 0)` and normalize.
  - length: `len × 0.7 (1 − 0.4 s²)` in year 0, else `len × (1 − 0.15 s²)`.
  - fading: only when `year == years − 1 && years >= 3`, one draw under 0.18. No draw otherwise.
  - each needle: phase `TAU × index / fascicle + azimuth`; sideways `cos × 0.13 + 0.04 g` along
    `p1 = Frame::along(direction, tangent).normal` and `sin × 0.13 + 0.04 g` along `direction × p1` (0.13 is
    0 for a fascicle of 1); length times `exp(0.1 g)`; then the draw for `shade`. Width 0.07.
- [ ] Commit `foliage(ch32): needles in bundles, at the golden angle round young shoots`.

### Task 2 (ch33): leaves and buds, in the mesh and the `.obj`

**Files:** create `foliage/leaves.rs`; modify `foliage/needles.rs`, `mesh/card.rs`, `mesh/mod.rs`, `mesh/tree.rs`,
`bin/sampler.rs`.

**Produces:** `Mesh::with_flat_cards(self) -> Mesh` (cards become triangles, `cards` ends empty);
`tree::of_tree` fills `cards`, so `generate`, `sampler` and `flora_gen` all get them.

- [ ] Red (placing): only a branch with no children that isn't a stub has leaves or buds; `perTip` leaves
      each, none at 0; a needle tip has 3 buds, or none with `buds` false; a planar plant's leaves have 0.15
      of the depth; a mixed plant has both, from one stream, needles then buds then leaves. Conifer defaults
      have 441 buds; `examples/sunflower.json` has 272 leaves and nothing else.
- [ ] Implement. Leaf: direction `normalize(g, 0.5 g + 0.6, g × (planar ? 0.15 : 1))`, base
      `size × 0.4 × draw` out from the tip, length `size × (0.8 + 0.4 draw)`, width `0.55 × length`, then
      the draw for `shade`. Bud: direction `normalize(tangent + (0.18 g, 0.1, 0.18 g))`, length
      `0.22 × len` (times 0.65 for the last two), width 0.28 (times 0.7 for the last two).
- [ ] Red (mesh): `Mesh::concat` joins cards in order; `with_flat_cards` adds 4 vertices and 2 triangles per
      card with unit normals; a level card's normal is +Y and its triangles face it; a vertical card still
      has area; a needle's side corners lie beside its base, a leaf's 0.4 of the way along.
- [ ] Implement the kite: vertices base, right, tip, left; indices `0 1 2, 0 2 3`; right is
      `+binormal × width / 2` of `Frame::along(axis, UP)`, the normal is that frame's.
- [ ] Red (sampler): the pine's `.obj` has `g needle` and `g bud`, and the `wrote …` line counts the kites.
- [ ] Commit `foliage(ch33): leaves and buds at the tips, and every card flat in the .obj`.

### Task 3 (ch34): an iterator that stops

**Files:** modify `foliage/mod.rs`, `bin/sampler.rs`; create `tests/golden_foliage.rs`, `tests/js_cards.rs`,
`tests/js_cards.json`.

- [ ] Red: a conifer with depth 11, years 5, fascicle 5, density 20 stops at exactly 160,000 cards, and they
      are the first 160,000 of the uncapped list; `sampler` warns
      `The foliage was cut off at 160000 cards; a lower foliage.density or form.depth lets it finish.`
- [ ] `cards_of` is nodes zipped with `tree.ranks()`, a lazy `flat_map`, then `take(MAX_CARDS)`: branches past
      the cap are never visited. Test an inner function that takes the cap, so the uncapped list is reachable.
- [ ] Golden: new `insta` snapshots of pine, white, maple, noisy and fractal (cards per part, first and last
      card). A test file of its own, so no existing snapshot changes.
- [ ] Sweep: every species × 32 seeds, and both ends of every `Needles` and `Leaves` hard range: finite
      points, base apart from tip, width above 0, at most `MAX_CARDS`.
- [ ] Parity (repo-only): `js_cards.json` from the JS's own `build`, 11 species at seeds 7, 11 and 23: cards per
      part equal; first card, last card and mean tip within 1e-3 cm (the JS writes 2π as 6.2832). At seed 7:
      pine 7,309, white 34,074, wildpine 29,453, chimera 42,232, maple 1,988, fractal 8,192.
- [ ] Commit `foliage(ch34): at most 160,000 cards; golden foliage`.

### Task 4 (ch35): cards across the C ABI

**Files:** modify `crates/flora-ffi/src/lib.rs`, `include/flora.h` (blessed, never by hand), `client/src/flora.zig`.

**Produces:** C `FloraCard { float base[3]; float tip[3]; float width; FloraPart part; uint8_t year, shade, fading; }`;
`FloraMesh` gains `const FloraCard *cards; uint32_t card_count;` after `owner`; `FloraPart_NEEDLE` 2, `_LEAF` 3,
`_BUD` 4. Zig `pub const Card = c.FloraCard` and `Mesh.cards() []const Card`.

- [ ] Red (Rust): `flora_gen` gives the cards of `generate`, byte for byte; `FloraCard` and `Card` agree in size
      and every offset (a `const` assertion beside the pointer cast); the empty mesh has `card_count` 0;
      `part_ids_follow_the_core_parts` covers all five.
- [ ] `fading` crosses as `uint8_t`, 1 or 0: a C `bool` would need another include in the header.
- [ ] `FLORA_BLESS=1 cargo test -p flora-ffi --test header`; commit in a call of its own. The commit hook
      accepts a struct that grew at its end.
- [ ] Red (Zig): `@sizeOf(Card) == 32`, with offsets 0, 12, 24, 28; `Species.init(.conifer)` has 7,309 cards,
      each a needle or a bud; a herb has only leaves.
- [ ] Commit `foliage(ch35): FloraMesh carries its cards`.

### Task 5 (ch36): the card shader

**Files:** create `client/src/cards.zig`, `client/src/shaders/cards.vs`, `client/src/shaders/cards.fs`; modify
`client/src/main.zig`.

**Produces:** `CardBatch` in `cards.zig`: `init(cards: []const flora.Card) CardBatch` uploads once,
`draw(batch, shader: CardShader, yaw: f32) void`, `deinit`; `CardShader.init() !CardShader` embeds both files.

- [ ] `cards.vs`, as it runs in the explainer, below `#version 330`:

```glsl
layout(location = 0) in vec2 corner;     // same six for every card: along, side
layout(location = 1) in vec3 cardBase;   // from here down: one per card
layout(location = 2) in vec3 cardTip;
layout(location = 3) in float cardWidth;
layout(location = 4) in vec4 cardTraits; // part, year, shade, fading

uniform mat4 mvp;            // the plant's spin, then the camera
uniform vec2 halfViewport;   // in pixels
uniform float pixelsPerUnit; // how tall one centimetre is at distance 1

out vec3 colour;
out float along;

const float LEAF = 3.0, BUD = 4.0;

vec3 colourOf(float part, float year, float shade, bool fading) {
    if (part == LEAF) return mix(vec3(0.20, 0.36, 0.11), vec3(0.45, 0.62, 0.22), shade);
    if (part == BUD) return vec3(0.68, 0.57, 0.42);
    if (fading) return vec3(0.60, 0.50, 0.20);
    vec3 young = vec3(0.52, 0.62, 0.22), old = vec3(0.16, 0.31, 0.14);
    return mix(young, old, min(year, 1.0)) * (0.8 + 0.45 * shade);
}

void main() {
    float part = cardTraits.x;
    float widest = part == LEAF ? 0.4 : part == BUD ? 0.3 : 0.0;
    along = mix(corner.x, widest, abs(corner.y));

    vec4 base = mvp * vec4(cardBase, 1.0);
    vec4 tip = mvp * vec4(cardTip, 1.0);
    vec2 axis = (tip.xy / tip.w - base.xy / base.w) * halfViewport;
    float size = length(axis);
    vec2 across = size > 1e-4 ? vec2(-axis.y, axis.x) / size : vec2(1.0, 0.0);

    vec4 position = mix(base, tip, along);
    float reach = max(0.5 * cardWidth * pixelsPerUnit / position.w, 0.5);
    position.xy += across * corner.y * reach / halfViewport * position.w;
    gl_Position = position;
    colour = colourOf(part, cardTraits.y, cardTraits.z / 255.0, cardTraits.w > 0.5);
}
```

- [ ] `cards.fs`: `pixel = vec4(colour * mix(0.75, 1.15, along), 1.0);`, darker at the base.
- [ ] `CardBatch.init`: one vertex array; buffer 0 holds the corners `(0,0) (0,-1) (1,0)  (0,0) (1,0) (0,1)`
      (counter-clockwise on screen from every side, so culling stays on); buffer 1 the cards, stride
      `@sizeOf(Card)`, attributes 1–4 at `@offsetOf` base, tip, width, part (the last is 4 × `rl_unsigned_byte`,
      not normalized), each with divisor 1. No cards: no buffer and no draw.
- [ ] `draw`, inside `beginMode3D`: `rlDrawRenderBatchActive` first; `mvp` is spin × `rlGetMatrixModelview` ×
      `rlGetMatrixProjection` with `matrixMultiply`, the same yaw the wood gets; `pixelsPerUnit` is
      `projection.m5 × half the render height`; `halfViewport` from `getRenderWidth/Height`, read every frame;
      then `rlDrawVertexArrayInstanced(0, 6, count)`, and disable the array and the shader after.
- [ ] `CardShader.init` returns `error.CardShaderUnusable` when `getShaderLocation(shader, "pixelsPerUnit")` is
      negative. A shader that doesn't compile is already `error.LoadShader`, but when the two don't link, raylib
      quietly hands back its own default shader.
- [ ] `main.zig`: build the batch from the same `flora.Mesh` before it goes back; P switches between the
      sunflower and a conifer with its class's defaults and frames the camera again; `cameraFor` counts card
      tips too; the text line names the P key. Up, down and S work on whichever plant is on show.
- [ ] By hand, since a GPU can't run in `zig build test`: `zig build run`; P, S, up, down, F and a resize; needles
      keep their width while the plant turns; no gap between needles and shoots. Put a screenshot in the PR.
- [ ] Commit `client(ch36): a shader turns every card to the camera`.

### Task 6: simplify, review, PR

- [ ] `README.md`: foliage is drawn; a mesh is four arrays and a list of cards; P in the key table.
- [ ] `/simplify` on `next-v2...pVI-code`; commit `simplify(foliage): …` (`--allow-empty` if nothing).
- [ ] Whole-branch code review; each fix starts with a red test; commit `review: …`.
- [ ] `cargo test`, clippy, `zig build test`, `zig build`; push, open the PR into `next-v2`.

## Review Focus

- Foliage `none`, `perTip` 0 and `buds` false: an empty card list through `flora_gen`, the buffers and the `.obj`
  (Tasks 2, 4 and 5).
- A card pointing straight at the camera: base and tip land on one pixel, and `across` must not divide by zero
  (the shader's `1e-4` guard; check by hand, looking down a shoot).
- A card pointing straight up in the `.obj`: "facing the sky" has no answer there (Task 2's vertical card).
- Switching plants or growing again many times: each old batch's buffers are given back (Task 5, `deinit`).
- A tree cut off at `MAX_NODES` with foliage on it: no panic, and at most `MAX_CARDS` (Task 3's sweep adds it).
