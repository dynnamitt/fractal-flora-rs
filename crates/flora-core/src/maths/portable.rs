//! Maths functions that give the same bits on every platform. std's `sin` or `exp` call whatever
//! maths library the platform has, and those disagree in the last bits; these come from `libm`,
//! one implementation in Rust that every target compiles the same way. Clippy refuses the std
//! versions (`clippy.toml`).

/// The sine of `x` radians.
pub fn sin(x: f64) -> f64 {
    libm::sin(x)
}

/// The cosine of `x` radians.
pub fn cos(x: f64) -> f64 {
    libm::cos(x)
}

/// The angle in radians, `0..=π`, whose cosine is `x`; `x` outside `-1..=1` gives `NaN`.
pub fn acos(x: f64) -> f64 {
    libm::acos(x)
}

/// e to the power `x`.
pub fn exp(x: f64) -> f64 {
    libm::exp(x)
}

/// `base` to the power `exponent`.
pub fn pow(base: f64, exponent: f64) -> f64 {
    libm::pow(base, exponent)
}
