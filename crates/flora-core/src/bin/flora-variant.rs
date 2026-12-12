//! `flora-variant`: prints the fields of one kind of a variant module, or checks one field.

use flora_core::cli::{EXIT_INVALID, EXIT_USAGE, finish};
use flora_core::kinds::{FoliageKind, Named, parse};
use flora_core::schema::row;
use flora_core::variant::{Foliage, Variant, WrongKind, homes};
use std::process::ExitCode;

const USAGE: &str = "usage: flora-variant foliage <kind> [--field <name>]";

/// The answer for one `--field` of `kind`: its row, or why it doesn't fit.
fn field_row(kind: FoliageKind, name: &str) -> Result<String, String> {
    let path = format!("{}.{name}", Foliage::NAME);
    if name == "kind" {
        return Err(format!("{path} is the selector, not a field."));
    }
    match Foliage::fields_of(kind).iter().find(|f| f.name == name) {
        Some(f) => Ok(row(f) + "\n"),
        None => match homes::<Foliage>(name) {
            h if h.is_empty() => Err(format!("{path} is not a field.")),
            h => Err(WrongKind {
                path,
                homes: h.iter().map(|k| k.as_str()).collect(),
                kind: kind.as_str(),
            }
            .to_string()),
        },
    }
}

fn run(args: &[String]) -> Result<String, (u8, String)> {
    let (module, kind, field) = match args {
        [m, k] => (m, k, None),
        [m, k, flag, f] if flag == "--field" => (m, k, Some(f)),
        _ => return Err((EXIT_USAGE, USAGE.into())),
    };
    if module != Foliage::NAME {
        return Err((
            EXIT_INVALID,
            format!(
                "\"{module}\" is not a variant module. Variant modules are {}.",
                Foliage::NAME
            ),
        ));
    }
    let kind = parse::<FoliageKind>(kind).map_err(|e| (EXIT_INVALID, e.to_string()))?;
    match field {
        Some(name) => field_row(kind, name).map_err(|msg| (EXIT_INVALID, msg)),
        None => Ok(match Foliage::fields_of(kind) {
            [] => "(no fields)\n".into(),
            fields => fields.iter().map(|f| row(f) + "\n").collect(),
        }),
    }
}

fn main() -> ExitCode {
    finish(run(&std::env::args().skip(1).collect::<Vec<_>>()))
}
