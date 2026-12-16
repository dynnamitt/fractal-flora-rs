//! The sunflower: a species drawn before any growth exists, as one stem, a head and its leaves.

use super::shapes::{ball, hexa_leaf, tube};
use super::{Mesh, Part};
use crate::species::Resolved;
use crate::species::kinds::Phyllo;
use std::f32::consts::PI;

/// The head's radius per unit of stem radius.
const HEAD_RADIUS_PER_STEM_RADIUS: f32 = 4.0;
/// The lowest leaf's band starts here, as a share of the stem's height.
const LEAF_LOW: f32 = 0.15;
/// The highest leaf's band ends here, as a share of the stem's height.
const LEAF_HIGH: f32 = 0.75;
/// Each leaf sits in the middle of its share of the leaf band.
const LEAF_IN_SLOT: f32 = 0.5;
/// The golden angle, 360° / φ² = 137.50776°, in radians.
const GOLDEN_ANGLE: f32 = 2.399_963_2;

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
        Phyllo::Golden | Phyllo::Random => |leaf| leaf as f32 * GOLDEN_ANGLE,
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
    let (tilt_sin, tilt_cos) = (form.angle as f32).to_radians().sin_cos();
    let (count, size) = resolved
        .foliage
        .leaves()
        .map_or((0, 0.0), |leaves| (leaves.per_tip, leaves.size as f32));
    let leaves = azimuths(form.phyllo).zip(0..count).map(|(azimuth, leaf)| {
        let height_share =
            LEAF_LOW + (LEAF_HIGH - LEAF_LOW) * (leaf as f32 + LEAF_IN_SLOT) / count as f32;
        let (sin, cos) = azimuth.sin_cos();
        hexa_leaf(
            [radius * cos, height * height_share, radius * sin],
            [tilt_sin * cos, tilt_cos, tilt_sin * sin],
            [-sin, 0.0, cos],
            size,
            Part::Leaf,
        )
    });
    Mesh::concat(
        [
            tube(radius, height, Part::Stem),
            ball(
                [0.0, height, 0.0],
                radius * HEAD_RADIUS_PER_STEM_RADIUS,
                Part::Head,
            ),
        ]
        .into_iter()
        .chain(leaves),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::tests::{SUNFLOWER, TOLERANCE, assert_close, assert_well_formed};
    use crate::species::load;

    fn first(phyllo: Phyllo, n: usize) -> Vec<f32> {
        azimuths(phyllo).take(n).collect()
    }

    fn assert_all_close(got: &[f32], want: &[f32]) {
        assert_eq!(got.len(), want.len());
        got.iter().zip(want).for_each(|(&g, &w)| assert_close(g, w));
    }

    #[test]
    fn decussate_turns_0_180_90_270() {
        assert_all_close(
            &first(Phyllo::Decussate, 4),
            &[0.0, PI, PI / 2.0, 3.0 * PI / 2.0],
        );
    }

    #[test]
    fn planar_alternates_and_golden_turns_by_the_golden_angle() {
        assert_all_close(&first(Phyllo::Planar, 3), &[0.0, PI, 2.0 * PI]);
        assert_all_close(
            &first(Phyllo::Golden, 2),
            &[0.0, 137.507_76_f32.to_radians()],
        );
        assert_eq!(first(Phyllo::Random, 3), first(Phyllo::Golden, 3));
    }

    /// The vertices of a stem and a head alone.
    fn stem_and_head() -> usize {
        tube(1.0, 1.0, Part::Stem).positions.len() + ball([0.0; 3], 1.0, Part::Head).positions.len()
    }

    #[test]
    fn sunflower_is_stem_head_and_eight_leaves() {
        let mesh = sunflower(&load(SUNFLOWER).unwrap());
        assert_well_formed(&mesh);
        let leaf = hexa_leaf([0.0; 3], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 1.0, Part::Leaf);
        assert_eq!(
            mesh.positions.len(),
            stem_and_head() + 8 * leaf.positions.len()
        );
        let top = mesh.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        // the head's top: trunkLen 40 plus 4 × baseR 1.2; f32 at 45 is coarser than TOLERANCE
        assert!((top - (40.0 + 4.8)).abs() < 10.0 * TOLERANCE, "{top}");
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
        heights[..14]
            .iter()
            .for_each(|&y| assert_close(y, heights[0]));
        // planar: the first leaf points along +X from x = 1 to x = 3, the second along −X
        let reach = |leaf: &[[f32; 3]]| leaf.iter().map(|p| p[0]).fold(f32::MIN, f32::max);
        assert_close(reach(&leaf_vertices[..14]), 3.0);
        assert!(leaf_vertices[14..].iter().all(|p| p[0] <= -1.0 + TOLERANCE));
    }
}
