//! A species: read from JSON, checked, and resolved through its layers.

pub mod classes;
pub mod fields;
pub mod in_code;
pub mod kinds;

pub use in_code::{FieldError, Species};

use fields::{
    Form, Leaves, Needles, Noise, SparseForm, SparseLeaves, SparseNeedles, SparseNoise, SparseWood,
    SparseWorld, Wood, World, number_error,
};
use kinds::{Class, FoliageKind, name_of, names_of};
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;
use std::ops::RangeInclusive;

/// The key, and the path, of the seed: the one number no module holds.
const SEED_KEY: &str = "seed";
/// The seed of a species that doesn't give one.
const DEFAULT_SEED: u32 = 7;
/// The seed's hard range: every `u32`.
const SEED_RANGE: RangeInclusive<f64> = 0.0..=u32::MAX as f64;

/// Joins the messages of an invalid species.
const LINE_SEP: &str = "\n";
/// Joins a range's bounds.
const RANGE_DASH: &str = "–";
/// Joins a range's bounds when one is negative, so `-1 – 1.5` doesn't read as `-1–1.5`.
const RANGE_DASH_SPACED: &str = " – ";

/// One layer of a species as written: only what it sets.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SparseSpec {
    /// A stable id, e.g. `sunflower`.
    pub id: Option<String>,
    /// The class whose defaults and natural ranges apply.
    pub class: Class,
    /// Which plant of the species to grow.
    pub seed: Option<f64>,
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

/// The foliage a layer sets. Its fields stay untyped until the kind is known, which may come from below.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct SparseFoliage {
    /// The kind, if this layer picks one.
    pub kind: Option<FoliageKind>,
    /// Every other key, checked against the resolved kind. A `BTreeMap`, so messages come in
    /// key order whatever serde_json's features are.
    #[serde(flatten)]
    pub fields: BTreeMap<String, Value>,
}

/// What grows at the tips, carrying only the fields of its kind.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Foliage {
    /// Needles.
    Needles(Needles),
    /// Leaves.
    Leaves(Leaves),
    /// Needles and leaves.
    Mixed {
        /// The needle fields.
        #[serde(flatten)]
        needles: Needles,
        /// The leaf fields.
        #[serde(flatten)]
        leaves: Leaves,
    },
    /// Bare wood.
    None,
}

impl Foliage {
    /// The module's name in paths and messages, shared by the needle and leaf fields.
    pub const MODULE: &'static str = "foliage";

    /// The defaults of one kind.
    ///
    /// - `kind`: the foliage kind.
    ///
    /// Returns that kind with every field at its default.
    pub fn defaults(kind: FoliageKind) -> Foliage {
        match kind {
            FoliageKind::Needles => Foliage::Needles(Needles::default()),
            FoliageKind::Leaves => Foliage::Leaves(Leaves::default()),
            FoliageKind::Mixed => Foliage::Mixed {
                needles: Needles::default(),
                leaves: Leaves::default(),
            },
            FoliageKind::None => Foliage::None,
        }
    }

    /// The kind.
    pub fn kind(&self) -> FoliageKind {
        match self {
            Foliage::Needles(_) => FoliageKind::Needles,
            Foliage::Leaves(_) => FoliageKind::Leaves,
            Foliage::Mixed { .. } => FoliageKind::Mixed,
            Foliage::None => FoliageKind::None,
        }
    }

    /// The needle fields, for the kinds that have needles.
    pub fn needles(&self) -> Option<&Needles> {
        match self {
            Foliage::Needles(needles) | Foliage::Mixed { needles, .. } => Some(needles),
            _ => None,
        }
    }

    /// The leaf fields, for the kinds that have leaves.
    pub fn leaves(&self) -> Option<&Leaves> {
        match self {
            Foliage::Leaves(leaves) | Foliage::Mixed { leaves, .. } => Some(leaves),
            _ => None,
        }
    }

    /// Applies one layer's foliage. A kind that differs from this one starts again from its defaults.
    ///
    /// - `sparse`: the layer's kind and fields.
    ///
    /// Returns the new foliage, or one message per misplaced field and per value outside its hard range.
    pub fn with(&self, sparse: &SparseFoliage) -> Result<Foliage, Vec<String>> {
        let start = match sparse.kind {
            Some(kind) if kind != self.kind() => Foliage::defaults(kind),
            _ => *self,
        };
        let misplaced: Vec<String> = sparse
            .fields
            .keys()
            .filter(|key| !owns(start.kind(), key))
            .map(|key| misplaced(start.kind(), key))
            .collect();
        let with_needles = |base: &Needles| {
            typed(&sparse.fields, Needles::type_of, |layer: &SparseNeedles| {
                base.with(layer)
            })
        };
        let with_leaves = |base: &Leaves| {
            typed(&sparse.fields, Leaves::type_of, |layer: &SparseLeaves| {
                base.with(layer)
            })
        };
        let applied = match start {
            Foliage::Needles(needles) => with_needles(&needles).map(Foliage::Needles),
            Foliage::Leaves(leaves) => with_leaves(&leaves).map(Foliage::Leaves),
            Foliage::Mixed { needles, leaves } => {
                both(with_needles(&needles), with_leaves(&leaves))
                    .map(|(needles, leaves)| Foliage::Mixed { needles, leaves })
            }
            Foliage::None => Ok(Foliage::None),
        };
        both(none(misplaced), applied).map(|((), foliage)| foliage)
    }
}

/// Whether foliage of `kind` has a field called `key`.
fn owns(kind: FoliageKind, key: &str) -> bool {
    match kind {
        FoliageKind::Needles => Needles::FIELD_NAMES.contains(&key),
        FoliageKind::Leaves => Leaves::FIELD_NAMES.contains(&key),
        FoliageKind::Mixed => owns(FoliageKind::Needles, key) || owns(FoliageKind::Leaves, key),
        FoliageKind::None => false,
    }
}

/// The message for a foliage field that `kind` doesn't have: where it lives instead, if anywhere.
fn misplaced(kind: FoliageKind, key: &str) -> String {
    let homes: Vec<FoliageKind> = FoliageKind::ALL
        .into_iter()
        .filter(|&home| owns(home, key))
        .collect();
    let module = Foliage::MODULE;
    match homes.is_empty() {
        true => format!("{module}.{key} is not a field."),
        false => format!(
            "{module}.{key} only exists for foliage kind {}, and this one is {}.",
            names_of(&homes),
            name_of(kind)
        ),
    }
}

/// Reads the foliage fields `type_of` knows into their sparse struct one key at a time, then
/// applies them with `with`: every wrong type is named, and the right ones still reach the range checks.
fn typed<S: DeserializeOwned, T>(
    fields: &BTreeMap<String, Value>,
    type_of: fn(&str) -> Option<&'static str>,
    with: impl Fn(&S) -> Result<T, Vec<String>>,
) -> Result<T, Vec<String>> {
    let read = |pairs: &[(&String, &Value)]| -> serde_json::Result<S> {
        serde_json::from_value(Value::Object(
            pairs
                .iter()
                .map(|&(key, value)| (key.clone(), value.clone()))
                .collect(),
        ))
    };
    let (right, wrong): (Vec<_>, Vec<_>) = fields
        .iter()
        .filter_map(|(key, value)| type_of(key).map(|kind| (key, value, kind)))
        .partition(|&(key, value, _)| read(&[(key, value)]).is_ok());
    let wrong: Vec<String> = wrong
        .iter()
        .map(|(key, value, kind)| {
            wrong_type(&format!("{}.{key}", Foliage::MODULE), &shown(value), kind)
        })
        .collect();
    let right: Vec<(&String, &Value)> = right.iter().map(|&(key, value, _)| (key, value)).collect();
    let layer = read(&right).expect("fields that each read alone read together");
    both(none(wrong), with(&layer)).map(|((), applied)| applied)
}

/// A value as messages print it: numbers as Rust prints them (`1`, not `1.0`), the rest as JSON.
fn shown(value: &Value) -> String {
    value
        .as_f64()
        .map_or_else(|| value.to_string(), |number| number.to_string())
}

/// The message for a value of the wrong type: `wood.domes = 1 is not a bool.`
///
/// - `path`: `module.field`.
/// - `value`: the value as the message prints it.
/// - `type_name`: the field's type, as messages name it.
///
/// Returns the message.
fn wrong_type(path: &str, value: &str, type_name: &str) -> String {
    format!("{path} = {value} is not a {type_name}.")
}

/// `Ok` when there are no messages.
fn none(messages: Vec<String>) -> Result<(), Vec<String>> {
    match messages.is_empty() {
        true => Ok(()),
        false => Err(messages),
    }
}

/// Both results, or every error from either.
fn both<A, B>(a: Result<A, Vec<String>>, b: Result<B, Vec<String>>) -> Result<(A, B), Vec<String>> {
    match (a, b) {
        (Ok(a), Ok(b)) => Ok((a, b)),
        (a, b) => Err(a.err().into_iter().chain(b.err()).flatten().collect()),
    }
}

/// Applies a module's sparse layer if there is one.
fn apply<T: Copy, S>(
    base: &T,
    sparse: Option<&S>,
    with: impl Fn(&T, &S) -> Result<T, Vec<String>>,
) -> Result<T, Vec<String>> {
    sparse.map_or(Ok(*base), |layer| with(base, layer))
}

/// The seed a layer gives.
///
/// - `seed`: the number as written.
///
/// Returns the seed, or what is wrong with it.
fn seed_from(seed: f64) -> Result<u32, Vec<String>> {
    number_error(SEED_KEY, seed, SEED_RANGE, seed.fract() == 0.0)
        .map_or(Ok(seed as u32), |message| Err(vec![message]))
}

/// A species with every field set, after all its layers.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Resolved {
    /// The species' id, if it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The class.
    pub class: Class,
    /// Which plant of the species this is: every random draw of its growth starts here.
    pub seed: u32,
    /// Relative rules.
    pub form: Form,
    /// Absolute rules.
    pub world: World,
    /// Natural noise.
    pub noise: Noise,
    /// Joints and taper.
    pub wood: Wood,
    /// The foliage and its fields.
    pub foliage: Foliage,
}

impl Resolved {
    /// The core layer: every field at its default, no foliage.
    ///
    /// - `class`: the class the species belongs to.
    ///
    /// Returns the species before any layer applies.
    pub fn core(class: Class) -> Resolved {
        Resolved {
            id: None,
            class,
            seed: DEFAULT_SEED,
            form: Form::default(),
            world: World::default(),
            noise: Noise::default(),
            wood: Wood::default(),
            foliage: Foliage::None,
        }
    }

    /// Applies one layer on top of this one.
    ///
    /// - `layer`: what the layer sets.
    ///
    /// Returns the new species, or every error from every module of the layer.
    pub fn with(&self, layer: &SparseSpec) -> Result<Resolved, Vec<String>> {
        let seed = layer.seed.map_or(Ok(self.seed), seed_from);
        let form = apply(&self.form, layer.form.as_ref(), Form::with);
        let world = apply(&self.world, layer.world.as_ref(), World::with);
        let noise = apply(&self.noise, layer.noise.as_ref(), Noise::with);
        let wood = apply(&self.wood, layer.wood.as_ref(), Wood::with);
        let foliage = apply(&self.foliage, layer.foliage.as_ref(), Foliage::with);
        both(
            seed,
            both(form, both(world, both(noise, both(wood, foliage)))),
        )
        .map(
            |(seed, (form, (world, (noise, (wood, foliage)))))| Resolved {
                id: layer.id.clone().or_else(|| self.id.clone()),
                class: self.class,
                seed,
                form,
                world,
                noise,
                wood,
                foliage,
            },
        )
    }

    /// A numeric field by its path.
    ///
    /// - `path`: `module.field`, e.g. `form.kids`, or `seed`.
    ///
    /// Returns the value as `f64`, or `None` when the path names no number, or a foliage field
    /// the species' foliage kind doesn't have.
    pub fn number(&self, path: &str) -> Option<f64> {
        match path.split_once('.') {
            None => (path == SEED_KEY).then_some(f64::from(self.seed)),
            Some((Form::MODULE, field)) => self.form.number(field),
            Some((World::MODULE, field)) => self.world.number(field),
            Some((Noise::MODULE, field)) => self.noise.number(field),
            Some((Foliage::MODULE, field)) => self
                .foliage
                .needles()
                .and_then(|needles| needles.number(field))
                .or_else(|| {
                    self.foliage
                        .leaves()
                        .and_then(|leaves| leaves.number(field))
                }),
            _ => None,
        }
    }

    /// A bool field by its path.
    ///
    /// - `path`: `module.field`, e.g. `wood.domes`.
    ///
    /// Returns the value, or `None` when the path names no bool, or a foliage field the species'
    /// foliage kind doesn't have.
    pub fn bool(&self, path: &str) -> Option<bool> {
        self.written(path)?.as_bool()
    }

    /// The name a choice field holds, by its path.
    ///
    /// - `path`: `module.field`, e.g. `form.phyllo` or `foliage.kind`.
    ///
    /// Returns the name as the species format spells it, e.g. `golden`, or `None` when the path
    /// names no choice.
    pub fn choice(&self, path: &str) -> Option<String> {
        self.written(path)?.as_str().map(str::to_owned)
    }

    /// A module's field as the species format writes it, so the format's names are the only list.
    fn written(&self, path: &str) -> Option<Value> {
        let (module, field) = path.split_once('.')?;
        serde_json::to_value(self)
            .ok()?
            .get(module)?
            .get(field)
            .cloned()
    }
}

/// The range no layer may leave, for a number field.
///
/// - `path`: `module.field`, e.g. `form.kids`, or `seed`.
///
/// Returns the range, or `None` when the path names no number.
pub fn hard_range(path: &str) -> Option<RangeInclusive<f64>> {
    [
        Form::HARD_RANGES,
        World::HARD_RANGES,
        Noise::HARD_RANGES,
        Wood::HARD_RANGES,
        Needles::HARD_RANGES,
        Leaves::HARD_RANGES,
    ]
    .into_iter()
    .flatten()
    .find(|&&(field, _, _)| field == path)
    .map(|&(_, low, high)| low..=high)
    .or_else(|| (path == SEED_KEY).then_some(SEED_RANGE))
}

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

impl std::error::Error for SpecError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            SpecError::Json(e) => Some(e),
            SpecError::Invalid(_) => None,
        }
    }
}

/// A range as messages print it: `1–12`, or `-1 – 1.5` when a bound is negative.
///
/// - `low`, `high`: the bounds.
///
/// Returns the bounds joined with an en dash.
pub fn range_text(low: f64, high: f64) -> String {
    let dash = match low < 0.0 || high < 0.0 {
        true => RANGE_DASH_SPACED,
        false => RANGE_DASH,
    };
    format!("{low}{dash}{high}")
}

/// Reads one layer of a species from JSON, without checking its values.
///
/// - `json`: the species text.
///
/// Returns the layer, or serde's first shape error.
pub fn parse(json: &str) -> Result<SparseSpec, SpecError> {
    serde_json::from_str(json).map_err(SpecError::Json)
}

/// Reads a species and resolves it through its layers.
///
/// - `json`: the species text.
///
/// Returns the resolved species, or what is wrong with it.
pub fn load(json: &str) -> Result<Resolved, SpecError> {
    resolve(&parse(json)?).map_err(SpecError::Invalid)
}

/// Resolves a species' own layer over its class: core, then class, then the species.
///
/// - `spec`: the species' own layer.
///
/// Returns the resolved species, or every message from every layer.
pub fn resolve(spec: &SparseSpec) -> Result<Resolved, Vec<String>> {
    let class_layer = spec.class.layer();
    [&class_layer, spec]
        .into_iter()
        .try_fold(Resolved::core(spec.class), |resolved, layer| {
            resolved.with(layer)
        })
}

#[cfg(test)]
mod tests {
    use super::fields::{Leaves, Needles};
    use super::kinds::Class;
    use super::*;

    #[test]
    fn a_shape_error_is_the_source() {
        use std::error::Error;
        assert!(load("{").unwrap_err().source().is_some());
        let invalid = load(r#"{"class":"experimental","form":{"depth":0}}"#).unwrap_err();
        assert!(invalid.source().is_none());
    }

    #[test]
    fn an_empty_species_is_the_core() {
        assert_eq!(
            load(r#"{"class":"experimental"}"#).unwrap(),
            Resolved::core(Class::Experimental)
        );
    }

    #[test]
    fn a_seed_is_a_whole_number_and_seven_when_left_out() {
        let seed = |json| load(json).map(|species| species.number("seed"));
        assert_eq!(seed(r#"{"class":"herb"}"#).unwrap(), Some(7.0));
        assert_eq!(seed(r#"{"class":"herb","seed":0}"#).unwrap(), Some(0.0));
        assert_eq!(
            seed(r#"{"class":"herb","seed":4294967295}"#).unwrap(),
            Some(4_294_967_295.0)
        );
        assert_eq!(
            seed(r#"{"class":"herb","seed":1.5}"#)
                .unwrap_err()
                .to_string(),
            "seed = 1.5 is not a whole number."
        );
    }

    #[test]
    fn a_bad_seed_is_reported_with_the_rest() {
        assert_eq!(
            load(r#"{"class":"herb","seed":-1,"form":{"depth":0}}"#)
                .unwrap_err()
                .to_string(),
            "seed = -1 is outside the hard range 0–4294967295.\nform.depth = 0 is outside the hard range 1–12."
        );
    }

    #[test]
    fn errors_from_every_module_come_together() {
        let e =
            load(r#"{"class":"experimental","form":{"depth":0},"world":{"light":9}}"#).unwrap_err();
        assert_eq!(
            e.to_string(),
            "form.depth = 0 is outside the hard range 1–12.\nworld.light = 9 is outside the hard range -1 – 1.5."
        );
    }

    #[test]
    fn shape_errors_say_where() {
        let e = load("{\"class\":\"experimental\",\n\"form\":{\"dept\":3}}")
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("unknown field `dept`") && e.contains("line 2"),
            "{e}"
        );
    }

    #[test]
    fn class_is_required_and_named() {
        let missing = load("{}").unwrap_err().to_string();
        assert!(missing.contains("missing field `class`"), "{missing}");
        let unknown = load(r#"{"class":"tree"}"#).unwrap_err().to_string();
        assert!(unknown.contains("unknown variant `tree`"), "{unknown}");
    }

    #[test]
    fn foliage_fields_belong_to_their_kind() {
        let e =
            load(r#"{"class":"experimental","foliage":{"kind":"leaves","years":2,"colour":1}}"#)
                .unwrap_err();
        assert_eq!(
            e.to_string(),
            // serde_json's Map keeps keys sorted, so misplaced fields come alphabetically.
            "foliage.colour is not a field.\nfoliage.years only exists for foliage kind needles or mixed, and this one is leaves."
        );
    }

    #[test]
    fn foliage_type_errors_name_the_field_and_come_with_range_errors() {
        let e = load(
            r#"{"class":"experimental","foliage":{"kind":"needles","buds":"yes","len":99,"years":"many"}}"#,
        )
        .unwrap_err();
        assert_eq!(
            e.to_string(),
            "foliage.buds = \"yes\" is not a bool.\nfoliage.years = \"many\" is not a number.\nfoliage.len = 99 is outside the hard range 0.5–8."
        );
    }

    #[test]
    fn keys_the_mesh_doesnt_need_are_read_and_dropped() {
        let r = load(
            r#"{"class":"experimental","name":"x","bark":{"kind":"birch"},"lineage":{"id":"x"},"view":{"camera":"orbit"},"bred":1}"#,
        )
        .unwrap();
        assert_eq!(r, Resolved::core(Class::Experimental));
        let written = serde_json::to_value(&r).unwrap();
        assert!(
            written.get("name").is_none() && written.get("bark").is_none(),
            "{written}"
        );
    }

    #[test]
    fn integers_below_their_range_are_range_errors_reported_together() {
        let e = load(r#"{"class":"experimental","form":{"depth":-1,"kids":9}}"#).unwrap_err();
        assert_eq!(
            e.to_string(),
            "form.depth = -1 is outside the hard range 1–12.\nform.kids = 9 is outside the hard range 2–8."
        );
    }

    #[test]
    fn mixed_takes_both_field_sets() {
        let r = load(r#"{"class":"experimental","foliage":{"kind":"mixed","years":2,"perTip":3}}"#)
            .unwrap();
        assert_eq!(
            r.foliage,
            Foliage::Mixed {
                needles: Needles {
                    years: 2,
                    ..Needles::default()
                },
                leaves: Leaves {
                    per_tip: 3,
                    ..Leaves::default()
                },
            }
        );
    }

    #[test]
    fn foliage_serializes_flat_with_its_kind() {
        let json = serde_json::to_value(Foliage::Leaves(Leaves::default())).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"kind":"leaves","perTip":7,"size":2.2})
        );
    }

    #[test]
    fn resolved_output_reads_back_as_the_same_species() {
        let resolved = load(include_str!("../../../../examples/sunflower.json")).unwrap();
        let written = serde_json::to_string(&resolved).unwrap();
        assert_eq!(load(&written).unwrap(), resolved, "{written}");
    }

    #[test]
    fn every_number_has_a_hard_range() {
        assert_eq!(hard_range("form.depth"), Some(1.0..=12.0));
        assert_eq!(hard_range("world.gravity"), Some(-0.5..=1.5));
        assert_eq!(hard_range("foliage.density"), Some(1.0..=20.0));
        assert_eq!(hard_range("foliage.perTip"), Some(0.0..=16.0));
        assert_eq!(hard_range("seed"), Some(0.0..=4_294_967_295.0));
        assert_eq!(hard_range("wood.domes"), None);
        assert_eq!(hard_range("form.dept"), None);
    }

    #[test]
    fn number_reads_a_path() {
        let r = Resolved::core(Class::Experimental);
        assert_eq!(r.number("form.kids"), Some(2.0));
        assert_eq!(r.number("world.light"), Some(0.7));
        assert_eq!(r.number("wood.domes"), None);
    }

    #[test]
    fn a_wrong_type_prints_its_number_as_the_range_messages_do() {
        let e = load(r#"{"class":"conifer","foliage":{"kind":"needles","buds":1.0}}"#).unwrap_err();
        assert_eq!(e.to_string(), "foliage.buds = 1 is not a bool.");
        let built = Species::new(Class::Conifer).with_field("foliage.buds", serde_json::json!(1.0));
        assert_eq!(built.unwrap_err().to_string(), e.to_string());
    }

    #[test]
    fn number_reads_the_foliage_of_the_kind() {
        let mixed =
            load(r#"{"class":"experimental","foliage":{"kind":"mixed","years":2,"perTip":3}}"#)
                .unwrap();
        assert_eq!(mixed.number("foliage.years"), Some(2.0));
        assert_eq!(mixed.number("foliage.perTip"), Some(3.0));
        assert_eq!(mixed.number("foliage.buds"), None);
        let leafy = load(r#"{"class":"herb"}"#).unwrap();
        assert_eq!(leafy.number("foliage.years"), None);
    }
}
