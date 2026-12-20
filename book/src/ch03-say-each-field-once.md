# Say each field once

*Code at [`ch03`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch03). · [Contents](../TOC.md)*

The `form` module has twelve fields. Think about where one of them, say the side branch's length
ratio, has to appear for the program to work.

The resolved species needs it as a struct field, `len_side: f64`. A layer of the species file needs
it as an `Option`, since a layer may leave it out. Both need the file's spelling, `lenSide`. The core
layer needs its default, 0.618, and the checks its hard range, 0.3–1. Code that looks fields up by
name needs it in a list and in a `match` or two. That's half a dozen places for one fact, times
twelve fields, times six modules.

Write those by hand and they'll drift. Add a field to the struct, forget the sparse twin, and the
file can't set it. Nothing complains until a plant comes out wrong.

So each field is said once, on one line, and a declarative macro writes every place from it. "Done"
was dull on purpose: `Form::default()` has depth 8, kids 2, golden phyllo and an angle of 55, the
values on the field lines.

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

The range is optional. `phyllo` has none: it's one of the [named choices](ch02-named-choices.md),
and serde already refuses anything off its list. `bool` fields like `wood.domes` have none either.
Only numbers get a range, and as you'll see, having one is what makes a field a number to the macro.

Every line spells the name twice, even when both spellings match (`depth "depth"`). `stringify!`
could save the second spelling for most fields, but then `lenSide` would need a second kind of line.
One shape that always works beats a short form with an exception. The JSON names keep their camel
case because they *are* the species format.

The other five modules are the same macro with fewer lines: `world` has three, `noise` four, `wood`
two, and the two foliage kinds, `Needles` and `Leaves`, six and two. All six blocks sit in
`fields.rs` one after another, so the whole species format fits in about seventy lines.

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
species stays a plain object. Read `form.lenSdie` somewhere and you get `undefined`; the first sign
of trouble is a tree full of `NaN`.

The Rust table is read by the compiler instead. The macro turns the rows into two struct types at
compile time, so a typo in a field name is a compile error, and `depth` in a resolved species is a
real `u32` that no later code has to second-guess.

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
                pub $field: Option<fields!(@sparse $type $(, $lo)?)>,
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
range optional. In the template, every `$( … )+` walks the same captured lines again, once per
piece: struct fields, sparse fields, defaults, names.

The punctuation in the field line isn't decoration. Rust only lets certain tokens follow some
fragment kinds, so the language can grow its grammar later without breaking macros. An `expr` may be
followed by `,`, `;` or `=>` and little else, which is why the default ends at a comma and the line
at `;`. A `ty` may be followed by `=`, which separates the type from its default. And `-60` counts as
one `literal`, so `curl`'s range needs no special case.

The template writes `serde::Serialize`, not `Serialize`. A macro's paths resolve where it's used, so
the expansion names serde itself instead of counting on an import at the call site.

### Two structs, two directions

`Form` is the resolved module, every field set. `SparseForm` is what one layer of a species says
about `form`: every field an `Option`, `None` meaning "this layer doesn't touch it". Both come from
the same lines, so they can't disagree on which fields exist.

Look at the derives. `Form` gets `Serialize` and no `Deserialize`; `SparseForm` the reverse. A
species file is read as sparse layers and written as a resolved species, never the other way round,
so no code path can parse a `Form` straight from JSON and skip the layers. The type system holds that
rule for free.

`Form` is also `Copy`: every field is a number, a `bool` or a fieldless enum, so the whole module
copies like an integer. That pays off when resolving builds new modules from old ones instead of
editing them in place.

Serde reads both structs through the attributes the macro writes onto each field. `#[serde(rename =
$json)]` is the per-field cousin of the `rename_all` you met on the
[enums](ch02-named-choices.md#what-derive-writes-for-you): the field is `len_side` in Rust and
`lenSide` in the file, in both directions. `#[serde(deny_unknown_fields)]` on the sparse twin turns
a key it doesn't know into an error. Without it, serde skips unknown keys, and a misspelt `lenSdie`
would be ignored without a word: the plant would come out with the default and you'd never know why.

An `Option` field also gives a layer two ways to say nothing. A missing key is `None`, and so is JSON
`null`, so `"kids": null` doesn't set kids to anything: the default stays. A layer can't "unset" a
field below it; it can only stay quiet.

Then the doc lines. The crate [denies missing
docs](ch01-a-workspace-and-one-binary.md#a-library-with-a-binary-attached), and a generated field is
a public item like any other. `#[doc = concat!(…)]` builds each doc string from literals at compile
time, so `len_side`'s reads `form.lenSide`.

### Defaults as one expression

`Default` is a struct literal with every field set to its line's default: one expression, so there's
no moment when a `Form` exists half filled. The sparse twin derives `Default` too, so
`SparseForm::default()` is a layer that says nothing. And a full default makes struct update syntax
read naturally: `Form { kids: 3, ..Form::default() }` is a new value built from an old one, the shape
the rest of Part I keeps returning to.

## Optional pieces

There's one awkward spot in the template. The sparse field isn't `Option<$type>`; its type comes from
a nested call, `fields!(@sparse $type $(, $lo)?)`. Some of what the macro writes depends on whether a
line has a range, and a `$( … )?` can only repeat the tokens inside it; it can't say "otherwise, do
this". So the macro has internal rules: extra arms at the top, each tagged with an
`@` word, that the main arm calls with the range's lower bound or without it.

**`crates/flora-core/src/species/fields.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03/crates/flora-core/src/species/fields.rs))

```rust
    (@sparse $type:ty, $lo:literal) => { f64 };
    (@sparse $type:ty) => { $type };
    (@from $value:expr, $type:ty, $lo:literal) => { $value as $type };
    (@from $value:expr, $type:ty) => { $value };
    (@type $type:ty, $lo:literal) => { "number" };
    (@type $type:ty) => { stringify!($type) };
    (@number $value:expr, $lo:literal) => {
        Some($value as f64)
    };
    (@number $value:expr) => {
        None
    };
```

Each pair reads the same way: the first arm is for a line with a range, the second for one without.
A field with a range is a number, and the four pairs say what that means in four places.

`@sparse` is the type the sparse twin reads. Every number is read as an `f64`, whatever its resolved
type, so `SparseForm::depth` is an `Option<f64>` while `Form::depth` is a `u32`. A field without a
range keeps its own type: `Option<Phyllo>`, `Option<bool>`.

`@from` turns the read value into the resolved type: an `as` cast for a number, the value itself for
the rest. An `f64`-to-`u32` cast never fails; it drops the fraction and clamps, so `6.5` would quietly
become `6` and `-1` would become `0`. So the cast only runs once the checks have passed. Those
checks, and `@check`, the one internal rule not shown here, are the [next
chapter's](ch04-every-error-at-once.md) story.

The sparse twin didn't always read numbers this way.

> **Review lesson: read input in the widest type, then judge it in your own words**
>
> With `Option<u32>` in the sparse twin, `"depth": 6.5` or `"kids": -1` failed inside serde with
> `expected u32`, a type the species author never sees, and parsing stopped at the first one.
>
> **Before:** **`crates/flora-core/src/species/fields.rs`** at `part1-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-simplify/crates/flora-core/src/species/fields.rs))
>
> ```rust
>         pub struct $sparse {
>             $(
>                 #[doc = concat!("`", $module, ".", $json, "`")]
>                 #[serde(rename = $json)]
>                 pub $field: Option<$type>,
>             )+
>         }
> ```
>
> **After:** **`crates/flora-core/src/species/fields.rs`** at `part1-review` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/part1-review/crates/flora-core/src/species/fields.rs))
>
> ```rust
>     (@sparse $type:ty, $lo:literal) => { f64 };
>     (@sparse $type:ty) => { $type };
> // …
>         pub struct $sparse {
>             $(
>                 #[doc = concat!("`", $module, ".", $json, "`")]
>                 #[serde(rename = $json)]
>                 pub $field: Option<fields!(@sparse $type $(, $lo)?)>,
>             )+
>         }
> ```
>
> JSON has one number type, so the twin now reads every ranged number as `f64`. Our checks judge it
> in the species format's words, and `@from` narrows it once it passes.

`@type` is the name a message gives a field's type: `number` for anything with a range, otherwise the
Rust type's name, which `stringify!` turns into a string literal. It feeds a generated `type_of`.
Foliage fields arrive untyped, and [Chapter 6](ch06-fields-that-depend-on-a-kind.md) uses `type_of`
to say which type one should have been.

`@number` gives a field's value as an `f64`, or `None` if it isn't a number. A generated `match` on
top of it, `Form::number("kids")`, is what [Chapter 8](ch08-advice.md) uses to check natural ranges.

The `@` prefix is a convention, not syntax. No real call starts with `@sparse`, so the helper arms
can't be hit by accident.

## Names as constants

The two names at the end of the template are const data. `MODULE` is the string from the block's
head, `"form"`. `FIELD_NAMES` is every JSON name in declaration order, a `&'static` slice built at
compile time: a table that code can ask with `contains` instead of branching on strings, as the
foliage modules do in Chapter 6.

Range messages put `MODULE` in front of a field: `form.depth`, not `depth`. A path like `form.kids`
uses the same name to find its module, and there it used to be typed again.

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
constant](ch02-named-choices.md#every-value-where-something-needs-them) of type `&'static str`, and a
`&str` constant in a pattern compares by value, just like the literal it replaced.

How a `SparseForm` lands on a `Form`, and what happens when its numbers are out of range, is the job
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
the other eleven are the field lines' defaults, unchanged, since the experimental class adds none of
its own.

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

`deny_unknown_fields` refused it, and the list after `expected one of` comes from the `rename`s the
macro put on each field. Nobody typed it.

Half a generation and a negative number of children:

```console
$ cat ints.json
{
  "class": "herb",
  "form": { "depth": 6.5, "kids": -1 }
}
$ cargo run -q --bin sampler -- ints.json
form.depth = 6.5 is not a whole number.
form.kids = -1 is outside the hard range 2–8.
$ echo $?
1
```

Both parse as `f64`, so both reach the checks and come back in the species format's words. That
there are two of them is the next chapter's business.

A whole number written as a float is still a whole number, and `null` is still nothing:

```console
$ cat whole.json
{
  "class": "experimental",
  "form": { "depth": 8.0, "kids": null }
}
$ cargo run -q --bin sampler -- whole.json | sed -n '3,6p'
  "form": {
    "depth": 8,
    "kids": 2,
    "phyllo": "golden",
```

`8.0` went in, `@from` cast it, and `depth` came out as the `u32` 8. `kids` kept its default.

One mistake still belongs to serde:

```console
$ cat word.json
{
  "class": "herb",
  "form": { "depth": "six" }
}
$ cargo run -q --bin sampler -- word.json
invalid type: string "six", expected f64 at line 3 column 26
```

A string isn't a number of any width, so serde stops at it with a line and column. Note the `f64`:
that's the twin's type showing through, not the field's, so the message can't say a `depth` is a
whole number. A fair trade for every other number mistake being ours.

---

Next: [Chapter 4, Every error at once](ch04-every-error-at-once.md) · [Contents](../TOC.md)
