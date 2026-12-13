# 3. One field list

*Code at [`ch03`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch03).*

A tree in this book is shaped by a few dozen numbers, switches and named choices. Take `depth`, the
number of generations a branch can fork. It is a whole number. It must lie between 1 and 12. It is
8 unless someone says otherwise. A settings panel shows it near the top, labelled "Generations
(max)". The tree builder reads it as a small integer.

That is six facts about one field, and they are needed in different places. The panel wants the
label, the range and the tier. The tree builder wants a typed struct. A species file names the
field by a string, so something has to find it by that string. And the default has to come from
somewhere when a species leaves the field out.

Write those facts down in four places and they will drift. Someone widens the range in the panel
and forgets the checker. Someone adds a field to the struct and forgets the lookup by name. This
chapter declares each field exactly once and makes everything else from that one declaration.

The tool is `flora-fields`. Given a module name, it prints the rows a panel would show for it.

## A value of any type

The fields come in four types: whole numbers, decimals, booleans, and the named choices of
chapter 2. A table that lists them all needs one type that can hold a default of any of them.

**`crates/flora-core/src/schema.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03/crates/flora-core/src/schema.rs))

```rust
/// One field's value, whatever its type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    /// A whole number.
    Int(i64),
    /// A real number.
    Num(f64),
    /// On or off.
    Bool(bool),
    /// One of an enum's names.
    Name(&'static str),
}
```

This is the same move as chapter 2's `Kind`: erase the type, keep what the caller needs. `Value`
doesn't know about `Phyllo`. It holds the name `"golden"`, which is all a panel or a message
needs. Because the name is a `&'static str`, the whole enum is `Copy` and can live in a `const`.

`Value` also implements `Display`, so `Num(55.0)` prints as `55` and `Name("golden")` as `golden`.

## A type that carries its range

Each field has a type and a hard range: the values that are simply not allowed, whatever the
species. You could store the two separately, a type tag and a `min`/`max` pair. But then a boolean
would have a range, and an integer field could carry a decimal minimum.

**`crates/flora-core/src/schema.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03/crates/flora-core/src/schema.rs))

```rust
/// A field's type, with its hard range: a range can't exist without its type.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ty {
    /// A whole number in `min..=max`.
    Int {
        /// Smallest allowed value.
        min: i64,
        /// Largest allowed value.
        max: i64,
    },
    /// A real number in `min..=max`.
    Num {
        /// Smallest allowed value.
        min: f64,
        /// Largest allowed value.
        max: f64,
    },
    /// On or off.
    Bool,
    /// One of these names.
    Name(&'static [&'static str]),
}
```

Each variant carries exactly the data that makes sense for it
([RPL 6.1](https://doc.rust-lang.org/book/ch06-01-defining-an-enum.html)). `Bool` has no range, so
it has no fields. An enum's "range" is its list of names, and `Name` holds the `NAMES` slice that
`kebab_enum!` already wrote. Chapter 2 kept `NAMES` as a constant so that a `const` table could hold
it; this is that table.

`Ty` has two small methods, `label` (`int`, `num`, `bool`, `enum`) and `range_text` (`1–12`,
`planar/golden/…`, `—`). Both are a single `match` used as an expression: each arm *is* the answer,
with no variable assigned along the way.

## A field, and a module of fields

With a value and a type in hand, a field is plain data:

**`crates/flora-core/src/schema.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03/crates/flora-core/src/schema.rs))

```rust
/// One declared field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    /// The field's name in a species file.
    pub name: &'static str,
    /// Its type and hard range.
    pub ty: Ty,
    /// The core default.
    pub def: Value,
    /// How prominent it is in a panel.
    pub tier: Tier,
    /// A label for people.
    pub label: &'static str,
    /// The unit, if it has one.
    pub unit: Option<&'static str>,
}
```

Nothing in `Field` owns heap memory. Every part is `Copy` and `'static`, so a whole slice of fields
can be a constant in the binary, built at compile time. `Tier`, defined in chapter 2 without a use,
finally has one.

Fields come in groups. A species file has a `form` block, a `world` block, a `wood` block. Each
group is a *module*, and each module is a Rust struct:

**`crates/flora-core/src/schema.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03/crates/flora-core/src/schema.rs))

```rust
/// A module of fields, with access by name.
pub trait Module: Default {
    /// The module's name in a species file.
    const NAME: &'static str;
    /// Every field, in declaration order.
    fn fields() -> &'static [Field];
    /// The value of `field`, or `None` if there is no such field.
    fn get(&self, field: &str) -> Option<Value>;
    /// Sets `field` to `v`. Returns `false`, changing nothing, for an unknown field or a value that doesn't
    /// fit the field's Rust type (`Int(300)` into a `u8`, an unknown name). Hard ranges are not checked here.
    fn set(&mut self, field: &str, v: Value) -> bool;
}
```

`NAME` is an associated constant, like `Named::WHAT`: a fact about the type, not about one value.
`fields()` takes no `self` for the same reason. `Default` is a supertrait, so every module can be
built from its defaults.

`get` and `set` are the bridge between the typed struct and the string-keyed world of species
files. `get` returns a new `Value`. `set` is the one spot in this chapter that mutates: it takes
`&mut self` and reports success as a `bool`. That is enough to fill a struct from defaults and
edits, but it is not the shape the rest of the book wants. A later chapter turns it into a method
that returns a new module instead.

The doc comment on `set` is longer than it first was, and the extra words matter.

> **Review lesson: a `bool` result needs a doc that says what `false` means**
>
> **Before:** **`crates/flora-core/src/schema.rs`** at `ch03-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03-simplify/crates/flora-core/src/schema.rs))
>
> ```rust
> /// Sets `field` to `v`. Returns `false`, changing nothing, for an unknown field or a value of the wrong type.
> fn set(&mut self, field: &str, v: Value) -> bool;
> ```
>
> **After:** **`crates/flora-core/src/schema.rs`** at `ch03-review` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03-review/crates/flora-core/src/schema.rs))
>
> ```rust
> /// Sets `field` to `v`. Returns `false`, changing nothing, for an unknown field or a value that doesn't
> /// fit the field's Rust type (`Int(300)` into a `u8`, an unknown name). Hard ranges are not checked here.
> fn set(&mut self, field: &str, v: Value) -> bool;
> ```
>
> "The wrong type" sounds clear until you try it. `set("depth", Value::Int(300))` passes an `Int`
> to an int field, so the type looks right, yet it returns `false`: 300 doesn't fit in a `u8`.
> `set("depth", Value::Int(99))` returns `true`, even though `depth` stops at 12. A reader of the old
> comment could guess wrong both ways.
>
> A `bool` carries no reason. When a function answers only yes or no, its doc is the only place the
> reason can live, so it has to name the cases. The new comment does that, and it also says what the
> function *doesn't* do. Hard ranges are a separate job, done once for a whole spec in chapter 6.
> The review added a unit test for both refusals, so the doc and the behaviour stay together.

## From a Rust type to a `Value` and back

The struct for `form` has a `u8`, a `Phyllo` and an `f64` in it. `get` and `set` need to turn each
of those into a `Value` and back. That is one small trait:

**`crates/flora-core/src/schema.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03/crates/flora-core/src/schema.rs))

```rust
/// A Rust type that a field can have, and its conversion to and from `Value`.
pub trait FieldValue: Copy {
    /// This value as a `Value`.
    fn to_value(self) -> Value;
    /// The `Value` as this type, or `None` if its type doesn't fit.
    fn from_value(v: Value) -> Option<Self>;
}

impl FieldValue for u8 {
    fn to_value(self) -> Value {
        Value::Int(self.into())
    }
    fn from_value(v: Value) -> Option<Self> {
        match v {
            Value::Int(i) => i.try_into().ok(),
            _ => None,
        }
    }
}
// … f64 and bool alike

impl<T: Named> FieldValue for T {
    fn to_value(self) -> Value {
        Value::Name(self.as_str())
    }
    fn from_value(v: Value) -> Option<Self> {
        match v {
            Value::Name(n) => crate::kinds::parse(n).ok(),
            _ => None,
        }
    }
}
```

The `u8` impl is where `Int(300)` gets refused. `i.try_into()` is the checked conversion from
`i64` to `u8`, and `.ok()` turns its `Result` into the `Option` the trait asks for. No comparison
against 255 is written anywhere; the standard library already knows the bounds of `u8`.

The last impl is a *blanket* implementation
([RPL 10.2](https://doc.rust-lang.org/book/ch10-02-traits.html)): every type that is `Named` is
also a `FieldValue`. It reuses chapter 2's `parse`, so a field set to `"spiral"` is refused by the
same code that refuses it on the command line.

Rust usually refuses a blanket impl next to concrete ones that might overlap. These can't overlap.
`Named` belongs to this crate, so the compiler can see that `u8`, `f64` and `bool` don't implement
it, and the orphan rule stops any other crate from adding such an impl.

That impl was not blanket at first.

> **Review lesson: implement for the trait, not for the one type you have today**
>
> **Before:** **`crates/flora-core/src/schema.rs`** at `ch03-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03-impl/crates/flora-core/src/schema.rs))
>
> ```rust
> impl FieldValue for Phyllo {
> ```
>
> **After:** **`crates/flora-core/src/schema.rs`** at `ch03-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03-simplify/crates/flora-core/src/schema.rs))
>
> ```rust
> impl<T: Named> FieldValue for T {
> ```
>
> The body didn't change by a single character. It never mentioned `Phyllo`: it called `as_str` and
> `parse`, which every `Named` type has. Only the header tied it to one enum.
>
> That tie would have cost a copy per enum. The seedling schema already has `FoliageKind`, and the
> full schema adds bark kinds and more. Each would need the same eight lines, pasted and renamed.
> With the blanket impl, any enum declared with `kebab_enum!` can be a field's type, with no extra
> line anywhere. When a body uses only a trait's methods, let the header say so.

## Declaring the modules: `schema!`

Now the struct, its `Default`, its field table and its `get`/`set` all have to agree on the same
list of fields. That is the problem chapter 2 solved for enums, and the answer is the same: write
the list once and let a declarative macro
([RPL 20.5](https://doc.rust-lang.org/book/ch20-05-macros.html)) write the rest. This is pattern
[P15](https://github.com/Webstep/bonsai-gen-rs/blob/main/docs/rust-patterns.md): a schema declared
as data, with the code that serves it generated from that data.

**`crates/flora-core/src/schema.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03/crates/flora-core/src/schema.rs))

```rust
/// Declares a module from one field list: the struct (each field documented by its label),
/// `Default` from the defaults, and `Module` with its field table and `get`/`set` arms.
/// A field can't be in one of them and missing from another.
#[macro_export]
macro_rules! schema {
    ($(#[$meta:meta])* pub struct $module:ident : $name:literal {
        $($field:ident $json:literal : $rty:ty = $def:expr, $ty:expr, $tier:ident, $label:literal, $unit:expr;)+
    }) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq)]
        pub struct $module { $(#[doc = $label] pub $field: $rty),+ }

        impl Default for $module {
            fn default() -> Self {
                Self { $($field: $crate::schema::FieldValue::from_value($def).expect("default fits its field")),+ }
            }
        }

        impl $crate::schema::Module for $module {
            const NAME: &'static str = $name;
            fn fields() -> &'static [$crate::schema::Field] {
                const FIELDS: &[$crate::schema::Field] = &[$($crate::schema::Field {
                    name: $json, ty: $ty, def: $def, tier: $crate::kinds::Tier::$tier, label: $label, unit: $unit,
                }),+];
                FIELDS
            }
            fn get(&self, field: &str) -> ::core::option::Option<$crate::schema::Value> {
                match field {
                    $($json => Some($crate::schema::FieldValue::to_value(self.$field)),)+
                    _ => None,
                }
            }
            fn set(&mut self, field: &str, v: $crate::schema::Value) -> bool {
                match field {
                    $($json => match $crate::schema::FieldValue::from_value(v) {
                        Some(x) => { self.$field = x; true }
                        None => false,
                    },)+
                    _ => false,
                }
            }
        }
    };
}
```

Read the matcher first. Each field is one line: a Rust name, the name used in species files, the
Rust type, the default, the `Ty`, the tier, the label and the unit. Every output then comes from the
same `$(...)+` repetition, so there are five copies of the list in the expansion and one in the
source.

Some details carry more weight than they look:

- **Two names per field.** `$field` is the Rust name, `$json` the species-file name. Today they
  match. Chapter 4's foliage has a field called `perTip`, which is not how a Rust field is spelled.
- **The label is the doc.** `#[doc = $label]` documents each struct field, so the crate's
  `deny(missing_docs)` from chapter 1 is satisfied by the label the panel needs anyway.
- **`Default` is one struct literal.** It is built from the repetition in a single expression, not
  by assigning fields one at a time. Each default goes through `FieldValue::from_value`, the same
  conversion `set` uses, so a default that doesn't fit its Rust type panics. The simplify pass added
  a unit test that builds every module's `Default` and compares it to its table, so that panic shows
  up in `cargo test`, not in a user's session.
- **The table is a `const` inside the function.** `fields()` returns a borrow of it. Nothing is
  built or allocated on a call; the slice was laid out at compile time.
- **The tier is an identifier.** The macro writes `$crate::kinds::Tier::$tier`, so a declaration
  says `Primary` without importing `Tier`.

Chapter 2's lesson about paths shows up here too: the crate's own items are reached through
`$crate::…`, so the macro works from any module that calls it.

Here is the whole seedling schema that doesn't depend on a kind:

**`crates/flora-core/src/schema.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03/crates/flora-core/src/schema.rs))

```rust
schema! {
    /// How the tree branches, measured in the parent branch's own frame.
    pub struct Form: "form" {
        depth "depth": u8 = Value::Int(8), Ty::Int { min: 1, max: 12 }, Primary, "Generations (max)", None;
        kids "kids": u8 = Value::Int(2), Ty::Int { min: 2, max: 8 }, Primary, "Children per fork", None;
        phyllo "phyllo": Phyllo = Value::Name("golden"), Ty::Name(Phyllo::NAMES), Primary, "Azimuth from fork to fork", None;
        angle "angle": f64 = Value::Num(55.0), Ty::Num { min: 0.0, max: 120.0 }, Primary, "Fork angle θ", Some("°");
    }
}

schema! {
    /// Rules measured against gravity and light.
    pub struct World: "world" {
        gravity "gravity": f64 = Value::Num(0.9), Ty::Num { min: -0.5, max: 1.5 }, Primary, "Gravity droop on old wood", None;
        light "light": f64 = Value::Num(0.7), Ty::Num { min: -1.0, max: 1.5 }, Primary, "Light lift on young tips", None;
    }
}

schema! {
    /// How stems join.
    pub struct Wood: "wood" {
        domes "domes": bool = Value::Bool(false), Ty::Bool, Primary, "Joint domes (soft stems)", None;
    }
}
```

Each line is a row of a table, and it reads like one. Adding a field is one more line; the struct,
the default, the panel row and the lookup by name all follow. Every field is `Primary` for now. The
`Detail` tier will fill up once the full schema arrives.

## A table of modules

The tool needs to find a module by name. These three modules are the *fixed* ones: their fields
are the same for every species. Foliage is different, since its fields depend on its kind, and it
gets its own chapter next.

**`crates/flora-core/src/schema.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03/crates/flora-core/src/schema.rs))

```rust
/// A module's field table, as a function so it can sit in a const list.
pub type FieldTable = fn() -> &'static [Field];

/// The modules whose fields don't depend on a kind, as (name, field table), in species-file order.
pub const FIXED: [(&str, FieldTable); 3] = [
    (Form::NAME, Form::fields),
    (World::NAME, World::fields),
    (Wood::NAME, Wood::fields),
];

/// The field table of a fixed module.
///
/// `module`: a module name.
/// Returns its fields, or `None` if it isn't a fixed module.
pub fn fixed_fields(module: &str) -> Option<&'static [Field]> {
    FIXED
        .iter()
        .find(|(name, _)| *name == module)
        .map(|(_, fields)| fields())
}
```

`FIXED` pairs each name with a function pointer, the same trick as `Kind::check` in chapter 2.
`Form::fields` is an associated function with no `self`, so it is already a plain `fn` and can sit
in a `const`.

`fixed_fields` is a pipeline with the same shape as chapter 2's `parse`: walk the table, `find` the
matching row, `map` it to the answer. It looks this way because of the simplify pass.

> **Review lesson: one table instead of a list and a `match`**
>
> **Before:** **`crates/flora-core/src/schema.rs`** at `ch03-impl` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03-impl/crates/flora-core/src/schema.rs))
>
> ```rust
> /// The modules whose fields don't depend on a kind.
> pub const FIXED: [&str; 3] = [Form::NAME, World::NAME, Wood::NAME];
>
> /// The field table of a fixed module.
> ///
> /// `module`: a name from `FIXED`.
> /// Returns its fields, or `None` for any other name.
> pub fn fixed_fields(module: &str) -> Option<&'static [Field]> {
>     match module {
>         Form::NAME => Some(Form::fields()),
>         World::NAME => Some(World::fields()),
>         Wood::NAME => Some(Wood::fields()),
>         _ => None,
>     }
> }
> ```
>
> **After:** **`crates/flora-core/src/schema.rs`** at `ch03-simplify` (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03-simplify/crates/flora-core/src/schema.rs))
>
> ```rust
> pub const FIXED: [(&str, FieldTable); 3] = [
>     (Form::NAME, Form::fields),
>     (World::NAME, World::fields),
>     (Wood::NAME, Wood::fields),
> ];
> // …
>     FIXED
>         .iter()
>         .find(|(name, _)| *name == module)
>         .map(|(_, fields)| fields())
> ```
>
> The old code listed the modules twice: once in `FIXED`, for the error message, and once in the
> `match`, for the lookup. Nothing tied the two together. Add a module to `FIXED` and forget the
> `match`, and `flora-fields` would offer a module in its error message and then refuse it.
>
> Now the name and the table travel as a pair, in one row. There is no second list to forget. The
> branching code became data plus a three-step pipeline, and adding a module is one line in a
> `const`. The test that checks every name in `FIXED` resolves to a non-empty table now also checks
> that `"forms"` resolves to nothing.

## One row of the panel

The last piece in the library formats a field as a row. Its column widths are tunable numbers, so
they sit in a named block at the top of the file:

**`crates/flora-core/src/schema.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03/crates/flora-core/src/schema.rs))

```rust
/// Column widths of a `row`.
const NAME_W: usize = 8;
const TY_W: usize = 5;
const RANGE_W: usize = 32;
const DEF_W: usize = 6;
const TIER_W: usize = 8;
// …
/// One field as a table row: name, type, range, default, tier, label and unit.
///
/// `f`: the field to describe.
/// Returns the row, without a trailing newline.
pub fn row(f: &Field) -> String {
    let unit = f.unit.map(|u| format!(" ({u})")).unwrap_or_default();
    format!(
        "{:<NAME_W$} {:<TY_W$} {:<RANGE_W$} def {:<DEF_W$} {:<TIER_W$} {}{unit}",
        f.name,
        f.ty.label(),
        f.ty.range_text(),
        f.def.to_string(),
        f.tier.to_string(),
        f.label
    )
}
```

The unit is handled without an `if`. `map` turns `Some("°")` into `Some(" (°)")`, and
`unwrap_or_default` turns `None` into an empty string. The `format!` then appends it either way.

`def` and `tier` go through `to_string()` first. The `{:<6}` padding is applied by `String`'s
formatter; a type's own `Display` impl may ignore width, and these do, because they write with
`write!` and `write_str`.

## The binary

**`crates/flora-core/src/bin/flora-fields.rs`**

```rust
//! `flora-fields`: prints a module's fields as a table.

use flora_core::cli::{EXIT_INVALID, EXIT_USAGE, finish};
use flora_core::schema::{FIXED, fixed_fields, row};
use std::process::ExitCode;

const USAGE: &str = "usage: flora-fields <module>";

fn run(args: &[String]) -> Result<String, (u8, String)> {
    let [module] = args else {
        return Err((EXIT_USAGE, USAGE.into()));
    };
    let fields = fixed_fields(module).ok_or_else(|| {
        (
            EXIT_INVALID,
            format!(
                "\"{module}\" is not a module. Modules are {}.",
                FIXED.map(|(name, _)| name).join(", ")
            ),
        )
    })?;
    Ok(fields.iter().map(|f| row(f) + "\n").collect())
}

fn main() -> ExitCode {
    finish(run(&std::env::args().skip(1).collect::<Vec<_>>()))
}
```

It has the shape every tool now has: a pure `run` that returns the output or an error, and a
`main` that hands it to `cli::finish`.

This tool takes exactly one argument, so it doesn't need `flora-kinds`' `match` with three arms. A
`let … else` ([RPL 6.3](https://doc.rust-lang.org/book/ch06-03-if-let.html)) with the slice pattern
`[module]` binds the one argument or bails out with the usage error. After that line, `module` is
simply there.

The error message takes the names from `FIXED`. `FIXED.map(...)` is the array's own `map`: it
returns a *new* array of three names and leaves `FIXED` alone, and `join` reads it as a slice. The
listing is the same pipeline as before: a row per field, collected straight into one `String`.

`cli::TOOLS` gained its third entry, so `flora --help` now lists `flora-fields`.

## What "done" meant

The chapter's first test runs the tool on `form` and compares its whole output to a stored
snapshot. This is the first use of `insta`, chosen back in chapter 1:

**`crates/flora-core/tests/ch03.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03/crates/flora-core/tests/ch03.rs))

```rust
insta::assert_snapshot!(r.out);
```

The snapshot lives in `tests/snapshots/ch03__form_table.snap`, and its first row is the goal
of the chapter: `depth`, `int`, `1–12`, `def 8`. A change to a label, a range or a column width
shows up as a diff to review, not as a vague failure.

## What we have

A field is now one line of a `schema!` block. From it come a typed struct for the code, a
`Default`, a `const` table for panels and messages, and lookup by name in both directions. `Value`
and `Ty` give any field's value and type one shape. `FieldValue` connects the Rust types to that
shape, and any `kebab_enum!` joins in for free. `FIXED` lists the modules as data, and `row` turns a
field into a line a person can read.

From the repository root:

```console
$ cargo run --bin flora-fields -- form
depth    int   1–12                             def 8      primary  Generations (max)
kids     int   2–8                              def 2      primary  Children per fork
phyllo   enum  planar/golden/decussate/random   def golden primary  Azimuth from fork to fork
angle    num   0–120                            def 55     primary  Fork angle θ (°)
$ cargo run --bin flora-fields -- world
gravity  num   -0.5–1.5                         def 0.9    primary  Gravity droop on old wood
light    num   -1–1.5                           def 0.7    primary  Light lift on young tips
$ cargo run --bin flora-fields -- wood
domes    bool  —                                def false  primary  Joint domes (soft stems)
$ cargo run --bin flora-fields -- forms
"forms" is not a module. Modules are form, world, wood.
$ echo $?
1
$ cargo run --bin flora-fields
usage: flora-fields <module>
$ echo $?
2
$ cargo run --bin flora -- --help
flora         lists the tools
flora-kinds   lists every named choice, or checks one
flora-fields  prints a module's fields
```

Foliage is missing from that list of modules, on purpose. Its fields depend on its kind: needles
have `years` and `len`, leaves have `perTip` and `size`. The next chapter makes that a type, so a
resolved foliage value can't hold the fields of the wrong kind.
