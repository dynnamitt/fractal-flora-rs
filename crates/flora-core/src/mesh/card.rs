//! A card: one needle, leaf or bud as a line with a width. The library says where it is; a shader
//! widens it into a flat kite that faces the camera, so no card knows which way its side looks.

use super::Part;
use crate::maths::vector::Vec3;

/// The shade of a card that has no random number of its own: the middle.
const MIDDLE_SHADE: u8 = 128;

/// How many shades a card can have.
const SHADES: f64 = 256.0;

/// One needle, leaf or bud: 32 bytes without padding, laid out as C and a graphics card read it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    /// Where it grows from, in centimetres.
    pub base: [f32; 3],
    /// Where it ends.
    pub tip: [f32; 3],
    /// How wide it is at its widest, in centimetres.
    pub width: f32,
    /// What it is.
    pub part: Part,
    /// A needle's age: the forks between its shoot and the nearest living tip. 0 for the rest.
    pub year: u8,
    /// A random number of its own, so a viewer can tell neighbours apart; 128 for buds.
    pub shade: u8,
    /// Whether it is an old needle about to drop, which yellows first.
    pub fading: bool,
}

impl Card {
    /// A card of this year, in the middle shade.
    ///
    /// - `base`, `tip`: its two ends.
    /// - `width`: how wide it is at its widest.
    /// - `part`: what it is.
    pub(crate) fn between(base: Vec3, tip: Vec3, width: f64, part: Part) -> Card {
        Card {
            base: base.to_f32(),
            tip: tip.to_f32(),
            width: width as f32,
            part,
            year: 0,
            shade: MIDDLE_SHADE,
            fading: false,
        }
    }
}

/// A draw in `[0, 1)` as a card's shade.
pub(crate) fn shade(draw: f64) -> u8 {
    (draw * SHADES) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn a_card_is_32_bytes_without_padding() {
        assert_eq!(size_of::<Card>(), 32);
        assert_eq!(
            [
                offset_of!(Card, base),
                offset_of!(Card, tip),
                offset_of!(Card, width),
                offset_of!(Card, part),
                offset_of!(Card, year),
                offset_of!(Card, shade),
                offset_of!(Card, fading),
            ],
            [0, 12, 24, 28, 29, 30, 31]
        );
    }
}
