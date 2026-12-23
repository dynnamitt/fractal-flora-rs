//! Meshes: a few flat arrays the viewer draws as they are.
//!
//! `f32`, Y up, centimetres, counter-clockwise front faces. No colours: every vertex carries the
//! [`Part`] it belongs to, and the viewer picks a colour per part.

use crate::growth::trunk::shaped;
use crate::species::Resolved;
use crate::species::kinds::Choice;
use serde::Serialize;

pub mod card;
pub mod obj;
pub mod shapes;
pub mod tree;

/// What a vertex belongs to; the viewer colours by it.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    /// Stems, trunks and branches.
    Stem,
    /// A flower head. No species grows one yet; the id stays, as C knows it.
    Head,
    /// A needle.
    Needle,
    /// A leaf.
    Leaf,
    /// A resting bud at a needle shoot's tip.
    Bud,
}

impl Choice for Part {}

/// A triangle mesh. `positions`, `normals` and `parts` have one entry per vertex; every three
/// `indices` make a triangle, wound counter-clockwise seen from its front.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// Where each vertex is.
    pub positions: Vec<[f32; 3]>,
    /// Each vertex's unit normal.
    pub normals: Vec<[f32; 3]>,
    /// Each vertex's part.
    pub parts: Vec<Part>,
    /// Three vertex indices per triangle.
    pub indices: Vec<u32>,
    /// Needles, leaves and buds, beside the triangles: a viewer widens each toward its camera, or
    /// [`Mesh::with_flat_cards`] makes triangles of them.
    pub cards: Vec<card::Card>,
}

impl Mesh {
    /// Joins meshes into one: each mesh's indices are offset by the vertices before it.
    ///
    /// - `meshes`: the meshes, in order.
    ///
    /// Returns one mesh holding all of them; no meshes give the empty mesh.
    pub fn concat(meshes: impl IntoIterator<Item = Mesh>) -> Mesh {
        meshes.into_iter().fold(Mesh::default(), |joined, mesh| {
            let offset = vertex_index(joined.positions.len());
            Mesh {
                positions: extended(joined.positions, mesh.positions),
                normals: extended(joined.normals, mesh.normals),
                parts: extended(joined.parts, mesh.parts),
                indices: extended(joined.indices, mesh.indices.iter().map(|i| i + offset)),
                cards: extended(joined.cards, mesh.cards),
            }
        })
    }

    /// The number of triangles.
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }
}

/// The mesh of a species: grown, posed, then drawn. What grows changes from part to part of the book,
/// this signature doesn't.
///
/// - `resolved`: the species.
///
/// Returns its mesh.
pub fn generate(resolved: &Resolved) -> Mesh {
    tree::of_tree(&shaped(resolved), resolved)
}

/// A vertex count or position as a mesh index.
///
/// - `n`: the count; a mesh this crate makes stays far below `u32::MAX` vertices.
///
/// Returns it as `u32`.
pub(crate) fn vertex_index(n: usize) -> u32 {
    u32::try_from(n).expect("a mesh has fewer than 2³² vertices")
}

/// `items` with `more` appended: the owned accumulator of [`Mesh::concat`]'s fold.
fn extended<T>(mut items: Vec<T>, more: impl IntoIterator<Item = T>) -> Vec<T> {
    items.extend(more);
    items
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::maths::vector::Vec3;

    /// Lengths and coordinates agree within this.
    pub(crate) const TOLERANCE: f64 = 1e-5;
    /// The sunflower example species.
    const SUNFLOWER: &str = include_str!("../../../../examples/sunflower.json");

    #[test]
    fn generate_draws_the_species_grown_tree() {
        let resolved = crate::species::load(SUNFLOWER).unwrap();
        let mesh = generate(&resolved);
        assert_well_formed(&mesh);
        let top = mesh.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        // The stem alone is trunkLen, 40 cm; the branches reach past it.
        assert!(top > 60.0, "{top}");
    }

    #[test]
    fn generate_leans_the_trunk() {
        let lean = |degrees: u32| {
            let species = format!(
                r#"{{"class":"conifer","form":{{"trunkLen":40,"kids":3,"depth":1,"trunkLean":{degrees}}},"foliage":{{"kind":"none"}}}}"#
            );
            let mesh = generate(&crate::species::load(&species).unwrap());
            assert_well_formed(&mesh);
            mesh.positions.iter().map(|p| p[0]).fold(f32::MIN, f32::max)
        };
        // The trunk and its leader are 73 cm together, and half of that is how far 30° reaches.
        assert!(lean(30) > lean(0) + 25.0, "{} and {}", lean(0), lean(30));
    }

    /// Asserts `got` is `want` within [`TOLERANCE`].
    pub(crate) fn assert_close(got: f64, want: f64) {
        assert!((got - want).abs() < TOLERANCE, "{got} is not {want}");
    }

    /// Checks the mesh invariant: one position, normal and part per vertex, whole triangles,
    /// indices in range, and unit normals.
    pub(crate) fn assert_well_formed(mesh: &Mesh) {
        let vertices = mesh.positions.len();
        assert_eq!(mesh.normals.len(), vertices, "a normal per vertex");
        assert_eq!(mesh.parts.len(), vertices, "a part per vertex");
        assert_eq!(mesh.indices.len() % 3, 0, "whole triangles");
        assert!(
            mesh.indices.iter().all(|&i| (i as usize) < vertices),
            "indices in range"
        );
        mesh.normals
            .iter()
            .for_each(|&n| assert_close(Vec3::from(n).length(), 1.0));
    }

    /// Each triangle's corners, in winding order.
    pub(crate) fn triangles(mesh: &Mesh) -> impl Iterator<Item = [Vec3; 3]> + '_ {
        mesh.indices
            .chunks_exact(3)
            .map(|t| [0, 1, 2].map(|c| Vec3::from(mesh.positions[t[c] as usize])))
    }

    /// A triangle's geometric normal, unnormalized: it points out of the counter-clockwise side.
    pub(crate) fn face_normal([a, b, c]: [Vec3; 3]) -> Vec3 {
        (b - a).cross(c - a)
    }

    /// One triangle in the XY plane, facing +Z, every vertex in `part`.
    pub(crate) fn triangle(part: Part) -> Mesh {
        Mesh {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            parts: vec![part; 3],
            indices: vec![0, 1, 2],
            cards: Vec::new(),
        }
    }

    #[test]
    fn concat_offsets_the_second_meshs_indices() {
        let joined = Mesh::concat([triangle(Part::Stem), triangle(Part::Head)]);
        assert_well_formed(&joined);
        assert_eq!(joined.indices, [0, 1, 2, 3, 4, 5]);
        assert_eq!(joined.parts[2..4], [Part::Stem, Part::Head]);
        assert_eq!(joined.triangle_count(), 2);
    }

    #[test]
    fn concat_joins_the_cards_in_order() {
        let of = |part| Mesh {
            cards: vec![card::Card::between(Vec3::default(), Vec3::UP, 1.0, part)],
            ..Mesh::default()
        };
        let joined = Mesh::concat([of(Part::Leaf), triangle(Part::Stem), of(Part::Bud)]);
        let parts: Vec<Part> = joined.cards.iter().map(|card| card.part).collect();
        assert_eq!(parts, [Part::Leaf, Part::Bud]);
    }

    #[test]
    fn generate_gives_a_plant_its_foliage() {
        let mesh = generate(&crate::species::load(SUNFLOWER).unwrap());
        assert_eq!(mesh.cards.len(), 272);
        assert!(mesh.parts.iter().all(|&part| part == Part::Stem));
    }

    #[test]
    fn concat_of_nothing_is_empty() {
        assert_eq!(Mesh::concat([]), Mesh::default());
    }

    #[test]
    fn parts_have_the_names_the_viewer_reads() {
        use crate::species::kinds::name_of;
        let parts = [Part::Stem, Part::Head, Part::Needle, Part::Leaf, Part::Bud];
        assert_eq!(
            parts.map(name_of),
            ["stem", "head", "needle", "leaf", "bud"]
        );
    }

    #[test]
    fn the_triangle_faces_plus_z() {
        assert_eq!(
            triangles(&triangle(Part::Stem))
                .map(face_normal)
                .collect::<Vec<_>>(),
            [Vec3::new(0.0, 0.0, 1.0)]
        );
    }
}
