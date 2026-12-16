//! The sunflower: a species drawn before any growth exists, as one stem and its head.

use super::shapes::{ball, tube};
use super::{Mesh, Part};
use crate::species::Resolved;

/// The head's radius per unit of stem radius.
const HEAD_RADIUS_PER_BASE_R: f32 = 4.0;

/// The sunflower of a species: a stem `form.trunkLen` tall and `form.baseR` wide, with a head on
/// top.
///
/// - `resolved`: the species.
///
/// Returns the stem (`Part::Stem`) and the head (`Part::Head`) as one mesh.
pub fn sunflower(resolved: &Resolved) -> Mesh {
    let form = &resolved.form;
    let (height, radius) = (form.trunk_len as f32, form.base_r as f32);
    Mesh::concat([
        tube(radius, height).as_part(Part::Stem),
        ball([0.0, height, 0.0], radius * HEAD_RADIUS_PER_BASE_R).as_part(Part::Head),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::tests::assert_well_formed;
    use crate::species::load;

    const SUNFLOWER: &str = include_str!("../../../../examples/sunflower.json");

    #[test]
    fn sunflower_is_a_stem_and_a_head() {
        let mesh = sunflower(&load(SUNFLOWER).unwrap());
        assert_well_formed(&mesh);
        let count = |part| mesh.parts.iter().filter(|&&p| p == part).count();
        assert_eq!([Part::Stem, Part::Head].map(count), [12, 20]);
        let top = mesh.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        // the head's top: trunkLen 40 plus 4 × baseR 1.2
        assert!((top - (40.0 + 4.8)).abs() < 1e-4, "{top}");
    }

    #[test]
    fn the_stem_is_trunk_len_tall_and_base_r_wide() {
        let mesh = sunflower(&load(SUNFLOWER).unwrap());
        let stem: Vec<[f32; 3]> = mesh
            .positions
            .iter()
            .zip(&mesh.parts)
            .filter(|&(_, &part)| part == Part::Stem)
            .map(|(&position, _)| position)
            .collect();
        assert_eq!(stem.len(), 12);
        stem.iter().for_each(|&[x, y, z]| {
            assert!(((x * x + z * z).sqrt() - 1.2).abs() < 1e-5, "{x} {z}");
            assert!(y == 0.0 || y == 40.0, "{y}");
        });
    }
}
