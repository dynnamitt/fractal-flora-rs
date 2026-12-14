# 3. One field list

*Code at [`ch03`](https://github.com/dynnamitt/fractal-flora-rs/tree/ch03).*

A tree in this book is shaped by a few dozen numbers, switches and named choices. Take `depth`, the
number of generations a branch can fork: a whole number from 1 to 12, 8 by default, shown near the
top of a panel as "Generations (max)", and read by the tree builder as a small integer.

Those facts are needed in different places. The panel wants the label, the range and the tier. The
tree builder wants a typed struct. A species file names the field by a string, so something has to
find it by that string. And a species that leaves the field out still needs a default.

Write those facts down in four places and they drift: someone widens the range in the panel and
forgets the checker. This chapter declares each field once and makes everything else from that.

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

It's the same move as chapter 2's [`Kind`](ch02-field-kinds-as-types.md#a-registry-of-kinds-with-the-type-erased):
erase the type, keep what the caller needs. `Value` doesn't know about `Phyllo`; it holds the name
`"golden"`, which is all a panel or a message needs. Because the name is a `&'static str`, the enum
is `Copy` and can live in a `const`. Its `Display` prints `Num(55.0)` as `55` and `Name("golden")`
as `golden`.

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
`kebab_enum!` already wrote. Chapter 2 kept `NAMES` a constant so that a `const` table could hold
it; this is that table.

`Ty`'s two small methods, `label` (`int`, `num`, `bool`, `enum`) and `range_text` (`1–12`,
`planar/golden/…`, `—`), are each a single `match` used as an expression: each arm *is* the answer.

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

Every part is `Copy` and `'static`, so a whole slice of fields can be a constant in the binary,
laid out at compile time. `Tier`, defined in chapter 2 without a use, finally has one.

Fields come in groups: a species file has a `form` block, a `world` block, a `wood` block. Each
group is a *module*, and each module is a Rust struct that implements this trait:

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

`NAME` is an associated constant, a fact about the type like
[`Named::WHAT`](ch02-field-kinds-as-types.md#the-trait-what-every-named-choice-knows), and `fields()` takes no `self` for
the same reason. `Default` is a supertrait, so every module can be built from its defaults.

`get` and `set` bridge the typed struct and the string-keyed species files. `get` returns a new
`Value`. `set` is the one spot in this chapter that mutates: it takes `&mut self` and reports
success as a `bool`. A later chapter turns it into a method that returns a new module instead.

The doc comment on `set` is longer than it first was.

> **Review lesson: a `bool` result needs a doc that says what `false` means**
>
> The old doc said `set` refuses "a value of the wrong type". But `Int(300)` is an `Int`, and
> `depth` still refuses it, since 300 doesn't fit a `u8`. `Int(99)` is accepted, though `depth`
> stops at 12.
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
> A `bool` carries no reason, so the doc has to name the cases, including what isn't checked.

Hard ranges are a separate job, done once for a whole spec in chapter 6.

## From a Rust type to a `Value` and back

The `form` struct holds a `u8`, a `Phyllo` and an `f64`. `get` and `set` turn each into a `Value`
and back through one small trait:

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

The `u8` impl is where `Int(300)` gets refused. `try_into()` is the checked conversion from `i64`
to `u8`, and `.ok()` turns its `Result` into the `Option` the trait asks for. Nobody writes a
comparison against 255; the standard library already knows the bounds of `u8`.

The last impl is a *blanket* implementation
([RPL 10.2](https://doc.rust-lang.org/book/ch10-02-traits.html)): every `Named` type is also a
`FieldValue`. It reuses chapter 2's `parse`, so a field set to `"spiral"` is refused by the same
code that refuses it on the command line.

Rust usually refuses a blanket impl beside concrete ones that might overlap. These can't: `Named`
belongs to this crate, so the compiler can see that `u8`, `f64` and `bool` don't implement it, and
the orphan rule stops any other crate from adding such an impl.

It wasn't blanket at first.

> **Review lesson: implement for the trait, not for the one type you have today**
>
> The impl named `Phyllo`, but its body only called `as_str` and `parse`, which every `Named` type
> has. Each new enum field would have needed the same eight lines, pasted and renamed.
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
> Any `kebab_enum!` can now be a field's type for free. When a body uses only a trait's methods,
> let the header say so.

## Declaring the modules: `schema!`

The struct, its `Default`, its field table and its `get`/`set` now all have to agree on one list
of fields. Chapter 2 solved that problem for enums with
[`kebab_enum!`](ch02-field-kinds-as-types.md#one-list-three-impls-kebab_enum), and the answer is the same: write the list
once and let a declarative macro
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

In the matcher, each field is one line: a Rust name, the species-file name, the Rust type, the
default, the `Ty`, the tier, the label and the unit. Every output comes from the same `$(...)+`
repetition, so the expansion has five copies of the list and the source has one.

A few details carry more weight than they look:

- **Two names per field.** `$field` is the Rust name, `$json` the species-file name. Today they
  match; chapter 4's foliage has `perTip`, which isn't how a Rust field is spelled.
- **The label is the doc.** `#[doc = $label]` satisfies the crate's
  [`deny(missing_docs)`](ch01-a-workspace-for-a-tree.md#one-library-many-binaries) with the label the panel needs anyway.
- **`Default` is one struct literal**, built in a single expression rather than field by field.
  Each default goes through `FieldValue::from_value`, the conversion `set` uses, so a default that
  doesn't fit its Rust type panics. The simplify pass added a test that builds every module's
  `Default`, so that panic shows up in `cargo test`, not in a user's session.
- **The table is a `const` inside the function.** `fields()` returns a borrow of it, so a call
  builds and allocates nothing.
- **The tier is an identifier.** The macro writes `$crate::kinds::Tier::$tier`, so a declaration
  says `Primary` without importing `Tier`. Crate items go through `$crate::…` for the
  [reason chapter 2 gave](ch02-field-kinds-as-types.md#one-list-three-impls-kebab_enum).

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

Each line reads like a row of a table. Adding a field is one more line; the struct, the default,
the panel row and the lookup by name all follow. Every field is `Primary` for now; `Detail` fills up
with the full schema.

## A table of modules

The tool finds a module by name. These three are the *fixed* modules, whose fields are the same for
every species. Foliage's fields depend on its kind, so it gets the next chapter.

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

`FIXED` pairs each name with a function pointer, like
[`Kind::check`](ch02-field-kinds-as-types.md#a-registry-of-kinds-with-the-type-erased). `Form::fields` is an associated
function with no `self`, so it's already a plain `fn` and can sit in a `const`. `fixed_fields` has
the shape of chapter 2's [`parse`](ch02-field-kinds-as-types.md#parsing-and-the-error-that-says-what-would-work): walk the
table, `find` the row, `map` it to the answer. That shape came from the simplify pass.

> **Review lesson: a lookup should read the list, not repeat it**
>
> The modules were listed twice: in `FIXED`, for the error message, and in the `match`, for the
> lookup. Nothing tied the two together. Add a module to `FIXED`, forget the `match`, and
> `flora-fields` would offer a module in its error and then refuse it.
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
> Now each name travels with its table in one row, so there's no second list to forget. Branching
> code became data plus a three-step pipeline, and adding a module is one line in a `const`.

## One row of the panel

The last library piece formats a field as a row. Its column widths live in a
[named block at the top of the file](ch01-a-workspace-for-a-tree.md#the-first-module-things-every-tool-shares):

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

The unit needs no `if`: `map` turns `Some("°")` into `Some(" (°)")`, `unwrap_or_default` turns
`None` into an empty string, and `format!` appends either.

`def` and `tier` go through `to_string()` first because the padding is applied by `String`'s
formatter. A type's own `Display` may ignore width, and these do: they write with `write!` and
`write_str`.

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

It has the [shape every tool now has](ch02-field-kinds-as-types.md#the-binary): a pure `run`, and a `main` that hands its
result to `cli::finish`.

The tool takes exactly one argument, so instead of `flora-kinds`' `match`, a `let … else`
([RPL 6.3](https://doc.rust-lang.org/book/ch06-03-if-let.html)) with the slice pattern `[module]`
binds it or bails out with the usage error. After that line, `module` is simply there.

The error message takes its names from `FIXED`. `FIXED.map(...)` is the array's own `map`: it
returns a *new* array of names and leaves `FIXED` alone. The listing collects a row per field
straight into one `String`.

`cli::TOOLS` gained its third entry, so `flora --help` now lists `flora-fields`.

## What "done" meant

The chapter's first test runs the tool on `form` and compares the whole output to a stored
snapshot, the first use of `insta`, chosen back in chapter 1:

**`crates/flora-core/tests/ch03.rs`** (excerpt, [full file](https://github.com/dynnamitt/fractal-flora-rs/blob/ch03/crates/flora-core/tests/ch03.rs))

```rust
insta::assert_snapshot!(r.out);
```

The snapshot is `tests/snapshots/ch03__form_table.snap`, and its first row is the chapter's goal:
`depth`, `int`, `1–12`, `def 8`. A changed label, range or column width shows up as a diff to
review, not a vague failure.

## What we have

A field is now one line of a `schema!` block, and from it come a typed struct, a `Default`, a
`const` table for panels and messages, and lookup by name both ways. `FieldValue` connects Rust
types to `Value`, and any `kebab_enum!` joins in for free.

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

Foliage is missing from that list on purpose. Its fields depend on its kind: needles have `years`
and `len`, leaves have `perTip` and `size`. The next chapter makes that a type, so a resolved
foliage value can't hold the wrong kind's fields.
