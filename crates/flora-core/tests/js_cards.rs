//! Repo-only parity: every species of the JS reference gets the same needles, leaves and buds here.
//! `js_cards.json` holds what the reference's own `build` places for each, at three seeds.

use flora_core::foliage::cards_of;
use flora_core::growth::grow;
use flora_core::maths::vector::Vec3;
use flora_core::mesh::Part;
use flora_core::mesh::card::Card;
use flora_core::species::{Resolved, load};
use serde::Deserialize;
use std::fs;

const TESTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");
/// The JS writes a whole turn as 6.2832, and a card here holds `f32`s; in centimetres.
const TOLERANCE: f64 = 1e-3;

/// One card the reference placed.
#[derive(Debug, Deserialize)]
struct JsCard {
    base: [f64; 3],
    tip: [f64; 3],
    width: f64,
}

/// The foliage of one tree the reference grew.
#[derive(Debug, Deserialize)]
struct JsFoliage {
    species: String,
    seed: u32,
    needles: usize,
    leaves: usize,
    buds: usize,
    first: JsCard,
    last: JsCard,
    mean_tip: [f64; 3],
}

/// Whether a point is where the reference has it.
fn near(ours: Vec3, [x, y, z]: [f64; 3]) -> bool {
    (ours - Vec3::new(x, y, z)).length() < TOLERANCE
}

/// Whether a card is the reference's.
fn same(ours: &Card, js: &JsCard) -> bool {
    near(ours.base.into(), js.base)
        && near(ours.tip.into(), js.tip)
        && (f64::from(ours.width) - js.width).abs() < TOLERANCE
}

/// What differs between the reference's foliage and ours, if anything.
fn difference(js: &JsFoliage) -> Option<String> {
    let file = fs::read_to_string(format!("{TESTS}/species/{}.json", js.species)).unwrap();
    let species = Resolved {
        seed: js.seed,
        ..load(&file).unwrap()
    };
    let cards = cards_of(&grow(&species), &species);
    let count = |part| cards.iter().filter(|card| card.part == part).count();
    let counts = [Part::Needle, Part::Leaf, Part::Bud].map(count);
    let tips: Vec3 = cards.iter().map(|card| Vec3::from(card.tip)).sum();
    let (first, last) = (cards.first()?, cards.last()?);
    let same = counts == [js.needles, js.leaves, js.buds]
        && same(first, &js.first)
        && same(last, &js.last)
        && near(tips * (1.0 / cards.len() as f64), js.mean_tip);
    (!same).then(|| format!("{counts:?}, {first:?} to {last:?}, want {js:?}"))
}

#[test]
fn every_js_species_has_the_same_foliage() {
    let json = fs::read_to_string(format!("{TESTS}/js_cards.json")).unwrap();
    let plants: Vec<JsFoliage> = serde_json::from_str(&json).unwrap();
    assert_eq!(plants.len(), 33);
    let differences: Vec<String> = plants.iter().filter_map(difference).collect();
    assert!(differences.is_empty(), "{differences:#?}");
}
