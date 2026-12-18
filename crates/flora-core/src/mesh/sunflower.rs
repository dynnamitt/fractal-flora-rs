//! The sunflower: a species drawn before any growth exists, as one stem and its head.

use super::shapes::{ball, tube};
use super::{Mesh, Part};
use crate::maths::vector::Vec3;
use crate::species::Resolved;

/// The head's radius per unit of stem radius.
const HEAD_RADIUS_PER_BASE_R: f64 = 4.0;
/// The head's radius is at most this share of the stem's height, so the stem's lower half shows.
const HEAD_RADIUS_MAX_PER_TRUNK_LEN: f64 = 0.5;

/// The sunflower of a species: a stem `form.trunkLen` tall and `form.baseR` wide, with a head on
/// top: a ball of radius `4 × baseR` that never reaches below half the stem.
///
/// - `resolved`: the species.
///
/// Returns the stem (`Part::Stem`) and the head (`Part::Head`) as one mesh.
pub fn sunflower(resolved: &Resolved) -> Mesh {
    let form = &resolved.form;
    let (height, radius) = (form.trunk_len, form.base_r);
    Mesh::concat([
        tube(radius, height, Part::Stem),
        ball(
            Vec3::new(0.0, height, 0.0),
            (radius * HEAD_RADIUS_PER_BASE_R).min(height * HEAD_RADIUS_MAX_PER_TRUNK_LEN),
            Part::Head,
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::tests::{SUNFLOWER, assert_close, assert_well_formed};
    use crate::species::load;

    #[test]
    fn sunflower_is_a_stem_and_a_head() {
        let mesh = sunflower(&load(SUNFLOWER).unwrap());
        assert_well_formed(&mesh);
        let count = |part| mesh.parts.iter().filter(|&&p| p == part).count();
        assert_eq!([Part::Stem, Part::Head].map(count), [12, 20]);
        // the stem: trunkLen 40 tall, baseR 1.2 wide
        mesh.positions
            .iter()
            .zip(&mesh.parts)
            .filter(|&(_, &part)| part == Part::Stem)
            .for_each(|(&[x, y, z], _)| {
                assert_close(Vec3::from([x, 0.0, z]).length(), 1.2);
                assert!(y == 0.0 || y == 40.0, "{y}");
            });
        // the head's top: trunkLen 40 plus 4 × baseR 1.2; f32 at 45 is coarser than TOLERANCE
        let top = mesh.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!((top - (40.0 + 4.8)).abs() < 1e-4, "{top}");
    }

    #[test]
    fn a_thick_short_stem_still_shows_below_its_head() {
        [(16, 4), (2, 8)].iter().for_each(|&(trunk_len, base_r)| {
            let species = format!(
                r#"{{"class": "herb", "form": {{"trunkLen": {trunk_len}, "baseR": {base_r}}}}}"#
            );
            let mesh = sunflower(&load(&species).unwrap());
            let lowest_head = mesh
                .positions
                .iter()
                .zip(&mesh.parts)
                .filter(|&(_, &part)| part == Part::Head)
                .map(|(p, _)| p[1])
                .fold(f32::MAX, f32::min);
            assert!(
                lowest_head >= trunk_len as f32 / 2.0 - 1e-4,
                "trunkLen {trunk_len}, baseR {base_r}: the head reaches down to {lowest_head}"
            );
        });
    }
}
