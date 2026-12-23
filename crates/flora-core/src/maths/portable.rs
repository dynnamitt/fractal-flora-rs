//! Maths functions that give the same bits on every platform. std's `sin` or `exp` call whatever
//! maths library the platform has, and those disagree in the last bits; these come from `libm`,
//! one implementation in Rust that every target compiles the same way. Clippy refuses the std
//! versions (`clippy.toml`, denied in the workspace's `[lints]`). Only the functions growth uses are passed on.

pub use libm::{acos, cos, exp, log as ln, pow, sin};
