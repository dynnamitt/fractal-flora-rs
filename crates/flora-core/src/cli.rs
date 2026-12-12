//! Shared pieces of the command-line tools.

use std::process::ExitCode;

/// Success.
pub const EXIT_OK: u8 = 0;
/// Bad input; the messages go to stderr.
pub const EXIT_INVALID: u8 = 1;
/// Bad arguments; the usage line goes to stderr.
pub const EXIT_USAGE: u8 = 2;

/// Every tool built so far, as (binary, one-line purpose). Each chapter adds its own.
pub const TOOLS: &[(&str, &str)] = &[
    ("flora", "lists the tools"),
    ("flora-kinds", "lists every named choice, or checks one"),
    ("flora-fields", "prints a module's fields"),
    ("flora-variant", "prints a variant kind's fields"),
];

/// Ends a tool's run: prints the output, or the message on stderr, and returns the exit code.
///
/// `result`: the text for stdout, or an exit code with the message for stderr.
/// Returns `EXIT_OK` for output, otherwise the given code.
pub fn finish(result: Result<String, (u8, String)>) -> ExitCode {
    match result {
        Ok(out) => {
            print!("{out}");
            ExitCode::from(EXIT_OK)
        }
        Err((code, msg)) => {
            eprintln!("{msg}");
            ExitCode::from(code)
        }
    }
}
