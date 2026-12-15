//! Named choices: enums that serde reads and writes by name.

use serde::{Deserialize, Serialize};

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

    /// The kind's name, as the species format spells it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Needles => "needles",
            Self::Leaves => "leaves",
            Self::Mixed => "mixed",
            Self::None => "none",
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foliage_kind_names_are_the_serde_names() {
        FoliageKind::ALL.iter().for_each(|&k| {
            assert_eq!(serde_json::to_value(k).unwrap(), k.name());
        });
    }
}
