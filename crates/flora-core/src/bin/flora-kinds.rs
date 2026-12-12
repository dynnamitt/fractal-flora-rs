//! `flora-kinds`: lists every named choice, or checks one name.

use flora_core::cli::{EXIT_INVALID, EXIT_OK, EXIT_USAGE};
use flora_core::kinds::{FoliageKind, Named, Phyllo, Tier, UnknownName, parse};
use std::process::ExitCode;

const USAGE: &str = "usage: flora-kinds [<kind> <name>]";

/// One named choice: what it's called, its names, and a check for one name.
struct Kind {
    what: &'static str,
    names: &'static [&'static str],
    check: fn(&str) -> Result<(), UnknownName>,
}

const fn kind<T: Named>() -> Kind {
    Kind {
        what: T::WHAT,
        names: T::NAMES,
        check: |s| parse::<T>(s).map(drop),
    }
}

const KINDS: [Kind; 3] = [kind::<Phyllo>(), kind::<FoliageKind>(), kind::<Tier>()];

/// The command-line spelling of a kind: spaces become dashes (`foliage-kind`).
fn arg_name(what: &str) -> String {
    what.replace(' ', "-")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match &args[..] {
        [] => {
            KINDS
                .iter()
                .for_each(|k| println!("{}: {}", k.what, k.names.join(" ")));
            ExitCode::from(EXIT_OK)
        }
        [what, name] => match KINDS.iter().find(|k| arg_name(k.what) == *what) {
            Some(k) => match (k.check)(name) {
                Ok(()) => {
                    println!("{name}");
                    ExitCode::from(EXIT_OK)
                }
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::from(EXIT_INVALID)
                }
            },
            None => {
                let known: Vec<String> = KINDS.iter().map(|k| arg_name(k.what)).collect();
                eprintln!("\"{what}\" is not a kind. Kinds are {}.", known.join(", "));
                ExitCode::from(EXIT_INVALID)
            }
        },
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(EXIT_USAGE)
        }
    }
}
