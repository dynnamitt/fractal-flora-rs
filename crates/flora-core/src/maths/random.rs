//! Seeded randomness: the same seed gives the same numbers, on every machine. All of it is
//! wrapping `u32` maths, so overflow is part of the recipe rather than a mistake.

/// What mulberry32 adds to its state before each draw: an odd step, so the state visits every
/// `u32` before it repeats.
const MULBERRY_STEP: u32 = 0x6d2b_79f5;
/// 2³²: a `u32` over this lies in `[0, 1)`, exactly.
const TWO_TO_THE_32: f64 = 4_294_967_296.0;
/// [`hash_pair`]'s multiplier for its first input: the prime just below 2³² over the golden ratio
/// (Knuth's multiplicative hash).
const FIRST_MULTIPLIER: u32 = 0x9e37_79b1;
/// [`hash_pair`]'s offset for its second input, so a second input of 0 still stirs the bits.
const SECOND_OFFSET: u32 = 0x632b_e5ab;
/// [`hash_pair`]'s multiplier for its second input.
const SECOND_MULTIPLIER: u32 = 0x85eb_ca77;
/// [`hash_pair`]'s finish: multiply, then fold the high bits down by the shift, once per row.
const FINISH: [(u32, u32); 2] = [(0x7feb_352d, 15), (0x846c_a68b, 16)];

/// mulberry32: a tiny random stream with a 32-bit state. Each draw is a `f64` in `[0, 1)`, and
/// the stream never ends, so take what you need: `Mulberry32::new(7).take(3)`.
#[derive(Clone, Debug)]
pub struct Mulberry32 {
    /// Steps by [`MULBERRY_STEP`] before each draw.
    state: u32,
}

impl Mulberry32 {
    /// The stream that `seed` starts.
    pub const fn new(seed: u32) -> Mulberry32 {
        Mulberry32 { state: seed }
    }

    /// The next draw, in `[0, 1)`: `next`, for a stream that never ends.
    pub fn draw(&mut self) -> f64 {
        self.next().expect("a stream never ends")
    }
}

impl Iterator for Mulberry32 {
    type Item = f64;

    /// The next draw: step the state, scramble a copy of it, and scale that to `[0, 1)`.
    fn next(&mut self) -> Option<f64> {
        self.state = self.state.wrapping_add(MULBERRY_STEP);
        Some(f64::from(scramble(self.state)) / TWO_TO_THE_32)
    }

    /// Never ends.
    fn size_hint(&self) -> (usize, Option<usize>) {
        (usize::MAX, None)
    }
}

/// mulberry32's output function: xor-shifts and multiplies that spread every bit of `state`
/// over the whole result.
fn scramble(state: u32) -> u32 {
    let mixed = (state ^ (state >> 15)).wrapping_mul(1 | state);
    let mixed = mixed.wrapping_add((mixed ^ (mixed >> 7)).wrapping_mul(61 | mixed)) ^ mixed;
    mixed ^ (mixed >> 14)
}

/// A draw from a bell curve, near enough: three even draws summed, centred and stretched.
///
/// - `draws`: an endless stream of even draws in `[0, 1)`; three are taken.
///
/// Returns a number around 0 with a standard deviation of 1, never past ±3.
pub fn near_gaussian(draws: &mut impl Iterator<Item = f64>) -> f64 {
    (draws.take(3).sum::<f64>() - 1.5) * 2.0
}

/// Two `u32`s hashed into one, order mattering: how a parent's key and a child's number make the
/// child's key.
///
/// - `a`, `b`: the inputs; any values.
///
/// Returns the hash; a change to either input changes about half its bits.
pub fn hash_pair(a: u32, b: u32) -> u32 {
    let joined = a.wrapping_mul(FIRST_MULTIPLIER)
        ^ b.wrapping_add(SECOND_OFFSET)
            .wrapping_mul(SECOND_MULTIPLIER);
    FINISH
        .iter()
        .fold(joined ^ (joined >> 16), |hash, &(multiplier, shift)| {
            let hash = hash.wrapping_mul(multiplier);
            hash ^ (hash >> shift)
        })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The first `count` draws of `stream`, as the `u32`s they were made from.
    pub(crate) fn as_u32s(stream: Mulberry32, count: usize) -> Vec<u32> {
        stream
            .take(count)
            .map(|draw| (draw * TWO_TO_THE_32) as u32)
            .collect()
    }

    #[test]
    fn near_gaussian_centres_on_zero_with_a_deviation_of_one() {
        const COUNT: usize = 10_000;
        let mut draws = Mulberry32::new(7);
        let values: Vec<f64> = std::iter::repeat_with(|| near_gaussian(&mut draws))
            .take(COUNT)
            .collect();
        let mean = values.iter().sum::<f64>() / COUNT as f64;
        let variance = values.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / COUNT as f64;
        assert!(mean.abs() < 0.05, "{mean}");
        assert!((variance.sqrt() - 1.0).abs() < 0.05, "{variance}");
    }

    #[test]
    fn near_gaussian_takes_three_draws() {
        let mut draws = Mulberry32::new(7);
        near_gaussian(&mut draws);
        assert!(draws.take(5).eq(Mulberry32::new(7).skip(3).take(5)));
    }

    /// The first five draws from `seed`, as `u32`s.
    fn first_five(seed: u32) -> Vec<u32> {
        as_u32s(Mulberry32::new(seed), 5)
    }

    #[test]
    fn mulberry32_gives_its_known_answers() {
        assert_eq!(
            first_five(0),
            [1144304738, 1416247, 958946056, 627933444, 2007157716]
        );
        assert_eq!(
            first_five(7),
            [50271532, 266108690, 4195786334, 3002305430, 2239590375]
        );
        assert_eq!(
            first_five(u32::MAX),
            [3850105811, 813802916, 3073704848, 4054706436, 3630262831]
        );
    }

    #[test]
    fn a_draw_is_exactly_its_u32_over_two_to_the_32() {
        assert_eq!(
            Mulberry32::new(0).next(),
            Some(1144304738.0 / TWO_TO_THE_32)
        );
    }

    #[test]
    fn every_draw_lies_in_zero_to_one() {
        (0..64).for_each(|seed| {
            Mulberry32::new(seed)
                .take(256)
                .for_each(|draw| assert!((0.0..1.0).contains(&draw), "{draw}"));
        });
    }

    #[test]
    fn the_same_seed_gives_the_same_stream() {
        assert!(
            Mulberry32::new(42)
                .take(100)
                .eq(Mulberry32::new(42).take(100))
        );
    }

    #[test]
    fn hash_pair_gives_its_known_answers() {
        assert_eq!(hash_pair(0, 0), 923832146);
        assert_eq!(hash_pair(7, 0x5eed), 2735883342);
        assert_eq!(hash_pair(u32::MAX, u32::MAX), 3552306438);
    }

    #[test]
    fn hash_pair_cares_about_order() {
        assert_ne!(hash_pair(1, 2), hash_pair(2, 1));
    }
}
