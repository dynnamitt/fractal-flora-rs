//! Shared pieces of the command-line tools.

/// Exit codes: success, bad input (messages on stderr), bad arguments.
pub const EXIT_OK: u8 = 0; pub const EXIT_INVALID: u8 = 1; pub const EXIT_USAGE: u8 = 2;

/// Every tool built so far, as (binary, one-line purpose). Each chapter adds its own.
pub const TOOLS: &[(&str, &str)] = &[("flora", "lists the tools")];
