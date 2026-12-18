//! The box a tree fits in.

use super::Tree;
use crate::maths::vector::Vec3;

/// The corners of the smallest upright box around a tree's axes, in centimetres. The wood is a
/// little wider: the box leaves out the radii.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// The lowest x, y and z.
    pub low: Vec3,
    /// The highest x, y and z.
    pub high: Vec3,
}

impl Bounds {
    /// The box around one point.
    fn around(point: Vec3) -> Bounds {
        Bounds {
            low: point,
            high: point,
        }
    }

    /// The box around this one and another.
    fn and(self, other: Bounds) -> Bounds {
        Bounds {
            low: each(self.low, other.low, f64::min),
            high: each(self.high, other.high, f64::max),
        }
    }
}

impl Tree {
    /// The box around every joint of the tree.
    pub fn bounds(&self) -> Bounds {
        self.nodes
            .iter()
            .flat_map(|node| &node.joints)
            .map(|joint| Bounds::around(joint.position))
            .reduce(Bounds::and)
            .expect("a tree has a trunk, and every branch has joints")
    }
}

/// Two vectors joined coordinate by coordinate.
fn each(a: Vec3, b: Vec3, join: fn(f64, f64) -> f64) -> Vec3 {
    Vec3::new(join(a.x, b.x), join(a.y, b.y), join(a.z, b.z))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth::tests::tree_of;

    #[test]
    fn the_box_holds_every_joint_and_touches_one_on_each_side() {
        let tree = tree_of(r#""form":{"depth":6},"world":{"gravity":1.5}"#);
        let xyz = |point: Vec3| [point.x, point.y, point.z];
        let (low, high) = (xyz(tree.bounds().low), xyz(tree.bounds().high));
        (0..3).for_each(|axis| {
            let joints = tree.nodes.iter().flat_map(|node| &node.joints);
            let values: Vec<f64> = joints.map(|joint| xyz(joint.position)[axis]).collect();
            let side = low[axis]..=high[axis];
            assert!(values.iter().all(|value| side.contains(value)));
            assert!(values.contains(&low[axis]) && values.contains(&high[axis]));
            assert!(low[axis] < high[axis]);
        });
    }
}
