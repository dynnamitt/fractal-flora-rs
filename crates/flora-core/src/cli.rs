//! Shared pieces of the command-line tools.

use std::process::ExitCode;

/// Success.
pub const EXIT_OK: u8 = 0;
/// Bad input; the messages go to stderr.
pub const EXIT_INVALID: u8 = 1;
/// Bad arguments; the usage line goes to stderr.
pub const EXIT_USAGE: u8 = 2;

/// Every tool built so far, as (binary, one-line purpose). Each arc adds its own.
pub const TOOLS: &[(&str, &str)] = &[
    ("flora", "lists the tools"),
    ("flora-schema", "the schema: named choices and fields"),
];

/// Ends a tool's run: prints what it produced and turns it into the exit code.
///
/// - `result`: `Ok` with the text for stdout, printed as is, or `Err` with an exit
///   code and a message for stderr.
///
/// Returns the process exit code.
pub fn finish(result: Result<String, (u8, String)>) -> ExitCode {
    match result {
        Ok(out) => {
            print!("{out}");
            ExitCode::from(EXIT_OK)
        }
        Err((code, message)) => {
            eprintln!("{message}");
            ExitCode::from(code)
        }
    }
}
