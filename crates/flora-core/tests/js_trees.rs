//! Repo-only parity: every species of the JS reference grows here the tree it grows there.
//! `js_trees.json` holds what the reference's own `build` gives for each, at three seeds.

use flora_core::growth::grow;
use flora_core::maths::vector::Vec3;
use flora_core::species::{Resolved, load};
use serde::Deserialize;
use std::fs;

const TESTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");
/// The JS uses its platform's maths, which differs from ours in the last bits; those add up along
/// a tree, to far less than this many centimetres.
const TOLERANCE: f64 = 1e-6;

/// One tree the reference grew.
#[derive(Deserialize)]
struct JsTree {
    species: String,
    seed: u32,
    branches: usize,
    steps: usize,
    stubs: usize,
    order: u32,
    newest: usize,
    low: [f64; 3],
    high: [f64; 3],
}

/// What differs between the reference's tree and ours, if anything.
fn difference(js: &JsTree) -> Option<String> {
    let file = fs::read_to_string(format!("{TESTS}/species/{}.json", js.species)).unwrap();
    let tree = grow(&Resolved {
        seed: js.seed,
        ..load(&file).unwrap()
    });
    let (ranks, bounds) = (tree.ranks(), tree.bounds());
    let ours = (
        tree.nodes.len(),
        tree.nodes.iter().map(|node| node.joints.len() - 1).sum(),
        tree.nodes.iter().filter(|node| node.stub).count(),
        ranks[0].order,
        ranks.iter().filter(|r| r.shoot_age == Some(0)).count(),
    );
    let theirs = (js.branches, js.steps, js.stubs, js.order, js.newest);
    let near = |ours: Vec3, [x, y, z]: [f64; 3]| (ours - Vec3::new(x, y, z)).length() < TOLERANCE;
    let same = ours == theirs && near(bounds.low, js.low) && near(bounds.high, js.high);
    (!same).then(|| {
        format!(
            "{} from seed {}: {ours:?} in {bounds:?}, want {theirs:?} in {:?} to {:?}",
            js.species, js.seed, js.low, js.high
        )
    })
}

#[test]
fn every_js_species_grows_the_same_tree() {
    let json = fs::read_to_string(format!("{TESTS}/js_trees.json")).unwrap();
    let trees: Vec<JsTree> = serde_json::from_str(&json).unwrap();
    assert_eq!(trees.len(), 33);
    let differences: Vec<String> = trees.iter().filter_map(difference).collect();
    assert!(differences.is_empty(), "{differences:#?}");
}
