//! `flora`: the version, and the list of tools built so far.

use flora_core::cli::{EXIT_OK, EXIT_USAGE, TOOLS};
use std::process::ExitCode;

const USAGE: &str = "usage: flora [--help | --version]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] | ["-h" | "--help"] => {
            TOOLS.iter().for_each(|(name, purpose)| println!("{name:<14}{purpose}"));
            ExitCode::from(EXIT_OK)
        }
        ["-V" | "--version"] => {
            println!("flora {}", env!("CARGO_PKG_VERSION"));
            ExitCode::from(EXIT_OK)
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(EXIT_USAGE)
        }
    }
}
