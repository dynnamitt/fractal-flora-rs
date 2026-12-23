//! The field modules, each declared once: resolved struct, sparse twin, hard ranges.

use crate::species::kinds::{FoliageKind, Phyllo, Taper};
use crate::species::range_text;
use std::ops::RangeInclusive;

/// How messages name the type of a number field.
pub const NUMBER_TYPE: &str = "number";

/// A field type other than a number, named as messages name it: `foliage.buds = 3 is not a bool.`
pub trait FieldType {
    /// The name, in the species format's words rather than Rust's.
    const NAME: &'static str;
}

impl FieldType for bool {
    const NAME: &'static str = "bool";
}

impl FieldType for Phyllo {
    const NAME: &'static str = "phyllo name";
}

impl FieldType for Taper {
    const NAME: &'static str = "taper name";
}

impl FieldType for FoliageKind {
    const NAME: &'static str = "foliage kind name";
}

/// What is wrong with a number, if anything.
///
/// - `path`: the field, as messages name it, e.g. `form.depth`.
/// - `value`: the number a layer gives it.
/// - `hard`: the range no layer may leave.
/// - `fits`: whether the field's type holds `value` exactly; only a fraction in a whole-number
///   field doesn't, once the range holds.
///
/// Returns the message, or `None` for a good value.
pub(super) fn number_error(
    path: &str,
    value: f64,
    hard: RangeInclusive<f64>,
    fits: bool,
) -> Option<String> {
    match (hard.contains(&value), fits) {
        (false, _) => Some(format!(
            "{path} = {value} is outside the hard range {}.",
            range_text(*hard.start(), *hard.end())
        )),
        (true, false) => Some(format!("{path} = {value} is not a whole number.")),
        (true, true) => None,
    }
}

/// Declares one field module from one line per field: `rust_name "jsonName": Type = default, lo..=hi;`.
///
/// Makes the resolved struct (every field), its sparse twin (every field an `Option`, unknown
/// keys refused), `Default`, `MODULE`, `FIELD_NAMES`, `HARD_RANGES`, `with`, `number` and `type_of`. The range is
/// given for numbers only; it is the hard range no layer may leave. The sparse twin reads every
/// number as `f64`, so a negative or fractional int is our message, reported with the rest.
macro_rules! fields {
    (@check $module:literal, $json:literal, $type:ty, $value:expr, $lo:literal, $hi:literal) => {
        $value.and_then(|v: f64| $crate::species::fields::number_error(
            concat!($module, ".", $json),
            v,
            ($lo as f64)..=($hi as f64),
            (v as $type) as f64 == v,
        ))
    };
    (@check $module:literal, $json:literal, $type:ty, $value:expr) => {
        None::<String>
    };
    (@sparse $type:ty, $lo:literal) => { f64 };
    (@sparse $type:ty) => { $type };
    (@from $value:expr, $type:ty, $lo:literal) => { $value as $type };
    (@from $value:expr, $type:ty) => { $value };
    (@type $type:ty, $lo:literal) => { $crate::species::fields::NUMBER_TYPE };
    (@type $type:ty) => { <$type as FieldType>::NAME };
    (@number $value:expr, $lo:literal) => {
        Some($value as f64)
    };
    (@number $value:expr) => {
        None
    };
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
            /// Every number field: its path, and the ends of its hard range.
            pub const HARD_RANGES: &'static [(&'static str, f64, f64)] =
                &[$($((concat!($module, ".", $json), $lo as f64, $hi as f64),)?)+];

            /// Applies one layer's fields on top of these.
            ///
            /// - `sparse`: the fields the layer sets.
            ///
            /// Returns the merged fields, or one message per value outside its hard range.
            pub fn with(&self, sparse: &$sparse) -> Result<Self, Vec<String>> {
                let errors: Vec<String> = [$(fields!(@check $module, $json, $type, sparse.$field $(, $lo, $hi)?)),+]
                    .into_iter()
                    .flatten()
                    .collect();
                match errors.is_empty() {
                    true => Ok(Self { $($field: sparse.$field.map(|v| fields!(@from v, $type $(, $lo)?)).unwrap_or(self.$field),)+ }),
                    false => Err(errors),
                }
            }

            /// A numeric field by its JSON name.
            ///
            /// - `json_name`: e.g. `kids`.
            ///
            /// Returns the value as `f64`, or `None` for an unknown name or a field that isn't a number.
            pub fn number(&self, json_name: &str) -> Option<f64> {
                match json_name {
                    $($json => fields!(@number self.$field $(, $lo)?),)+
                    _ => None,
                }
            }

            /// A field's type as messages name it.
            ///
            /// - `json_name`: e.g. `kids`.
            ///
            /// Returns `number` for a number, the [`FieldType`] name for the rest, or `None` for an unknown name.
            pub fn type_of(json_name: &str) -> Option<&'static str> {
                match json_name {
                    $($json => Some(fields!(@type $type $(, $lo)?)),)+
                    _ => None,
                }
            }
        }
    };
}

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
        trunk_lean "trunkLean": f64 = 0.0, 0..=60;
        trunk_bend "trunkBend": f64 = 0.0, -110..=110;
        trunk_bends "trunkBends": f64 = 2.0, 1..=6;
        trunk_bend_ratio "trunkBendRatio": f64 = 0.618, 0.5..=2;
    }
}

fields! {
    /// Absolute rules, measured against gravity and light.
    World, SparseWorld, "world" {
        gravity "gravity": f64 = 0.9, -0.5..=1.5;
        light "light": f64 = 0.7, -1..=1.5;
        prune "prune": f64 = 0.0, 0..=0.9;
    }
}

fields! {
    /// Natural noise: amounts that scale each branch's own seeded draws.
    Noise, SparseNoise, "noise" {
        jitter "jitter": f64 = 9.0, 0..=30;
        death "death": f64 = 0.3, 0..=0.9;
        len_noise "lenNoise": f64 = 0.15, 0..=0.5;
        wobble "wobble": f64 = 0.12, 0..=0.5;
    }
}

fields! {
    /// How stems join and narrow.
    Wood, SparseWood, "wood" {
        domes "domes": bool = false;
        taper "taper": Taper = Taper::Continuous;
    }
}

fields! {
    /// The fields of needle foliage.
    Needles, SparseNeedles, "foliage" {
        years "years": u32 = 3, 1..=5;
        fascicle "fascicle": u32 = 2, 1..=5;
        len "len": f64 = 3.2, 0.5..=8;
        density "density": f64 = 7.0, 1..=20;
        spread "spread": f64 = 50.0, 10..=85;
        buds "buds": bool = true;
    }
}

fields! {
    /// The fields of leaf foliage.
    Leaves, SparseLeaves, "foliage" {
        per_tip "perTip": u32 = 7, 0..=16;
        size "size": f64 = 2.2, 0.3..=5;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::kinds::Phyllo;

    #[test]
    fn defaults_are_the_species_format_defaults() {
        let f = Form::default();
        assert_eq!(
            (f.depth, f.kids, f.phyllo, f.angle, f.rad_side),
            (8, 2, Phyllo::Golden, 55.0, 0.618)
        );
        assert_eq!(Needles::default().years, 3);
        assert_eq!(Leaves::default().per_tip, 7);
        assert!(!Wood::default().domes);
    }

    #[test]
    fn types_are_named_as_the_species_format_spells_them() {
        assert_eq!(
            (
                Form::type_of("kids"),
                Form::type_of("phyllo"),
                Wood::type_of("taper"),
                Wood::type_of("domes")
            ),
            (
                Some("number"),
                Some("phyllo name"),
                Some("taper name"),
                Some("bool")
            )
        );
    }

    #[test]
    fn with_reports_every_range_error() {
        let sparse: SparseForm =
            serde_json::from_str(r#"{"depth":14,"angle":-1,"kids":3}"#).unwrap();
        assert_eq!(
            Form::default().with(&sparse).unwrap_err(),
            [
                "form.depth = 14 is outside the hard range 1–12.",
                "form.angle = -1 is outside the hard range 0–120.",
            ]
        );
    }

    #[test]
    fn a_trunk_stands_straight_unless_a_species_bends_it() {
        let f = Form::default();
        assert_eq!((f.trunk_lean, f.trunk_bend, f.trunk_bends), (0.0, 0.0, 2.0));
        assert_eq!(f.trunk_bend_ratio, 0.618);
        let sparse: SparseForm = serde_json::from_str(
            r#"{"trunkLean":-1,"trunkBend":-111,"trunkBends":0.5,"trunkBendRatio":3}"#,
        )
        .unwrap();
        assert_eq!(
            f.with(&sparse).unwrap_err(),
            [
                "form.trunkLean = -1 is outside the hard range 0–60.",
                "form.trunkBend = -111 is outside the hard range -110 – 110.",
                "form.trunkBends = 0.5 is outside the hard range 1–6.",
                "form.trunkBendRatio = 3 is outside the hard range 0.5–2.",
            ]
        );
    }

    #[test]
    fn with_applies_only_given_fields() {
        let sparse: SparseForm = serde_json::from_str(r#"{"kids":3}"#).unwrap();
        assert_eq!(
            Form::default().with(&sparse).unwrap(),
            Form {
                kids: 3,
                ..Form::default()
            }
        );
    }

    #[test]
    fn json_names_keep_their_js_spelling() {
        assert!(Form::FIELD_NAMES.contains(&"lenSide"));
        assert!(Leaves::FIELD_NAMES.contains(&"perTip"));
        let e = serde_json::from_str::<SparseForm>(r#"{"len_side":0.5}"#)
            .unwrap_err()
            .to_string();
        assert!(e.contains("unknown field `len_side`"), "{e}");
    }

    #[test]
    fn a_whole_float_is_an_int_and_a_fraction_is_not() {
        let whole: SparseForm = serde_json::from_str(r#"{"depth":8.0}"#).unwrap();
        assert_eq!(Form::default().with(&whole).unwrap().depth, 8);
        let half: SparseForm = serde_json::from_str(r#"{"depth":6.5}"#).unwrap();
        assert_eq!(
            Form::default().with(&half).unwrap_err(),
            ["form.depth = 6.5 is not a whole number."]
        );
    }

    #[test]
    fn null_means_the_default() {
        let sparse: SparseForm = serde_json::from_str(r#"{"kids":null}"#).unwrap();
        assert_eq!(Form::default().with(&sparse).unwrap(), Form::default());
    }

    #[test]
    fn number_reads_ints_and_floats() {
        assert_eq!(Form::default().number("kids"), Some(2.0));
        assert_eq!(Form::default().number("phyllo"), None);
    }
}
