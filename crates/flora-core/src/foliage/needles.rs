//! Needles: bundles (fascicles) that spiral round the youngest shoots at the golden angle.

use crate::growth::Node;
use crate::growth::fork::GOLDEN_ANGLE;
use crate::maths::frame::{Frame, Joint};
use crate::maths::portable;
use crate::maths::random::{Mulberry32, near_gaussian};
use crate::maths::vector::Vec3;
use crate::mesh::Part;
use crate::mesh::card::{Card, shade};
use crate::species::fields::Needles;
use std::f64::consts::TAU;

/// The share of a shoot, from its base, that stays bare.
const BARE_SHARE: f64 = 0.1;
/// How far this year's needles open, as a share of `foliage.spread`: they still hug the shoot.
const YOUNG_SPREAD: f64 = 0.55;
/// How much further needles open with every year past their second, as a share of the spread.
const SPREAD_PER_YEAR: f64 = 0.1;
/// How far a bundle's opening angle strays, as a share of it.
const SPREAD_NOISE: f64 = 0.12;
/// How far a bundle turns up toward the light, over its length, in its first year.
const LIFT: f64 = 0.22;
/// How much of [`LIFT`] goes with every year: old needles sag.
const LIFT_LOST_PER_YEAR: f64 = 0.08;
/// This year's needles haven't grown out: their length as a share of `foliage.len`.
const YOUNG_LENGTH: f64 = 0.7;
/// How much shorter needles get toward the tip of a shoot, this year's and older ones.
const TIP_SHORTENING: (f64, f64) = (0.4, 0.15);
/// How far a needle's length strays: a bell curve in its exponent.
const LENGTH_NOISE: f64 = 0.1;
/// The fewest years a species keeps its needles for the oldest to yellow before they drop.
const FEWEST_YEARS_TO_FADE: u32 = 3;
/// The share of the oldest year's bundles that has yellowed.
const FADING_SHARE: f64 = 0.18;
/// How far the needles of a bundle lean apart, over their length.
const SPLIT: f64 = 0.13;
/// How far each needle wanders on its own, over its length.
const WANDER: f64 = 0.04;
/// How wide a needle is, in centimetres.
const WIDTH: f64 = 0.07;

/// The buds at a tip: each one's length and width, as a share of the largest bud's.
const BUDS: [(f64, f64); 3] = [(1.0, 1.0), (0.65, 0.7), (0.65, 0.7)];
/// The largest bud's length, over `foliage.len`.
const BUD_LENGTH: f64 = 0.22;
/// The largest bud's width, in centimetres.
const BUD_WIDTH: f64 = 0.28;
/// How far a bud leans off its shoot's line, over its length.
const BUD_SWAY: f64 = 0.18;
/// How far every bud turns up, over its length.
const BUD_LIFT: f64 = 0.1;

/// What the needles of one bundle share.
struct Bundle {
    /// Where they grow from.
    base: Vec3,
    /// The way the bundle points, and where its first needle leans from there.
    aim: Frame,
    /// How far round the bundle its first needle lies, in radians.
    azimuth: f64,
    /// Their length, before each strays.
    length: f64,
    /// Whether they are old and about to drop.
    fading: bool,
}

/// The needles of a shoot.
///
/// - `node`: the shoot.
/// - `year`: its age in years.
/// - `needles`: the species' needle fields.
/// - `draws`: the shoot's foliage stream.
///
/// Returns every bundle's needles, from the base of the shoot to its tip.
pub(super) fn needles_on(
    node: &Node,
    year: u32,
    needles: &Needles,
    draws: &mut Mulberry32,
) -> Vec<Card> {
    let bundles = (node.length * needles.density).round().max(1.0) as u32;
    let start = draws.draw() * TAU;
    (0..bundles)
        .flat_map(|index| {
            let along = (f64::from(index) + 0.5) / f64::from(bundles);
            let share = BARE_SHARE + (1.0 - BARE_SHARE) * along;
            let azimuth = start + f64::from(index) * GOLDEN_ANGLE;
            let bundle = bundle_at(node.at(share), share, azimuth, year, needles, draws);
            fan(&bundle, year, needles.fascicle, draws)
        })
        .collect()
}

/// One bundle, before its needles fan out.
///
/// - `joint`: where it sits on the shoot.
/// - `share`: how far along the shoot that is, 0 at the base and 1 at the tip.
/// - `azimuth`: how far round the shoot, in radians.
/// - `year`, `needles`, `draws`: as in [`needles_on`].
fn bundle_at(
    joint: Joint,
    share: f64,
    azimuth: f64,
    year: u32,
    needles: &Needles,
    draws: &mut Mulberry32,
) -> Bundle {
    let tangent = joint.frame.tangent;
    let around = Frame::along(tangent, Frame::UPRIGHT.tangent);
    let out = around.normal * portable::cos(azimuth) + around.binormal() * portable::sin(azimuth);
    let age = f64::from(year);
    let (young_shortening, old_shortening) = TIP_SHORTENING;
    let toward_tip = share * share;
    let (opening, length) = match year {
        0 => (
            YOUNG_SPREAD,
            YOUNG_LENGTH * (1.0 - young_shortening * toward_tip),
        ),
        _ => (
            1.0 + SPREAD_PER_YEAR * (age - 1.0),
            1.0 - old_shortening * toward_tip,
        ),
    };
    let angle =
        (needles.spread * opening).to_radians() * (1.0 + near_gaussian(draws) * SPREAD_NOISE);
    let lift = Vec3::new(0.0, LIFT - LIFT_LOST_PER_YEAR * age, 0.0);
    let direction = tangent * portable::cos(angle) + out * portable::sin(angle) + lift;
    // The last year a species keeps its needles; only then is there a draw to take.
    let oldest = year + 1 == needles.years && needles.years >= FEWEST_YEARS_TO_FADE;
    Bundle {
        base: joint.position,
        aim: Frame::along(direction.normalized().unwrap_or(tangent), tangent),
        azimuth,
        length: needles.len * length,
        fading: oldest && draws.draw() < FADING_SHARE,
    }
}

/// The needles of a bundle, spread evenly round the way it points.
///
/// - `bundle`: the bundle.
/// - `year`: its age in years.
/// - `count`: how many needles it has; a single one doesn't lean.
/// - `draws`: the shoot's foliage stream.
fn fan(bundle: &Bundle, year: u32, count: u32, draws: &mut Mulberry32) -> Vec<Card> {
    let Frame { tangent, normal } = bundle.aim;
    let split = match count {
        1 => 0.0,
        _ => SPLIT,
    };
    (0..count)
        .map(|index| {
            let phase = f64::from(index) / f64::from(count) * TAU + bundle.azimuth;
            let across = portable::cos(phase) * split + near_gaussian(draws) * WANDER;
            let aside = portable::sin(phase) * split + near_gaussian(draws) * WANDER;
            let leaning = tangent + normal * across + bundle.aim.binormal() * aside;
            let direction = leaning.normalized().unwrap_or(tangent);
            let length = bundle.length * portable::exp(near_gaussian(draws) * LENGTH_NOISE);
            let tip = bundle.base + direction * length;
            Card {
                // The hard range of `foliage.years` ends at 5.
                year: year as u8,
                shade: shade(draws.draw()),
                fading: bundle.fading,
                ..Card::between(bundle.base, tip, WIDTH, Part::Needle)
            }
        })
        .collect()
}

/// The buds at a needle shoot's tip, the middle one largest.
///
/// - `node`: the shoot.
/// - `needles`: the species' needle fields.
/// - `draws`: the shoot's foliage stream.
///
/// Returns one card per row of [`BUDS`].
pub(super) fn buds_on(node: &Node, needles: &Needles, draws: &mut Mulberry32) -> Vec<Card> {
    let Joint { position, frame } = node.end();
    BUDS.iter()
        .map(|&(length, width)| {
            let sway = Vec3::new(
                near_gaussian(draws) * BUD_SWAY,
                BUD_LIFT,
                near_gaussian(draws) * BUD_SWAY,
            );
            let direction = (frame.tangent + sway).normalized().unwrap_or(frame.tangent);
            let tip = position + direction * (needles.len * BUD_LENGTH * length);
            Card::between(position, tip, BUD_WIDTH * width, Part::Bud)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth::tests::still_tree_of;
    use crate::maths::portable;
    use crate::maths::streams::Stream;
    use crate::maths::vector::Vec3;
    use crate::mesh::Part;

    /// The needles of a straight, upright shoot without forces on it.
    fn on_a_shoot(length: f64, year: u32, needles: &Needles) -> Vec<Card> {
        let tree = still_tree_of(&format!(
            r#""form":{{"depth":1,"trunkLen":{length}}},"world":{{"gravity":0,"light":0}}"#
        ));
        let shoot = &tree.nodes[0];
        needles_on(shoot, year, needles, &mut shoot.key.stream(Stream::Foliage))
    }

    const FOUR_PER_CM: Needles = Needles {
        years: 3,
        fascicle: 5,
        len: 2.0,
        density: 4.0,
        spread: 50.0,
        buds: true,
    };

    #[test]
    fn a_shoot_has_its_length_times_density_bundles() {
        let cards = on_a_shoot(9.0, 0, &FOUR_PER_CM);
        assert_eq!(cards.len(), 36 * 5);
        assert!(cards.iter().all(|card| card.part == Part::Needle));
    }

    #[test]
    fn a_very_short_shoot_still_has_one_bundle() {
        let sparse = Needles {
            density: 0.1,
            ..FOUR_PER_CM
        };
        assert_eq!(on_a_shoot(2.0, 0, &sparse).len(), 5);
    }

    #[test]
    fn a_bundle_shares_one_base_on_the_outer_nine_tenths_of_the_axis() {
        let cards = on_a_shoot(9.0, 1, &FOUR_PER_CM);
        let heights: Vec<f32> = cards
            .chunks_exact(5)
            .map(|bundle| {
                let base = bundle[0].base;
                assert!(bundle.iter().all(|card| card.base == base));
                assert!(base[0].abs() < 1e-6 && base[2].abs() < 1e-6, "{base:?}");
                base[1]
            })
            .collect();
        assert_eq!(heights.len(), 36);
        assert!(heights.is_sorted());
        // 10% of 9 cm, and half of one of the 36 even steps.
        assert!((heights[0] - 1.0125).abs() < 1e-5, "{heights:?}");
        assert!((heights[35] - 8.8875).abs() < 1e-5, "{heights:?}");
    }

    #[test]
    fn each_bundle_turns_the_golden_angle_on() {
        let single = Needles {
            fascicle: 1,
            ..FOUR_PER_CM
        };
        let outward: Vec<Vec3> = on_a_shoot(9.0, 1, &single)
            .iter()
            .map(|card| {
                let out = Vec3::from(card.tip) - Vec3::from(card.base);
                let level = Vec3::new(out.x, 0.0, out.z);
                level.normalized().unwrap()
            })
            .collect();
        assert_eq!(outward.len(), 36);
        outward.windows(2).for_each(|pair| {
            let turn = portable::acos(pair[0].dot(pair[1])).to_degrees();
            // Every needle wanders a little on its own.
            assert!((turn - 137.5).abs() < 25.0, "{turn}");
        });
    }

    #[test]
    fn needles_open_out_after_their_first_year() {
        let rise = |year| -> f64 {
            let cards = on_a_shoot(9.0, year, &FOUR_PER_CM);
            let rises = cards.iter().map(|card| {
                let out = Vec3::from(card.tip) - Vec3::from(card.base);
                out.y / out.length()
            });
            rises.sum::<f64>() / cards.len() as f64
        };
        assert!(rise(0) > rise(1) && rise(1) > rise(2));
    }

    #[test]
    fn only_the_oldest_of_three_years_or_more_fades() {
        let fading = |year, years| {
            let needles = Needles {
                years,
                ..FOUR_PER_CM
            };
            let cards = on_a_shoot(9.0, year, &needles);
            cards.iter().filter(|card| card.fading).count()
        };
        assert_eq!([fading(0, 3), fading(1, 3), fading(1, 2)], [0, 0, 0]);
        let oldest = fading(2, 3);
        // Whole bundles yellow, about one in six.
        assert!(oldest % 5 == 0 && (5..=75).contains(&oldest), "{oldest}");
    }

    #[test]
    fn a_tip_has_three_buds_the_first_largest() {
        let tree = still_tree_of(r#""form":{"depth":1}"#);
        let shoot = &tree.nodes[1];
        let mut draws = shoot.key.stream(Stream::Foliage);
        let buds = buds_on(shoot, &FOUR_PER_CM, &mut draws);
        let sizes: Vec<(f64, f32)> = buds
            .iter()
            .map(|bud| {
                assert_eq!((bud.part, bud.year, bud.fading), (Part::Bud, 0, false));
                assert_eq!(bud.base, shoot.end().position.to_f32());
                let axis = Vec3::from(bud.tip) - Vec3::from(bud.base);
                assert!(axis.dot(shoot.end().frame.tangent) > 0.0, "{axis:?}");
                (axis.length(), bud.width)
            })
            .collect();
        // 0.22 of the needles' 2 cm, and 0.65 of that for the two beside it.
        let want = [(0.44, 0.28), (0.286, 0.196), (0.286, 0.196)];
        assert_eq!(sizes.len(), want.len());
        sizes.iter().zip(want).for_each(|(got, want)| {
            assert!((got.0 - want.0).abs() < 1e-5, "{got:?}");
            assert!((got.1 - want.1).abs() < 1e-6, "{got:?}");
        });
    }

    #[test]
    fn needles_carry_their_year_and_a_shade_of_their_own() {
        let cards = on_a_shoot(9.0, 2, &FOUR_PER_CM);
        assert!(cards.iter().all(|card| card.year == 2));
        let (low, high) = cards.iter().fold((u8::MAX, u8::MIN), |(low, high), card| {
            (low.min(card.shade), high.max(card.shade))
        });
        assert!(low < 32 && high > 224, "{low} to {high}");
    }
}
