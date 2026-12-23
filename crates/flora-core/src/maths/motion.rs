//! A rigid motion: a turn and a shift, which move a thing without changing its shape.

use super::frame::{Frame, Joint};
use super::vector::Vec3;

/// Where a turn takes the three axes, and the shift after it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    x: Vec3,
    y: Vec3,
    z: Vec3,
    shift: Vec3,
}

impl Motion {
    /// The motion that leaves everything where it is.
    pub const STILL: Motion = Motion {
        x: Vec3::new(1.0, 0.0, 0.0),
        y: Vec3::UP,
        z: Vec3::new(0.0, 0.0, 1.0),
        shift: Vec3::new(0.0, 0.0, 0.0),
    };

    /// A turn first, then this motion.
    ///
    /// - `pivot`: a point the turn leaves in place.
    /// - `axis`: the unit vector it turns around.
    /// - `angle`: how far, in radians, counter-clockwise seen from the axis' tip.
    pub fn after_turn(self, pivot: Vec3, axis: Vec3, angle: f64) -> Motion {
        let turned = |image: Vec3| self.direction(image.rotated(axis, angle));
        let turn = Motion {
            x: turned(Motion::STILL.x),
            y: turned(Motion::STILL.y),
            z: turned(Motion::STILL.z),
            ..Motion::STILL
        };
        Motion {
            // Whatever puts the pivot where this motion alone would.
            shift: self.point(pivot) - turn.direction(pivot),
            ..turn
        }
    }

    /// A direction, turned.
    fn direction(self, Vec3 { x, y, z }: Vec3) -> Vec3 {
        self.x * x + self.y * y + self.z * z
    }

    /// A point, moved.
    fn point(self, point: Vec3) -> Vec3 {
        self.direction(point) + self.shift
    }

    /// A joint, moved with its frame.
    pub fn joint(self, joint: Joint) -> Joint {
        Joint {
            position: self.point(joint.position),
            frame: Frame {
                tangent: self.direction(joint.frame.tangent),
                normal: self.direction(joint.frame.normal),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_2;

    /// Coordinates agree within this.
    const TOLERANCE: f64 = 1e-12;
    const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
    const Z: Vec3 = Vec3::new(0.0, 0.0, 1.0);

    fn assert_near(got: Vec3, want: Vec3) {
        assert!((got - want).length() < TOLERANCE, "{got:?} is not {want:?}");
    }

    #[test]
    fn standing_still_moves_nothing() {
        let joint = Joint {
            position: Vec3::new(0.1, -2.7, 3.3),
            frame: Frame::UPRIGHT,
        };
        assert_eq!(Motion::STILL.joint(joint), joint);
    }

    #[test]
    fn a_turn_leaves_its_pivot_and_swings_the_rest_around_it() {
        let motion = Motion::STILL.after_turn(X, Z, FRAC_PI_2);
        assert_near(motion.point(X), X);
        assert_near(motion.point(X * 3.0), Vec3::new(1.0, 2.0, 0.0));
        assert_near(motion.direction(X), Vec3::UP);
    }

    #[test]
    fn the_turn_comes_first_and_the_motion_carries_it() {
        let first = Motion::STILL.after_turn(Vec3::default(), Z, FRAC_PI_2);
        let both = first.after_turn(X, Vec3::UP, FRAC_PI_2);
        // The pivot goes where the first turn alone puts it: +X to +Y.
        assert_near(both.point(X), Vec3::UP);
        // +Z turns around +Y into +X, and that into +Y.
        assert_near(both.direction(Z), Vec3::UP);
    }
}
