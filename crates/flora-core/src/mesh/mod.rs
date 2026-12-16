//! Meshes: a few flat arrays the viewer draws as they are.
//!
//! `f32`, Y up, centimetres, counter-clockwise front faces. No colours: every vertex carries the
//! [`Part`] it belongs to, and the viewer picks a colour per part.

use crate::species::kinds::Choice;
use serde::Serialize;

pub mod obj;
pub mod shapes;
pub mod sunflower;

/// What a vertex belongs to; the viewer colours by it.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    /// The stem.
    Stem,
    /// The flower head.
    Head,
    /// A leaf.
    Leaf,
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
            }
        })
    }

    /// The same mesh with every vertex in one part.
    ///
    /// - `part`: the part every vertex gets.
    ///
    /// Returns the relabelled mesh.
    pub fn as_part(self, part: Part) -> Mesh {
        Mesh {
            parts: vec![part; self.positions.len()],
            ..self
        }
    }

    /// The number of triangles.
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }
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

/// `a + b`.
pub fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// `a − b`.
pub fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `a · s`.
pub fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
    a.map(|c| c * s)
}

/// The dot product.
pub fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The cross product, right-handed.
pub fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The same direction with length 1; the zero vector stays zero.
pub fn normalize(a: [f32; 3]) -> [f32; 3] {
    match dot(a, a).sqrt() {
        0.0 => a,
        length => scale(a, 1.0 / length),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Normals are unit within this.
    const UNIT_TOLERANCE: f32 = 1e-5;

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
        mesh.normals.iter().for_each(|&n| {
            assert!(
                (dot(n, n).sqrt() - 1.0).abs() < UNIT_TOLERANCE,
                "unit normal {n:?}"
            )
        });
    }

    /// Each triangle's corners, in winding order.
    pub(crate) fn triangles(mesh: &Mesh) -> impl Iterator<Item = [[f32; 3]; 3]> + '_ {
        mesh.indices
            .chunks_exact(3)
            .map(|t| [0, 1, 2].map(|c| mesh.positions[t[c] as usize]))
    }

    /// A triangle's geometric normal, unnormalized: it points out of the counter-clockwise side.
    pub(crate) fn face_normal([a, b, c]: [[f32; 3]; 3]) -> [f32; 3] {
        cross(sub(b, a), sub(c, a))
    }

    fn triangle(part: Part) -> Mesh {
        Mesh {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            parts: vec![part; 3],
            indices: vec![0, 1, 2],
        }
    }

    #[test]
    fn concat_offsets_the_second_meshs_indices() {
        let joined = Mesh::concat([triangle(Part::Stem), triangle(Part::Leaf)]);
        assert_well_formed(&joined);
        assert_eq!(joined.indices, [0, 1, 2, 3, 4, 5]);
        assert_eq!(joined.parts[2..4], [Part::Stem, Part::Leaf]);
        assert_eq!(joined.triangle_count(), 2);
    }

    #[test]
    fn concat_of_nothing_is_empty() {
        assert_eq!(Mesh::concat([]), Mesh::default());
    }

    #[test]
    fn as_part_relabels_every_vertex() {
        assert_eq!(
            triangle(Part::Stem).as_part(Part::Head).parts,
            [Part::Head; 3]
        );
    }

    #[test]
    fn parts_have_the_names_the_viewer_reads() {
        use crate::species::kinds::name_of;
        assert_eq!(
            [Part::Stem, Part::Head, Part::Leaf].map(name_of),
            ["stem", "head", "leaf"]
        );
    }

    #[test]
    fn the_triangle_faces_plus_z() {
        assert_eq!(
            triangles(&triangle(Part::Leaf))
                .map(face_normal)
                .collect::<Vec<_>>(),
            [[0.0, 0.0, 1.0]]
        );
        assert_eq!(normalize([0.0; 3]), [0.0; 3]);
        assert_eq!(normalize([0.0, 3.0, 4.0]), [0.0, 0.6, 0.8]);
    }
}
