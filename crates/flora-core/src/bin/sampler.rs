//! `sampler`: reads one species file, prints it resolved, and says what is wrong with it.

use flora_core::species::classes::advise;
use flora_core::species::load;
use std::process::ExitCode;

/// Bad input: the messages go to stderr.
const EXIT_INVALID: u8 = 1;
/// Bad arguments: the usage line goes to stderr.
const EXIT_USAGE: u8 = 2;
const USAGE: &str = "usage: sampler <species.json>";

/// What a successful run prints: data on stdout, advice for people on stderr.
struct Sampled {
    out: String,
    err: String,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(Sampled { out, err }) => {
            print!("{out}");
            eprint!("{err}");
            ExitCode::SUCCESS
        }
        Err((code, message)) => {
            eprintln!("{message}");
            ExitCode::from(code)
        }
    }
}

fn run(args: &[String]) -> Result<Sampled, (u8, String)> {
    let [path] = args else {
        return Err((EXIT_USAGE, USAGE.to_owned()));
    };
    let json = std::fs::read_to_string(path)
        .map_err(|e| (EXIT_INVALID, format!("cannot read {path}: {e}.")))?;
    let resolved = load(&json).map_err(|e| (EXIT_INVALID, e.to_string()))?;
    let advice = advise(&resolved);
    let out =
        serde_json::to_string_pretty(&resolved).expect("a resolved species serializes") + "\n";
    let err = advice
        .warnings
        .iter()
        .map(|warning| format!("warning: {warning}\n"))
        .chain(
            advice
                .alien
                .iter()
                .map(|trait_| format!("alien: {trait_}\n")),
        )
        .collect();
    Ok(Sampled { out, err })
}
