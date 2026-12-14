//! `flora`: the version, and the list of tools built so far.

use flora_core::cli::{EXIT_OK, EXIT_USAGE, TOOLS};
use std::process::ExitCode;

const USAGE: &str = "usage: flora [--help | --version]";
const NAME_WIDTH: usize = 14;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match (args.next().as_deref(), args.next()) {
        (None | Some("-h" | "--help"), None) => {
            TOOLS
                .iter()
                .for_each(|(name, purpose)| println!("{name:<NAME_WIDTH$}{purpose}"));
            ExitCode::from(EXIT_OK)
        }
        (Some("-V" | "--version"), None) => {
            println!("flora {}", env!("CARGO_PKG_VERSION"));
            ExitCode::from(EXIT_OK)
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(EXIT_USAGE)
        }
    }
}
