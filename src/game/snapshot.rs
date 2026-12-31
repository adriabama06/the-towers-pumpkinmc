//! Map snapshots used to restore `game.area` when a match ends.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::Arc,
};

use pumpkin_plugin_api::{
    Server,
    common::BlockPos as ApiBlockPos,
    world::{BlockFlags, World, block_state_to_info},
};
use tracing::{info, warn};

use crate::geometry::{Cuboid, Vec3};

/// File inside the plugin data folder where the pristine `game.area` snapshot is stored.
pub const SNAPSHOT_FILE_NAME: &str = "game_area.snapshot";

/// Marker file created while a match is active and removed after a clean restore.
///
/// If this file is still present when a new match starts (for example after a crash or
/// unclean shutdown), the plugin performs a full snapshot restore before starting.
pub const DIRTY_MARKER_FILE_NAME: &str = "game_area.dirty";

const SNAPSHOT_MAGIC: &[u8; 8] = b"TWRSNP01";

/// Saved block states and block entities for `game.area`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapSnapshot {
    world_name: String,
    layout: SnapshotLayout,
    blocks: Vec<u16>,
    block_entities: BTreeMap<Vec3<i32>, Vec<u8>>,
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

    fn index_of(self, pos: Vec3<i32>) -> Option<usize> {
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

fn put_bytes(out: &mut Vec<u8>, value: &[u8]) {
    let len = u32::try_from(value.len()).expect("snapshot field exceeds 4 GiB");
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(value);
}

fn put_i32(out: &mut Vec<u8>, value: i32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}

struct ByteReader<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> ByteReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    fn remaining(&self) -> usize {
        self.bytes.len() - self.offset
    }

    fn is_finished(&self) -> bool {
        self.offset == self.bytes.len()
    }

    fn read_exact(&mut self, len: usize) -> Result<&'a [u8], String> {
        let end = self
            .offset
            .checked_add(len)
            .filter(|&end| end <= self.bytes.len())
            .ok_or_else(|| "snapshot is truncated".to_string())?;

        let slice = &self.bytes[self.offset..end];
        self.offset = end;

        Ok(slice)
    }

    fn read_u32(&mut self) -> Result<u32, String> {
        let bytes = self.read_exact(4)?;

        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn read_u64(&mut self) -> Result<u64, String> {
        let bytes = self.read_exact(8)?;

        Ok(u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    fn read_i32(&mut self) -> Result<i32, String> {
        Ok(self.read_u32()? as i32)
    }

    fn read_bytes(&mut self) -> Result<&'a [u8], String> {
        let len = usize::try_from(self.read_u32()?)
            .map_err(|_| "snapshot field length is too large".to_string())?;

        self.read_exact(len)
    }
}

/// Marks the arena as dirty on disk while a match is active.
pub fn mark_arena_dirty(data_folder: &str) -> Result<(), String> {
    let path = format!("{data_folder}/{DIRTY_MARKER_FILE_NAME}");

    std::fs::write(&path, b"1")
        .map_err(|err| format!("Failed to write dirty marker '{path}': {err}"))
}

/// Clears the dirty marker on disk after a clean restore or snapshot save.
pub fn clear_arena_dirty(data_folder: &str) -> Result<(), String> {
    let path = format!("{data_folder}/{DIRTY_MARKER_FILE_NAME}");

    match std::fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("Failed to remove dirty marker '{path}': {err}")),
    }
}

/// Returns whether the arena dirty marker is present on disk.
pub fn is_arena_dirty(data_folder: &str) -> bool {
    Path::new(&format!("{data_folder}/{DIRTY_MARKER_FILE_NAME}")).exists()
}

/// Writes a snapshot to `data_folder/game_area.snapshot`, replacing any previous file.
pub fn save_snapshot_file(data_folder: &str, snapshot: &MapSnapshot) -> Result<(), String> {
    let path = format!("{data_folder}/{SNAPSHOT_FILE_NAME}");
    let temp_path = format!("{path}.tmp");
    let bytes = snapshot.encode();

    std::fs::write(&temp_path, bytes)
        .map_err(|err| format!("Failed to write snapshot file '{temp_path}': {err}"))?;

    if let Err(err) = std::fs::rename(&temp_path, &path) {
        let _ = std::fs::remove_file(&temp_path);

        return Err(format!("Failed to replace snapshot file '{path}': {err}"));
    }

    Ok(())
}

/// Loads `data_folder/game_area.snapshot`, or returns `None` when no snapshot was saved yet.
pub fn load_snapshot_file(data_folder: &str) -> Result<Option<MapSnapshot>, String> {
    let path = format!("{data_folder}/{SNAPSHOT_FILE_NAME}");

    match std::fs::read(&path) {
        Ok(bytes) => MapSnapshot::decode(&bytes)
            .map(Some)
            .map_err(|err| format!("Invalid snapshot file '{path}': {err}")),

        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),

        Err(err) => Err(format!("Failed to read snapshot file '{path}': {err}")),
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

    fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(
            SNAPSHOT_MAGIC.len()
                + self.world_name.len()
                + 4
                + 6 * 4
                + 8
                + self.blocks.len() * 2
                + 8,
        );

        bytes.extend_from_slice(SNAPSHOT_MAGIC);
        put_bytes(&mut bytes, self.world_name.as_bytes());
        put_i32(&mut bytes, self.layout.min.x);
        put_i32(&mut bytes, self.layout.min.y);
        put_i32(&mut bytes, self.layout.min.z);
        put_i32(&mut bytes, self.layout.max.x);
        put_i32(&mut bytes, self.layout.max.y);
        put_i32(&mut bytes, self.layout.max.z);
        put_u64(&mut bytes, self.blocks.len() as u64);

        for &state in &self.blocks {
            bytes.extend_from_slice(&state.to_le_bytes());
        }

        put_u64(&mut bytes, self.block_entities.len() as u64);

        for (pos, nbt) in &self.block_entities {
            put_i32(&mut bytes, pos.x);
            put_i32(&mut bytes, pos.y);
            put_i32(&mut bytes, pos.z);
            put_bytes(&mut bytes, nbt);
        }

        bytes
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut reader = ByteReader::new(bytes);

        if reader.read_exact(SNAPSHOT_MAGIC.len())? != SNAPSHOT_MAGIC {
            return Err("unrecognized snapshot file format".into());
        }

        let world_name = String::from_utf8(reader.read_bytes()?.to_vec())
            .map_err(|_| "snapshot world name is not valid UTF-8".to_string())?;

        let min = Vec3::new(reader.read_i32()?, reader.read_i32()?, reader.read_i32()?);
        let max = Vec3::new(reader.read_i32()?, reader.read_i32()?, reader.read_i32()?);

        if min.x > max.x || min.y > max.y || min.z > max.z {
            return Err("snapshot area corners are inverted".into());
        }

        let layout = SnapshotLayout::from_cuboid(Cuboid::from_corners(min, max))?;
        let block_count = reader.read_u64()?;
        let block_count = usize::try_from(block_count)
            .map_err(|_| "snapshot block count is too large".to_string())?;

        if block_count != layout.volume() {
            return Err(format!(
                "snapshot is corrupted: expected {} blocks, found {block_count}",
                layout.volume()
            ));
        }

        let remaining = reader.remaining();
        let required_block_bytes = block_count
            .checked_mul(2)
            .ok_or_else(|| "snapshot block count is too large".to_string())?;

        if remaining < required_block_bytes {
            return Err("snapshot is truncated while reading block states".into());
        }

        let mut blocks = Vec::with_capacity(block_count);
        for _ in 0..block_count {
            let bytes = reader.read_exact(2)?;
            blocks.push(u16::from_le_bytes([bytes[0], bytes[1]]));
        }

        let entity_count = reader.read_u64()?;
        let entity_count = usize::try_from(entity_count)
            .map_err(|_| "snapshot block entity count is too large".to_string())?;
        let mut block_entities = BTreeMap::new();

        for _ in 0..entity_count {
            let pos = Vec3::new(reader.read_i32()?, reader.read_i32()?, reader.read_i32()?);
            let nbt = reader.read_bytes()?.to_vec();
            block_entities.insert(pos, nbt);
        }

        if !reader.is_finished() {
            return Err("snapshot contains unexpected trailing data".into());
        }

        Ok(Self {
            world_name,
            layout,
            blocks,
            block_entities,
        })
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

    /// Restores only the tracked `dirty_blocks` and all saved block entities from this snapshot.
    pub async fn restore_dirty(
        &self,
        world: &World,
        dirty_blocks: &BTreeSet<Vec3<i32>>,
    ) -> Result<RestoreReport, String> {
        if self.blocks.len() != self.layout.volume() {
            return Err("Snapshot is corrupted: unexpected block count".into());
        }

        let mut changed_blocks = 0;
        let mut restored_block_entities = 0;

        for &pos in dirty_blocks {
            let Some(original) = self.block_state_at(pos) else {
                continue;
            };

            let api_pos = ApiBlockPos {
                x: pos.x,
                y: pos.y,
                z: pos.z,
            };
            let current = world.get_block_state_id(api_pos);

            if current != original {
                world.remove_block_entity(api_pos);
                world
                    .set_block_state(api_pos, original, BlockFlags::NOTIFY_LISTENERS)
                    .await;
                changed_blocks += 1;
            }
        }

        for (&pos, nbt) in &self.block_entities {
            let api_pos = ApiBlockPos {
                x: pos.x,
                y: pos.y,
                z: pos.z,
            };

            if let Some(original) = self.block_state_at(pos) {
                let current = world.get_block_state_id(api_pos);

                if current != original {
                    world.remove_block_entity(api_pos);
                    world
                        .set_block_state(api_pos, original, BlockFlags::NOTIFY_LISTENERS)
                        .await;
                    changed_blocks += 1;
                }
            }

            match world.set_block_entity_nbt(api_pos, nbt) {
                Ok(()) => restored_block_entities += 1,
                Err(err) => warn!(
                    "Failed to restore block entity at ({}, {}, {}): {err}",
                    pos.x, pos.y, pos.z
                ),
            }
        }

        Ok(RestoreReport {
            changed_blocks,
            restored_block_entities,
        })
    }
}

/// Loads or reuses the persisted snapshot for a new match.
///
/// A full world restore is only executed when the dirty marker on disk indicates that a
/// previous match did not finish restoring cleanly (for example after a crash or shutdown).
/// If no snapshot file exists yet, the current state of `game_area` is captured and saved.
pub async fn prepare_match_snapshot(
    data_folder: &str,
    server: &Server,
    world: &World,
    game_area: Cuboid,
    cached_snapshot: Option<Arc<MapSnapshot>>,
) -> Result<Arc<MapSnapshot>, String> {
    let snapshot = match cached_snapshot.filter(|snapshot| snapshot.area() == game_area) {
        Some(snapshot) => snapshot,
        None => match load_snapshot_file(data_folder)? {
            Some(snapshot) => {
                if snapshot.area() != game_area {
                    return Err(format!(
                        "saved snapshot area {}..{} does not match configured game.area {}..{}; run /towers save first",
                        snapshot.area().min,
                        snapshot.area().max,
                        game_area.min,
                        game_area.max
                    ));
                }

                info!(
                    "Loaded saved game.area snapshot: {} blocks, {} block entities",
                    snapshot.block_count(),
                    snapshot.block_entity_count()
                );

                Arc::new(snapshot)
            }

            None => {
                let snapshot = MapSnapshot::capture(world, game_area)?;

                save_snapshot_file(data_folder, &snapshot)?;
                if let Err(err) = clear_arena_dirty(data_folder) {
                    warn!("{err}");
                }

                info!(
                    "Created saved game.area snapshot: {} blocks, {} block entities",
                    snapshot.block_count(),
                    snapshot.block_entity_count()
                );

                return Ok(Arc::new(snapshot));
            }
        },
    };

    if is_arena_dirty(data_folder) {
        info!("Previous match did not finish restoring cleanly; running full game.area restore");
        restore_snapshot(&snapshot, server).await?;
        if let Err(err) = clear_arena_dirty(data_folder) {
            warn!("{err}");
        }
    }

    Ok(snapshot)
}

/// Resolves a world by name, falling back to the world of the first online player.
pub fn resolve_world(server: &Server, world_name: &str) -> Option<World> {
    server.get_world_by_name(world_name).or_else(|| {
        server
            .get_all_players()
            .first()
            .map(|player| player.get_world())
    })
}

/// Regenerates all original map chests from `chests`, leaving player-placed chests untouched.
pub async fn restore_chests(world: &World, chests: &[SavedChest]) -> usize {
    let mut restored = 0;

    for chest in chests {
        let api_pos = ApiBlockPos {
            x: chest.pos.x,
            y: chest.pos.y,
            z: chest.pos.z,
        };
        let current = world.get_block_state_id(api_pos);

        if current != chest.block_state {
            world.remove_block_entity(api_pos);
            world
                .set_block_state(api_pos, chest.block_state, BlockFlags::NOTIFY_LISTENERS)
                .await;
        }

        match world.set_block_entity_nbt(api_pos, &chest.nbt) {
            Ok(()) => restored += 1,
            Err(err) => warn!(
                "Failed to regenerate chest at ({}, {}, {}): {err}",
                chest.pos.x, chest.pos.y, chest.pos.z
            ),
        }
    }

    restored
}

fn remove_non_player_entities(world: &World, server: &Server, world_name: &str) {
    let player_ids: BTreeSet<u32> = server
        .get_all_players()
        .into_iter()
        .map(|player| player.as_entity().get_id())
        .collect();
    let mut removed_entities = 0;

    for entity in world.get_entities() {
        if !player_ids.contains(&entity.get_id()) {
            entity.remove();
            removed_entities += 1;
        }
    }

    info!(
        "Removed {removed_entities} non-player entities from world '{world_name}' while restoring game.area"
    );
}

/// Restores a saved snapshot into its world and removes non-player entities.
pub async fn restore_snapshot(snapshot: &MapSnapshot, server: &Server) -> Result<(), String> {
    let world = resolve_world(server, snapshot.world_name())
        .ok_or_else(|| format!("world '{}' is not available", snapshot.world_name()))?;

    let report = snapshot.restore(&world).await?;

    info!(
        "Restored game.area from snapshot: {} changed blocks, {} block entities restored",
        report.changed_blocks, report.restored_block_entities
    );

    remove_non_player_entities(&world, server, snapshot.world_name());

    Ok(())
}

/// Restores only tracked dirty blocks and original block entities, then removes non-player
/// entities.
pub async fn restore_dirty_snapshot(
    snapshot: &MapSnapshot,
    dirty_blocks: &BTreeSet<Vec3<i32>>,
    server: &Server,
) -> Result<(), String> {
    let world = resolve_world(server, snapshot.world_name())
        .ok_or_else(|| format!("world '{}' is not available", snapshot.world_name()))?;

    let report = snapshot.restore_dirty(&world, dirty_blocks).await?;

    info!(
        "Restored game.area incrementally: {} tracked blocks, {} changed blocks, {} block entities restored",
        dirty_blocks.len(),
        report.changed_blocks,
        report.restored_block_entities
    );

    remove_non_player_entities(&world, server, snapshot.world_name());

    Ok(())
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

    fn test_snapshot() -> MapSnapshot {
        let mut block_entities = BTreeMap::new();
        block_entities.insert(Vec3::new(2, 3, 4), vec![4, 5, 6]);

        MapSnapshot {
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

    #[test]
    fn snapshot_round_trips_through_bytes() {
        let snapshot = test_snapshot();
        let decoded = MapSnapshot::decode(&snapshot.encode()).expect("valid snapshot");

        assert_eq!(decoded, snapshot);
        assert_eq!(
            decoded.area(),
            Cuboid::from_corners(Vec3::new(2, 3, 4), Vec3::new(3, 4, 5))
        );
    }

    #[test]
    fn snapshot_decode_rejects_invalid_data() {
        let bytes = test_snapshot().encode();

        let mut wrong_magic = bytes.clone();
        wrong_magic[0] = b'X';
        assert!(MapSnapshot::decode(&wrong_magic).is_err());

        assert!(MapSnapshot::decode(&bytes[..bytes.len() - 1]).is_err());
        assert!(MapSnapshot::decode(&[bytes.as_slice(), &[0]].concat()).is_err());
    }

    #[test]
    fn snapshot_file_saves_and_loads() {
        let data_folder = std::env::temp_dir().join(format!(
            "thetowers-snapshot-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&data_folder).expect("create temp dir");
        let data_folder = data_folder.to_string_lossy().into_owned();

        assert_eq!(load_snapshot_file(&data_folder).expect("no file"), None);

        let snapshot = test_snapshot();
        save_snapshot_file(&data_folder, &snapshot).expect("save snapshot");
        assert_eq!(
            load_snapshot_file(&data_folder).expect("load snapshot"),
            Some(snapshot)
        );

        std::fs::remove_dir_all(&data_folder).expect("clean temp dir");
    }

    #[test]
    fn block_state_at_matches_capture_order_and_extracts_chests() {
        let mut snapshot = test_snapshot();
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

    #[test]
    fn dirty_marker_tracks_unclean_arena_state() {
        let data_folder = std::env::temp_dir().join(format!(
            "thetowers-dirty-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        std::fs::create_dir_all(&data_folder).expect("create temp dir");
        let data_folder = data_folder.to_string_lossy().into_owned();

        assert!(!is_arena_dirty(&data_folder));
        clear_arena_dirty(&data_folder).expect("clearing absent marker should succeed");

        mark_arena_dirty(&data_folder).expect("mark dirty");
        assert!(is_arena_dirty(&data_folder));

        clear_arena_dirty(&data_folder).expect("clear dirty");
        assert!(!is_arena_dirty(&data_folder));

        std::fs::remove_dir_all(&data_folder).expect("clean temp dir");
    }
}
