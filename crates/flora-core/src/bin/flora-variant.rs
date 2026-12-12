//! `flora-variant`: prints the fields of one kind of a variant module, or checks one field.

use flora_core::cli::{EXIT_INVALID, EXIT_USAGE, finish};
use flora_core::kinds::{FoliageKind, parse};
use flora_core::schema::{row, rows};
use flora_core::variant::{Foliage, Variant, field_in};
use std::process::ExitCode;

const USAGE: &str = "usage: flora-variant foliage <kind> [--field <name>]";

fn run(args: &[String]) -> Result<String, (u8, String)> {
    let invalid = |msg: String| (EXIT_INVALID, msg);
    let (module, kind, field) = match args {
        [m, k] => Some((m, k, None)),
        [m, k, flag, f] if flag == "--field" => Some((m, k, Some(f))),
        _ => None,
    }
    .ok_or((EXIT_USAGE, USAGE.into()))?;
    (module == Foliage::NAME).then_some(()).ok_or_else(|| {
        invalid(format!(
            "\"{module}\" is not a variant module. Variant modules are {}.",
            Foliage::NAME
        ))
    })?;
    let kind = parse::<FoliageKind>(kind).map_err(|e| invalid(e.to_string()))?;
    match (field, Foliage::fields_of(kind)) {
        (Some(name), _) => field_in::<Foliage>(kind, name)
            .map(|f| row(f) + "\n")
            .map_err(|e| invalid(e.to_string())),
        (None, []) => Ok("(no fields)\n".into()),
        (None, fields) => Ok(rows(fields)),
    }
}

fn main() -> ExitCode {
    finish(run(&std::env::args().skip(1).collect::<Vec<_>>()))
}
