//! Wavefront OBJ: the mesh as text any 3D viewer opens.

use super::{Mesh, Part};
use crate::species::kinds::name_of;

/// The first line of every file `to_obj` writes.
const HEADER: &str = "# fractal-flora sampler";

/// The mesh as OBJ text: `v` lines, `vn` lines, then the faces, with a `g <part>` line wherever
/// the part changes. A face's part is its first vertex's; indices are 1-based, each vertex
/// using its own normal.
///
/// - `mesh`: the mesh.
///
/// Returns the text, ending in a newline.
pub fn to_obj(mesh: &Mesh) -> String {
    let vertices = mesh
        .positions
        .iter()
        .map(|[x, y, z]| format!("v {x} {y} {z}\n"));
    let normals = mesh
        .normals
        .iter()
        .map(|[x, y, z]| format!("vn {x} {y} {z}\n"));
    let faces = mesh.indices.chunks_exact(3);
    let parts: Vec<Part> = faces.clone().map(|t| mesh.parts[t[0] as usize]).collect();
    let groups = std::iter::once(None)
        .chain(parts.iter().map(Some))
        .zip(&parts)
        .map(|(previous, part)| match previous == Some(part) {
            true => String::new(),
            false => format!("g {}\n", name_of(*part)),
        });
    let faces = groups.zip(faces).map(|(group, t)| {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| i + 1);
        format!("{group}f {a}//{a} {b}//{b} {c}//{c}\n")
    });
    std::iter::once(format!("{HEADER}\n"))
        .chain(vertices)
        .chain(normals)
        .chain(faces)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::sunflower::sunflower;
    use crate::species::load;

    fn triangle(part: Part) -> Mesh {
        Mesh {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            parts: vec![part; 3],
            indices: vec![0, 1, 2],
        }
    }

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
        let groups: Vec<&str> = obj
            .lines()
            .filter(|line| line.starts_with('g') || line.starts_with('f'))
            .collect();
        assert_eq!(
            groups,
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
        let species = load(include_str!("../../../../examples/sunflower.json")).unwrap();
        insta::assert_snapshot!(to_obj(&sunflower(&species)));
    }
}
