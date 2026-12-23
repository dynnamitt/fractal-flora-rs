//! Whole trees: five pinned by a snapshot, and every species swept over many seeds.

mod common;

use common::species;
use flora_core::foliage::{MAX_CARDS, cards_of};
use flora_core::growth::bounds::Bounds;
use flora_core::growth::trunk::shaped;
use flora_core::growth::{MAX_NODES, Node, Tree, grow};
use flora_core::maths::frame::Joint;
use flora_core::mesh::card::Card;
use flora_core::mesh::tree::of_tree;
use flora_core::mesh::{Mesh, Part};
use flora_core::species::fields::{Form, Leaves, Needles, Noise, World};
use flora_core::species::kinds::Class;
use flora_core::species::{Resolved, Species, load};
use std::fs;

const SPECIES_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/species");
/// The species pinned by a snapshot.
const GOLDEN: [&str; 5] = ["pine", "white", "maple", "noisy", "fractal"];
/// How many seeds each species is grown from.
const SEEDS: u32 = 32;
/// Unit lengths and right angles hold within this.
const TOLERANCE: f64 = 1e-9;
/// The same for what a mesh stores as `f32`.
const MESH_TOLERANCE: f32 = 1e-5;
/// The ends of the seed's range; the fields' own come from the library.
const SEED_RANGE: (&str, f64, f64) = ("seed", 0.0, 4_294_967_295.0);

/// What a snapshot pins of a tree: enough that any change to growth shows, little enough to read.
#[derive(Debug)]
#[allow(dead_code, reason = "read through Debug, by the snapshot")]
struct Summary {
    branches_per_generation: Vec<usize>,
    steps: usize,
    stubs: usize,
    trunk_order: u32,
    youngest_shoots: usize,
    bounds: Bounds,
    last_branch_ends: Joint,
    vertices: usize,
    triangles: usize,
}

/// A tree and its mesh.
fn grown(resolved: &Resolved) -> (Tree, Mesh) {
    let tree = shaped(resolved);
    let mesh = of_tree(&tree, resolved);
    (tree, mesh)
}

fn summary(resolved: &Resolved) -> Summary {
    let (tree, mesh) = grown(resolved);
    let in_generation = |g| tree.nodes.iter().filter(|n| n.generation == g).count();
    let ranks = tree.ranks();
    Summary {
        branches_per_generation: (0..=resolved.form.depth).map(in_generation).collect(),
        steps: tree.nodes.iter().map(Node::steps).sum(),
        stubs: tree.nodes.iter().filter(|node| node.stub).count(),
        trunk_order: ranks[0].order,
        youngest_shoots: ranks.iter().filter(|r| r.shoot_age == Some(0)).count(),
        bounds: tree.bounds(),
        last_branch_ends: tree.nodes[tree.nodes.len() - 1].end(),
        vertices: mesh.positions.len(),
        triangles: mesh.triangle_count(),
    }
}

/// Whether a joint is a real point with a square frame.
fn is_sound(Joint { position, frame }: &Joint) -> bool {
    let unit = |length: f64| (length - 1.0).abs() < TOLERANCE;
    position.length().is_finite()
        && unit(frame.tangent.length())
        && unit(frame.normal.length())
        && frame.tangent.dot(frame.normal).abs() < TOLERANCE
}

/// What a snapshot pins of a tree's foliage.
#[derive(Debug)]
#[allow(dead_code, reason = "read through Debug, by the snapshot")]
struct FoliageSummary {
    needles: usize,
    leaves: usize,
    buds: usize,
    fading: usize,
    first: Card,
    last: Card,
}

fn foliage_summary(resolved: &Resolved) -> FoliageSummary {
    let cards = cards_of(&shaped(resolved), resolved);
    let count = |part| cards.iter().filter(|card| card.part == part).count();
    FoliageSummary {
        needles: count(Part::Needle),
        leaves: count(Part::Leaf),
        buds: count(Part::Bud),
        fading: cards.iter().filter(|card| card.fading).count(),
        first: cards[0],
        last: cards[cards.len() - 1],
    }
}

/// Whether a card can be drawn: real points apart from each other, and a width.
fn is_drawable_card(card: &Card) -> bool {
    let ends = [card.base, card.tip];
    ends.iter().flatten().all(|c| c.is_finite()) && card.base != card.tip && card.width > 0.0
}

/// Whether a mesh can be drawn: real points, unit normals, and only indices it has.
fn is_drawable(mesh: &Mesh) -> bool {
    let vertices = mesh.positions.len();
    let unit = |n: &[f32; 3]| (n.iter().map(|c| c * c).sum::<f32>() - 1.0).abs() < MESH_TOLERANCE;
    mesh.positions.iter().flatten().all(|c| c.is_finite())
        && mesh.normals.len() == vertices
        && mesh.parts.len() == vertices
        && mesh.normals.iter().all(unit)
        && mesh.indices.len().is_multiple_of(3)
        && mesh
            .indices
            .iter()
            .all(|&index| (index as usize) < vertices)
}

/// Checks what holds for every tree of every species.
fn assert_sound(resolved: &Resolved, label: &str) {
    let (tree, mesh) = grown(resolved);
    assert!((1..=MAX_NODES).contains(&tree.nodes.len()), "{label}");
    tree.nodes.iter().for_each(|node| {
        assert!(node.joints.iter().all(is_sound), "{label}: {node:?}");
        assert!(node.length > 0.0, "{label}: {node:?}");
        assert!(
            0.0 < node.end_radius && node.end_radius <= node.start_radius,
            "{label}: {node:?}"
        );
        let parent = node.parent.map(|id| &tree[id]);
        assert!(
            parent.is_none_or(|parent| node.start_radius <= parent.start_radius
                && node.generation == parent.generation + 1
                && node.joints[0].position == parent.end().position),
            "{label}: {node:?}"
        );
    });
    assert!(is_drawable(&mesh), "{label}");
    assert!(mesh.cards.len() <= MAX_CARDS, "{label}");
    assert!(mesh.cards.iter().all(is_drawable_card), "{label}");
}

#[test]
fn golden_trees() {
    GOLDEN.iter().for_each(|&name| {
        insta::assert_debug_snapshot!(name, summary(&species(name)));
    });
}

#[test]
fn golden_foliage() {
    GOLDEN.iter().for_each(|&name| {
        insta::assert_debug_snapshot!(format!("foliage_{name}"), foliage_summary(&species(name)));
    });
}

#[test]
fn a_tree_cut_off_at_the_cap_is_sound_with_its_foliage() {
    let species = load(include_str!("inputs/too-many-leaves.json")).unwrap();
    assert!(grow(&species).capped);
    assert_sound(&species, "too-many-leaves");
}

#[test]
fn every_species_is_sound_from_every_seed() {
    let names: Vec<String> = fs::read_dir(SPECIES_DIR)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| path.file_stem().unwrap().to_str().unwrap().to_owned())
        .collect();
    assert!(!names.is_empty());
    names.iter().for_each(|name| {
        let species = species(name);
        (0..SEEDS).for_each(|seed| {
            let seeded = Resolved {
                seed,
                ..species.clone()
            };
            assert_sound(&seeded, &format!("{name} from seed {seed}"));
        });
    });
}

#[test]
fn the_ends_of_every_hard_range_are_sound() {
    assert_sound_at_the_ends_of(
        &Species::new(Class::Shrub),
        &[
            Form::HARD_RANGES,
            World::HARD_RANGES,
            Noise::HARD_RANGES,
            Leaves::HARD_RANGES,
            &[SEED_RANGE],
        ]
        .concat(),
    );
    assert_sound_at_the_ends_of(&Species::new(Class::Conifer), Needles::HARD_RANGES);
}

/// Checks a species with each field at either end of its range, then with all of them there.
fn assert_sound_at_the_ends_of(plain: &Species, ranges: &[(&str, f64, f64)]) {
    ranges
        .iter()
        .flat_map(|&(path, low, high)| [(path, low), (path, high)])
        .for_each(|(path, value)| {
            let species = plain.with_number(path, value).unwrap();
            assert_sound(species.resolved(), &format!("{path} = {value}"));
        });
    // All of them at once, too: every field at its low end, then every field at its high end.
    [0, 1].iter().for_each(|&end| {
        let extreme = ranges
            .iter()
            .try_fold(plain.clone(), |species, &(path, low, high)| {
                species.with_number(path, [low, high][end])
            })
            .unwrap();
        assert_sound(extreme.resolved(), ["all lowest", "all highest"][end]);
    });
}
