//! Whole trees: five pinned by a snapshot, and every species swept over many seeds.

use flora_core::growth::bounds::Bounds;
use flora_core::growth::world::Joint;
use flora_core::growth::{MAX_NODES, Tree, grow};
use flora_core::mesh::Mesh;
use flora_core::mesh::tree::of_tree;
use flora_core::species::kinds::Class;
use flora_core::species::{Resolved, Species, load};
use std::fs;
use std::path::Path;

const SPECIES_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/species");
/// The species pinned by a snapshot.
const GOLDEN: [&str; 5] = ["pine", "white", "maple", "noisy", "fractal"];
/// How many seeds each species is grown from.
const SEEDS: u32 = 32;
/// Unit lengths and right angles hold within this.
const TOLERANCE: f64 = 1e-9;
/// The same for what a mesh stores as `f32`.
const MESH_TOLERANCE: f32 = 1e-5;
/// Every number field of a leafy species, with the ends of its hard range.
const HARD_RANGES: [(&str, f64, f64); 21] = [
    ("seed", 0.0, 4_294_967_295.0),
    ("form.depth", 1.0, 12.0),
    ("form.kids", 2.0, 8.0),
    ("form.angle", 0.0, 120.0),
    ("form.deflect", 0.0, 1.0),
    ("form.lenSide", 0.3, 1.0),
    ("form.lenLead", 0.3, 1.0),
    ("form.radSide", 0.3, 0.707),
    ("form.trunkLen", 2.0, 40.0),
    ("form.baseR", 0.1, 8.0),
    ("form.curl", -60.0, 60.0),
    ("form.minR", 0.02, 1.0),
    ("world.gravity", -0.5, 1.5),
    ("world.light", -1.0, 1.5),
    ("world.prune", 0.0, 0.9),
    ("noise.jitter", 0.0, 30.0),
    ("noise.death", 0.0, 0.9),
    ("noise.lenNoise", 0.0, 0.5),
    ("noise.wobble", 0.0, 0.5),
    ("foliage.perTip", 0.0, 16.0),
    ("foliage.size", 0.3, 5.0),
];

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

/// A species of the test folder, by its file's name.
fn species(name: &str) -> Resolved {
    let path = Path::new(SPECIES_DIR).join(name).with_extension("json");
    load(&fs::read_to_string(path).unwrap()).unwrap()
}

/// A tree and its mesh.
fn grown(resolved: &Resolved) -> (Tree, Mesh) {
    let tree = grow(resolved);
    let mesh = of_tree(&tree, &resolved.wood);
    (tree, mesh)
}

fn summary(resolved: &Resolved) -> Summary {
    let (tree, mesh) = grown(resolved);
    let in_generation = |g| tree.nodes.iter().filter(|n| n.generation == g).count();
    let ranks = tree.ranks();
    Summary {
        branches_per_generation: (0..=resolved.form.depth).map(in_generation).collect(),
        steps: tree.nodes.iter().map(|node| node.joints.len() - 1).sum(),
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

/// Whether a mesh can be drawn: real points, unit normals, and only indices it has.
fn is_drawable(mesh: &Mesh) -> bool {
    let vertices = mesh.positions.len();
    let unit = |n: &[f32; 3]| (n.iter().map(|c| c * c).sum::<f32>() - 1.0).abs() < MESH_TOLERANCE;
    mesh.positions.iter().flatten().all(|c| c.is_finite())
        && mesh.normals.len() == vertices
        && mesh.parts.len() == vertices
        && mesh.normals.iter().all(unit)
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
}

#[test]
fn golden_trees() {
    GOLDEN.iter().for_each(|&name| {
        insta::assert_debug_snapshot!(name, summary(&species(name)));
    });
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
    let shrub = Species::new(Class::Shrub);
    HARD_RANGES
        .iter()
        .flat_map(|&(path, low, high)| [(path, low), (path, high)])
        .for_each(|(path, value)| {
            let species = shrub.with_number(path, value).unwrap();
            assert_sound(species.resolved(), &format!("{path} = {value}"));
        });
    // All of them at once, too: the smallest plant and the wildest one.
    [|low, _| low, |_, high| high]
        .iter()
        .for_each(|end: &fn(f64, f64) -> f64| {
            let extreme = HARD_RANGES
                .iter()
                .try_fold(shrub.clone(), |species, &(path, low, high)| {
                    species.with_number(path, end(low, high))
                })
                .unwrap();
            assert_sound(extreme.resolved(), "every field at one end");
        });
}
