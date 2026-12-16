//! Wavefront OBJ: the mesh as text any 3D viewer opens.

use super::Mesh;
use crate::species::kinds::name_of;
use std::fmt::Write;

/// The first line of every file `to_obj` writes.
const HEADER: &str = "# fractal-flora sampler";
/// A guess at one line's length in bytes, to size the text once.
const LINE_BYTES: usize = 32;

/// The mesh as OBJ text: `v` lines, `vn` lines, then the faces, with a `g <part>` line wherever
/// the part changes. A face's part is its first vertex's; indices are 1-based, each vertex
/// using its own normal.
///
/// - `mesh`: the mesh.
///
/// Returns the text, ending in a newline.
pub fn to_obj(mesh: &Mesh) -> String {
    let faces = mesh.indices.chunks_exact(3);
    let face_part = |t: &[u32]| mesh.parts[t[0] as usize];
    let previous_parts = std::iter::once(None).chain(faces.clone().map(|t| Some(face_part(t))));
    let lines = 1 + mesh.positions.len() + mesh.normals.len() + 2 * mesh.triangle_count();
    let header = with_line(
        String::with_capacity(lines * LINE_BYTES),
        format_args!("{HEADER}"),
    );
    let coordinates = mesh
        .positions
        .iter()
        .map(|position| ("v", position))
        .chain(mesh.normals.iter().map(|normal| ("vn", normal)));
    let text = coordinates.fold(header, |text, (kind, [x, y, z])| {
        with_line(text, format_args!("{kind} {x} {y} {z}"))
    });
    previous_parts.zip(faces).fold(text, |text, (previous, t)| {
        let part = face_part(t);
        let text = match previous == Some(part) {
            true => text,
            false => with_line(text, format_args!("g {}", name_of(part))),
        };
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| i + 1);
        with_line(text, format_args!("f {a}//{a} {b}//{b} {c}//{c}"))
    })
}

/// `text` with `line` and a newline appended: the owned accumulator of `to_obj`'s folds.
fn with_line(mut text: String, line: std::fmt::Arguments) -> String {
    writeln!(text, "{line}").expect("writing to a String cannot fail");
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::Part;
    use crate::mesh::sunflower::sunflower;
    use crate::mesh::tests::{SUNFLOWER, triangle};
    use crate::species::load;

    #[test]
    fn obj_of_one_triangle() {
        assert_eq!(
            to_obj(&triangle(Part::Head)),
            "# fractal-flora sampler\nv 0 0 0\nv 1 0 0\nv 0 1 0\nvn 0 0 1\nvn 0 0 1\nvn 0 0 1\ng head\nf 1//1 2//2 3//3\n"
        );
    }

    #[test]
    fn a_group_line_only_where_the_part_changes() {
        let mesh = Mesh::concat([
            triangle(Part::Stem),
            triangle(Part::Stem),
            triangle(Part::Head),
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
                "g head",
                "f 7//7 8//8 9//9"
            ]
        );
    }

    #[test]
    fn the_empty_mesh_is_the_header_alone() {
        assert_eq!(to_obj(&Mesh::default()), format!("{HEADER}\n"));
    }

    #[test]
    fn sunflower_obj_snapshot() {
        let species = load(SUNFLOWER).unwrap();
        insta::assert_snapshot!(to_obj(&sunflower(&species)));
    }
}
