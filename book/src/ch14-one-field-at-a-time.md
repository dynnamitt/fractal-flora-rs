# One field at a time

*Code at [`ch14`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch14). · [Contents](../TOC.md)*

So far a species has had one way in: a JSON file, read by `load`. That suits `sampler`. It suits a
program that draws the plant and lets you change it while you watch much less. Such a program knows
which field it wants to change and to what. Writing JSON text only for the library to parse it again
would be a detour, and when something goes wrong it would get back a string where it wants a reason.

This part builds that program. First the library needs a second way in: a species built in code, one
field at a time, with every check from Part I still standing guard. A herb told its depth is 14
should hear exactly what `sampler` says about the same file. "Done" started with this call being
refused with `form.depth = 14 is outside the hard range 1–12.`:

```rust
herb().with_number("form.depth", 14.0)
```

## A species keeps its own layer

**`crates/flora-core/src/species/in_code.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch14/crates/flora-core/src/species/in_code.rs))

```rust
/// A species built in code: its own layer, as the JSON tree a species file gives, and that layer
/// resolved over its class. Every `Species` resolves: a field that would break it is refused.
#[derive(Clone, Debug, PartialEq)]
pub struct Species {
    /// The species' own layer, without its class's.
    layer: Map<String, Value>,
    /// `layer` resolved over the class.
    resolved: Resolved,
}

impl Species {
    /// A species that sets nothing of its own.
    ///
    /// - `class`: the class whose defaults apply.
    ///
    /// Returns the class's species.
    pub fn new(class: Class) -> Species {
        let layer = Map::from_iter([(CLASS_KEY.to_owned(), Value::String(name_of(class)))]);
        let resolved = resolve(&read(&layer))
            .unwrap_or_else(|messages| panic!("the {class:?} class doesn't resolve: {messages:?}"));
        Species { layer, resolved }
    }

    /// The species with every field set.
    pub fn resolved(&self) -> &Resolved {
        &self.resolved
    }
    // …
}
```

Two fields, and the first is the surprising one. `layer` is a `serde_json::Map`: the species' own
layer as the untyped tree a file would give, `{"class": "herb", "form": {"trunkLen": 30}}`.
`resolved` is that layer resolved over its class, the same `Resolved` that `load` returns and
`sampler` prints.

Why keep an untyped tree, after [Chapter 3](ch03-say-each-field-once.md) went to such lengths to type
everything? Because the layer is where [Chapter 7](ch07-layers.md)'s rules live. A layer is checked
against what lies below it. A field it takes out must let the class value show again. A foliage kind
it changes drops what came with the old kind. `resolve` already does all of that, given a
`SparseSpec`. Keep the layer in the shape a file has, and every set can go down the same road:

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch14/crates/flora-core/src/species/mod.rs))

```rust
/// Reads a species and resolves it through its layers.
///
/// - `json`: the species text.
///
/// Returns the resolved species, or what is wrong with it.
pub fn load(json: &str) -> Result<Resolved, SpecError> {
    resolve(&parse(json)?).map_err(SpecError::Invalid)
}

/// Resolves a species' own layer over its class: core, then class, then the species.
///
/// - `spec`: the species' own layer.
///
/// Returns the resolved species, or every message from every layer.
pub fn resolve(spec: &SparseSpec) -> Result<Resolved, Vec<String>> {
    let class_layer = spec.class.layer();
    [&class_layer, spec]
        .into_iter()
        .try_fold(Resolved::core(spec.class), |resolved, layer| {
            resolved.with(layer)
        })
}
```

`resolve` is Chapter 7's fold, lifted out of `load` so it has a name, and `load` is now parse, then
resolve. A file and a species built in code both reach a `Resolved` through it. There's still only
one road in, so there's one set of checks and one set of messages.

Keeping only a `Resolved` and changing its fields would have been shorter. It would also lose what the
species set itself. A `Resolved` can't tell the herb's `trunkLen` 6 from yours, so it can't take yours
out again.

`new` builds the smallest layer there is: one key, naming the class the way a species file spells it
([`name_of`](ch02-named-choices.md#a-name-for-messages)). If that fails to resolve, the crate's own
class text is broken. That's a bug here, never a caller's mistake, the same stance
[Chapter 7](ch07-layers.md#a-class-is-a-layer) takes, so `new` panics rather than return a `Result`
nobody could act on.

Both fields are private. The only way to get a `Species` is `new` plus sets that passed, so every
`Species` that exists resolves. The doc comment promises that; privacy keeps the promise.

## A new species, or why not

**`crates/flora-core/src/species/in_code.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch14/crates/flora-core/src/species/in_code.rs))

```rust
    /// This species with one field set, as a species file would set it.
    ///
    /// - `path`: `module.field`, with the field's JSON name, e.g. `form.trunkLen` or `foliage.kind`.
    /// - `value`: the value; `null` takes the field out of this species, so its class's value shows.
    ///
    /// Returns the new species, or why the field can't be set; `self` is unchanged either way.
    pub fn with_field(&self, path: &str, value: Value) -> Result<Species, FieldError> {
        let field = field(path).ok_or_else(|| unknown(path))?;
        if !value.is_null() && !(field.reads_as)(field.key, &value) {
            return Err(FieldError::WrongType(wrong_type(
                path,
                &shown(&value),
                field.type_name,
            )));
        }
        let layer = with_entry(&self.layer, field.module, field.key, value);
        let kind = foliage_kind(&layer, self.resolved.class);
        let misplaced: Vec<String> = foliage_keys(&layer)
            .filter(|key| !owns(kind, key))
            .map(|key| misplaced(kind, key))
            .collect();
        if !misplaced.is_empty() {
            return Err(FieldError::NotInKind(misplaced.join(LINE_SEP)));
        }
        resolve(&read(&layer))
            .map(|resolved| Species { layer, resolved })
            .map_err(|messages| FieldError::OutOfRange(messages.join(LINE_SEP)))
    }
```

Read top to bottom, it's four checks, each one a reason to refuse:

1. The path must name a field. If not, `ok_or_else` turns the `None` into `Unknown` and `?` returns it.
2. The value must read as that field's type. `null` always passes: it means "take this out".
3. Every foliage field in the new layer must belong to the kind the layer ends up with.
4. `resolve` runs the range checks on the whole layer, every module at once
   ([Chapter 5](ch05-a-species-file.md#every-module-at-once)).

Step 3 checks with Part I's own pieces, [`owns` and `misplaced`](ch06-fields-that-depend-on-a-kind.md#where-a-field-lives).
It only needs to know which kind the layer ends up with, and which foliage keys it sets:

**`crates/flora-core/src/species/in_code.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch14/crates/flora-core/src/species/in_code.rs))

```rust
/// The foliage kind a layer resolves to: its own, or else its class's.
fn foliage_kind(layer: &Map<String, Value>, class: Class) -> FoliageKind {
    layer
        .get(Foliage::MODULE)
        .and_then(|foliage| foliage.get(KIND_KEY))
        .and_then(|kind| serde_json::from_value(kind.clone()).ok())
        .or_else(|| class.layer().foliage.and_then(|foliage| foliage.kind))
        .unwrap_or(FoliageKind::None)
}

/// The foliage fields a layer sets, without the kind.
fn foliage_keys(layer: &Map<String, Value>) -> impl Iterator<Item = &str> {
    layer
        .get(Foliage::MODULE)
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(Map::keys)
        .map(String::as_str)
        .filter(|&key| key != KIND_KEY)
}
```

Both are chains on `Option`. `foliage_kind` reads as the layering rule itself: this layer's kind, or
else the class's, or else the core's none. `foliage_keys` turns "maybe a foliage object" into "its
keys, or nothing" with `into_iter`, the zero-or-one trick from
[Chapter 5](ch05-a-species-file.md#two-results-every-error).

The signature is the real point. Like [`Form::with`](ch04-every-error-at-once.md#one-signature),
`with_field` takes `&self` ([RPL 5.3](https://doc.rust-lang.org/book/ch05-03-method-syntax.html))
and builds a new value, so on `Err` you still hold the old species, untouched. When Chapter 15's C
setter has to keep the old value after a refusal, it gets that for free.

It also makes a sequence of sets a fold: five `(path, value)` pairs run through `try_fold` from
`Species::new(Class::Herb)` give the same `Resolved` that `load` makes of `examples/sunflower.json`,
`id` aside. That's [Chapter 7](ch07-layers.md#folding-the-layers)'s `try_fold` again.

### The same set in JavaScript

The JavaScript app keeps the same kind of layer, `U`, the values you set, and writes into it
when an input changes:

**`src/app.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/app.js))

```js
  el.addEventListener(el.type==='range'?'input':'change',()=>{(U[m]=U[m]||{})[k]=f.type==='bool'?el.checked:f.type==='enum'?el.value:+el.value;changed(false)});
  w.querySelector('.prov').addEventListener('click',()=>{if(!U[m]||!(k in U[m]))return;delete U[m][k];if(!Object.keys(U[m]).length)delete U[m];changed(false)});
```

The shape is familiar: a sparse object that holds only what you set, with a module dropped once its
last field is cleared. The difference is when the check happens. The JS writes first and lets
`resolve` complain on the next recompute, so for a while `U` holds a value that's wrong and every
reader has to cope with it. `with_field` checks first, and a refused value never gets into any
`Species`. The borrow checker holds up the other end: through `&self` there's no way to change the
species halfway and then fail.

## An error that says why

**`crates/flora-core/src/species/in_code.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch14/crates/flora-core/src/species/in_code.rs))

```rust
/// Why one field can't be set. Each variant carries its message, a full sentence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldError {
    /// No field has this path: `form.dept is not a field.`
    Unknown(String),
    /// The value is not of the field's type: `wood.domes = 1 is not a bool.`
    WrongType(String),
    /// The value is outside the field's hard range, or not whole where it must be.
    OutOfRange(String),
    /// A foliage field that the species' foliage kind doesn't have.
    NotInKind(String),
}

impl fmt::Display for FieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FieldError::Unknown(message)
            | FieldError::WrongType(message)
            | FieldError::OutOfRange(message)
            | FieldError::NotInKind(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for FieldError {}
```

[Chapter 5](ch05-a-species-file.md#two-kinds-of-mistake)'s `SpecError` splits by stage: the JSON was
bad, or the values were. A file can hold many mistakes, so `Invalid` carries a list, and the reader is
a person. One set fails for one reason, and the reader is a program that wants to know which. Chapter
15 hands each variant to C as its own status. Because the reasons are variants
([RPL 9.2](https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html)), a `match` on
`FieldError` is checked for exhaustiveness: a fifth reason added later is a compile error in every
caller that doesn't handle it yet.

Each variant still carries Part I's sentence, so a person gets the same words either way. `Display`
writes it with a single arm, an or-pattern that binds `message` in all four variants, as
[Chapter 6](ch06-fields-that-depend-on-a-kind.md#asking-an-enum-questions)'s `leaves` did.
`NotInKind` can hold several lines: a kind change may strand more than one field, and the messages are joined with `"\n"`, as `SpecError` joins them.

> **Review lesson: an error's reason comes from the check that found it, not from a guess afterwards**
>
> `resolve` fails with sentences and no reason attached. The old code guessed one: a foliage path that
> was the kind, or a field the kind *before* the change lacked, must have been a kind problem. It was
> right, but only by a case analysis nobody wrote down, and it restated `Foliage::with`'s ownership
> rule in a second place.
>
> **Before:** **`crates/flora-core/src/species/in_code.rs`** at `part3-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-impl/crates/flora-core/src/species/in_code.rs))
>
> ```rust
>         let layer = with_entry(&self.layer, module, key, value);
>         resolve(&read(&layer))
>             .map(|resolved| Species { layer, resolved })
>             .map_err(|messages| {
>                 let message = messages.join(LINE_SEP);
>                 let foliage = self.resolved.foliage.kind();
>                 match module == Needles::MODULE && (key == KIND_KEY || !owns(foliage, key)) {
>                     true => FieldError::NotInKind(message),
>                     false => FieldError::OutOfRange(message),
>                 }
>             })
> ```
>
> **After:** **`crates/flora-core/src/species/in_code.rs`** at `part3-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-simplify/crates/flora-core/src/species/in_code.rs))
>
> ```rust
>         let layer = with_entry(&self.layer, field.module, field.key, value);
>         let kind = foliage_kind(&layer, self.resolved.class);
>         let misplaced: Vec<String> = foliage_keys(&layer)
>             .filter(|key| !owns(kind, key))
>             .map(|key| misplaced(kind, key))
>             .collect();
>         if !misplaced.is_empty() {
>             return Err(FieldError::NotInKind(misplaced.join(LINE_SEP)));
>         }
>         resolve(&read(&layer))
>             .map(|resolved| Species { layer, resolved })
>             .map_err(|messages| FieldError::OutOfRange(messages.join(LINE_SEP)))
> ```
>
> The kind check now runs on its own, before `resolve`, against the kind the new layer ends up with,
> through the same `owns` and `misplaced` that `Foliage::with` calls. `NotInKind` is what that check
> found, and whatever `resolve` refuses after it really is a range. The variant is a fact, and who owns
> a field is still decided in one place.

## Finding a field by its path

A path is `module.field`, with the field's JSON name. Turning one into something to check against
takes a table:

**`crates/flora-core/src/species/in_code.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch14/crates/flora-core/src/species/in_code.rs))

```rust
/// Every module a path can name, with the type of each of its fields as messages name it, and
/// whether a value reads as that field on its own.
const MODULES: [(&str, TypeOf, ReadsAs); 5] = [
    (Form::MODULE, Form::type_of, reads_alone::<SparseForm>),
    (World::MODULE, World::type_of, reads_alone::<SparseWorld>),
    (Noise::MODULE, Noise::type_of, reads_alone::<SparseNoise>),
    (Wood::MODULE, Wood::type_of, reads_alone::<SparseWood>),
    (Foliage::MODULE, foliage_type_of, foliage_reads_as),
];

/// A field's type as messages name it, by its JSON name; `None` for no such field.
type TypeOf = fn(&str) -> Option<&'static str>;
/// Whether a value reads as a field, by its JSON name.
type ReadsAs = fn(&str, &Value) -> bool;
// …

/// A field a path names.
struct Field<'path> {
    /// Its module, e.g. `form`.
    module: &'path str,
    /// Its JSON name, e.g. `trunkLen`.
    key: &'path str,
    /// Its type, as messages name it.
    type_name: &'static str,
    /// Whether a value reads as it.
    reads_as: ReadsAs,
}

/// The field a path names.
///
/// - `path`: e.g. `form.depth`.
///
/// Returns the field, or `None` when the path names no field.
fn field(path: &str) -> Option<Field<'_>> {
    let (module, key) = path.split_once('.')?;
    let &(_, type_of, reads_as) = MODULES.iter().find(|&&(name, _, _)| name == module)?;
    type_of(key).map(|type_name| Field {
        module,
        key,
        type_name,
        reads_as,
    })
}
// …

/// Whether `value` reads as field `key` of the sparse struct `S`, on its own.
fn reads_alone<S: DeserializeOwned>(key: &str, value: &Value) -> bool {
    let alone = Map::from_iter([(key.to_owned(), value.clone())]);
    serde_json::from_value::<S>(Value::Object(alone)).is_ok()
}
```

`MODULES` is a `const` table of function pointers. `Form::type_of` is an ordinary function, the one
the field macro generates. `reads_alone::<SparseForm>` is a generic function with its type parameter
filled in, which makes it an ordinary function too. Both coerce to `fn` pointers, plain addresses
that need no allocation, so they fit in a `const` where a `Map` couldn't
([Chapter 7](ch07-layers.md#a-class-is-a-layer)). Foliage gets two hand-written functions, because its
fields come from two sparse structs and its kind is a field of its own.

`reads_alone` is [Chapter 6](ch06-fields-that-depend-on-a-kind.md#types-one-key-at-a-time)'s trick:
wrap the one value in a one-key object and ask serde whether the module's sparse struct takes it.
Every other field of the sparse twin is optional, so the only thing that can fail is this value's
type. Nothing here repeats what a `bool` or a `phyllo` name looks like.

`field` is three steps: split, find the row, look up the type. Each can come up empty, and `?` on an
`Option` returns `None` at the first that does. The pattern `let &(_, type_of, reads_as)` copies two
pointers out of the borrowed row. And `Field<'path>` borrows `module` and `key` straight from the
caller's string, since `split_once` hands back two slices of it. The lifetime says a `Field` can't
outlive its path, and nothing is allocated to look one up. Only `type_name` is `'static`: it comes
from `type_of`, which names a type the way the species format does (`number`, `bool`, `phyllo name`).

> **Review lesson: two matches over the same keys are one table**
>
> Two functions matched on the module name, each with its own arm per module: one for a field's type,
> one for whether a value reads as it. A sixth module meant two new arms in two places, and nothing
> made them agree.
>
> **Before:** **`crates/flora-core/src/species/in_code.rs`** at `part3-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-impl/crates/flora-core/src/species/in_code.rs))
>
> ```rust
> fn field(path: &str) -> Option<(&str, &str, &'static str)> {
>     let (module, key) = path.split_once('.')?;
>     let type_name = match module {
>         Form::MODULE => Form::type_of(key),
>         World::MODULE => World::type_of(key),
>         Noise::MODULE => Noise::type_of(key),
>         Wood::MODULE => Wood::type_of(key),
>         Needles::MODULE => match key {
>             KIND_KEY => Some(FOLIAGE_KIND_TYPE),
>             _ => Needles::type_of(key).or_else(|| Leaves::type_of(key)),
>         },
>         _ => None,
>     }?;
>     Some((module, key, type_name))
> }
> // …
> fn reads_as(module: &str, key: &str, value: &Value) -> bool {
>     let alone = || Value::Object(Map::from_iter([(key.to_owned(), value.clone())]));
>     match (module, key) {
>         (Form::MODULE, _) => reads::<SparseForm>(alone()),
>         (World::MODULE, _) => reads::<SparseWorld>(alone()),
>         (Noise::MODULE, _) => reads::<SparseNoise>(alone()),
>         (Wood::MODULE, _) => reads::<SparseWood>(alone()),
>         (_, KIND_KEY) => reads::<FoliageKind>(value.clone()),
>         _ if Needles::type_of(key).is_some() => reads::<SparseNeedles>(alone()),
>         _ => reads::<SparseLeaves>(alone()),
>     }
> }
> ```
>
> **After:** **`crates/flora-core/src/species/in_code.rs`** at `part3-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-simplify/crates/flora-core/src/species/in_code.rs))
>
> ```rust
> const MODULES: [(&str, TypeOf, ReadsAs); 5] = [
>     (Form::MODULE, Form::type_of, reads_alone::<SparseForm>),
>     (World::MODULE, World::type_of, reads_alone::<SparseWorld>),
>     (Noise::MODULE, Noise::type_of, reads_alone::<SparseNoise>),
>     (Wood::MODULE, Wood::type_of, reads_alone::<SparseWood>),
>     (Foliage::MODULE, foliage_type_of, foliage_reads_as),
> ];
> // …
> fn field(path: &str) -> Option<Field<'_>> {
>     let (module, key) = path.split_once('.')?;
>     let &(_, type_of, reads_as) = MODULES.iter().find(|&&(name, _, _)| name == module)?;
>     // …
> }
> ```
>
> One row per module holds both answers, and `field` finds the row once. A module is one line now,
> and half a module doesn't compile: a row missing its second function doesn't fit the tuple type.
> Branching code became data, a `find` over a `const` table instead of the same `match` written
> twice, and `with_field` gets both answers from the one `Field` it already holds.

## Setting and taking out

`with_field` builds the new layer with `with_entry`:

**`crates/flora-core/src/species/in_code.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch14/crates/flora-core/src/species/in_code.rs))

```rust
/// A layer with `module.key` set to `value`, or taken out when `value` is `null`; a module left
/// with no fields leaves the layer too, so taking out what was set gives the layer before.
fn with_entry(
    layer: &Map<String, Value>,
    module: &str,
    key: &str,
    value: Value,
) -> Map<String, Value> {
    let no_fields = Map::new();
    let fields = replaced(
        layer
            .get(module)
            .and_then(Value::as_object)
            .unwrap_or(&no_fields),
        key,
        (!value.is_null()).then(|| (key.to_owned(), value)),
    );
    replaced(
        layer,
        module,
        (!fields.is_empty()).then(|| (module.to_owned(), Value::Object(fields))),
    )
}

/// `map` without `name`, plus `entry` when there is one.
fn replaced(
    map: &Map<String, Value>,
    name: &str,
    entry: Option<(String, Value)>,
) -> Map<String, Value> {
    map.iter()
        .filter(|&(old, _)| old != name)
        .map(|(old, value)| (old.clone(), value.clone()))
        .chain(entry)
        .collect()
}
```

`replaced` is a pipeline: every entry but the named one, cloned, then the new entry chained on. That
entry is an `Option` from `bool::then`, which `chain` takes as zero or one items, the pair
[Chapter 8](ch08-advice.md#one-function-three-lists) builds its warnings with, so "maybe one more
entry" needs no `if`. The old map is only read and a new one is collected, which is why
`with_entry` can take `&Map` while `self` keeps its own. A layer holds a handful of keys, so the
clones cost nothing worth measuring. `with_entry` needs the same filter-and-chain twice, once for the
field inside its module and once for the module inside the layer, so it gets a name, as
[Chapter 2](ch02-named-choices.md#a-name-for-messages) did for a phrase used in two places.

The second call is what makes taking out exact. Set `form.trunkLen`, then set it to `null`, and the
`form` object is left empty, so it leaves the layer too. The result equals `Species::new(Class::Herb)`,
layer and all, not a herb with a stray `"form": {}`.

## Setting a number

A caller in C or Zig holds an `f64`, not a `serde_json::Value`, so there's a shortcut for numbers:

**`crates/flora-core/src/species/in_code.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch14/crates/flora-core/src/species/in_code.rs))

```rust
    /// This species with one number set.
    ///
    /// - `path`: `module.field`, e.g. `form.trunkLen`.
    /// - `value`: the number; NaN and the infinities are refused.
    ///
    /// Returns the new species, or why the field can't be set.
    pub fn with_number(&self, path: &str, value: f64) -> Result<Species, FieldError> {
        match (Number::from_f64(value), field(path)) {
            (Some(number), _) => self.with_field(path, Value::Number(number)),
            (None, None) => Err(unknown(path)),
            (
                None,
                Some(Field {
                    type_name: NUMBER_TYPE,
                    ..
                }),
            ) => Err(FieldError::OutOfRange(format!(
                "{path} = {value} is not a finite number."
            ))),
            (None, Some(Field { type_name, .. })) => Err(FieldError::WrongType(wrong_type(
                path,
                &value.to_string(),
                type_name,
            ))),
        }
    }
```

JSON has no NaN and no infinity, so `Number::from_f64` answers `None` for them. That gives two
questions per call, whether the number is one JSON can hold and which field the path names, and the
`match` asks both at once, as [Chapter 4](ch04-every-error-at-once.md#the-check)'s lesson on values
that fail two ways recommends. A finite number goes on to `with_field` and all its checks. A NaN or an
infinity is a range problem for a number field and a type problem for anything else: `wood.domes = inf is not a
bool.`

The third arm matches a constant inside a struct pattern, which compares by value as in
[Chapter 3](ch03-say-each-field-once.md#names-as-constants). It's the same `NUMBER_TYPE` the field
macro gives every number field, so this `match` and the messages can't disagree about what a number is called.

`with_number` formats its NaN with `value.to_string()`, and that's fine for an `f64`. A JSON value is
another matter:

> **Review lesson: two ways into one check should end in the same sentence**
>
> A species file with `"buds": 1.0` on needles said `foliage.buds = 1.0 is not a bool.` The same value
> set in code said `= 1`. `typed` printed the JSON value as JSON, while `with_field` used `shown`,
> which prints numbers the way every range message does.
>
> **Before:** **`crates/flora-core/src/species/mod.rs`** at `part3-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-simplify/crates/flora-core/src/species/mod.rs))
>
> ```rust
>         .map(|(key, value, kind)| {
>             wrong_type(
>                 &format!("{}.{key}", Foliage::MODULE),
>                 &value.to_string(),
>                 kind,
>             )
>         })
> ```
>
> **After:** **`crates/flora-core/src/species/mod.rs`** at `part3-review` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part3-review/crates/flora-core/src/species/mod.rs))
>
> ```rust
>         .map(|(key, value, kind)| {
>             wrong_type(&format!("{}.{key}", Foliage::MODULE), &shown(value), kind)
>         })
> // …
> /// A value as messages print it: numbers as Rust prints them (`1`, not `1.0`), the rest as JSON.
> fn shown(value: &Value) -> String {
>     value
>         .as_f64()
>         .map_or_else(|| value.to_string(), |number| number.to_string())
> }
> ```
>
> `shown` now lives beside `wrong_type`, and both roads call it. A species file and a species built
> in code are refused in the same words, which is the whole promise of this chapter.

## Running it

`sampler` still only reads files, so it can't build a species in code. What it can do is show the
words a file gets, which are the words the tests expect from code. Here are a herb that's too deep, a
herb with needle years, and the review lesson's `buds`, as files:

```console
$ cat deep.json
{
  "class": "herb",
  "form": { "depth": 14 }
}
$ cargo run -q --bin sampler -- deep.json
form.depth = 14 is outside the hard range 1–12.
$ cat years.json
{
  "class": "herb",
  "foliage": { "years": 2 }
}
$ cargo run -q --bin sampler -- years.json
foliage.years only exists for foliage kind needles or mixed, and this one is leaves.
$ cat buds.json
{
  "class": "conifer",
  "foliage": { "kind": "needles", "buds": 1.0 }
}
$ cargo run -q --bin sampler -- buds.json
foliage.buds = 1 is not a bool.
```

Each exits 1. In code, those are `herb().with_number("form.depth", 14.0)`,
`herb().with_number("foliage.years", 2.0)` and `Species::new(Class::Conifer).with_field("foliage.buds",
json!(1.0))`, answering `OutOfRange`, `NotInKind` and `WrongType` with the very same sentences.
`form.dept` gets `form.dept is not a field.` The tests in `in_code.rs` pin these down:

```console
$ cargo test -q -p flora-core --lib in_code
running 9 tests
.........
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 53 filtered out; finished in 0.00s
```

The library now has a species you can hold and change one field at a time, and that never stops being
valid. The next chapter hands it to C behind an opaque pointer.

---

Next: [Chapter 15, A handle across the C ABI](ch15-a-handle-across-the-c-abi.md) · [Contents](../TOC.md)
