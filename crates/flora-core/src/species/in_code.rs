//! A species built in code, one field at a time: the same layer a species file holds, checked as it grows.

use super::fields::{
    Form, Leaves, NUMBER_TYPE, Needles, Noise, SparseForm, SparseLeaves, SparseNeedles,
    SparseNoise, SparseWood, SparseWorld, Wood, World,
};
use super::kinds::{Class, FoliageKind, name_of};
use super::{LINE_SEP, Resolved, SparseSpec, owns, resolve};
use serde::de::DeserializeOwned;
use serde_json::{Map, Number, Value};
use std::fmt;

/// The key that names the class.
const CLASS_KEY: &str = "class";
/// The foliage key that picks the kind.
const KIND_KEY: &str = "kind";
/// How messages name the type of `foliage.kind`.
const FOLIAGE_KIND_TYPE: &str = "foliage kind name";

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
            .unwrap_or_else(|e| panic!("the {class:?} class doesn't resolve: {e:?}"));
        Species { layer, resolved }
    }

    /// The species with every field set.
    pub fn resolved(&self) -> &Resolved {
        &self.resolved
    }

    /// This species with one field set, as a species file would set it.
    ///
    /// - `path`: `module.field`, with the field's JSON name, e.g. `form.trunkLen` or `foliage.kind`.
    /// - `value`: the value; `null` takes the field out of this species, so its class's value shows.
    ///
    /// Returns the new species, or why the field can't be set; `self` is unchanged either way.
    pub fn with_field(&self, path: &str, value: Value) -> Result<Species, FieldError> {
        let (module, key, type_name) = field(path).ok_or_else(|| unknown(path))?;
        match value.is_null() || reads_as(module, key, &value) {
            true => Ok(()),
            false => Err(FieldError::WrongType(format!(
                "{path} = {} is not a {type_name}.",
                shown(&value)
            ))),
        }?;
        let layer = with_entry(&self.layer, module, key, value);
        resolve(&read(&layer))
            .map(|resolved| Species { layer, resolved })
            .map_err(|messages| {
                let message = messages.join(LINE_SEP);
                let foliage = self.resolved.foliage.kind();
                match module == Needles::MODULE && (key == KIND_KEY || !owns(foliage, key)) {
                    true => FieldError::NotInKind(message),
                    false => FieldError::OutOfRange(message),
                }
            })
    }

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
            (None, Some((_, _, NUMBER_TYPE))) => Err(FieldError::OutOfRange(format!(
                "{path} = {value} is not a finite number."
            ))),
            (None, Some((_, _, type_name))) => Err(FieldError::WrongType(format!(
                "{path} = {value} is not a {type_name}."
            ))),
        }
    }
}

/// Splits a path into its module and field, with the field's type as messages name it.
///
/// - `path`: e.g. `form.depth`.
///
/// Returns `(module, field, type)`, or `None` when the path names no field.
fn field(path: &str) -> Option<(&str, &str, &'static str)> {
    let (module, key) = path.split_once('.')?;
    let type_name = match module {
        Form::MODULE => Form::type_of(key),
        World::MODULE => World::type_of(key),
        Noise::MODULE => Noise::type_of(key),
        Wood::MODULE => Wood::type_of(key),
        Needles::MODULE => match key {
            KIND_KEY => Some(FOLIAGE_KIND_TYPE),
            _ => Needles::type_of(key).or_else(|| Leaves::type_of(key)),
        },
        _ => None,
    }?;
    Some((module, key, type_name))
}

/// The message for a path that names no field.
fn unknown(path: &str) -> FieldError {
    FieldError::Unknown(format!("{path} is not a field."))
}

/// A value as messages print it: numbers as Rust prints them (`1`, not `1.0`), the rest as JSON.
fn shown(value: &Value) -> String {
    value
        .as_f64()
        .map_or_else(|| value.to_string(), |number| number.to_string())
}

/// Whether `value` reads as the type of `module.key`, on its own.
fn reads_as(module: &str, key: &str, value: &Value) -> bool {
    let alone = || Value::Object(Map::from_iter([(key.to_owned(), value.clone())]));
    match (module, key) {
        (Form::MODULE, _) => reads::<SparseForm>(alone()),
        (World::MODULE, _) => reads::<SparseWorld>(alone()),
        (Noise::MODULE, _) => reads::<SparseNoise>(alone()),
        (Wood::MODULE, _) => reads::<SparseWood>(alone()),
        (_, KIND_KEY) => reads::<FoliageKind>(value.clone()),
        _ if Needles::type_of(key).is_some() => reads::<SparseNeedles>(alone()),
        _ => reads::<SparseLeaves>(alone()),
    }
}

/// Whether serde reads `value` as a `T`.
fn reads<T: DeserializeOwned>(value: Value) -> bool {
    serde_json::from_value::<T>(value).is_ok()
}

/// A layer with `module.key` set to `value`, or taken out when `value` is `null`; a module left
/// with no fields leaves the layer too, so taking out what was set gives the layer before.
fn with_entry(
    layer: &Map<String, Value>,
    module: &str,
    key: &str,
    value: Value,
) -> Map<String, Value> {
    let fields: Map<String, Value> = layer
        .get(module)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|&(name, _)| name != key)
        .map(|(name, old)| (name.clone(), old.clone()))
        .chain((!value.is_null()).then(|| (key.to_owned(), value)))
        .collect();
    layer
        .iter()
        .filter(|&(name, _)| name != module)
        .map(|(name, old)| (name.clone(), old.clone()))
        .chain((!fields.is_empty()).then(|| (module.to_owned(), Value::Object(fields))))
        .collect()
}

/// Reads a layer whose fields have each been read alone.
fn read(layer: &Map<String, Value>) -> SparseSpec {
    serde_json::from_value(Value::Object(layer.clone()))
        .unwrap_or_else(|e| panic!("a layer of fields that each read alone reads: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::fields::Leaves;
    use crate::species::load;
    use serde_json::json;

    fn herb() -> Species {
        Species::new(Class::Herb)
    }

    #[test]
    fn a_value_outside_its_hard_range_gets_the_part_one_message() {
        assert_eq!(
            herb().with_number("form.depth", 14.0),
            Err(FieldError::OutOfRange(
                "form.depth = 14 is outside the hard range 1–12.".to_owned()
            ))
        );
        assert_eq!(
            herb().with_number("form.depth", 6.5),
            Err(FieldError::OutOfRange(
                "form.depth = 6.5 is not a whole number.".to_owned()
            ))
        );
    }

    #[test]
    fn a_path_that_names_no_field_is_unknown() {
        assert_eq!(
            herb().with_number("form.dept", 3.0),
            Err(FieldError::Unknown("form.dept is not a field.".to_owned()))
        );
        assert_eq!(
            herb().with_number("depth", 3.0),
            Err(FieldError::Unknown("depth is not a field.".to_owned()))
        );
    }

    #[test]
    fn a_value_of_another_type_is_named_in_the_species_words() {
        assert_eq!(
            herb().with_number("wood.domes", 1.0),
            Err(FieldError::WrongType(
                "wood.domes = 1 is not a bool.".to_owned()
            ))
        );
        assert_eq!(
            herb().with_field("form.phyllo", json!("spiral")),
            Err(FieldError::WrongType(
                "form.phyllo = \"spiral\" is not a phyllo name.".to_owned()
            ))
        );
    }

    #[test]
    fn a_foliage_field_of_another_kind_gets_the_kind_message() {
        assert_eq!(
            herb().with_number("foliage.years", 2.0),
            Err(FieldError::NotInKind(
                "foliage.years only exists for foliage kind needles or mixed, and this one is leaves."
                    .to_owned()
            ))
        );
        let leafy = herb().with_number("foliage.perTip", 5.0).unwrap();
        assert_eq!(
            leafy.with_field("foliage.kind", json!("needles")),
            Err(FieldError::NotInKind(
                "foliage.perTip only exists for foliage kind leaves or mixed, and this one is needles."
                    .to_owned()
            ))
        );
    }

    #[test]
    fn a_set_field_resolves_and_the_old_species_stays_as_it_was() {
        let before = herb();
        let after = before.with_number("form.trunkLen", 30.0).unwrap();
        assert_eq!(after.resolved().form.trunk_len, 30.0);
        assert_eq!(before, herb());
        let leafy = before.with_number("foliage.perTip", 5.0).unwrap();
        assert_eq!(
            leafy.resolved().foliage.leaves().map(|l| l.per_tip),
            Some(5)
        );
    }

    #[test]
    fn null_takes_the_field_out_and_the_class_value_shows_again() {
        let set = herb().with_number("form.trunkLen", 30.0).unwrap();
        assert_eq!(
            set.with_field("form.trunkLen", Value::Null).unwrap(),
            herb()
        );
    }

    #[test]
    fn a_number_that_is_not_finite_is_refused() {
        assert_eq!(
            herb().with_number("form.angle", f64::NAN),
            Err(FieldError::OutOfRange(
                "form.angle = NaN is not a finite number.".to_owned()
            ))
        );
        assert_eq!(
            herb().with_number("wood.domes", f64::INFINITY),
            Err(FieldError::WrongType(
                "wood.domes = inf is not a bool.".to_owned()
            ))
        );
    }

    #[test]
    fn the_sunflower_built_in_code_is_the_sunflower_file() {
        let built = [
            ("form.trunkLen", 40.0),
            ("form.baseR", 1.2),
            ("form.angle", 50.0),
            ("foliage.perTip", 8.0),
            ("foliage.size", 5.0),
        ]
        .into_iter()
        .try_fold(herb(), |species, (path, value)| {
            species.with_number(path, value)
        })
        .unwrap();
        let file = load(include_str!("../../../../examples/sunflower.json")).unwrap();
        assert_eq!(built.resolved(), &Resolved { id: None, ..file });
        assert_eq!(
            built.resolved().foliage.leaves(),
            Some(&Leaves {
                per_tip: 8,
                size: 5.0
            })
        );
    }

    #[test]
    fn the_message_is_the_display() {
        let refused = herb().with_number("form.depth", 14.0).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "form.depth = 14 is outside the hard range 1–12."
        );
    }
}
