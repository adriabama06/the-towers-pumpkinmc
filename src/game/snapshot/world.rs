//! Pumpkin world operations for capturing and restoring [`MapSnapshot`]s.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use pumpkin_plugin_api::{
    Server,
    common::BlockPos as ApiBlockPos,
    world::{BlockFlags, World},
};
use tracing::{info, warn};

use crate::geometry::{Cuboid, Vec3};

use super::{
    MapSnapshot, RestoreReport, SavedChest, SnapshotLayout, clear_arena_dirty, is_arena_dirty,
    load_snapshot_file, save_snapshot_file,
};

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
