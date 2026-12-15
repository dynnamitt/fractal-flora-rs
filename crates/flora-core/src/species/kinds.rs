//! Named choices: enums that serde reads and writes by name.

use serde::{Deserialize, Serialize};

/// Joins kind names in a message.
const KIND_SEP: &str = " or ";

/// How the children of a fork turn around their parent, fork after fork.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phyllo {
    /// One plane.
    Planar,
    /// The golden angle, 137.5°.
    Golden,
    /// 90°, opposite pairs.
    Decussate,
    /// A random turn.
    Random,
}

/// How a stem narrows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Taper {
    /// Continuous along each axis.
    Continuous,
    /// Stepped at every fork.
    Stepped,
}

/// The bark drawn on the wood.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BarkKind {
    /// Dark pine plates.
    Plates,
    /// Grey-brown, smooth.
    Smooth,
    /// White with dark dashes.
    Birch,
    /// Deep vertical ridges.
    Oak,
    /// Smooth silver-grey.
    Beech,
    /// Red-brown with bands.
    Cherry,
    /// Camouflage patches.
    Plane,
}

/// What grows at the tips.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FoliageKind {
    /// Pine needles.
    Needles,
    /// Broad leaves.
    Leaves,
    /// Needles and leaves (a chimera).
    Mixed,
    /// Bare wood.
    None,
}

impl FoliageKind {
    /// Every kind, in declaration order.
    pub const ALL: [FoliageKind; 4] = [Self::Needles, Self::Leaves, Self::Mixed, Self::None];
}

/// What kind of plant a species is: its class adds defaults and natural ranges.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Class {
    /// Conifer.
    Conifer,
    /// Broadleaf tree.
    Broadleaf,
    /// Shrub.
    Shrub,
    /// Herb or flower.
    Herb,
    /// Experimental (alien): no natural ranges.
    Experimental,
    /// A reference fixture, not a plant.
    Reference,
}

impl Class {
    /// Every class, in declaration order.
    pub const ALL: [Class; 6] = [
        Self::Conifer,
        Self::Broadleaf,
        Self::Shrub,
        Self::Herb,
        Self::Experimental,
        Self::Reference,
    ];
}

/// One of this module's enums: serde writes each as a bare name, which `name_of` relies on.
pub trait Choice: Serialize + Copy {}

impl Choice for Phyllo {}
impl Choice for Taper {}
impl Choice for BarkKind {}
impl Choice for FoliageKind {}
impl Choice for Class {}

/// A choice's name as the species format spells it: serde's, so it is written in one place.
///
/// - `choice`: any of this module's enums.
///
/// Returns the name, e.g. `needles`.
pub fn name_of<T: Choice>(choice: T) -> String {
    match serde_json::to_value(choice) {
        Ok(serde_json::Value::String(name)) => name,
        other => unreachable!("a kind serializes to its name, not {other:?}"),
    }
}

/// Several choices' names, as a message lists them: `needles or mixed`.
///
/// - `choices`: any of this module's enums.
///
/// Returns the names joined with ` or `.
pub fn names_of<T: Choice>(choices: &[T]) -> String {
    let names: Vec<String> = choices.iter().map(|&choice| name_of(choice)).collect();
    names.join(KIND_SEP)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_the_species_spelling() {
        assert_eq!(name_of(FoliageKind::Needles), "needles");
        assert_eq!(name_of(BarkKind::Birch), "birch");
        assert_eq!(
            names_of(&[FoliageKind::Needles, FoliageKind::Mixed]),
            "needles or mixed"
        );
    }

    #[test]
    fn an_unknown_name_is_refused_with_the_known_ones() {
        let e = serde_json::from_str::<Phyllo>(r#""spiral""#)
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("unknown variant `spiral`, expected one of `planar`, `golden`"),
            "{e}"
        );
    }
}
