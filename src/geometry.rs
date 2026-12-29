//! Small geometry types shared by the configuration and the game logic.

use std::fmt;

use serde::{Deserialize, Deserializer};

/// A 3D vector/point.
///
/// Use [`Vec3<f64>`] for world positions where decimals matter (such as spawn points)
/// and [`Vec3<i32>`] for integer block coordinates (such as areas and cages).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Vec3<T> {
    pub x: T,
    pub y: T,
    pub z: T,
}

impl<T> Vec3<T> {
    pub const fn new(x: T, y: T, z: T) -> Self {
        Self { x, y, z }
    }
}

impl Vec3<f64> {
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

impl Vec3<i32> {
    /// Block containing the given world position.
    pub fn from_position(position: Vec3<f64>) -> Self {
        Self {
            x: position.x.floor() as i32,
            y: position.y.floor() as i32,
            z: position.z.floor() as i32,
        }
    }
}

impl From<[f64; 3]> for Vec3<f64> {
    fn from([x, y, z]: [f64; 3]) -> Self {
        Self { x, y, z }
    }
}

impl From<[i32; 3]> for Vec3<i32> {
    fn from([x, y, z]: [i32; 3]) -> Self {
        Self { x, y, z }
    }
}

impl TryFrom<[f64; 3]> for Vec3<i32> {
    type Error = String;

    fn try_from([x, y, z]: [f64; 3]) -> Result<Self, Self::Error> {
        fn coordinate(value: f64) -> Result<i32, String> {
            if !value.is_finite() {
                return Err("Coordinates must be finite numbers".into());
            }

            let floored = value.floor();

            if floored < f64::from(i32::MIN) || floored > f64::from(i32::MAX) {
                return Err("Coordinate is out of range for an integer block position".into());
            }

            Ok(floored as i32)
        }

        Ok(Self::new(coordinate(x)?, coordinate(y)?, coordinate(z)?))
    }
}

impl fmt::Display for Vec3<i32> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {}, {})", self.x, self.y, self.z)
    }
}

impl fmt::Display for Vec3<f64> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({:.2}, {:.2}, {:.2})", self.x, self.y, self.z)
    }
}

impl<'de> Deserialize<'de> for Vec3<i32> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let coordinates = <[f64; 3]>::deserialize(deserializer)?;

        Self::try_from(coordinates).map_err(serde::de::Error::custom)
    }
}

impl<'de> Deserialize<'de> for Vec3<f64> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        <[f64; 3]>::deserialize(deserializer).map(Self::from)
    }
}

/// An axis-aligned cuboid defined by two opposite integer block corners.
///
/// Corners are normalized on construction, so the order used in the config file does not
/// matter: `min` always holds the lower coordinate on every axis. Both corners are inclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cuboid {
    pub min: Vec3<i32>,
    pub max: Vec3<i32>,
}

impl Default for Cuboid {
    fn default() -> Self {
        let zero = Vec3::new(0, 0, 0);

        Self::from_corners(zero, zero)
    }
}

impl Cuboid {
    pub fn from_corners(a: Vec3<i32>, b: Vec3<i32>) -> Self {
        Self {
            min: Vec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)),
            max: Vec3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)),
        }
    }

    /// Returns whether the block at `pos` is inside the cuboid, including its boundary.
    pub fn contains_block(&self, pos: Vec3<i32>) -> bool {
        pos.x >= self.min.x
            && pos.x <= self.max.x
            && pos.y >= self.min.y
            && pos.y <= self.max.y
            && pos.z >= self.min.z
            && pos.z <= self.max.z
    }

    /// Returns whether the block containing `point` is inside the cuboid.
    pub fn contains(&self, point: Vec3<f64>) -> bool {
        self.contains_block(Vec3::from_position(point))
    }

    /// Center of the cuboid in world coordinates.
    pub fn center(&self) -> Vec3<f64> {
        Vec3::new(
            (f64::from(self.min.x) + f64::from(self.max.x) + 1.0) / 2.0,
            (f64::from(self.min.y) + f64::from(self.max.y) + 1.0) / 2.0,
            (f64::from(self.min.z) + f64::from(self.max.z) + 1.0) / 2.0,
        )
    }
}

impl<'de> Deserialize<'de> for Cuboid {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let [a, b] = <[Vec3<i32>; 2]>::deserialize(deserializer)?;

        Ok(Self::from_corners(a, b))
    }
}
