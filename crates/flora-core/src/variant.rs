//! Variant modules: fields that exist only for one kind, such as foliage.

use crate::kinds::{FoliageKind, Named};
use crate::schema::{Field, Module, Ty, Value};
use std::fmt;

/// The selector key in every variant module.
pub const SELECTOR: &str = "kind";

crate::schema! {
    /// Needles, on the youngest shoots.
    pub struct Needle: "needles" {
        years "years": u8 = Value::Int(3), Ty::Int { min: 1, max: 5 }, Primary, "Years of needles kept", None;
        len "len": f64 = Value::Num(3.2), Ty::Num { min: 0.5, max: 8.0 }, Primary, "Needle length", Some("cm");
    }
}

crate::schema! {
    /// Broad leaves, at the tips.
    pub struct Leaf: "leaves" {
        per_tip "perTip": u8 = Value::Int(7), Ty::Int { min: 0, max: 16 }, Primary, "Leaves per tip", None;
        size "size": f64 = Value::Num(2.2), Ty::Num { min: 0.3, max: 5.0 }, Primary, "Leaf length", Some("cm");
    }
}

/// A module whose fields depend on its kind.
pub trait Variant: Sized {
    /// The enum that picks the kind.
    type Kind: Named;
    /// The module's name in a species file.
    const NAME: &'static str;
    /// The kind of `self`.
    fn kind(&self) -> Self::Kind;
    /// A value of `kind` with every field at its default.
    fn with_defaults(kind: Self::Kind) -> Self;
    /// The fields that exist for `kind`.
    fn fields_of(kind: Self::Kind) -> &'static [Field];
    /// The value of `field`, or `None` if this kind has no such field.
    fn get(&self, field: &str) -> Option<Value>;
    /// A copy with `field` set to `v`, same kind; `None` if this kind has no such field or `v` doesn't fit.
    fn with(&self, field: &str, v: Value) -> Option<Self>;
}

/// The foliage a plant carries, with only that kind's fields.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Foliage {
    /// Needles.
    Needles(Needle),
    /// Broad leaves.
    Leaves(Leaf),
    /// Bare wood.
    #[default]
    None,
}

impl Variant for Foliage {
    type Kind = FoliageKind;
    const NAME: &'static str = "foliage";

    fn kind(&self) -> FoliageKind {
        match self {
            Foliage::Needles(_) => FoliageKind::Needles,
            Foliage::Leaves(_) => FoliageKind::Leaves,
            Foliage::None => FoliageKind::None,
        }
    }

    fn with_defaults(kind: FoliageKind) -> Self {
        match kind {
            FoliageKind::Needles => Foliage::Needles(Needle::default()),
            FoliageKind::Leaves => Foliage::Leaves(Leaf::default()),
            FoliageKind::None => Foliage::None,
        }
    }

    fn fields_of(kind: FoliageKind) -> &'static [Field] {
        match kind {
            FoliageKind::Needles => Needle::fields(),
            FoliageKind::Leaves => Leaf::fields(),
            FoliageKind::None => &[],
        }
    }

    fn get(&self, field: &str) -> Option<Value> {
        match self {
            Foliage::Needles(n) => n.get(field),
            Foliage::Leaves(l) => l.get(field),
            Foliage::None => None,
        }
    }

    fn with(&self, field: &str, v: Value) -> Option<Self> {
        match self {
            Foliage::Needles(n) => n.with(field, v).map(Foliage::Needles),
            Foliage::Leaves(l) => l.with(field, v).map(Foliage::Leaves),
            Foliage::None => None,
        }
    }
}

/// The kinds of `V` that have a field called `field`, in declaration order.
///
/// `field`: the field name to look for.
/// Returns those kinds; empty if no kind has it.
pub fn homes<V: Variant>(field: &str) -> Vec<V::Kind> {
    V::Kind::ALL
        .iter()
        .copied()
        .filter(|&k| V::fields_of(k).iter().any(|f| f.name == field))
        .collect()
}

/// Why a name isn't a field of the current kind.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldMiss {
    /// `kind` picks the kind; it isn't a field.
    Selector {
        /// `module.kind`.
        path: String,
    },
    /// No kind has a field with this name.
    NotAField {
        /// `module.field`.
        path: String,
    },
    /// Other kinds have it, this one doesn't.
    WrongKind(WrongKind),
}

impl fmt::Display for FieldMiss {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FieldMiss::Selector { path } => write!(f, "{path} is the selector, not a field."),
            FieldMiss::NotAField { path } => write!(f, "{path} is not a field."),
            FieldMiss::WrongKind(w) => w.fmt(f),
        }
    }
}

/// Looks `name` up among the fields of `kind`, and says why when it isn't there.
///
/// `kind`: the kind in use; `name`: the key as written in a species file.
/// Returns the field, or the reason it doesn't fit: the selector, no such field, or another kind's field.
pub fn field_in<V: Variant>(kind: V::Kind, name: &str) -> Result<&'static Field, FieldMiss> {
    let path = format!("{}.{name}", V::NAME);
    match (
        name,
        V::fields_of(kind).iter().find(|f| f.name == name),
        homes::<V>(name),
    ) {
        (SELECTOR, _, _) => Err(FieldMiss::Selector { path }),
        (_, Some(f), _) => Ok(f),
        (_, None, h) if h.is_empty() => Err(FieldMiss::NotAField { path }),
        (_, None, h) => Err(FieldMiss::WrongKind(WrongKind {
            path,
            homes: h.into_iter().map(Named::as_str).collect(),
            kind: kind.as_str(),
        })),
    }
}

/// A field used with a kind that doesn't have it.
#[derive(Clone, Debug, PartialEq)]
pub struct WrongKind {
    /// The field's path, `module.field`.
    pub path: String,
    /// The kinds that do have the field.
    pub homes: Vec<&'static str>,
    /// The kind in use.
    pub kind: &'static str,
}

impl fmt::Display for WrongKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let module = self.path.split('.').next().unwrap_or_default();
        write!(
            f,
            "{} only exists for {module} kind {}, and this one is {}.",
            self.path,
            self.homes.join(" or "),
            self.kind
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn years_lives_in_needles() {
        assert_eq!(homes::<Foliage>("years"), vec![FoliageKind::Needles]);
        assert!(homes::<Foliage>("xyz").is_empty());
    }

    #[test]
    fn defaults_per_kind() {
        assert_eq!(
            Foliage::with_defaults(FoliageKind::Leaves).get("perTip"),
            Some(Value::Int(7))
        );
        assert_eq!(Foliage::default().kind(), FoliageKind::None);
    }

    #[test]
    fn a_field_of_another_kind_is_refused() {
        let f = Foliage::with_defaults(FoliageKind::Leaves);
        assert!(f.with("years", Value::Int(2)).is_none());
        assert!(f.get("years").is_none());
    }

    #[test]
    fn with_keeps_the_kind() {
        let f = Foliage::with_defaults(FoliageKind::Needles)
            .with("years", Value::Int(2))
            .unwrap();
        assert_eq!(
            (f.kind(), f.get("years")),
            (FoliageKind::Needles, Some(Value::Int(2)))
        );
    }

    #[test]
    fn none_has_no_fields() {
        let f = Foliage::None;
        assert!(Foliage::fields_of(FoliageKind::None).is_empty());
        assert!(f.get("years").is_none() && f.with("years", Value::Int(2)).is_none());
    }

    #[test]
    fn every_kind_default_matches_its_table() {
        FoliageKind::ALL.iter().for_each(|&k| {
            let f = Foliage::with_defaults(k);
            Foliage::fields_of(k)
                .iter()
                .for_each(|fd| assert_eq!(f.get(fd.name), Some(fd.def), "{k}.{}", fd.name));
        });
    }

    #[test]
    fn field_in_sorts_every_miss() {
        assert_eq!(
            field_in::<Foliage>(FoliageKind::Leaves, "size").map(|f| f.name),
            Ok("size")
        );
        assert_eq!(
            field_in::<Foliage>(FoliageKind::Leaves, "kind")
                .unwrap_err()
                .to_string(),
            "foliage.kind is the selector, not a field."
        );
        assert_eq!(
            field_in::<Foliage>(FoliageKind::Leaves, "xyz")
                .unwrap_err()
                .to_string(),
            "foliage.xyz is not a field."
        );
        assert!(matches!(
            field_in::<Foliage>(FoliageKind::Leaves, "years"),
            Err(FieldMiss::WrongKind(_))
        ));
    }

    #[test]
    fn every_kind_default_fits_its_type() {
        FoliageKind::ALL
            .iter()
            .flat_map(|&k| Foliage::fields_of(k).iter())
            .for_each(|f| assert!(f.ty.admits(&f.def), "{}", f.name));
    }

    #[test]
    fn wrong_kind_message() {
        let w = WrongKind {
            path: "foliage.years".into(),
            homes: vec!["needles"],
            kind: "leaves",
        };
        assert_eq!(
            w.to_string(),
            "foliage.years only exists for foliage kind needles, and this one is leaves."
        );
        let two = WrongKind {
            homes: vec!["needles", "mixed"],
            ..w
        };
        assert!(two.to_string().contains("kind needles or mixed,"));
    }
}
