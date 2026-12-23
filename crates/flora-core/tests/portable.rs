//! `maths::portable` gives the same bits as when its snapshot was written, on every platform and
//! with every version of the maths library underneath.

use flora_core::maths::portable;
use flora_core::maths::random::Mulberry32;

/// Inputs per function.
const CASES: usize = 32;

/// A function under test: its name, the range each input is drawn from, and how to call it.
struct Function {
    name: &'static str,
    ranges: &'static [(f64, f64)],
    apply: fn(&[f64]) -> f64,
}

/// Every function in `portable`, with inputs from the ranges growth uses.
const FUNCTIONS: [Function; 6] = [
    Function {
        name: "sin",
        ranges: &[(-10.0, 10.0)],
        apply: |x| portable::sin(x[0]),
    },
    Function {
        name: "cos",
        ranges: &[(-10.0, 10.0)],
        apply: |x| portable::cos(x[0]),
    },
    Function {
        name: "acos",
        ranges: &[(-1.0, 1.0)],
        apply: |x| portable::acos(x[0]),
    },
    Function {
        name: "exp",
        ranges: &[(-10.0, 10.0)],
        apply: |x| portable::exp(x[0]),
    },
    Function {
        name: "pow",
        ranges: &[(0.0, 4.0), (-3.0, 3.0)],
        apply: |x| portable::pow(x[0], x[1]),
    },
    Function {
        name: "ln",
        ranges: &[(0.01, 1.0)],
        apply: |x| portable::ln(x[0]),
    },
];

/// The snapshot's lines: [`CASES`] calls of each function, its inputs drawn from a stream of its own.
fn lines() -> impl Iterator<Item = String> {
    FUNCTIONS.iter().zip(0..).flat_map(|(function, seed)| {
        let arity = function.ranges.len();
        let draws: Vec<f64> = Mulberry32::new(seed).take(CASES * arity).collect();
        (0..CASES).map(move |case| line(function, &draws[case * arity..][..arity]))
    })
}

/// The snapshot line of one call: the function, each input's bits, the output's bits, and the same
/// in decimal after a `#` for people.
///
/// - `function`: what is called.
/// - `draws`: one draw in `[0, 1)` per input, scaled into that input's range.
fn line(function: &Function, draws: &[f64]) -> String {
    let inputs: Vec<f64> = function
        .ranges
        .iter()
        .zip(draws)
        .map(|(&(low, high), draw)| low + (high - low) * draw)
        .collect();
    let output = (function.apply)(&inputs);
    let bits = inputs
        .iter()
        .chain([&output])
        .map(|value| format!("{:016x}", value.to_bits()))
        .collect::<Vec<_>>()
        .join(" ");
    let decimals = inputs
        .iter()
        .map(f64::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{} {bits} # {}({decimals}) = {output}",
        function.name, function.name
    )
}

#[test]
fn portable_maths_gives_the_bits_in_its_snapshot() {
    insta::assert_snapshot!("portable", lines().collect::<Vec<_>>().join("\n"));
}
