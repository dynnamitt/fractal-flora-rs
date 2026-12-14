//! `flora-schema`: the schema's named choices, listed and checked.

use flora_core::cli::{EXIT_INVALID, EXIT_USAGE, finish};
use flora_core::schema::kinds::{KINDS, Kind};
use std::process::ExitCode;

const USAGE: &str = "usage:
  flora-schema kinds                  lists every kind and its names
  flora-schema kinds <kind> <name>    checks one name";

fn main() -> ExitCode {
    finish(run(std::env::args().skip(1).collect()))
}

fn run(args: Vec<String>) -> Result<String, (u8, String)> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["kinds"] => Ok(list_kinds()),
        ["kinds", kind, name] => check_name(kind, name),
        _ => Err((EXIT_USAGE, USAGE.to_owned())),
    }
}

/// One line per kind, spelled as `kinds <kind> <name>` accepts it.
fn list_kinds() -> String {
    KINDS
        .iter()
        .map(|k| format!("{}: {}\n", k.arg(), k.names.join(" ")))
        .collect()
}

fn check_name(kind: &str, name: &str) -> Result<String, (u8, String)> {
    let found = KINDS.iter().find(|k| k.arg() == kind).ok_or_else(|| {
        let kinds: Vec<String> = KINDS.iter().map(Kind::arg).collect();
        (
            EXIT_INVALID,
            format!("\"{kind}\" is not a kind. Kinds are {}.", kinds.join(", ")),
        )
    })?;
    (found.check)(name)
        .map(|()| format!("{name}\n"))
        .map_err(|e| (EXIT_INVALID, e.to_string()))
}
