//! The sunflower: a species drawn before any growth exists, as one stem, a head and its leaves.

use super::shapes::{ball, hexa_leaf, tube};
use super::{Mesh, Part};
use crate::species::Resolved;
use crate::species::kinds::Phyllo;
use std::f32::consts::PI;

/// The head's radius per unit of stem radius.
const HEAD_RADIUS_PER_BASE_R: f32 = 4.0;
/// The lowest leaf's band starts here, as a share of the stem's height.
const LEAF_LOW: f32 = 0.15;
/// The highest leaf's band ends here, as a share of the stem's height.
const LEAF_HIGH: f32 = 0.75;
/// The golden angle, 360° / φ², in degrees.
const GOLDEN_DEGREES: f32 = 137.507_76;

/// How far round the stem each leaf turns, leaf after leaf.
///
/// - `phyllo`: planar alternates sides; golden turns by the golden angle; decussate places
///   opposite pairs, each pair a quarter turn from the last.
///
/// Returns the azimuth of leaf 0, 1, 2, … in radians, without end.
pub fn azimuths(phyllo: Phyllo) -> impl Iterator<Item = f32> {
    let turn: fn(u32) -> f32 = match phyllo {
        Phyllo::Planar => |leaf| leaf as f32 * PI,
        Phyllo::Decussate => |leaf| (leaf / 2) as f32 * (PI / 2.0) + (leaf % 2) as f32 * PI,
        // shortcut: random needs the seeded streams; golden until they exist.
        Phyllo::Golden | Phyllo::Random => |leaf| (leaf as f32 * GOLDEN_DEGREES).to_radians(),
    };
    (0..).map(turn)
}

/// The sunflower of a species: the stem from `form.trunkLen` and `form.baseR`, a head on top,
/// and `foliage.perTip` leaves of `foliage.size` up the stem, tilted out by `form.angle` and
/// turned by `form.phyllo`.
///
/// - `resolved`: the species; without leaf foliage there are no leaves.
///
/// Returns the stem (`Part::Stem`), the head (`Part::Head`) and the leaves (`Part::Leaf`) as one mesh.
pub fn sunflower(resolved: &Resolved) -> Mesh {
    let form = &resolved.form;
    let (height, radius) = (form.trunk_len as f32, form.base_r as f32);
    let tilt = (form.angle as f32).to_radians();
    let (count, size) = resolved
        .foliage
        .leaves()
        .map_or((0, 0.0), |leaves| (leaves.per_tip, leaves.size as f32));
    let leaves = azimuths(form.phyllo).zip(0..count).map(|(azimuth, leaf)| {
        let share = LEAF_LOW + (LEAF_HIGH - LEAF_LOW) * (leaf as f32 + 0.5) / count as f32;
        let (sin, cos) = azimuth.sin_cos();
        hexa_leaf(
            [radius * cos, height * share, radius * sin],
            [tilt.sin() * cos, tilt.cos(), tilt.sin() * sin],
            [-sin, 0.0, cos],
            size,
        )
        .as_part(Part::Leaf)
    });
    Mesh::concat(
        [
            tube(radius, height).as_part(Part::Stem),
            ball([0.0, height, 0.0], radius * HEAD_RADIUS_PER_BASE_R).as_part(Part::Head),
        ]
        .into_iter()
        .chain(leaves),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::tests::assert_well_formed;
    use crate::species::load;

    const SUNFLOWER: &str = include_str!("../../../../examples/sunflower.json");
    /// Azimuths agree within this, in radians.
    const ANGLE_TOLERANCE: f32 = 1e-5;

    fn first(phyllo: Phyllo, n: usize) -> Vec<f32> {
        azimuths(phyllo).take(n).collect()
    }

    fn assert_close(got: &[f32], want: &[f32]) {
        assert_eq!(got.len(), want.len());
        got.iter()
            .zip(want)
            .for_each(|(g, w)| assert!((g - w).abs() < ANGLE_TOLERANCE, "{got:?} vs {want:?}"));
    }

    #[test]
    fn decussate_turns_0_180_90_270() {
        assert_close(
            &first(Phyllo::Decussate, 4),
            &[0.0, PI, PI / 2.0, 3.0 * PI / 2.0],
        );
    }

    #[test]
    fn planar_alternates_and_golden_turns_by_the_golden_angle() {
        assert_close(&first(Phyllo::Planar, 3), &[0.0, PI, 2.0 * PI]);
        assert_close(
            &first(Phyllo::Golden, 2),
            &[0.0, 137.507_76_f32.to_radians()],
        );
        assert_eq!(first(Phyllo::Random, 3), first(Phyllo::Golden, 3));
    }

    /// The vertices of a stem and a head alone.
    fn stem_and_head() -> usize {
        tube(1.0, 1.0).positions.len() + ball([0.0; 3], 1.0).positions.len()
    }

    #[test]
    fn sunflower_is_stem_head_and_eight_leaves() {
        let mesh = sunflower(&load(SUNFLOWER).unwrap());
        assert_well_formed(&mesh);
        let leaf = hexa_leaf([0.0; 3], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 1.0);
        assert_eq!(
            mesh.positions.len(),
            stem_and_head() + 8 * leaf.positions.len()
        );
        let top = mesh.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!((top - (40.0 + 4.8)).abs() < 1e-4, "{top}");
        let count = |part| mesh.parts.iter().filter(|&&p| p == part).count();
        assert_eq!(
            [Part::Stem, Part::Head, Part::Leaf].map(count),
            [12, 20, 8 * 14]
        );
    }

    #[test]
    fn no_leaves_is_still_a_sunflower() {
        let base = r#""class": "herb", "form": {"trunkLen": 40, "baseR": 1.2}"#;
        [
            r#"{"kind": "none"}"#,
            r#"{"kind": "needles"}"#,
            r#"{"perTip": 0}"#,
        ]
        .iter()
        .for_each(|foliage| {
            let species = format!("{{{base}, \"foliage\": {foliage}}}");
            let mesh = sunflower(&load(&species).unwrap());
            assert_well_formed(&mesh);
            assert_eq!(mesh.positions.len(), stem_and_head(), "{foliage}");
        });
    }

    #[test]
    fn leaves_start_on_the_stem_and_tilt_by_the_angle() {
        let species = r#"{"class": "herb", "form": {"trunkLen": 10, "baseR": 1, "angle": 90, "phyllo": "planar"}, "foliage": {"perTip": 2, "size": 2}}"#;
        let mesh = sunflower(&load(species).unwrap());
        let leaf_vertices: Vec<[f32; 3]> = mesh
            .positions
            .iter()
            .zip(&mesh.parts)
            .filter(|&(_, &part)| part == Part::Leaf)
            .map(|(&p, _)| p)
            .collect();
        // a 90° tilt lays each leaf flat: every leaf vertex is at its base's height
        let heights: Vec<f32> = leaf_vertices.iter().map(|p| p[1]).collect();
        assert!(heights[..14].iter().all(|&y| (y - heights[0]).abs() < 1e-5));
        // planar: the first leaf points along +X from x = 1 to x = 3, the second along −X
        let reach = |leaf: &[[f32; 3]]| leaf.iter().map(|p| p[0]).fold(f32::MIN, f32::max);
        assert!((reach(&leaf_vertices[..14]) - 3.0).abs() < 1e-5);
        assert!(leaf_vertices[14..].iter().all(|p| p[0] <= -1.0 + 1e-5));
    }
}
