# Say each field once

*Code at [`ch03`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch03).*

The `form` module has twelve fields. Think about where one of them, say the side branch's length
ratio, has to appear for the program to work.

The resolved species needs it as a struct field, `len_side: f64`. A layer of the species file needs
it too, but as something it may leave out, so `Option<f64>`. The file spells it `lenSide`, not
`len_side`, so both structs need that name. The core layer needs its default, 0.618. The checks need
its hard range, 0.3–1. Code that looks fields up by name needs the name in a list. That's six places
for one fact, times twelve fields, times six field modules.

Write those by hand and they'll drift. Somebody adds a field to the struct and forgets the sparse
twin, and the file can't set it. Somebody fixes a default in one place and not in the other. Nothing
complains until a plant comes out wrong.

So each field is said once, on one line, and a declarative macro writes the six places from it. What
"done" meant was dull on purpose: `Form::default()` has depth 8, kids 2, golden phyllo and an angle
of 55, the values written on the field lines.

## One line per field

Here's the whole declaration of `form`:

**`crates/flora-core/src/species/fields.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03/crates/flora-core/src/species/fields.rs))

```rust
fields! {
    /// Relative rules, measured in the parent branch's own frame, so they repeat at every scale.
    Form, SparseForm, "form" {
        depth "depth": u32 = 8, 1..=12;
        kids "kids": u32 = 2, 2..=8;
        phyllo "phyllo": Phyllo = Phyllo::Golden;
        angle "angle": f64 = 55.0, 0..=120;
        deflect "deflect": f64 = 0.15, 0..=1;
        len_side "lenSide": f64 = 0.618, 0.3..=1;
        len_lead "lenLead": f64 = 0.82, 0.3..=1;
        rad_side "radSide": f64 = 0.618, 0.3..=0.707;
        trunk_len "trunkLen": f64 = 16.0, 2..=40;
        base_r "baseR": f64 = 4.0, 0.1..=8;
        curl "curl": f64 = 0.0, -60..=60;
        min_r "minR": f64 = 0.06, 0.02..=1;
    }
}
```

The head of the block names three things: the resolved struct, its sparse twin, and the module's
name as messages spell it. Each line after that is one field. Read `len_side` left to right: Rust
name, JSON name, type, default, hard range.

The range is optional. `phyllo` has none, because it's one of the [named
choices](ch02-named-choices.md) and serde already refuses anything off its list. The same goes for
`bool` fields like `wood.domes`. Only numbers get a range.

Every line spells the name twice, even when both spellings are the same word (`depth "depth"`). The
macro could turn the identifier into a string with `stringify!` and save the second spelling for most
fields. But then `lenSide` would need a second kind of line. One shape that always works beats a
short form with an exception. And the JSON names keep their camel case because they *are* the
species format, the names a person types into the file.

The other five modules are the same macro with fewer lines. `world` has three, `noise` four, `wood`
two, and the two foliage kinds, `Needles` and `Leaves`, six and two. All six blocks sit in
`fields.rs` one after the other, so the whole species format fits in about seventy lines.

### The same table in JavaScript

The same generator exists in JavaScript, and its schema is one table with a row per field:

**`src/core/schema.js`** (excerpt, [full file](https://github.com/dynnamitt/fractal_flora-js/blob/main/src/core/schema.js))

```js
const F=(type,hard,def,tier,label,o)=>Object.assign({type,hard,def,tier,label},o||{});
// …
  form:{label:'Form',note:'Relative rules, measured in the parent branch’s own frame, so they repeat at every scale.',fields:{
    depth:   F('int',[1,12],8,'primary','Generations (max)'),
    kids:    F('int',[2,8],2,'primary','Children per fork'),
    // …
    lenSide: F('num',[0.3,1],0.618,'primary','Side length ratio',{step:0.001,scale:1,gold:1}),
```

That table is data. Generic code walks it at run time to fill defaults and check ranges, and a
species stays a plain object. If some later code reads `form.lenSdie`, it gets `undefined`, and the
first sign of trouble is a tree with `NaN` in it.

The Rust table is read by the compiler instead. The macro runs at compile time and turns the rows
into two struct types, so a typo in a field name is a compile error, and a field's type is a real
type that serde enforces when it reads the file. Same single source; it just feeds the type checker
instead of a loop.

## What the macro writes

A `macro_rules!` macro ([RPL 20.5](https://doc.rust-lang.org/book/ch20-05-macros.html)) is a set of
patterns over tokens, each with a template. Here's the pattern that reads a block, and the first part
of what it writes:

**`crates/flora-core/src/species/fields.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03/crates/flora-core/src/species/fields.rs))

```rust
macro_rules! fields {
    // …
    (
        $(#[$meta:meta])*
        $name:ident, $sparse:ident, $module:literal {
            $( $field:ident $json:literal : $type:ty = $default:expr $(, $lo:literal ..= $hi:literal)? ; )+
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
        pub struct $name {
            $(
                #[doc = concat!("`", $module, ".", $json, "`")]
                #[serde(rename = $json)]
                pub $field: $type,
            )+
        }

        #[doc = concat!("The `", $module, "` fields one layer sets; the rest stay `None`.")]
        #[derive(Clone, Debug, Default, PartialEq, serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $sparse {
            $(
                #[doc = concat!("`", $module, ".", $json, "`")]
                #[serde(rename = $json)]
                pub $field: Option<$type>,
            )+
        }

        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $default,)+ }
            }
        }

        impl $name {
            /// The module's name in paths and messages.
            pub const MODULE: &'static str = $module;
            /// Every field's JSON name, in declaration order.
            pub const FIELD_NAMES: &'static [&'static str] = &[$($json),+];
            // …
        }
    };
}
```

The pattern is the field line from above, written in fragments: `$field:ident`, `$json:literal`,
`$type:ty`, `$default:expr`. `$( … )+` repeats it once or more, and the inner `$( … )?` makes the
range optional. In the template, every `$( … )+` walks the same captured lines again, so each loop
over the fields produces one more piece: struct fields, sparse fields, defaults, names.

The punctuation in the field line isn't decoration. Rust only lets certain tokens follow some
fragment kinds, so that a later version of the language can grow the grammar without breaking
macros. An `expr` may be followed by `,`, `;` or `=>` and little else. That's why the default ends at
a comma before the range, and the line ends with `;`. A `ty` may be followed by `=`, which is what
separates the type from its default. `-60` still counts as one `literal`, so `curl`'s range needs no
special case.

### Two structs, two directions

`Form` is the resolved module, every field set. `SparseForm` is what one layer of a species says
about `form`: every field an `Option`, `None` meaning "this layer doesn't touch it". Both come from
the same lines, so they can't disagree on which fields exist or what type each one has.

Look at the derives. `Form` gets `Serialize` and no `Deserialize`. `SparseForm` gets `Deserialize`
and no `Serialize`. Each derives only the direction it's used in. A species file is read as sparse
layers and written as a resolved species, never the other way round, so no code path can parse a
`Form` straight from JSON and skip the layers. The type system holds that rule for free.

`Form` is also `Copy`. Every field is a number, a `bool` or a fieldless enum, so the whole module is
under a hundred bytes that copy like an integer. That pays off in later chapters, where resolving a
species makes new modules from old ones instead of editing them in place.

Serde reads both structs through the attributes the macro writes onto each field. `#[serde(rename =
$json)]` is the per-field cousin of the `rename_all` you met on the [enums](ch02-named-choices.md#what-derive-writes-for-you):
the field is `len_side` in Rust and `lenSide` in the file, in both directions. `#[serde(deny_unknown_fields)]`
on the sparse twin turns a key it doesn't know into an error. Without it, serde skips unknown keys, and
a misspelt `lenSdie` would be ignored without a word: the plant would come out with the default and
you'd never know why.

Then there are the doc lines. The crate [denies missing
docs](ch01-a-workspace-and-one-binary.md#a-library-with-a-binary-attached), and a generated field is
a public item like any other. `#[doc = concat!(…)]` builds each field's doc string at compile time,
so `len_side`'s reads `form.lenSide`, which is what a reader of the species format wants to know.
`concat!` works here because every piece is a literal.

The template writes `serde::Serialize`, not `Serialize`. A macro's paths resolve
where it's used, and a full path works without the caller having imported anything.

### Defaults as one expression

`Default` is the struct literal with every field set to its line's default. It builds a value and
returns it, with nothing assigned after the fact, so there's no moment when a `Form` exists half
filled. And because the sparse twin derives `Default` too, `SparseForm::default()` is a layer with
every field `None`: a layer that says nothing.

A full default plus struct update syntax is the natural way to write "the default, but different
here": `Form { kids: 3, ..Form::default() }`. That's a new value built from an old one, which is the
shape the rest of Part I keeps returning to.

### Optional pieces

There's one awkward spot in the template. The range is optional, and some generated code depends on
whether a line has one. A `$( … )?` can only repeat the tokens inside it, it can't say "otherwise, do
this". The macro handles that with internal rules: extra arms at the top, tagged `@number` and
`@check`, that the main arm calls with or without the range.

**`crates/flora-core/src/species/fields.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03/crates/flora-core/src/species/fields.rs))

```rust
    (@number $value:expr, $lo:literal) => {
        Some($value as f64)
    };
    (@number $value:expr) => {
        None
    };
```

Called as `fields!(@number self.$field $(, $lo)?)`, the range's lower bound is either there or not,
and the arm that matches decides. A field with a range is a number, so it comes back as an `f64`; a
field without one isn't. That's what `Form::number("kids")` is built on: a generated `match` from
each JSON name to its value, which [Chapter 8](ch08-advice.md) uses to check natural ranges.
`@check` uses the same trick to write a range check only for fields that have one, and it's the
subject of the next chapter.

The `@` prefix is a convention, not syntax. No real call starts with `@number`, so the helper arms
can't be hit by accident.

## Names as constants

The last two items in the template are the names. `MODULE` is the string from the block's head,
`"form"`. `FIELD_NAMES` is every JSON name in declaration order, a `&'static` slice built at compile
time. A list of names held as const data is a table, and code that needs to know whether a key
belongs to a module asks the table with `contains` instead of branching on strings. The foliage
modules lean on that in [Chapter 6](ch06-fields-that-depend-on-a-kind.md).

`MODULE` holds the name that range messages put in front of a field: `form.depth`, not `depth`. A
path like `form.kids` uses the same name to find its module, and there it used to be typed again.

> **Review lesson: a name the code already holds shouldn't be typed again**
>
> Range messages name a module from its field block, which `MODULE` holds; the path lookup retyped
> `"form"`, `"world"` and `"noise"`. Two spellings of one name can drift apart.
>
> **Before:** **`crates/flora-core/src/species/mod.rs`** at `part1-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-impl/crates/flora-core/src/species/mod.rs))
>
> ```rust
>     pub fn number(&self, path: &str) -> Option<f64> {
>         match path.split_once('.')? {
>             ("form", field) => self.form.number(field),
>             ("world", field) => self.world.number(field),
>             ("noise", field) => self.noise.number(field),
>             _ => None,
>         }
>     }
> ```
>
> **After:** **`crates/flora-core/src/species/mod.rs`** at `part1-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-simplify/crates/flora-core/src/species/mod.rs))
>
> ```rust
>     pub fn number(&self, path: &str) -> Option<f64> {
>         match path.split_once('.')? {
>             (Form::MODULE, field) => self.form.number(field),
>             (World::MODULE, field) => self.world.number(field),
>             (Noise::MODULE, field) => self.noise.number(field),
>             _ => None,
>         }
>     }
> ```
>
> Each arm reads the name from its declaration, so there's one spelling. A `const` may stand in a
> pattern, so the `match` stays a `match`.

That works because `MODULE` is an [associated
constant](ch02-named-choices.md#every-value-where-something-needs-them) of type `&'static str`, and a `&str` constant
in a pattern compares by value, just like the literal it replaced. Reach for that whenever a `match`
needs to agree with a name defined somewhere else.

## Where the sparse twins go

A species file is a stack of layers, and one layer is a `SparseSpec`. It holds each module's sparse
twin, and the module itself is optional too:

**`crates/flora-core/src/species/mod.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03/crates/flora-core/src/species/mod.rs))

```rust
/// One layer of a species as written: only what it sets.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SparseSpec {
    // …
    /// `form` fields.
    pub form: Option<SparseForm>,
    /// `world` fields.
    pub world: Option<SparseWorld>,
    /// `noise` fields.
    pub noise: Option<SparseNoise>,
    /// `wood` fields.
    pub wood: Option<SparseWood>,
    // …
}
```

So a layer can leave out the whole `form` object, or give one with some fields, or give `{}`. The
first and last mean the same thing. Serde treats an `Option` field as missing-means-`None`, and it
reads JSON `null` as `None` too, so `"kids": null` doesn't set kids to anything: the default stays.
A layer can't "unset" a field below it; it can only say nothing.

How a `SparseForm` lands on a `Form` (and what happens when its numbers are out of range) is the job
of `Form::with`, and of the next chapter.

## Running it

A species that sets one field and leaves the rest to the macro's defaults:

```console
$ cat kids.json
{
  "class": "experimental",
  "form": { "kids": 3 }
}
$ cargo run -q --bin sampler -- kids.json | sed -n '1,17p'
{
  "class": "experimental",
  "form": {
    "depth": 8,
    "kids": 3,
    "phyllo": "golden",
    "angle": 55.0,
    "deflect": 0.15,
    "lenSide": 0.618,
    "lenLead": 0.82,
    "radSide": 0.618,
    "trunkLen": 16.0,
    "baseR": 4.0,
    "curl": 0.0,
    "minR": 0.06
  },
  "world": {
```

Every field of `form` is there, in declaration order, under its JSON name. `kids` is the layer's;
the other eleven are the defaults from the field lines. The experimental class adds no defaults of
its own, so you see the macro's values unchanged.

Now the Rust spelling of a field:

```console
$ cat snake.json
{
  "class": "herb",
  "form": { "len_side": 0.5 }
}
$ cargo run -q --bin sampler -- snake.json
unknown field `len_side`, expected one of `depth`, `kids`, `phyllo`, `angle`, `deflect`, `lenSide`, `lenLead`, `radSide`, `trunkLen`, `baseR`, `curl`, `minR` at line 3 column 22
$ echo $?
1
```

`deny_unknown_fields` refused it, and the list after `expected one of` is the `rename`s, written by
serde's derive from the attributes the macro put on each field. Nobody typed that list.

The type on a field line counts as a check too:

```console
$ cat half.json
{
  "class": "herb",
  "form": { "depth": 6.5 }
}
$ cargo run -q --bin sampler -- half.json
invalid type: floating point `6.5`, expected u32 at line 3 column 24
```

Half a generation doesn't parse as a `u32`, so it never gets as far as a range. A `depth` of 14
would. It's a perfectly good `u32` and a bad depth, and that's the line the next chapter teaches
`with` to write, along with every other bad field in the same layer.
