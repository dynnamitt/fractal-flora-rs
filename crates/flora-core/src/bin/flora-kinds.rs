//! `flora-kinds`: lists every named choice, or checks one name.

use flora_core::cli::{EXIT_INVALID, EXIT_USAGE, finish};
use flora_core::kinds::KINDS;
use std::process::ExitCode;

const USAGE: &str = "usage: flora-kinds [<kind> <name>]";

fn run(args: &[String]) -> Result<String, (u8, String)> {
    match args {
        [] => Ok(KINDS
            .iter()
            .map(|k| format!("{}: {}\n", k.arg(), k.names.join(" ")))
            .collect()),
        [what, name] => {
            let k = KINDS.iter().find(|k| k.arg() == *what).ok_or_else(|| {
                let known: Vec<String> = KINDS.iter().map(|k| k.arg()).collect();
                (
                    EXIT_INVALID,
                    format!("\"{what}\" is not a kind. Kinds are {}.", known.join(", ")),
                )
            })?;
            (k.check)(name).map_err(|e| (EXIT_INVALID, e.to_string()))?;
            Ok(format!("{name}\n"))
        }
        _ => Err((EXIT_USAGE, USAGE.into())),
    }
}

fn main() -> ExitCode {
    finish(run(&std::env::args().skip(1).collect::<Vec<_>>()))
}
