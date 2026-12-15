# A species file

*Code at [`ch05`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch05).*

[Chapter 4](ch04-every-error-at-once.md) checked one module of one layer and reported every bad value
in it. A species file is bigger than that. It names a class, has up to five modules, and may carry
keys that don't concern the mesh at all. And it can go wrong in two different ways.

It can have the wrong shape: a key nobody knows, a string where a number goes, a missing `class`.
Or the shape can be fine and the values wrong: a depth of 0, a light of 9. The first kind is serde's
to find, and serde stops at the first one. The second kind is ours, and we've just learned to collect
all of them.

"Done" was a misspelt field on the second line of a file, reported with its place. The test asks for
both halves of the message:

```rust
assert!(e.contains("unknown field `dept`") && e.contains("line 2"), "{e}");
```

## One layer, as written

Here's what a species file is to the crate: one layer, every part of it optional except the class.

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch05/crates/flora-core/src/species/mod.rs))

```rust
/// One layer of a species as written: only what it sets.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SparseSpec {
    /// A stable id, e.g. `sunflower`.
    pub id: Option<String>,
    /// The class whose defaults and natural ranges apply.
    pub class: Class,
    /// `form` fields.
    pub form: Option<SparseForm>,
    /// `world` fields.
    pub world: Option<SparseWorld>,
    /// `noise` fields.
    pub noise: Option<SparseNoise>,
    /// `wood` fields.
    pub wood: Option<SparseWood>,
    /// The foliage kind and its fields.
    pub foliage: Option<SparseFoliage>,
    /// A name for people: read, then dropped, as the mesh doesn't need it.
    pub name: Option<IgnoredAny>,
    /// A bark kind: read, then dropped; the client colours the wood.
    pub bark: Option<IgnoredAny>,
    /// Where a bred species came from: read, then dropped.
    pub lineage: Option<IgnoredAny>,
    /// A camera hint: read, then dropped.
    pub view: Option<IgnoredAny>,
    /// Read, then dropped.
    pub bred: Option<IgnoredAny>,
}
```

It's the same move one level up from [`SparseForm`](ch03-say-each-field-once.md#two-structs-two-directions).
Each module is an `Option` of its sparse twin, so a file that doesn't mention `world` leaves it
`None`, and the layer below decides. `foliage` is the odd one out, a `SparseFoliage` that keeps its
fields untyped until it knows its kind; [Chapter 6](ch06-fields-that-depend-on-a-kind.md) is about why.

`class` is the one field that isn't an `Option`. A species without a class has no defaults to sit on
and no natural ranges to be judged against, so the type doesn't allow one. There's no check to write:
to the derive, a field that isn't an `Option` is required, so serde refuses `{}` with
`missing field `class``.

`deny_unknown_fields` does here what it does [on the modules](ch03-say-each-field-once.md#two-structs-two-directions): a top-level key that isn't one of these
is an error, not a shrug. Misspell `foliage` as `folage` and you hear about it.

### Keys read and dropped

The last five fields are the interesting ones. Species files out in the world carry a `name` for
people, a `bark` for whoever paints the wood, a `lineage` and a `bred` from breeding, a `view` for a
camera. None of them changes the mesh, but a file that has them should still load, and
`deny_unknown_fields` would refuse it.

Drop `deny_unknown_fields` and they get through, but so does `folage`, and you're back to the plant
that quietly ignores you. What you want is a short, exact list of keys that are allowed and unused.

That's what serde's `IgnoredAny` is for. Its `Deserialize` reads any value, of any shape, and keeps
nothing: serde still walks it, so it has to be valid JSON, but nothing is built or stored.
`Option<IgnoredAny>` makes the key optional like the rest, and the type tells the reader what
happens to it.

That's how [Chapter 2](ch02-named-choices.md#four-enums)'s `"bark": {"kind": "brich"}` got through:
nobody looked at it, so nobody could object to the spelling.

The same generator in JavaScript keeps the same list as a set, checked by hand:

**`src/core/schema.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/schema.js))

```js
const SPEC_KEYS=new Set(['id','name','class','lineage','view','bred',...Object.keys(MODULES)]);
// …
  for(const [ln,L] of layers)for(const k in L)if(!SPEC_KEYS.has(k))errors.push(ln+': “'+k+'” is not a module. Modules are '+Object.keys(MODULES).join(', ')+'.');
```

The JS builds its list at runtime and checks it with a loop someone had to write and has to keep
calling. In Rust the struct *is* the list: the derive writes the check from the fields, and you
can't forget to run it. The types also tell the keys that get read from the ones merely let through;
in the JS set they look exactly alike.

The trade: the JS runs that loop after resolving, so an unknown key comes back alongside every range
error. Serde refuses an unknown key while it parses, before any range is checked.

The reader didn't always drop these keys.

> **Review lesson: a key you accept but never use is read and dropped, not carried**
>
> `name` and `bark` travelled through every layer into the resolved species. Bark needed its own
> sparse struct, an enum, a merge line in `with` and a custom serializer so the output read back as
> input, all for two values nothing downstream reads.
>
> **Before:** **`crates/flora-core/src/species/mod.rs`** at `part1-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-simplify/crates/flora-core/src/species/mod.rs))
>
> ```rust
> pub struct SparseSpec {
>     // …
>     /// A name for people.
>     pub name: Option<String>,
>     // …
>     /// The bark kind.
>     pub bark: Option<SparseBark>,
>     // …
> }
>
> /// The bark a layer picks.
> #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
> #[serde(deny_unknown_fields)]
> pub struct SparseBark {
>     /// The kind, if this layer picks one.
>     pub kind: Option<BarkKind>,
> }
> // …
>     /// Joints and taper.
>     pub wood: Wood,
>     /// The bark kind, written `{"kind": …}` as a layer writes it.
>     #[serde(serialize_with = "bark_as_layer")]
>     pub bark: BarkKind,
>     /// The foliage and its fields.
>     pub foliage: Foliage,
> }
>
> /// Writes the bark the way a species layer does, so a resolved species reads back as one.
> fn bark_as_layer<S: serde::Serializer>(kind: &BarkKind, serializer: S) -> Result<S::Ok, S::Error> {
>     SparseBark { kind: Some(*kind) }.serialize(serializer)
> }
> ```
>
> **After:** **`crates/flora-core/src/species/mod.rs`** at `part1-review` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-review/crates/flora-core/src/species/mod.rs))
>
> ```rust
> pub struct SparseSpec {
>     // …
>     /// A name for people: read, then dropped, as the mesh doesn't need it.
>     pub name: Option<IgnoredAny>,
>     /// A bark kind: read, then dropped; the client colours the wood.
>     pub bark: Option<IgnoredAny>,
>     // …
> }
> // …
>     /// Joints and taper.
>     pub wood: Wood,
>     /// The foliage and its fields.
>     pub foliage: Foliage,
> }
> ```
>
> Each key is now one line that says what happens to it. The resolved species holds only what the
> mesh reads, so it has nothing to merge, default or write back in a special shape. Data that isn't
> carried can't drift.

## Two kinds of mistake

A file can fail in two ways, so the error is an enum with two variants:

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch05/crates/flora-core/src/species/mod.rs))

```rust
/// Why a species can't be used.
#[derive(Debug)]
pub enum SpecError {
    /// The JSON has the wrong shape: serde's first error, with its line and column.
    Json(serde_json::Error),
    /// The shape is right but values are not: one message each.
    Invalid(Vec<String>),
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SpecError::Json(e) => write!(f, "{e}"),
            SpecError::Invalid(messages) => f.write_str(&messages.join(LINE_SEP)),
        }
    }
}

impl std::error::Error for SpecError {}
```

`Json` keeps serde's error whole. A `serde_json::Error` knows its line and column, and its `Display`
already ends with `at line 3 column 18`, so `{e}` is all the formatting it needs.

`Invalid` holds the messages `with` returns, now from every module, joined one per line with
`LINE_SEP`. [Chapter 4](ch04-every-error-at-once.md#one-signature) saw nothing to gain from an error
enum while that list was all there was. Now there are two different things to carry: a parser's
error with a position, and a list of sentences. A caller can `match` on them. `sampler` doesn't need
to; it calls `to_string()`, and `Display` makes both read the same way to a person.

`impl std::error::Error` with an empty body is the last piece: the trait's methods all have
defaults, and `Debug` plus `Display` are all it asks for. With it, a `SpecError` fits anywhere
Rust code expects an error, `Box<dyn Error>` included
([RPL 9.2](https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html)).

Making a `SpecError` is the shortest code in the chapter:

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch05/crates/flora-core/src/species/mod.rs))

```rust
/// Reads one layer of a species from JSON, without checking its values.
///
/// - `json`: the species text.
///
/// Returns the layer, or serde's first shape error.
pub fn parse(json: &str) -> Result<SparseSpec, SpecError> {
    serde_json::from_str(json).map_err(SpecError::Json)
}
```

`SpecError::Json` is passed to `map_err` with no closure around it. A tuple variant is also a
function, here `fn(serde_json::Error) -> SpecError`, so naming it is enough. You'll see the same
trick wherever a variant wraps a value: `map(Foliage::Needles)`, `map_err(SpecError::Invalid)`.

## Parse, then validate

`parse` says "without checking its values", and the split is deliberate. Serde builds a
`SparseSpec` in one pass over the text. When a value doesn't fit, there's no struct to keep filling,
so it stops and reports that one place. That isn't a flaw you could configure away; it's what
building a typed value from a stream means.

So the crate gives serde as little to judge as it can. [Chapter 3](ch03-say-each-field-once.md#optional-pieces)
made every number in the sparse twins an `f64`, so `"depth": 6.5` and `"kids": -1` both parse and
reach our checks. What's left for serde is true shape: unknown keys, missing `class`, a string where
a number goes, a variant that doesn't exist. Everything about values is ours, and ours collects.

Here's what that looks like when a file has both kinds:

```console
$ cat both.json
{
  "class": "herb",
  "form": { "depth": 0 },
  "world": { "light": "bright" }
}
$ cargo run -q --bin sampler -- both.json
invalid type: string "bright", expected f64 at line 4 column 30
```

`depth: 0` is out of range, and you don't hear about it. The file never became a `SparseSpec`, so
there was nothing to check. Fix the shape and the next run tells you every range mistake at once.
At worst that's two round trips, not one per mistake.

It's [Chapter 4](ch04-every-error-at-once.md#what-a-form-promises)'s [P5] promise in two stages:
`parse` gives a `SparseSpec` with the right keys and kinds of value, and resolving gives a
`Resolved` whose values are all in range.

## Every module at once

Resolving a layer calls each module's `with` and puts the answers together:

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch05/crates/flora-core/src/species/mod.rs))

```rust
    /// Applies one layer on top of this one.
    ///
    /// - `layer`: what the layer sets.
    ///
    /// Returns the new species, or every error from every module of the layer.
    pub fn with(&self, layer: &SparseSpec) -> Result<Resolved, Vec<String>> {
        let form = apply(&self.form, layer.form.as_ref(), Form::with);
        let world = apply(&self.world, layer.world.as_ref(), World::with);
        let noise = apply(&self.noise, layer.noise.as_ref(), Noise::with);
        let wood = apply(&self.wood, layer.wood.as_ref(), Wood::with);
        let foliage = apply(&self.foliage, layer.foliage.as_ref(), Foliage::with);
        both(both(both(form, world), both(noise, wood)), foliage).map(
            |(((form, world), (noise, wood)), foliage)| Resolved {
                id: layer.id.clone().or_else(|| self.id.clone()),
                class: self.class,
                form,
                world,
                noise,
                wood,
                foliage,
            },
        )
    }
```

It's the same signature as `Form::with`, one level up: borrow the species so far, borrow a layer,
return a new species or the messages. Nothing is mutated, so the layers can be folded later.

The five `let`s hold five `Result`s, and none of them uses `?`. Write `apply(…)?` and a bad `form`
would return before `world` was ever looked at, the exact thing [Chapter 4](ch04-every-error-at-once.md#why-not-)
avoided inside a module. No module's check depends on another's value, so all five run, every time.

### Two results, every error

Putting them together is the job of a small generic function:

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch05/crates/flora-core/src/species/mod.rs))

```rust
/// Both results, or every error from either.
fn both<A, B>(a: Result<A, Vec<String>>, b: Result<B, Vec<String>>) -> Result<(A, B), Vec<String>> {
    match (a, b) {
        (Ok(a), Ok(b)) => Ok((a, b)),
        (a, b) => Err(a.err().into_iter().chain(b.err()).flatten().collect()),
    }
}
```

`both` takes two results of any two types and gives back one. If both are `Ok`, you get the pair. If
either failed, you get every message from both, `a`'s first. `?` or `and_then` would give you `a`'s
errors and never look at `b`.

The second arm is a pipeline you've nearly met before. `Result::err()` turns a result into an
`Option` of its error, so `a.err().into_iter()` is an iterator of zero or one `Vec<String>`. `chain`
adds `b`'s zero or one. `flatten` opens each `Vec` into its strings, the way it opened `Option`s in
[Chapter 4](ch04-every-error-at-once.md#collect-then-decide), and `collect` gathers them. One
expression covers three cases (`a` failed, `b` failed, both failed), and the `Ok` half of a mixed
pair is dropped: all or nothing, as before.

Because `both` makes pairs, five results make a nested tuple, and the closure in `with` takes it
apart with a pattern that mirrors the calls: `(((form, world), (noise, wood)), foliage)`. It's not
pretty, but get the nesting wrong and it doesn't compile. The messages come out
in the order of the calls, form to foliage, whatever order the file wrote its modules in.

The `id` line is the only field that isn't a module: the layer's id if it has one, the one below if
not, built with `or_else` rather than an `if`.

### A module the layer doesn't mention

Each `let` goes through `apply`:

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch05/crates/flora-core/src/species/mod.rs))

```rust
/// Applies a module's sparse layer if there is one.
fn apply<T: Copy, S>(
    base: &T,
    sparse: Option<&S>,
    with: impl Fn(&T, &S) -> Result<T, Vec<String>>,
) -> Result<T, Vec<String>> {
    sparse.map_or(Ok(*base), |layer| with(base, layer))
}
```

If the layer has no such module, the result is `Ok` with a copy of the one below; `T: Copy` lets
`*base` make it, and every module is a small plain value, as
[Chapter 3](ch03-say-each-field-once.md#two-structs-two-directions) set up. Otherwise `apply` calls
the module's `with`, passed in as `Form::with`, `World::with` and so on. A method is a function too,
with `&self` as its first argument, so `Form::with` has exactly the shape
`Fn(&Form, &SparseForm) -> Result<Form, Vec<String>>`. One generic helper serves all five modules,
`Foliage` included, because they all agreed on that shape.

The `sparse` parameter used to be spelled differently.

> **Review lesson: take `Option<&T>`, not `&Option<T>`**
>
> `apply` borrowed the whole `Option`, so every caller needed an `Option<S>` it owned to lend, and the
> body had to call `as_ref()` before it could look inside. The signature asked for more than the
> function used.
>
> **Before:** **`crates/flora-core/src/species/mod.rs`** at `part1-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-impl/crates/flora-core/src/species/mod.rs))
>
> ```rust
> fn apply<T: Copy, S>(
>     base: &T,
>     sparse: &Option<S>,
>     with: impl Fn(&T, &S) -> Result<T, Vec<String>>,
> ) -> Result<T, Vec<String>> {
>     sparse.as_ref().map_or(Ok(*base), |s| with(base, s))
> }
> // …
>         let form = apply(&self.form, &layer.form, Form::with);
> ```
>
> **After:** **`crates/flora-core/src/species/mod.rs`** at `part1-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-simplify/crates/flora-core/src/species/mod.rs))
>
> ```rust
> fn apply<T: Copy, S>(
>     base: &T,
>     sparse: Option<&S>,
>     with: impl Fn(&T, &S) -> Result<T, Vec<String>>,
> ) -> Result<T, Vec<String>> {
>     sparse.map_or(Ok(*base), |layer| with(base, layer))
> }
> // …
>         let form = apply(&self.form, layer.form.as_ref(), Form::with);
> ```
>
> `Option<&S>` asks only for "maybe a reference". Any caller can make one, from a field with
> `as_ref()`, from a plain value with `Some(&x)`, or as `None`, without owning an `Option` to lend.
> The body reads the value directly, and the conversion happens once, where the data lives.

## Loading a file

`parse` and `Resolved::with` meet in `load`, the function `sampler` calls:

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch05/crates/flora-core/src/species/mod.rs))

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

The `?`s are the parse stage: a file with the wrong shape has nothing to resolve, so stopping is
right, and since `parse` already returns a `SpecError`, `?` needs no conversion. The class defaults
go through the same `parse`, because they're written as species JSON too. The rest is the validate
stage: it folds the layers, starting from the core, and wraps whatever messages come back in
`SpecError::Invalid`. How that `try_fold` builds a species out of layers is
[Chapter 7](ch07-layers.md)'s subject; for now, the species file is the layer whose mistakes you see.

## Running it

The shape mistake from the first test:

```console
$ cat dept.json
{
  "class": "herb",
  "form": { "dept": 6 }
}
$ cargo run -q --bin sampler -- dept.json
unknown field `dept`, expected one of `depth`, `kids`, `phyllo`, `angle`, `deflect`, `lenSide`, `lenLead`, `radSide`, `trunkLen`, `baseR`, `curl`, `minR` at line 3 column 18
$ echo $?
1
```

That's `SpecError::Json` printing serde's message as it is, place included.

And the keys that get read and dropped:

```console
$ cat dropped.json
{
  "id": "daisy",
  "name": "A daisy",
  "class": "herb",
  "bark": { "kind": "brich" },
  "view": { "camera": "orbit" },
  "form": { "depth": 3 }
}
$ cargo run -q --bin sampler -- dropped.json | head -4
{
  "id": "daisy",
  "class": "herb",
  "form": {
```

It loads and exits 0. `id` survives, because the resolved species keeps it. `name`, `bark` and
`view` were accepted, walked and forgotten; there's no trace of them in the output, misspelt bark
and all.

Last, the repo's own catalogue of errors, `examples/mistakes.json`:

```console
$ cat examples/mistakes.json
{
  "id": "mistakes",
  "name": "A sunflower with every kind of mistake",
  "class": "herb",
  "view": { "camera": "orbit" },
  "form": { "depth": -1, "kids": 2.5, "trunkLen": 40.0 },
  "world": { "light": 9 },
  "foliage": { "perTip": "many", "size": 99, "years": 2 }
}
$ cargo run -q --bin sampler -- examples/mistakes.json
form.depth = -1 is outside the hard range 1–12.
form.kids = 2.5 is not a whole number.
world.light = 9 is outside the hard range -1–1.5.
foliage.years only exists for foliage kind needles or mixed, and this one is leaves.
foliage.perTip = "many" is not a number.
foliage.size = 99 is outside the hard range 0.3–5.
```

Six mistakes from three modules, each said once. `name` and `view` aren't among them. The foliage
lines are a different breed: `years` is a real field, just not for leaves, and `"many"` is a type
mistake that somehow didn't stop serde. Both come from foliage keeping its fields untyped until it
knows its kind, which is the [next chapter](ch06-fields-that-depend-on-a-kind.md).
