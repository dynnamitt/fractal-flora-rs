//! Shared pieces of the command-line tools.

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
];
