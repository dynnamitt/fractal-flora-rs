//! A card: one needle, leaf or bud as a line with a width. The library says where it is; a shader
//! widens it into a flat kite that faces the camera, so no card knows which way its side looks.

use super::{Mesh, Part};
use crate::maths::frame::Frame;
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

    /// The way from its base to its tip, as long as the card is.
    pub(crate) fn axis(&self) -> Vec3 {
        Vec3::from(self.tip) - Vec3::from(self.base)
    }
}

impl Mesh {
    /// The mesh for a viewer without a card shader, or a file: every card becomes a flat kite that
    /// faces the sky as far as its line allows, seen from that side only.
    ///
    /// Returns a mesh without cards, 4 vertices and 2 triangles larger for each.
    pub fn with_flat_cards(self) -> Mesh {
        let wood = Mesh {
            cards: Vec::new(),
            ..self
        };
        // `..self` moved every field but the cards.
        let kites = self.cards.iter().map(flat);
        Mesh::concat(std::iter::once(wood).chain(kites))
    }
}

/// A card as a flat kite that faces the sky: its base, right, tip and left corners.
fn flat(card: &Card) -> Mesh {
    let (base, axis) = (Vec3::from(card.base), card.axis());
    let frame = Frame::along(axis.normalized().unwrap_or(Vec3::UP), Vec3::UP);
    let middle = base + axis * widest(card.part);
    let aside = frame.binormal() * (f64::from(card.width) / 2.0);
    Mesh {
        positions: [base, middle + aside, base + axis, middle - aside]
            .map(Vec3::to_f32)
            .to_vec(),
        normals: vec![frame.normal.to_f32(); 4],
        parts: vec![card.part; 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        ..Mesh::default()
    }
}

/// How far along a kite of this part is widest, from 0 at its base to 1 at its tip. The card shader
/// of a viewer uses the same: `flora.h` gives them with the part ids.
fn widest(part: Part) -> f64 {
    match part {
        Part::Leaf => 0.4,
        Part::Bud => 0.3,
        Part::Needle | Part::Stem | Part::Head => 0.0,
    }
}

/// A draw in `[0, 1)` as a card's shade.
pub(crate) fn shade(draw: f64) -> u8 {
    (draw * SHADES) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::tests::{assert_well_formed, face_normal, triangle, triangles};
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

    /// The kite of one card from the origin to `tip`, 1 cm wide.
    fn kite(tip: Vec3, part: Part) -> Mesh {
        let cards = vec![Card::between(Vec3::default(), tip, 1.0, part)];
        let wood = Mesh {
            cards,
            ..triangle(Part::Stem)
        };
        let flat = wood.with_flat_cards();
        assert_well_formed(&flat);
        assert_eq!(flat.cards, []);
        assert_eq!(
            (flat.positions.len(), flat.triangle_count()),
            (3 + 4, 1 + 2)
        );
        Mesh {
            positions: flat.positions[3..].to_vec(),
            normals: flat.normals[3..].to_vec(),
            parts: flat.parts[3..].to_vec(),
            indices: flat.indices[3..].iter().map(|index| index - 3).collect(),
            cards: Vec::new(),
        }
    }

    #[test]
    fn a_level_kite_faces_the_sky() {
        let mesh = kite(Vec3::new(0.0, 0.0, 10.0), Part::Leaf);
        assert_eq!(mesh.parts, [Part::Leaf; 4]);
        assert_eq!(mesh.normals, [[0.0, 1.0, 0.0]; 4]);
        triangles(&mesh).for_each(|t| assert!(face_normal(t).y > 0.0, "{t:?}"));
    }

    #[test]
    fn an_upright_kite_still_has_area() {
        let mesh = kite(Vec3::UP * 10.0, Part::Leaf);
        triangles(&mesh).for_each(|t| assert!(face_normal(t).length() > 1.0, "{t:?}"));
    }

    #[test]
    fn each_part_is_widest_at_its_own_place() {
        // Seen from above with +Z up the page, right is −X.
        let sides = |part| {
            let [_, right, _, left] = kite(Vec3::new(0.0, 0.0, 10.0), part).positions[..] else {
                panic!("a kite has four corners");
            };
            (right, left)
        };
        assert_eq!(sides(Part::Needle), ([-0.5, 0.0, 0.0], [0.5, 0.0, 0.0]));
        assert_eq!(sides(Part::Bud), ([-0.5, 0.0, 3.0], [0.5, 0.0, 3.0]));
        assert_eq!(sides(Part::Leaf), ([-0.5, 0.0, 4.0], [0.5, 0.0, 4.0]));
    }
}
