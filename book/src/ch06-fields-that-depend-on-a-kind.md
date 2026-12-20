# Fields that depend on a kind

*Code at [`ch06`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch06). · [Contents](../TOC.md)*

Every module so far has had one fixed set of fields. A `form` always has a depth and a kids count,
whatever the plant. Foliage doesn't work like that. Needles have `years`, `fascicle` and `buds`.
Leaves have `perTip` and `size`. A chimera has both, and bare wood has none.

You could put all eight fields in one struct and let the mesh code read the ones that matter. Then a
leafy herb carries a needle count nobody looks at. A species that sets `years` on leaves loads
without a word and does nothing. That's the quiet plant from [Chapter 3](ch03-say-each-field-once.md)
all over again, just one level down.

So foliage carries only the fields of its kind, and a field written for another kind gets a message
that says where it belongs. "Done" was a leafy species that set `years`:

```rust
"foliage.colour is not a field.\nfoliage.years only exists for foliage kind needles or mixed, and this one is leaves."
```

## An enum that carries its fields

Here's foliage once it's resolved:

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch06/crates/flora-core/src/species/mod.rs))

```rust
/// What grows at the tips, carrying only the fields of its kind.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Foliage {
    /// Needles.
    Needles(Needles),
    /// Leaves.
    Leaves(Leaves),
    /// Needles and leaves.
    Mixed {
        /// The needle fields.
        #[serde(flatten)]
        needles: Needles,
        /// The leaf fields.
        #[serde(flatten)]
        leaves: Leaves,
    },
    /// Bare wood.
    None,
}
```

`Needles` and `Leaves` are two more `fields!` blocks, written exactly like `form`, with `"foliage"` as
their module name. The enum puts them where they belong. Each variant holds the data of its kind and
nothing else: a `Foliage::Leaves` has a `per_tip` and a `size`, and there's no `years` in it to read,
set or forget. `None` holds nothing. `Mixed` holds both structs.

This is the enum from [RPL 6.1](https://doc.rust-lang.org/book/ch06-01-defining-an-enum.html) with
data in its variants. The four kinds were already a
`FoliageKind` in [Chapter 2](ch02-named-choices.md), a plain enum of names. `Foliage` is the same four
choices, each with its fields attached.

`Mixed` is a struct variant, with named fields, rather than `Mixed(Needles, Leaves)`. That's for
serde: `#[serde(flatten)]` needs a named field to hang on, and it's what lets a chimera's output be one
flat object. More on that below.

The enum is `Copy` because both structs are. `apply` from [Chapter 5](ch05-a-species-file.md#a-module-the-layer-doesnt-mention)
needs `T: Copy` to hand back the module below untouched, so foliage goes through the same helper as
every other module.

### Asking an enum questions

A few small methods do the rest:

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch06/crates/flora-core/src/species/mod.rs))

```rust
impl Foliage {
    /// The defaults of one kind.
    ///
    /// - `kind`: the foliage kind.
    ///
    /// Returns that kind with every field at its default.
    pub fn defaults(kind: FoliageKind) -> Foliage {
        match kind {
            FoliageKind::Needles => Foliage::Needles(Needles::default()),
            FoliageKind::Leaves => Foliage::Leaves(Leaves::default()),
            FoliageKind::Mixed => Foliage::Mixed {
                needles: Needles::default(),
                leaves: Leaves::default(),
            },
            FoliageKind::None => Foliage::None,
        }
    }

    /// The kind.
    pub fn kind(&self) -> FoliageKind {
        match self {
            Foliage::Needles(_) => FoliageKind::Needles,
            Foliage::Leaves(_) => FoliageKind::Leaves,
            Foliage::Mixed { .. } => FoliageKind::Mixed,
            Foliage::None => FoliageKind::None,
        }
    }

    /// The leaf fields, for the kinds that have leaves.
    pub fn leaves(&self) -> Option<&Leaves> {
        match self {
            Foliage::Leaves(leaves) | Foliage::Mixed { leaves, .. } => Some(leaves),
            _ => None,
        }
    }
    // …
}
```

`defaults` and `kind` go back and forth between the name of a kind and a value of it. Neither has a
wildcard arm, so a fifth kind won't compile until both say what it means, as with
[`Class::rules`](ch02-named-choices.md#once-its-a-value).

`leaves` is the one to look at twice. Its first arm is two patterns joined by `|`, and both bind a
variable called `leaves`: from the tuple variant by position, from the struct variant by name, with
`..` ignoring the needles. Rust allows an or-pattern as long as every side binds the same names with
the same types ([RPL 19](https://doc.rust-lang.org/book/ch19-00-patterns.html)). One arm answers
"does this plant have leaves?" for both kinds that do. The mesh in Part II asks exactly that question.

### The same idea in JavaScript

The same generator in JavaScript keeps foliage as one object with a `kind` string, and looks up which
fields belong to that kind in a table:

**`src/core/schema.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/schema.js))

```js
MODULES.foliage.kinds.needles.fields=NEEDLE_F;
MODULES.foliage.kinds.leaves.fields=LEAF_F;
MODULES.foliage.kinds.mixed.fields=Object.assign({},NEEDLE_F,LEAF_F);
// …
function fieldsOf(mod,kind){const M=MODULES[mod];return M.variant?(M.kinds[kind]||{fields:{}}).fields:M.fields}
```

That works, but the resolved value is still a bag: `{kind:'leaves', perTip:3, size:1.2}`. Read
`foliage.years` from it and you get `undefined`, and nothing objects. The pairing of a kind with its
fields lives in a table every reader has to remember to consult.

In Rust the pairing is the type. To reach `years` you have to match `Needles` or `Mixed` first.
There's no way to hold a leaf plant and read its needles.

## One flat object out

`#[serde(tag = "kind")]` decides how the enum is written. Serde calls this an
[internally tagged](https://serde.rs/enum-representations.html#internally-tagged) enum: the variant's
name goes into a `kind` field, next to the variant's own fields, in one object. Here's the sunflower's
foliage as `sampler` prints it:

```console
$ cargo run -q --bin sampler -- examples/sunflower.json | tail -6
  "foliage": {
    "kind": "leaves",
    "perTip": 8,
    "size": 5.0
  }
}
```

That's the same shape a species file writes. For `Mixed`, the two `flatten`s pour both structs' fields
into that one object, so a chimera prints `kind`, the six needle fields and the two leaf fields side
by side. Without `flatten` you'd get `"needles": {…}, "leaves": {…}`, a shape no species file uses.

Notice what's missing from the derive: `Deserialize`. `Foliage` is written, never read. Input goes
through a different type.

## Why a layer can't know its kind

Look at the sunflower again:

**`examples/sunflower.json`**

```json
{
  "id": "sunflower",
  "name": "Sunflower",
  "class": "herb",
  "form": { "trunkLen": 40, "baseR": 1.2, "angle": 50 },
  "foliage": { "perTip": 8, "size": 5 }
}
```

Its foliage has no `kind`. It doesn't need one: the herb class's defaults say
`"foliage":{"kind":"leaves","perTip":3,"size":1.2}`, and the sunflower only changes the two numbers.
Layers say only what differs, so the kind may come from a layer below.

That rules out reading a layer straight into `Foliage`. An internally tagged enum needs its tag to
pick a variant, so serde would refuse `{"perTip": 8, "size": 5}` outright. And even with a tag,
reading leaf fields means knowing it's leaves, which this layer may not.

So the sparse foliage keeps its fields as JSON until the kind is settled:

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch06/crates/flora-core/src/species/mod.rs))

```rust
/// The foliage a layer sets. Its fields stay untyped until the kind is known, which may come from below.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct SparseFoliage {
    /// The kind, if this layer picks one.
    pub kind: Option<FoliageKind>,
    /// Every other key, checked against the resolved kind.
    #[serde(flatten)]
    pub fields: Map<String, Value>,
}
```

`kind` is typed, so a misspelt kind is still a shape error with a line and column. Everything else
lands in a `serde_json::Map` through `flatten`: whatever keys the object has besides `kind`, with
their values as they were written.

This struct has no `deny_unknown_fields`, and it can't have one: a flattened map accepts every key by
design. The check for keys that don't belong moves out of serde and into our code, and that's a
gain: serde stops at the first unknown key, while our code collects them alongside the range errors.
That's how `foliage.years` came back with everything else in
[Chapter 5's `mistakes.json`](ch05-a-species-file.md#running-it).

## Applying a layer

`Foliage::with` has the same signature as `Form::with`: borrow the foliage so far, borrow a layer,
return new foliage or every message.

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch06/crates/flora-core/src/species/mod.rs))

```rust
    /// Applies one layer's foliage. A kind that differs from this one starts again from its defaults.
    ///
    /// - `sparse`: the layer's kind and fields.
    ///
    /// Returns the new foliage, or one message per misplaced field and per value outside its hard range.
    pub fn with(&self, sparse: &SparseFoliage) -> Result<Foliage, Vec<String>> {
        let start = match sparse.kind {
            Some(kind) if kind != self.kind() => Foliage::defaults(kind),
            _ => *self,
        };
        let misplaced: Vec<String> = sparse
            .fields
            .keys()
            .filter(|key| !owns(start.kind(), key))
            .map(|key| misplaced(start.kind(), key))
            .collect();
        let with_needles = |base: &Needles| {
            typed(&sparse.fields, Needles::type_of, |layer: &SparseNeedles| {
                base.with(layer)
            })
        };
        let with_leaves = |base: &Leaves| {
            typed(&sparse.fields, Leaves::type_of, |layer: &SparseLeaves| {
                base.with(layer)
            })
        };
        let applied = match start {
            Foliage::Needles(needles) => with_needles(&needles).map(Foliage::Needles),
            Foliage::Leaves(leaves) => with_leaves(&leaves).map(Foliage::Leaves),
            Foliage::Mixed { needles, leaves } => {
                both(with_needles(&needles), with_leaves(&leaves))
                    .map(|(needles, leaves)| Foliage::Mixed { needles, leaves })
            }
            Foliage::None => Ok(Foliage::None),
        };
        both(none(misplaced), applied).map(|((), foliage)| foliage)
    }
```

It reads in four steps, each a value built from the one before. Nothing is mutated.

**Pick the starting point.** The first `match` has a guard: `Some(kind) if kind != self.kind()` only
matches when the layer names a *different* kind. Then the layer starts over from that kind's defaults,
because a herb's leaf size means nothing to the needles you just switched to. Any other case, no kind
or the same kind, keeps what the layers below built. `*self` is a copy, which is fine for a small
`Copy` value.

**Find what doesn't belong.** A pipeline over the layer's keys keeps those the starting kind doesn't
own and turns each into a message. It's judged against `start`, so after a switch to needles,
a `perTip` in the same layer is misplaced.

**Apply what does.** Two closures, one per field set, each hand `typed` the untyped map and a way to
apply the result. Then a `match` on `start` that has to cover all four kinds. `Mixed` runs both
closures and joins them with [`both`](ch05-a-species-file.md#two-results-every-error), so a chimera
reports its needle and leaf mistakes together. `None` has no fields to apply.

**Join the two lists.** `both` again, with the misplaced messages on the left. Misplaced fields come
first, then type and range errors, all in one `Vec`. The `()` in the closure's pattern is the `Ok`
of `none`, which carries nothing.

`none` is the bridge from a list of messages to a `Result`:

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch06/crates/flora-core/src/species/mod.rs))

```rust
/// `Ok` when there are no messages.
fn none(messages: Vec<String>) -> Result<(), Vec<String>> {
    match messages.is_empty() {
        true => Ok(()),
        false => Err(messages),
    }
}
```

That line used to be written in place, and more cleverly.

> **Review lesson: a branch should read as a branch**
>
> Three combinators spelled one if/else: `then_some(())` makes an `Option`, `ok_or` turns it into a
> `Result`, and you have to run both in your head to see "`Ok` when there are no messages". The single
> letter `f` in the closure didn't help.
>
> **Before:** **`crates/flora-core/src/species/mod.rs`** at `part1-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-impl/crates/flora-core/src/species/mod.rs))
>
> ```rust
>         both(misplaced.is_empty().then_some(()).ok_or(misplaced), applied).map(|((), f)| f)
> ```
>
> **After:** **`crates/flora-core/src/species/mod.rs`** at `part1-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-simplify/crates/flora-core/src/species/mod.rs))
>
> ```rust
>         let placed = match misplaced.is_empty() {
>             true => Ok(()),
>             false => Err(misplaced),
>         };
>         both(placed, applied).map(|((), foliage)| foliage)
> ```
>
> The `match` names both outcomes and the value each carries, side by side. It's still one
> expression with the same type; it just doesn't make you decode it.

A plain branch also lifts out easily: `typed` needs the same one, so it's now `none`.

### Where a field lives

Two helpers decide what's misplaced and what to say about it:

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch06/crates/flora-core/src/species/mod.rs))

```rust
/// Whether foliage of `kind` has a field called `key`.
fn owns(kind: FoliageKind, key: &str) -> bool {
    match kind {
        FoliageKind::Needles => Needles::FIELD_NAMES.contains(&key),
        FoliageKind::Leaves => Leaves::FIELD_NAMES.contains(&key),
        FoliageKind::Mixed => owns(FoliageKind::Needles, key) || owns(FoliageKind::Leaves, key),
        FoliageKind::None => false,
    }
}

/// The message for a foliage field that `kind` doesn't have: where it lives instead, if anywhere.
fn misplaced(kind: FoliageKind, key: &str) -> String {
    let homes: Vec<FoliageKind> = FoliageKind::ALL
        .into_iter()
        .filter(|&home| owns(home, key))
        .collect();
    match homes.is_empty() {
        true => format!("foliage.{key} is not a field."),
        false => format!(
            "foliage.{key} only exists for foliage kind {}, and this one is {}.",
            names_of(&homes),
            name_of(kind)
        ),
    }
}
```

`owns` asks the field tables instead of listing names: `FIELD_NAMES` is the `&'static` slice the
macro builds ([Chapter 3](ch03-say-each-field-once.md#names-as-constants)), so adding a needle field
to its `fields!` line updates this check too. `Mixed` doesn't get a table of its own. It owns
whatever either of the other two owns, and says so by asking them.

`misplaced` is where `FoliageKind::ALL` from [Chapter 2](ch02-named-choices.md#every-value-where-something-needs-them)
earns its place. A pipeline walks every kind and keeps the ones that own the key: its homes. No homes
means the key is simply wrong, `colour` say. Otherwise the message lists them, `needles or mixed`,
and names the kind it's in now. Both names come from serde's spelling through `name_of` and
`names_of`, so the message can't disagree with what the parser accepts. `names_of` exists because
this list and the class advice both join kinds with ` or `; that change is
[Chapter 2's lesson](ch02-named-choices.md#a-name-for-messages) on a phrase used in two places.

## Types, one key at a time

A misplaced key is one mistake. A key in the right place with the wrong type is another:
`"buds": "yes"` on needles. Serde would catch it if the fields were typed, but here they're
`Value`s, so `typed` turns them into a sparse struct itself:

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch06/crates/flora-core/src/species/mod.rs))

```rust
/// Reads the foliage fields `type_of` knows into their sparse struct one key at a time, then
/// applies them with `with`: every wrong type is named, and the right ones still reach the range checks.
fn typed<S: DeserializeOwned, T>(
    fields: &Map<String, Value>,
    type_of: fn(&str) -> Option<&'static str>,
    with: impl Fn(&S) -> Result<T, Vec<String>>,
) -> Result<T, Vec<String>> {
    let (right, wrong): (Map<String, Value>, Map<String, Value>) = fields
        .iter()
        .filter(|(key, _)| type_of(key).is_some())
        .map(|(key, value)| (key.clone(), value.clone()))
        .partition(|(key, value)| {
            serde_json::from_value::<S>(Value::Object(Map::from_iter([(
                key.clone(),
                value.clone(),
            )])))
            .is_ok()
        });
    let wrong: Vec<String> = wrong
        .iter()
        .filter_map(|(key, value)| {
            type_of(key).map(|kind| format!("foliage.{key} = {value} is not a {kind}."))
        })
        .collect();
    let layer =
        serde_json::from_value(Value::Object(right)).map_err(|e| vec![format!("foliage: {e}.")]);
    both(none(wrong), layer.and_then(|layer| with(&layer))).map(|((), applied)| applied)
}
```

It's generic over the sparse struct `S` it reads into and the result `T` it builds, so one function
serves needles and leaves. `type_of` is the generated function from
[Chapter 3](ch03-say-each-field-once.md#optional-pieces), passed as a plain `fn` pointer. It does two
jobs here: `type_of(key).is_some()` keeps only the keys this field set knows (the misplaced ones were
already reported), and its answer, `number` or `bool`, goes into the message.

The pipeline ends in `partition`, which splits one iterator into two collections by a test, in one
pass. The test tries each key alone: a one-entry map, read as `S`. Since every field of a sparse
struct is an `Option`, a map with one key is a valid `S` exactly when that value has the right type.
Rights go left, wrongs go right, and both collections are `Map`s because `Map` implements
`FromIterator` for key-value pairs.

The wrongs become messages. The rights are read into `S` together, which can no longer fail on type,
since each passed alone; the `map_err` is a guard, not a path you'll see. Then `with` runs the range
checks on what was read, and `both` puts the type messages in front of the range messages.

Reading each key alone wasn't the first version.

> **Review lesson: check untyped values one at a time, so one bad value can't hide the rest**
>
> `typed` read every known key into the sparse struct in one go. The first wrong type failed the
> whole read, so you got one message, in serde's words, with the module but not the field. And since
> `and_then` only calls `with` on success, no range check ran at all. A foliage layer with three
> mistakes needed three runs, the thing [Chapter 4](ch04-every-error-at-once.md) set out to stop.
>
> **Before:** **`crates/flora-core/src/species/mod.rs`** at `part1-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-simplify/crates/flora-core/src/species/mod.rs))
>
> ```rust
>         let with_needles = |base: &Needles| {
>             typed::<SparseNeedles>(&sparse.fields, Needles::FIELD_NAMES)
>                 .and_then(|layer| base.with(&layer))
>         };
> // …
> /// Reads the keys in `names` from untyped foliage fields into their sparse struct.
> fn typed<S: DeserializeOwned>(
>     fields: &Map<String, Value>,
>     names: &[&str],
> ) -> Result<S, Vec<String>> {
>     let picked: Map<String, Value> = fields
>         .iter()
>         .filter(|(key, _)| names.contains(&key.as_str()))
>         .map(|(key, value)| (key.clone(), value.clone()))
>         .collect();
>     serde_json::from_value(Value::Object(picked)).map_err(|e| vec![format!("foliage: {e}.")])
> }
> ```
>
> **After:** **`crates/flora-core/src/species/mod.rs`** at `part1-review` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-review/crates/flora-core/src/species/mod.rs))
>
> ```rust
>         let with_needles = |base: &Needles| {
>             typed(&sparse.fields, Needles::type_of, |layer: &SparseNeedles| {
>                 base.with(layer)
>             })
>         };
> // …
> fn typed<S: DeserializeOwned, T>(
>     fields: &Map<String, Value>,
>     type_of: fn(&str) -> Option<&'static str>,
>     with: impl Fn(&S) -> Result<T, Vec<String>>,
> ) -> Result<T, Vec<String>> {
>     let (right, wrong): (Map<String, Value>, Map<String, Value>) = fields
>         .iter()
>         .filter(|(key, _)| type_of(key).is_some())
>         .map(|(key, value)| (key.clone(), value.clone()))
>         .partition(|(key, value)| {
>             serde_json::from_value::<S>(Value::Object(Map::from_iter([(
>                 key.clone(),
>                 value.clone(),
>             )])))
>             .is_ok()
>         });
>     // …
>     both(none(wrong), layer.and_then(|layer| with(&layer))).map(|((), applied)| applied)
> }
> ```
>
> Trying each key alone turns one failure into a list, and `partition` sorts rights from wrongs in a
> single pass with no mutable accumulator. Taking `with` as a parameter is the other half: `typed`
> applies what it could read itself, so it can return type and range messages together instead of
> handing back a `Result` that ends the story at the first wrong type.

## Running it

Switch the kind in a layer, and a leaf field in the same layer becomes the stray:

```console
$ cat switch.json
{
  "class": "herb",
  "foliage": { "kind": "needles", "years": 2, "perTip": 3 }
}
$ cargo run -q --bin sampler -- switch.json
foliage.perTip only exists for foliage kind leaves or mixed, and this one is needles.
```

Wrong types and wrong ranges together, on a conifer, whose class supplies the needles:

```console
$ cat types.json
{
  "class": "conifer",
  "foliage": { "buds": "yes", "len": 99, "years": "many" }
}
$ cargo run -q --bin sampler -- types.json
foliage.buds = "yes" is not a bool.
foliage.years = "many" is not a number.
foliage.len = 99 is outside the hard range 0.5–8.
```

Two type mistakes and a range mistake, one run, and the layer never named a kind.

Last, a chimera that resolves, to see `Mixed` written flat (the other four modules trimmed):

```console
$ cat chimera.json
{
  "class": "experimental",
  "foliage": { "kind": "mixed", "years": 2, "perTip": 3 }
}
$ cargo run -q --bin sampler -- chimera.json
{
  "class": "experimental",
  …
  "foliage": {
    "kind": "mixed",
    "years": 2,
    "fascicle": 2,
    "len": 3.2,
    "density": 7.0,
    "spread": 50.0,
    "buds": true,
    "perTip": 3,
    "size": 2.2
  }
}
alien: foliage mixed (no natural class has it)
```

One flat object, and it reads back as a species file, `kind` and all. The line on stderr is advice, not an error, and it exits 0. Where that comes from is
[Chapter 8](ch08-advice.md). First, the layers that let a sunflower leave out its kind are
[Chapter 7](ch07-layers.md)'s subject.

---

Next: [Chapter 7, Layers](ch07-layers.md) · [Contents](../TOC.md)
