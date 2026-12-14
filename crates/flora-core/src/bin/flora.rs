//! `flora`: the version, and the list of tools built so far.

use flora_core::cli::{EXIT_USAGE, TOOLS, finish};
use std::process::ExitCode;

const USAGE: &str = "usage: flora [--help | --version]";
const NAME_WIDTH: usize = 14;

fn main() -> ExitCode {
    finish(run(std::env::args().skip(1).collect()))
}

fn run(args: Vec<String>) -> Result<String, (u8, String)> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] | ["-h" | "--help"] => Ok(TOOLS
            .iter()
            .map(|(name, purpose)| format!("{name:<NAME_WIDTH$}{purpose}\n"))
            .collect()),
        ["-V" | "--version"] => Ok(format!("flora {}\n", env!("CARGO_PKG_VERSION"))),
        _ => Err((EXIT_USAGE, USAGE.to_owned())),
    }
}
