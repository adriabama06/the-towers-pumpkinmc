//! Map snapshots used to restore `game.area` when a match ends.

use std::collections::BTreeMap;

use pumpkin_plugin_api::{
    common::BlockPos as ApiBlockPos,
    world::{BlockFlags, World},
};
use tracing::warn;

use crate::geometry::{Cuboid, Vec3};

/// Saved block states and block entities for `game.area`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapSnapshot {
    world_name: String,
    layout: SnapshotLayout,
    blocks: Vec<u16>,
    block_entities: BTreeMap<Vec3<i32>, Vec<u8>>,
}

/// Result of restoring a [`MapSnapshot`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestoreReport {
    pub changed_blocks: usize,
    pub restored_block_entities: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SnapshotLayout {
    min: Vec3<i32>,
    max: Vec3<i32>,
    volume: usize,
}

impl SnapshotLayout {
    fn from_cuboid(area: Cuboid) -> Result<Self, String> {
        let size_x = i64::from(area.max.x) - i64::from(area.min.x) + 1;
        let size_y = i64::from(area.max.y) - i64::from(area.min.y) + 1;
        let size_z = i64::from(area.max.z) - i64::from(area.min.z) + 1;

        let size_x = usize::try_from(size_x)
            .map_err(|_| "game.area is too large on the X axis to snapshot".to_string())?;
        let size_y = usize::try_from(size_y)
            .map_err(|_| "game.area is too large on the Y axis to snapshot".to_string())?;
        let size_z = usize::try_from(size_z)
            .map_err(|_| "game.area is too large on the Z axis to snapshot".to_string())?;

        let volume = size_x
            .checked_mul(size_y)
            .and_then(|value| value.checked_mul(size_z))
            .ok_or_else(|| "game.area is too large to snapshot".to_string())?;

        Ok(Self {
            min: area.min,
            max: area.max,
            volume,
        })
    }

    fn volume(self) -> usize {
        self.volume
    }
}

impl MapSnapshot {
    /// Captures every block state and block entity in `area`.
    pub fn capture(world: &World, area: Cuboid) -> Result<Self, String> {
        let layout = SnapshotLayout::from_cuboid(area)?;
        let mut blocks = Vec::new();

        blocks.try_reserve_exact(layout.volume()).map_err(|_| {
            format!(
                "Not enough memory to snapshot game.area ({} blocks)",
                layout.volume()
            )
        })?;

        let mut block_entities = BTreeMap::new();

        for y in area.min.y..=area.max.y {
            for z in area.min.z..=area.max.z {
                for x in area.min.x..=area.max.x {
                    let pos = ApiBlockPos { x, y, z };
                    let state = world.get_block_state_id(pos);

                    blocks.push(state);

                    if state != 0 {
                        if let Some(nbt) = world.get_block_entity_nbt(pos) {
                            block_entities.insert(Vec3::<i32>::new(x, y, z), nbt);
                        }
                    }
                }
            }
        }

        Ok(Self {
            world_name: world.get_name(),
            layout,
            blocks,
            block_entities,
        })
    }

    pub fn world_name(&self) -> &str {
        &self.world_name
    }

    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }

    pub fn block_entity_count(&self) -> usize {
        self.block_entities.len()
    }

    /// Restores every changed block in the snapshot area, and all saved block entities.
    pub async fn restore(&self, world: &World) -> Result<RestoreReport, String> {
        if self.blocks.len() != self.layout.volume() {
            return Err("Snapshot is corrupted: unexpected block count".into());
        }

        let min = self.layout.min;
        let max = self.layout.max;
        let mut index = 0;
        let mut changed_blocks = 0;
        let mut restored_block_entities = 0;

        for y in min.y..=max.y {
            for z in min.z..=max.z {
                for x in min.x..=max.x {
                    let original = self.blocks[index];
                    index += 1;

                    let api_pos = ApiBlockPos { x, y, z };
                    let current = world.get_block_state_id(api_pos);

                    if current != original {
                        world.remove_block_entity(api_pos);
                        world
                            .set_block_state(api_pos, original, BlockFlags::NOTIFY_LISTENERS)
                            .await;
                        changed_blocks += 1;
                    }

                    if let Some(nbt) = self.block_entities.get(&Vec3::<i32>::new(x, y, z)) {
                        match world.set_block_entity_nbt(api_pos, nbt) {
                            Ok(()) => restored_block_entities += 1,
                            Err(err) => {
                                warn!("Failed to restore block entity at ({x}, {y}, {z}): {err}")
                            }
                        }
                    }
                }
            }
        }

        Ok(RestoreReport {
            changed_blocks,
            restored_block_entities,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_computes_volume_and_keeps_corners() {
        let area = Cuboid::from_corners(Vec3::<i32>::new(2, 3, 4), Vec3::<i32>::new(4, 5, 6));
        let layout = SnapshotLayout::from_cuboid(area).expect("valid layout");

        assert_eq!(layout.volume(), 27);
        assert_eq!(layout.min, Vec3::<i32>::new(2, 3, 4));
        assert_eq!(layout.max, Vec3::<i32>::new(4, 5, 6));
    }

    #[test]
    fn layout_rejects_overflowing_volume() {
        let area = Cuboid::from_corners(
            Vec3::<i32>::new(i32::MIN, i32::MIN, i32::MIN),
            Vec3::<i32>::new(i32::MAX, i32::MAX, i32::MAX),
        );

        assert!(SnapshotLayout::from_cuboid(area).is_err());
    }
}
