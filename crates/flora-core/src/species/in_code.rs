//! A species built in code, one field at a time: the same layer a species file holds, checked as it grows.

use super::fields::{
    FieldType, Form, Leaves, NUMBER_TYPE, Needles, Noise, SparseForm, SparseLeaves, SparseNeedles,
    SparseNoise, SparseWood, SparseWorld, Wood, World,
};
use super::kinds::{Class, FoliageKind, name_of};
use super::{
    Foliage, LINE_SEP, Resolved, SEED_KEY, SparseSpec, misplaced, owns, resolve, shown, wrong_type,
};
use serde::de::DeserializeOwned;
use serde_json::{Map, Number, Value};
use std::fmt;

/// The key that names the class.
const CLASS_KEY: &str = "class";
/// The foliage key that picks the kind.
const KIND_KEY: &str = "kind";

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
            .unwrap_or_else(|messages| panic!("the {class:?} class doesn't resolve: {messages:?}"));
        Species { layer, resolved }
    }

    /// The species with every field set.
    pub fn resolved(&self) -> &Resolved {
        &self.resolved
    }

    /// This species with one field set, as a species file would set it.
    ///
    /// - `path`: `module.field`, with the field's JSON name, e.g. `form.trunkLen` or `foliage.kind`;
    ///   or `seed`, which no module holds.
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
        let layer = match field.module {
            Some(module) => with_entry(&self.layer, module, field.key, value),
            None => with_value(&self.layer, field.key, value),
        };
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

    /// This species with one number set.
    ///
    /// - `path`: `module.field`, e.g. `form.trunkLen`, or `seed`.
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

    /// This species with one bool set.
    ///
    /// - `path`: `module.field`, e.g. `wood.domes`.
    /// - `value`: the bool.
    ///
    /// Returns the new species, or why the field can't be set.
    pub fn with_bool(&self, path: &str, value: bool) -> Result<Species, FieldError> {
        self.with_field(path, Value::Bool(value))
    }

    /// This species with one choice set.
    ///
    /// - `path`: `module.field`, e.g. `form.phyllo` or `foliage.kind`.
    /// - `name`: the choice as the species format spells it, e.g. `golden`.
    ///
    /// Returns the new species, or why the field can't be set.
    pub fn with_choice(&self, path: &str, name: &str) -> Result<Species, FieldError> {
        self.with_field(path, Value::String(name.to_owned()))
    }

    /// This species without a field of its own, so its class's value shows.
    ///
    /// - `path`: `module.field`, or `seed`; one the species doesn't set changes nothing.
    ///
    /// Returns the new species, or why the field can't be taken out: the path names none, or it is
    /// the foliage kind that other fields of the species need.
    pub fn without(&self, path: &str) -> Result<Species, FieldError> {
        self.with_field(path, Value::Null)
    }
}

/// A field a path names.
struct Field<'path> {
    /// Its module, e.g. `form`; `None` for the seed.
    module: Option<&'path str>,
    /// Its JSON name, e.g. `trunkLen`.
    key: &'path str,
    /// Its type, as messages name it.
    type_name: &'static str,
    /// Whether a value reads as it.
    reads_as: ReadsAs,
}

/// The field a path names.
///
/// - `path`: e.g. `form.depth`, or `seed`.
///
/// Returns the field, or `None` when the path names no field.
fn field(path: &str) -> Option<Field<'_>> {
    let Some((module, key)) = path.split_once('.') else {
        return (path == SEED_KEY).then_some(Field {
            module: None,
            key: path,
            type_name: NUMBER_TYPE,
            reads_as: |_, value| value.is_number(),
        });
    };
    let &(_, type_of, reads_as) = MODULES.iter().find(|&&(name, _, _)| name == module)?;
    type_of(key).map(|type_name| Field {
        module: Some(module),
        key,
        type_name,
        reads_as,
    })
}

/// The type of a foliage field: the kind, or a needle or leaf field.
fn foliage_type_of(key: &str) -> Option<&'static str> {
    match key {
        KIND_KEY => Some(FoliageKind::NAME),
        _ => Needles::type_of(key).or_else(|| Leaves::type_of(key)),
    }
}

/// Whether a value reads as a foliage field.
fn foliage_reads_as(key: &str, value: &Value) -> bool {
    match (key, Needles::type_of(key)) {
        (KIND_KEY, _) => serde_json::from_value::<FoliageKind>(value.clone()).is_ok(),
        (_, Some(_)) => reads_alone::<SparseNeedles>(key, value),
        (_, None) => reads_alone::<SparseLeaves>(key, value),
    }
}

/// Whether `value` reads as field `key` of the sparse struct `S`, on its own.
fn reads_alone<S: DeserializeOwned>(key: &str, value: &Value) -> bool {
    let alone = Map::from_iter([(key.to_owned(), value.clone())]);
    serde_json::from_value::<S>(Value::Object(alone)).is_ok()
}

/// The message for a path that names no field.
fn unknown(path: &str) -> FieldError {
    FieldError::Unknown(format!("{path} is not a field."))
}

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

/// A layer with `module.key` set to `value`, or taken out when `value` is `null`; a module left
/// with no fields leaves the layer too, so taking out what was set gives the layer before.
fn with_entry(
    layer: &Map<String, Value>,
    module: &str,
    key: &str,
    value: Value,
) -> Map<String, Value> {
    let no_fields = Map::new();
    let fields = with_value(
        layer
            .get(module)
            .and_then(Value::as_object)
            .unwrap_or(&no_fields),
        key,
        value,
    );
    replaced(
        layer,
        module,
        (!fields.is_empty()).then(|| (module.to_owned(), Value::Object(fields))),
    )
}

/// `map` with `key` set to `value`, or taken out when `value` is `null`.
fn with_value(map: &Map<String, Value>, key: &str, value: Value) -> Map<String, Value> {
    replaced(
        map,
        key,
        (!value.is_null()).then(|| (key.to_owned(), value)),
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

/// Reads a layer whose fields have each been read alone.
fn read(layer: &Map<String, Value>) -> SparseSpec {
    serde_json::from_value(Value::Object(layer.clone()))
        .unwrap_or_else(|error| panic!("a layer of fields that each read alone reads: {error}"))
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
    fn the_seed_is_set_like_a_field_though_no_module_holds_it() {
        let seeded = herb().with_number("seed", 9.0).unwrap();
        assert_eq!(seeded.resolved().number("seed"), Some(9.0));
        assert_eq!(seeded.with_field("seed", Value::Null).unwrap(), herb());
        assert_eq!(
            herb().with_number("seed", -1.0),
            Err(FieldError::OutOfRange(
                "seed = -1 is outside the hard range 0–4294967295.".to_owned()
            ))
        );
        assert_eq!(
            herb().with_field("seed", json!("seven")),
            Err(FieldError::WrongType(
                "seed = \"seven\" is not a number.".to_owned()
            ))
        );
    }

    #[test]
    fn bools_and_choices_are_set_and_read_by_path() {
        let built = herb()
            .with_bool("wood.domes", true)
            .and_then(|species| species.with_choice("form.phyllo", "random"))
            .and_then(|species| species.with_choice("foliage.kind", "mixed"))
            .and_then(|species| species.with_bool("foliage.buds", false))
            .unwrap();
        let resolved = built.resolved();
        assert_eq!(resolved.bool("wood.domes"), Some(true));
        assert_eq!(resolved.bool("foliage.buds"), Some(false));
        assert_eq!(resolved.choice("form.phyllo").as_deref(), Some("random"));
        assert_eq!(resolved.choice("wood.taper").as_deref(), Some("continuous"));
        assert_eq!(resolved.choice("foliage.kind").as_deref(), Some("mixed"));
        // A field of another type, one of another kind, and no field at all.
        assert_eq!(resolved.bool("form.depth"), None);
        assert_eq!(resolved.choice("wood.domes"), None);
        assert_eq!(herb().resolved().bool("foliage.buds"), None);
        assert_eq!(resolved.choice("form.phylo"), None);
    }

    #[test]
    fn without_a_field_the_foliage_kind_can_change() {
        let leafy = herb().with_number("foliage.perTip", 5.0).unwrap();
        assert!(leafy.with_choice("foliage.kind", "needles").is_err());
        let needled = leafy
            .without("foliage.perTip")
            .and_then(|species| species.with_choice("foliage.kind", "needles"))
            .unwrap();
        assert!(needled.resolved().foliage.needles().is_some());
        assert_eq!(needled.without("foliage.kind").unwrap(), herb());
        assert_eq!(
            herb().without("form.dept"),
            Err(FieldError::Unknown("form.dept is not a field.".to_owned()))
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
