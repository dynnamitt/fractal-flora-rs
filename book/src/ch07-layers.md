# Layers

*Code at [`ch07`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch07). · [Contents](../TOC.md)*

The sunflower file sets five values. `sampler` prints about 25. The rest has to come from
somewhere, and it comes from two places: the defaults every plant starts with, and the defaults of
its class. A herb has short stems, a dome on the end of every branch and a few leaves per tip. (A dome
is a ball as thick as the branch end it closes: it rounds off a tip, and at a fork it fills the notch
where the next branches bend away.) A herb species shouldn't have to say any of that. It says only
what makes it a sunflower.

That gives three layers, bottom to top: the core, the class, the species file. Each one says only
what differs from the layers below it. "Done" was a herb that says nothing at all and still gets the
herb's domes and three leaves per tip:

```rust
let r = load(r#"{"class":"herb"}"#).unwrap();
```

## The core

The bottom layer isn't read from anywhere. It's a function:

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch07/crates/flora-core/src/species/mod.rs))

```rust
    /// The core layer: every field at its default, no foliage.
    ///
    /// - `class`: the class the species belongs to.
    ///
    /// Returns the species before any layer applies.
    pub fn core(class: Class) -> Resolved {
        Resolved {
            id: None,
            class,
            form: Form::default(),
            world: World::default(),
            noise: Noise::default(),
            wood: Wood::default(),
            foliage: Foliage::None,
        }
    }
```

Every module's `default()` comes from the field table in
[Chapter 3](ch03-say-each-field-once.md), so the core is that table's default column, laid out as a
species. It's a `Resolved`, not a `SparseSpec`: every field is set, which is what makes it a floor.
Anything a layer above leaves out lands on a real value.

The core does take one argument. The class isn't something a layer can change, so it's fixed from the
start, and every layer after it carries it along untouched.

## A class is a layer

A class could have been a function too, one per class, each building its own `Resolved`. Instead
it's written the way a species is written:

**`crates/flora-core/src/species/classes.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch07/crates/flora-core/src/species/classes.rs))

```rust
pub struct ClassRules {
    // …
    /// The class's layer, as species JSON (its `class` names itself).
    pub defaults: &'static str,
    // …
}
// …
const HERB: ClassRules = ClassRules {
    label: "herb or flower",
    natural: true,
    defaults: r#"{"class":"herb","wood":{"domes":true},"foliage":{"kind":"leaves","perTip":3,"size":1.2},"form":{"depth":6,"baseR":0.5,"trunkLen":6,"minR":0.02},"world":{"gravity":0.15,"light":0.8}}"#,
    // …
};
```

`defaults` is a species file in a string. The raw literal `r#"…"#` lets the quotes stay as they are,
so you can copy the text into a `.json` file and `sampler` would load it. The rest of `ClassRules`
(natural ranges, the kinds that fit) is advice, and [Chapter 8](ch08-advice.md) covers it. This
chapter only needs the layer.

The text is `&'static str`: a literal compiled into the binary, alive for as long as the program
is. That's what lets `HERB` be a `const`. A `SparseSpec` couldn't be one. Its foliage keeps a
`serde_json::Map` of untyped fields ([Chapter 6](ch06-fields-that-depend-on-a-kind.md#why-a-layer-cant-know-its-kind)),
and a `const` can't allocate a map with anything in it. Text can wait in the binary until someone
asks for it.

The JavaScript version keeps the same layer as an object literal:

**`src/core/schema.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/schema.js))

```js
const CLASSES={
  // …
  herb:{label:'Herb or flower',natural:true,
    defaults:{wood:{domes:true},bark:{kind:'smooth'},foliage:{kind:'leaves',perTip:3,size:1.2},form:{depth:6,baseR:0.5,trunkLen:6,minR:0.02},world:{gravity:0.15,light:0.8}},
```

In JS an object literal and parsed JSON are the same thing, so the table is already a layer. Rust
has no such shortcut, and the string turns that into a feature: the class layer goes through
`parse`, the same function a species file goes through. It gets the same `deny_unknown_fields`, the
same enum names, the same range checks. There's no second way into a `Resolved` for a class to sneak
through, the guarantee [Chapter 3](ch03-say-each-field-once.md#two-structs-two-directions) made for
species files.

The `class` key inside the string is there because `SparseSpec` requires one, and it never matters:
the core already fixed the class. It does make the text a complete species file, which is the point.

The trade is that a typo in that string is a runtime error, not a compile error. The compiler can't
check the JSON, so `cargo test` does: it parses every class in `Class::ALL` and resolves it on the
core, long before a user could see `unknown field` about text they never wrote.

## Folding the layers

[Chapter 5](ch05-a-species-file.md#loading-a-file) showed `load` and left one expression for here:

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch07/crates/flora-core/src/species/mod.rs))

```rust
/// Reads a species and resolves it through its layers.
///
/// - `json`: the species text.
///
/// Returns the resolved species, or what is wrong with it.
pub fn load(json: &str) -> Result<Resolved, SpecError> {
    let spec = parse(json)?;
    let class_layer = parse(spec.class.rules().defaults)?;
    [&class_layer, &spec]
        .into_iter()
        .try_fold(Resolved::core(spec.class), |resolved, layer| {
            resolved.with(layer)
        })
        .map_err(SpecError::Invalid)
}
```

The species file is parsed first, because its `class` says which class layer to fetch. Then the
layers go into an array in the order they apply, bottom to top, and the fold walks it.

`fold` is the iterator method that carries a value from item to item
([RPL 13.2](https://doc.rust-lang.org/book/ch13-02-iterators.html) introduces the adaptors it sits
beside). It starts with the core, and for each layer it calls the closure with the species so far and
the layer, and keeps what comes back for the next step. `try_fold` is the same, except the closure
returns a `Result`. On `Ok` the fold goes on with the value inside. On the first `Err` it stops and
returns that error.

With two layers, that unrolls to the core's `with(&class_layer)`, then `.and_then` on the result
for `with(&spec)`. The array says the same thing as data: the order of the layers is the order of the
array, and a third layer would be a third element, not another `and_then` someone has to nest
correctly.

This is the fold [Chapter 4](ch04-every-error-at-once.md#one-signature) built `with` for, and there's
no `let mut resolved`. The accumulator moves into the closure by value, `with` borrows it and returns
a new species, and the old one is dropped when the step ends, untouched.

### Stop between layers, collect within one

That `try_fold` stops at the first bad layer looks like the opposite of everything since Chapter 4.
Inside a layer, [`both`](ch05-a-species-file.md#two-results-every-error) makes sure every module's
messages come back together. Between layers, the first failure ends it.

It's fine because only one layer can fail. The core is built in code and has nothing to check. The
class layers are checked on every `cargo test`. That leaves the species file, the one
layer a person wrote, and its mistakes all arrive in one go. Stopping between layers costs nothing.

The JS, by contrast, prefixes every message with the layer it came from (`species: form.depth = …`),
because any of its layers may hold a mistake. Here a message needs no prefix: it's always yours.

The layers also can't simply be merged first and checked afterwards. A layer is checked against what
lies below it. A herb species that sets `"foliage": {"years": 2}` is wrong only because the class
below made its foliage leaves:

```text
foliage.years only exists for foliage kind needles or mixed, and this one is leaves.
```

The fold gives each layer exactly what that check needs: the resolved species so far.

## Saying only what differs

What "on top" means is decided field by field, not module by module. A layer that doesn't mention a
module leaves it alone ([`apply`](ch05-a-species-file.md#a-module-the-layer-doesnt-mention)). A layer
that does mention it replaces only the fields it sets; [Chapter 4](ch04-every-error-at-once.md)'s
`with` keeps the value below for every `None`. The `id` works the same way with `or_else`.

Take the sunflower:

```console
$ cat examples/sunflower.json
{
  "id": "sunflower",
  "name": "Sunflower",
  "class": "herb",
  "form": { "trunkLen": 40, "baseR": 1.2, "angle": 50 },
  "foliage": { "perTip": 8, "size": 5 }
}
```

Its `form` ends up with three values from three places. `trunkLen` 40 is the sunflower's own,
replacing the herb's 6. `depth` 6 is the herb's, replacing the core's 8. `kids` 2 is the core's,
since neither layer above says anything about it. Its foliage gets its kind from the herb, as
[Chapter 6](ch06-fields-that-depend-on-a-kind.md#why-a-layer-cant-know-its-kind) showed.

### Changing kind drops what came with it

There's one place where a layer replaces more than it names. The herb's foliage is leaves with three
per tip. A herb species that asks for needles doesn't get needles with `perTip` 3 left over; needles
have no such field. [`Foliage::with`](ch06-fields-that-depend-on-a-kind.md#applying-a-layer) starts
again from the new kind's defaults when the kind changes, so everything the class said about leaves
goes with them.

Only foliage is reset. The herb's `wood.domes` and its short trunk stay, because they belong to
other modules and the layer didn't touch them.

## Running it

A herb that says nothing but its class:

```console
$ cat herb.json
{
  "class": "herb"
}
$ cargo run -q --bin sampler -- herb.json
{
  "class": "herb",
  "form": {
    "depth": 6,
    "kids": 2,
    …
    "trunkLen": 6.0,
    "baseR": 0.5,
    "curl": 0.0,
    "minR": 0.02
  },
  …
  "wood": {
    "domes": true,
    "taper": "continuous"
  },
  "foliage": {
    "kind": "leaves",
    "perTip": 3,
    "size": 1.2
  }
}
```

Domes and three leaves per tip, from a file with one key. Now the same herb asking for needles:

```console
$ cat needles.json
{
  "class": "herb",
  "foliage": { "kind": "needles" }
}
$ cargo run -q --bin sampler -- needles.json
{
  "class": "herb",
  …
  "wood": {
    "domes": true,
    "taper": "continuous"
  },
  "foliage": {
    "kind": "needles",
    "years": 3,
    "fascicle": 2,
    "len": 3.2,
    "density": 7.0,
    "spread": 50.0,
    "buds": true
  }
}
warning: foliage “needles” is unusual for a herb or flower (expects leaves or none).
```

The domes stayed; `perTip` and `size` went with the leaves. The needles are all at their defaults,
since no layer said anything about them. The warning on stderr isn't an error, it exits 0, and it's
[Chapter 8](ch08-advice.md)'s business.

Last, a party trick. `sampler`'s output is a species file too, one that sets every field. Feed it
back in:

```console
$ cargo run -q --bin sampler -- examples/sunflower.json > sunflower-resolved.json
$ cargo run -q --bin sampler -- sunflower-resolved.json | diff - sunflower-resolved.json && echo same
same
```

The herb layer still applies underneath, and it changes nothing, because the top layer now says
everything. A resolved species is just the layer that leaves the layers below with nothing to add.

---

Next: [Chapter 8, Advice](ch08-advice.md) · [Contents](../TOC.md)
