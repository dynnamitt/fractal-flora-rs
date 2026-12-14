//! The schema: every field declared once, with its type, hard range, default, tier and label.

use crate::kinds::{Named, Phyllo, Tier};
use std::fmt;

/// Column widths of a `row`.
const NAME_W: usize = 8;
const TY_W: usize = 5;
const RANGE_W: usize = 32;
const DEF_W: usize = 6;
const TIER_W: usize = 8;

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

impl Value {
    /// The value as a number, for `Int` and `Num`; `None` otherwise.
    pub fn as_f64(&self) -> Option<f64> {
        match *self {
            Value::Int(i) => Some(i as f64),
            Value::Num(x) => Some(x),
            _ => None,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Int(i) => write!(f, "{i}"),
            Value::Num(x) => write!(f, "{x}"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Name(n) => f.write_str(n),
        }
    }
}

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

impl Ty {
    /// The type's short name: `int`, `num`, `bool` or `enum`.
    pub fn label(&self) -> &'static str {
        match self {
            Ty::Int { .. } => "int",
            Ty::Num { .. } => "num",
            Ty::Bool => "bool",
            Ty::Name(_) => "enum",
        }
    }

    /// Whether `v` has this type and lies within its hard range (or among its names).
    pub fn admits(&self, v: &Value) -> bool {
        match (self, v) {
            (Ty::Int { min, max }, Value::Int(i)) => (min..=max).contains(&i),
            (Ty::Num { min, max }, Value::Num(x)) => (min..=max).contains(&x),
            (Ty::Bool, Value::Bool(_)) => true,
            (Ty::Name(names), Value::Name(n)) => names.contains(n),
            _ => false,
        }
    }

    /// The allowed values as text: `1–12`, `planar/golden/…`, or `—` for a bool.
    pub fn range_text(&self) -> String {
        match self {
            Ty::Int { min, max } => format!("{min}–{max}"),
            Ty::Num { min, max } => format!("{min}–{max}"),
            Ty::Bool => "—".into(),
            Ty::Name(names) => names.join("/"),
        }
    }
}

/// One declared field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    /// The field's name in a species file.
    pub name: &'static str,
    /// Its type and hard range.
    pub ty: Ty,
    /// The core default.
    pub def: Value,
    /// How central it is: primary or detail.
    pub tier: Tier,
    /// A label for people.
    pub label: &'static str,
    /// The unit, if it has one.
    pub unit: Option<&'static str>,
}

/// A module of fields, with access by name.
pub trait Module: Default {
    /// The module's name in a species file.
    const NAME: &'static str;
    /// Every field, in declaration order.
    fn fields() -> &'static [Field];
    /// The value of `field`, or `None` if there is no such field.
    fn get(&self, field: &str) -> Option<Value>;
    /// A copy of `self` with `field` set to `v`; `self` is unchanged. Returns `None` for an unknown field or a
    /// value that doesn't fit the field's Rust type (`Int(300)` into a `u8`, an unknown name). Hard ranges are
    /// not checked here.
    fn with(&self, field: &str, v: Value) -> Option<Self>;
}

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

impl FieldValue for f64 {
    fn to_value(self) -> Value {
        Value::Num(self)
    }
    fn from_value(v: Value) -> Option<Self> {
        match v {
            Value::Num(x) => Some(x),
            _ => None,
        }
    }
}

impl FieldValue for bool {
    fn to_value(self) -> Value {
        Value::Bool(self)
    }
    fn from_value(v: Value) -> Option<Self> {
        match v {
            Value::Bool(b) => Some(b),
            _ => None,
        }
    }
}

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

        impl ::core::default::Default for $module {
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
                    $($json => ::core::option::Option::Some($crate::schema::FieldValue::to_value(self.$field)),)+
                    _ => ::core::option::Option::None,
                }
            }
            #[allow(clippy::needless_update)] // a one-field module has nothing left to copy
            fn with(&self, field: &str, v: $crate::schema::Value) -> ::core::option::Option<Self> {
                match field {
                    $($json => $crate::schema::FieldValue::from_value(v).map(|x| Self { $field: x, ..self.clone() }),)+
                    _ => ::core::option::Option::None,
                }
            }
        }
    };
}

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

/// Every field as a table row, one per line.
///
/// `fields`: the fields to describe.
/// Returns the rows, each ending in a newline.
pub fn rows(fields: &[Field]) -> String {
    fields.iter().map(|f| row(f) + "\n").collect()
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::Phyllo;

    #[test]
    fn defaults_come_from_the_table() {
        let f = Form::default();
        assert_eq!(
            (f.depth, f.kids, f.phyllo, f.angle),
            (8, 2, Phyllo::Golden, 55.0)
        );
        Form::fields()
            .iter()
            .for_each(|fd| assert_eq!(f.get(fd.name), Some(fd.def), "{}", fd.name));
    }

    #[test]
    fn with_returns_a_new_value_and_leaves_the_old_one() {
        let f = Form::default();
        let g = f.with("depth", Value::Int(5)).unwrap();
        assert_eq!((g.depth, f.depth), (5, 8));
    }

    #[test]
    fn with_refuses_a_wrong_type_or_name() {
        let f = Form::default();
        assert!(f.with("depth", Value::Bool(true)).is_none());
        assert!(f.with("dept", Value::Int(5)).is_none());
    }

    #[test]
    fn with_parses_names_and_refuses_what_does_not_fit() {
        let f = Form::default();
        assert_eq!(
            f.with("phyllo", Value::Name("planar")).map(|g| g.phyllo),
            Some(Phyllo::Planar)
        );
        assert!(f.with("phyllo", Value::Name("spiral")).is_none());
        assert!(
            f.with("depth", Value::Int(256)).is_none() && f.with("depth", Value::Int(-1)).is_none()
        );
    }

    /// A caller whose glob import shadows `None` (as `FoliageKind::*` does) can still use the macro.
    #[allow(dead_code)]
    mod shadowed_none {
        #[allow(unused_imports)] // only there to shadow the prelude's `None`
        use crate::kinds::FoliageKind::*;
        use crate::schema::{Ty, Value};
        crate::schema! {
            /// Test-only.
            pub struct Probe: "probe" {
                on "on": bool = Value::Bool(false), Ty::Bool, Primary, "On", ::core::option::Option::None;
            }
        }
    }

    #[test]
    fn admits_checks_type_and_range() {
        let depth = Ty::Int { min: 1, max: 12 };
        assert!(
            depth.admits(&Value::Int(12))
                && !depth.admits(&Value::Int(13))
                && !depth.admits(&Value::Num(8.0))
        );
        assert!(
            Ty::Name(Phyllo::NAMES).admits(&Value::Name("golden"))
                && !Ty::Name(Phyllo::NAMES).admits(&Value::Name("x"))
        );
        assert!(
            Ty::Num {
                min: -0.5,
                max: 1.5
            }
            .admits(&Value::Num(-0.5))
                && Ty::Bool.admits(&Value::Bool(true))
        );
    }

    #[test]
    fn every_default_fits_its_type() {
        FIXED
            .iter()
            .flat_map(|(_, fields)| fields().iter())
            .for_each(|f| assert!(f.ty.admits(&f.def), "{}", f.name));
    }

    #[test]
    fn depth_row() {
        let r = row(&Form::fields()[0]);
        assert!(
            r.contains("int") && r.contains("1–12") && r.contains("def 8"),
            "{r}"
        );
    }

    #[test]
    fn num_displays_without_trailing_zero() {
        assert_eq!(Value::Num(55.0).to_string(), "55");
        assert_eq!(Value::Num(-0.5).to_string(), "-0.5");
    }

    fn defaults_match<M: Module>() {
        let m = M::default();
        M::fields()
            .iter()
            .for_each(|fd| assert_eq!(m.get(fd.name), Some(fd.def), "{}.{}", M::NAME, fd.name));
    }

    #[test]
    fn every_module_default_matches_its_table() {
        defaults_match::<Form>();
        defaults_match::<World>();
        defaults_match::<Wood>();
    }

    #[test]
    fn every_fixed_module_has_a_table() {
        FIXED
            .iter()
            .for_each(|(m, _)| assert!(fixed_fields(m).is_some_and(|f| !f.is_empty()), "{m}"));
        assert!(fixed_fields("forms").is_none());
    }
}
