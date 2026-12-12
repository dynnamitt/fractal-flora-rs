//! `flora`: the version, and the list of tools built so far.

use flora_core::cli::{EXIT_USAGE, TOOLS, finish};
use std::process::ExitCode;

const USAGE: &str = "usage: flora [--help | --version]";
const NAME_WIDTH: usize = 14;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    finish(match (args.next().as_deref(), args.next()) {
        (None | Some("-h" | "--help"), None) => Ok(TOOLS
            .iter()
            .map(|(name, purpose)| format!("{name:<NAME_WIDTH$}{purpose}\n"))
            .collect()),
        (Some("-V" | "--version"), None) => Ok(format!("flora {}\n", env!("CARGO_PKG_VERSION"))),
        _ => Err((EXIT_USAGE, USAGE.into())),
    })
}
