//! A direction with a side to it: what it takes to aim a branch and to draw a ring around it.

use super::vector::Vec3;

/// A normal shorter than this has lost its direction: the tangent has turned into it.
const SHORTEST_NORMAL: f64 = 1e-6;
/// A tangent nearer to the X axis than this takes +Z as its spare normal, not +X.
const NEAR_X: f64 = 0.9;

/// Which way a branch points, and which way its side faces: two unit vectors at right angles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// Along the branch, toward its tip.
    pub tangent: Vec3,
    /// Away from its axis.
    pub normal: Vec3,
}

impl Frame {
    /// The trunk's frame where it leaves the ground: straight up, facing the viewer.
    pub const UPRIGHT: Frame = Frame {
        tangent: Vec3::new(0.0, 1.0, 0.0),
        normal: Vec3::new(0.0, 0.0, 1.0),
    };

    /// The frame along a new tangent that turns the old normal as little as it can.
    ///
    /// - `tangent`: a unit vector.
    /// - `normal`: the normal before; it loses the part that runs along `tangent`.
    ///
    /// Returns the frame; with nothing left of `normal`, any direction square to `tangent` serves.
    pub fn along(tangent: Vec3, normal: Vec3) -> Frame {
        let square = normal - tangent * tangent.dot(normal);
        let spare = match tangent.x.abs() < NEAR_X {
            true => Vec3::new(1.0, 0.0, 0.0),
            false => Vec3::new(0.0, 0.0, 1.0),
        };
        let normal = match square.length() >= SHORTEST_NORMAL {
            true => square,
            false => tangent.cross(spare),
        };
        Frame {
            tangent,
            normal: normal
                .normalized()
                .expect("a spare axis is never along the tangent"),
        }
    }

    /// The third direction, square to the other two.
    pub fn binormal(self) -> Vec3 {
        self.tangent.cross(self.normal)
    }
}

/// A point on a branch's axis, with the frame the branch has there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joint {
    /// Where it is, in centimetres.
    pub position: Vec3,
    /// The branch's frame there.
    pub frame: Frame,
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: Vec3 = Frame::UPRIGHT.tangent;

    #[test]
    fn a_normal_loses_what_runs_along_the_tangent() {
        let frame = Frame::along(UP, Vec3::new(0.0, 5.0, 2.0));
        assert_eq!(frame.normal, Vec3::new(0.0, 0.0, 1.0));
        assert_eq!(frame.binormal(), Vec3::new(1.0, 0.0, 0.0));
    }

    #[test]
    fn a_normal_along_the_tangent_is_replaced_by_one_that_is_square() {
        [UP, Vec3::new(1.0, 0.0, 0.0), Vec3::new(-1.0, 0.0, 0.0)]
            .iter()
            .for_each(|&tangent| {
                let frame = Frame::along(tangent, tangent);
                assert_eq!(frame.normal.length(), 1.0);
                assert_eq!(frame.normal.dot(tangent), 0.0);
            });
    }
}
