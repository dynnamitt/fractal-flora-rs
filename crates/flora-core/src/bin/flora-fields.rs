//! `flora-fields`: prints a module's fields as a table.

use flora_core::cli::{EXIT_INVALID, EXIT_USAGE, finish};
use flora_core::schema::{FIXED, fixed_fields, row};
use std::process::ExitCode;

const USAGE: &str = "usage: flora-fields <module>";

fn run(args: &[String]) -> Result<String, (u8, String)> {
    let [module] = args else {
        return Err((EXIT_USAGE, USAGE.into()));
    };
    let fields = fixed_fields(module).ok_or_else(|| {
        (
            EXIT_INVALID,
            format!(
                "\"{module}\" is not a module. Modules are {}.",
                FIXED.map(|(name, _)| name).join(", ")
            ),
        )
    })?;
    Ok(fields.iter().map(|f| row(f) + "\n").collect())
}

fn main() -> ExitCode {
    finish(run(&std::env::args().skip(1).collect::<Vec<_>>()))
}
