//! `maths::portable` gives the same bits as when `tests/fixtures/portable.txt` was written, on
//! every platform and with every version of the maths library underneath.

use flora_core::maths::portable;
use flora_core::maths::random::Mulberry32;
use std::path::Path;

/// Set this to rewrite the fixture instead of checking it.
const BLESS: &str = "FLORA_BLESS";
/// Inputs per function.
const CASES: usize = 32;

/// A function under test: its name, the range each input is drawn from, and how to call it.
struct Function {
    name: &'static str,
    ranges: &'static [(f64, f64)],
    apply: fn(&[f64]) -> f64,
}

/// Every function in `portable`, with inputs from the ranges growth uses.
const FUNCTIONS: [Function; 5] = [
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
];

/// The fixture's lines: [`CASES`] calls of each function, its inputs drawn from a stream of its own.
fn lines() -> impl Iterator<Item = String> {
    FUNCTIONS.iter().zip(0..).flat_map(|(function, seed)| {
        let arity = function.ranges.len();
        let draws: Vec<f64> = Mulberry32::new(seed).take(CASES * arity).collect();
        draws
            .chunks_exact(arity)
            .map(|chunk| line(function, chunk))
            .collect::<Vec<_>>()
    })
}

/// The fixture line of one call: the function, each input's bits, the output's bits, and the same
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
fn portable_maths_gives_the_bits_in_the_fixture() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/portable.txt");
    let written: String = lines().map(|line| line + "\n").collect();
    match std::env::var_os(BLESS) {
        Some(_) => std::fs::write(&path, &written)
            .unwrap_or_else(|error| panic!("{} can't be written: {error}", path.display())),
        None => {
            let committed = std::fs::read_to_string(&path).unwrap_or_default();
            let different: Vec<String> = written
                .lines()
                .zip(committed.lines().map(Some).chain(std::iter::repeat(None)))
                .filter(|&(now, then)| Some(now) != then)
                .map(|(now, then)| format!("now  {now}\nthen {}", then.unwrap_or("(missing)")))
                .collect();
            assert!(
                different.is_empty() && written.lines().count() == committed.lines().count(),
                "{} differs from what portable gives now:\n{}\nIf the change is deliberate, run `{BLESS}=1 cargo test -p flora-core --test portable` and review the diff",
                path.display(),
                different.join("\n")
            );
        }
    }
}
