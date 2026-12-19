//! `Vec3`: a point or a direction in space, three `f64`s that are copied, never allocated.

use super::portable;
use std::iter::Sum;
use std::ops::{Add, Mul, Sub};

/// A point or a direction: Y up, centimetres. `Copy`, so every operation gives a new value.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    /// Across.
    pub x: f64,
    /// Up.
    pub y: f64,
    /// Toward the viewer.
    pub z: f64,
}

impl Vec3 {
    /// Straight up, 1 cm.
    pub const UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);

    /// The vector `(x, y, z)`.
    pub const fn new(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3 { x, y, z }
    }

    /// The dot product: how far `self` reaches along `other`, times `other`'s length.
    ///
    /// - `other`: the second vector.
    ///
    /// Returns `x·x′ + y·y′ + z·z′`; zero when the two are at right angles.
    pub fn dot(self, other: Vec3) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// The cross product, right-handed: at right angles to both, `x × y = z`.
    ///
    /// - `other`: the second vector.
    ///
    /// Returns a vector whose length is the area of the parallelogram the two span.
    pub fn cross(self, other: Vec3) -> Vec3 {
        Vec3::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    /// The length, by Pythagoras.
    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    /// The unit vector that points the same way.
    ///
    /// Returns it, or `None` for a vector without length, which points nowhere.
    pub fn normalized(self) -> Option<Vec3> {
        let length = self.length();
        (length > 0.0).then(|| Vec3::new(self.x / length, self.y / length, self.z / length))
    }

    /// This vector turned around an axis, counter-clockwise seen from the axis' tip.
    ///
    /// - `axis`: a unit vector.
    /// - `angle`: how far, in radians.
    ///
    /// Returns it by Rodrigues' formula: the part along the axis stays, the rest goes round.
    pub fn rotated(self, axis: Vec3, angle: f64) -> Vec3 {
        let (sin, cos) = (portable::sin(angle), portable::cos(angle));
        self * cos + axis.cross(self) * sin + axis * (axis.dot(self) * (1.0 - cos))
    }

    /// The vector as a mesh stores it: each coordinate rounded to `f32` once.
    pub fn to_f32(self) -> [f32; 3] {
        [self.x, self.y, self.z].map(|coordinate| coordinate as f32)
    }
}

impl From<[f32; 3]> for Vec3 {
    /// A mesh's `f32` coordinates, widened without loss.
    fn from([x, y, z]: [f32; 3]) -> Vec3 {
        Vec3::new(x.into(), y.into(), z.into())
    }
}

impl Add for Vec3 {
    type Output = Vec3;

    fn add(self, other: Vec3) -> Vec3 {
        Vec3::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}

impl Sub for Vec3 {
    type Output = Vec3;

    fn sub(self, other: Vec3) -> Vec3 {
        Vec3::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }
}

impl Mul<f64> for Vec3 {
    type Output = Vec3;

    fn mul(self, scale: f64) -> Vec3 {
        Vec3::new(self.x * scale, self.y * scale, self.z * scale)
    }
}

impl Sum for Vec3 {
    fn sum<I: Iterator<Item = Vec3>>(vectors: I) -> Vec3 {
        vectors.fold(Vec3::default(), Add::add)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
    const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);
    const Z: Vec3 = Vec3::new(0.0, 0.0, 1.0);

    #[test]
    fn adds_subtracts_and_scales_component_by_component() {
        let a = Vec3::new(1.0, 2.0, 3.0);
        let b = Vec3::new(4.0, -5.0, 0.5);
        assert_eq!(a + b, Vec3::new(5.0, -3.0, 3.5));
        assert_eq!(a - b, Vec3::new(-3.0, 7.0, 2.5));
        assert_eq!(a * 2.0, Vec3::new(2.0, 4.0, 6.0));
    }

    #[test]
    fn dot_and_cross_follow_the_right_hand() {
        assert_eq!(
            Vec3::new(1.0, 2.0, 3.0).dot(Vec3::new(4.0, -5.0, 6.0)),
            12.0
        );
        assert_eq!(X.dot(Y), 0.0);
        assert_eq!(X.cross(Y), Z);
        assert_eq!(Y.cross(Z), X);
        assert_eq!(Y.cross(X), Z * -1.0);
    }

    #[test]
    fn length_is_pythagoras() {
        assert_eq!(Vec3::new(2.0, 3.0, 6.0).length(), 7.0);
    }

    #[test]
    fn normalized_keeps_the_direction_and_a_point_has_none() {
        assert_eq!(
            Vec3::new(0.0, 3.0, 4.0).normalized(),
            Some(Vec3::new(0.0, 0.6, 0.8))
        );
        assert_eq!(Vec3::default().normalized(), None);
    }

    #[test]
    fn rotated_turns_by_the_right_hand() {
        let quarter = std::f64::consts::FRAC_PI_2;
        let near = |a: Vec3, b: Vec3| assert!((a - b).length() < 1e-12, "{a:?} is not {b:?}");
        near(X.rotated(Z, quarter), Y);
        near(Y.rotated(X, quarter), Z);
        near((X + Z).rotated(Z, quarter), Y + Z);
    }

    #[test]
    fn vectors_sum() {
        assert_eq!(
            [X, Y, Z, X].into_iter().sum::<Vec3>(),
            Vec3::new(2.0, 1.0, 1.0)
        );
        assert_eq!(std::iter::empty().sum::<Vec3>(), Vec3::default());
    }

    #[test]
    fn to_f32_rounds_each_coordinate_once() {
        let third = Vec3::new(1.0 / 3.0, 0.1, -2.5);
        assert_eq!(third.to_f32(), [1.0_f32 / 3.0, 0.1, -2.5]);
        assert_eq!(Vec3::from([0.1_f32, 2.0, -1.0]).x, f64::from(0.1_f32));
    }
}
