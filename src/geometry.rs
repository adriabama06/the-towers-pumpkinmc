//! Small geometry types shared by the configuration and the game logic.

use std::fmt;

use serde::{Deserialize, Deserializer};

/// A 3D point in world coordinates, used for spawn positions where decimals matter.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(from = "[f64; 3]")]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

impl From<[f64; 3]> for Vec3 {
    fn from([x, y, z]: [f64; 3]) -> Self {
        Self { x, y, z }
    }
}

impl fmt::Display for Vec3 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({:.2}, {:.2}, {:.2})", self.x, self.y, self.z)
    }
}

/// Integer block coordinates, used by areas and cages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPos {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// Block containing the given world position.
    pub fn from_position(position: Vec3) -> Self {
        Self {
            x: position.x.floor() as i32,
            y: position.y.floor() as i32,
            z: position.z.floor() as i32,
        }
    }
}

impl TryFrom<[f64; 3]> for BlockPos {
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

impl fmt::Display for BlockPos {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {}, {})", self.x, self.y, self.z)
    }
}

impl<'de> Deserialize<'de> for BlockPos {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let coordinates = <[f64; 3]>::deserialize(deserializer)?;

        Self::try_from(coordinates).map_err(serde::de::Error::custom)
    }
}

/// An axis-aligned cuboid defined by two opposite integer block corners.
///
/// Corners are normalized on construction, so the order used in the config file does not
/// matter: `min` always holds the lower coordinate on every axis. Both corners are inclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cuboid {
    pub min: BlockPos,
    pub max: BlockPos,
}

impl Default for Cuboid {
    fn default() -> Self {
        let zero = BlockPos::new(0, 0, 0);

        Self::from_corners(zero, zero)
    }
}

impl Cuboid {
    pub fn from_corners(a: BlockPos, b: BlockPos) -> Self {
        Self {
            min: BlockPos::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)),
            max: BlockPos::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)),
        }
    }

    /// Returns whether the block at `pos` is inside the cuboid, including its boundary.
    pub fn contains_block(&self, pos: BlockPos) -> bool {
        pos.x >= self.min.x
            && pos.x <= self.max.x
            && pos.y >= self.min.y
            && pos.y <= self.max.y
            && pos.z >= self.min.z
            && pos.z <= self.max.z
    }

    /// Returns whether the block containing `point` is inside the cuboid.
    pub fn contains(&self, point: Vec3) -> bool {
        self.contains_block(BlockPos::from_position(point))
    }

    /// Center of the cuboid in world coordinates.
    pub fn center(&self) -> Vec3 {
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
        let [a, b] = <[BlockPos; 2]>::deserialize(deserializer)?;

        Ok(Self::from_corners(a, b))
    }
}
