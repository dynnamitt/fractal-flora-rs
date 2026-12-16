//! Wavefront OBJ: the mesh as text any 3D viewer opens.

use super::{Mesh, Part};
use crate::species::kinds::name_of;
use std::fmt::Write;

/// The first line of every file `to_obj` writes.
const HEADER: &str = "# fractal-flora sampler\n";
/// Bytes to reserve per vertex: a `v` and a `vn` line of about 30 bytes each.
const BYTES_PER_VERTEX: usize = 60;
/// Bytes to reserve per triangle: one `f` line.
const BYTES_PER_TRIANGLE: usize = 30;

/// The mesh as OBJ text: `v` lines, `vn` lines, then the faces, with a `g <part>` line wherever
/// the part changes. A face's part is its first vertex's; indices are 1-based, each vertex
/// using its own normal.
///
/// - `mesh`: the mesh.
///
/// Returns the text, ending in a newline.
pub fn to_obj(mesh: &Mesh) -> String {
    let capacity = HEADER.len()
        + BYTES_PER_VERTEX * mesh.positions.len()
        + BYTES_PER_TRIANGLE * mesh.triangle_count();
    let text = vectors(
        String::with_capacity(capacity) + HEADER,
        "v",
        &mesh.positions,
    );
    let text = vectors(text, "vn", &mesh.normals);
    let (text, _) = mesh.indices.chunks_exact(3).fold(
        (text, None::<Part>),
        |(mut text, previous), triangle| {
            let part = mesh.parts[triangle[0] as usize];
            if previous != Some(part) {
                writeln!(text, "g {}", name_of(part)).expect("writing to a String");
            }
            let [a, b, c] = [triangle[0], triangle[1], triangle[2]].map(|i| i + 1);
            writeln!(text, "f {a}//{a} {b}//{b} {c}//{c}").expect("writing to a String");
            (text, Some(part))
        },
    );
    text
}

/// `text` with one `<prefix> x y z` line per vector appended.
fn vectors(text: String, prefix: &str, vectors: &[[f32; 3]]) -> String {
    vectors.iter().fold(text, |mut text, [x, y, z]| {
        writeln!(text, "{prefix} {x} {y} {z}").expect("writing to a String");
        text
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::sunflower::sunflower;
    use crate::mesh::tests::{SUNFLOWER, triangle};
    use crate::species::load;

    #[test]
    fn obj_of_one_triangle() {
        assert_eq!(
            to_obj(&triangle(Part::Leaf)),
            "# fractal-flora sampler\nv 0 0 0\nv 1 0 0\nv 0 1 0\nvn 0 0 1\nvn 0 0 1\nvn 0 0 1\ng leaf\nf 1//1 2//2 3//3\n"
        );
    }

    #[test]
    fn a_group_line_only_where_the_part_changes() {
        let mesh = Mesh::concat([
            triangle(Part::Stem),
            triangle(Part::Stem),
            triangle(Part::Leaf),
        ]);
        let obj = to_obj(&mesh);
        let faces: Vec<&str> = obj
            .lines()
            .filter(|line| line.starts_with('g') || line.starts_with('f'))
            .collect();
        assert_eq!(
            faces,
            [
                "g stem",
                "f 1//1 2//2 3//3",
                "f 4//4 5//5 6//6",
                "g leaf",
                "f 7//7 8//8 9//9"
            ]
        );
    }

    #[test]
    fn the_empty_mesh_is_the_header_alone() {
        assert_eq!(to_obj(&Mesh::default()), "# fractal-flora sampler\n");
    }

    #[test]
    fn sunflower_obj_snapshot() {
        insta::assert_snapshot!(to_obj(&sunflower(&load(SUNFLOWER).unwrap())));
    }
}
