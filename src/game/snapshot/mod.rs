//! Map snapshots used to restore `game.area` when a match ends.
//!
//! - [`codec`] handles the binary snapshot format.
//! - [`storage`] handles disk persistence and the arena dirty marker.
//! - [`world`] handles capturing and restoring blocks, block entities, chests and entities.

mod codec;
mod storage;
mod world;

use std::collections::BTreeMap;

use pumpkin_plugin_api::world::block_state_to_info;

use crate::geometry::{Cuboid, Vec3};

pub use storage::{
    clear_arena_dirty, is_arena_dirty, load_snapshot_file, mark_arena_dirty, save_snapshot_file,
};
pub use world::{prepare_match_snapshot, resolve_world, restore_chests, restore_dirty_snapshot};

/// Saved block states and block entities for `game.area`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapSnapshot {
    pub(super) world_name: String,
    pub(super) layout: SnapshotLayout,
    pub(super) blocks: Vec<u16>,
    pub(super) block_entities: BTreeMap<Vec3<i32>, Vec<u8>>,
}

/// Summary of a snapshot captured with `/towers save`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedSnapshot {
    pub blocks: usize,
    pub block_entities: usize,
}

/// Result of restoring a [`MapSnapshot`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestoreReport {
    pub changed_blocks: usize,
    pub restored_block_entities: usize,
}

/// A chest block and its saved NBT captured in a [`MapSnapshot`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedChest {
    pub pos: Vec3<i32>,
    pub block_state: u16,
    pub nbt: Vec<u8>,
}

/// Returns whether a Minecraft block registry name represents a chest block.
pub(crate) fn is_chest_block_name(name: &str) -> bool {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    matches!(name, "chest" | "trapped_chest")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SnapshotLayout {
    pub(super) min: Vec3<i32>,
    pub(super) max: Vec3<i32>,
    pub(super) volume: usize,
}

impl SnapshotLayout {
    pub(super) fn from_cuboid(area: Cuboid) -> Result<Self, String> {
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

    pub(super) fn volume(self) -> usize {
        self.volume
    }

    pub(super) fn index_of(self, pos: Vec3<i32>) -> Option<usize> {
        if pos.x < self.min.x
            || pos.x > self.max.x
            || pos.y < self.min.y
            || pos.y > self.max.y
            || pos.z < self.min.z
            || pos.z > self.max.z
        {
            return None;
        }

        let size_x = usize::try_from(i64::from(self.max.x) - i64::from(self.min.x) + 1).ok()?;
        let size_z = usize::try_from(i64::from(self.max.z) - i64::from(self.min.z) + 1).ok()?;
        let dx = usize::try_from(i64::from(pos.x) - i64::from(self.min.x)).ok()?;
        let dy = usize::try_from(i64::from(pos.y) - i64::from(self.min.y)).ok()?;
        let dz = usize::try_from(i64::from(pos.z) - i64::from(self.min.z)).ok()?;

        Some((dy * size_z + dz) * size_x + dx)
    }
}

impl MapSnapshot {
    pub fn world_name(&self) -> &str {
        &self.world_name
    }

    pub fn area(&self) -> Cuboid {
        Cuboid::from_corners(self.layout.min, self.layout.max)
    }

    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }

    pub fn block_entity_count(&self) -> usize {
        self.block_entities.len()
    }

    /// Returns the saved block state ID at `pos`, if `pos` is inside the snapshot area.
    pub fn block_state_at(&self, pos: Vec3<i32>) -> Option<u16> {
        let index = self.layout.index_of(pos)?;
        self.blocks.get(index).copied()
    }

    /// Collects all saved block entities whose original block state matches `is_chest`.
    pub fn saved_chests_where(&self, mut is_chest: impl FnMut(u16) -> bool) -> Vec<SavedChest> {
        self.block_entities
            .iter()
            .filter_map(|(&pos, nbt)| {
                let block_state = self.block_state_at(pos)?;
                if is_chest(block_state) {
                    Some(SavedChest {
                        pos,
                        block_state,
                        nbt: nbt.clone(),
                    })
                } else {
                    None
                }
            })
            .collect()
    }

    /// Collects all original map chests stored in this snapshot.
    pub fn saved_chests(&self) -> Vec<SavedChest> {
        self.saved_chests_where(|state_id| {
            block_state_to_info(state_id).is_some_and(|info| is_chest_block_name(&info.name))
        })
    }

    #[cfg(test)]
    pub(crate) fn synthetic(area: Cuboid) -> Self {
        let layout = SnapshotLayout::from_cuboid(area).expect("valid test area");

        Self {
            world_name: "world".into(),
            layout,
            blocks: vec![0; layout.volume()],
            block_entities: BTreeMap::new(),
        }
    }

    #[cfg(test)]
    pub(super) fn sample() -> Self {
        let mut block_entities = BTreeMap::new();
        block_entities.insert(Vec3::new(2, 3, 4), vec![4, 5, 6]);

        Self {
            world_name: "world".into(),
            layout: SnapshotLayout {
                min: Vec3::new(2, 3, 4),
                max: Vec3::new(3, 4, 5),
                volume: 8,
            },
            blocks: vec![0, 1, 2, 3, 4, 5, 6, 7],
            block_entities,
        }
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

    #[test]
    fn block_state_at_matches_capture_order_and_extracts_chests() {
        let mut snapshot = MapSnapshot::sample();
        // Layout is 2..=3 on X, 3..=4 on Y, 4..=5 on Z -> blocks [0..8].
        // (2,3,4)=0, (3,3,4)=1, (2,3,5)=2, (3,3,5)=3, (2,4,4)=4, (3,4,4)=5, (2,4,5)=6, (3,4,5)=7.
        assert_eq!(snapshot.block_state_at(Vec3::new(2, 3, 4)), Some(0));
        assert_eq!(snapshot.block_state_at(Vec3::new(3, 3, 4)), Some(1));
        assert_eq!(snapshot.block_state_at(Vec3::new(2, 3, 5)), Some(2));
        assert_eq!(snapshot.block_state_at(Vec3::new(3, 4, 5)), Some(7));
        assert_eq!(snapshot.block_state_at(Vec3::new(1, 3, 4)), None);

        snapshot
            .block_entities
            .insert(Vec3::new(3, 4, 5), vec![9, 8, 7]);

        // Pretend state 7 is a chest and state 0 is a furnace.
        let chests = snapshot.saved_chests_where(|state| state == 7);
        assert_eq!(
            chests,
            vec![SavedChest {
                pos: Vec3::new(3, 4, 5),
                block_state: 7,
                nbt: vec![9, 8, 7],
            }]
        );
    }

    #[test]
    fn identifies_chest_block_names() {
        assert!(is_chest_block_name("minecraft:chest"));
        assert!(is_chest_block_name("chest"));
        assert!(is_chest_block_name("minecraft:trapped_chest"));
        assert!(is_chest_block_name("trapped_chest"));
        assert!(!is_chest_block_name("minecraft:ender_chest"));
        assert!(!is_chest_block_name("minecraft:barrel"));
    }
}
