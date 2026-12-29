//! Server-side actions: teleports, loadouts, scoreboard refreshes and winner handling.

use std::collections::BTreeSet;

use pumpkin_plugin_api::{
    ItemStack, ItemStackExt, Player, Server,
    data_components::DataComponent,
    world::{EquipmentSlot, World},
};
use tracing::{error, info};

use crate::{
    geometry::Cuboid,
    state::PluginState,
    text::{self, Texts},
};

use super::{
    rules::{TeleportTarget, team_spawn_target, wait_spawn_target},
    scoreboard::refresh_player_scoreboard,
    snapshot::{MapSnapshot, load_snapshot_file, save_snapshot_file},
    team::{Scores, Team},
};

/// Summary of a snapshot captured with `/towers save`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedSnapshot {
    pub blocks: usize,
    pub block_entities: usize,
}

/// Result of asking to join a team.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinOutcome {
    Joined,
    AlreadyOnTeam(Team),
}

/// Reasons a player cannot join a team right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinError {
    Disabled,
    RestoringMap,
    TeamChangeNotAllowed(Team),
    SnapshotFailed(String),
}

impl JoinError {
    pub fn message(&self, texts: &Texts) -> String {
        match self {
            Self::Disabled => texts.format_message(&texts.messages.game_disabled, &[]),
            Self::RestoringMap => texts.format_message(&texts.messages.restoring_map, &[]),
            Self::TeamChangeNotAllowed(team) => texts.format_message(
                &texts.messages.team_change_not_allowed,
                &[("team", team.display_name())],
            ),
            Self::SnapshotFailed(err) => {
                texts.format_message(&texts.messages.snapshot_failed, &[("error", err)])
            }
        }
    }
}

/// Clears the player's inventory, equipment and status, restoring full health and hunger.
pub async fn reset_player_state(player: &Player) {
    // Clear equipped items first so tracking players receive the equipment update too.
    if let Some(living) = player.as_entity().as_living() {
        living.clear_equipment();
    }

    let inventory = player.get_inventory();
    inventory.clear_all().await;
    inventory.set_cursor_item(None).await;

    player.set_health(player.get_max_health());
    player.set_absorption(0.0);
    player.set_food_level(20).await;
    player.set_saturation(20.0);
    player.set_exhaustion(0.0);
    player.set_experience_level(0).await;
    player.set_experience_progress(0.0).await;
    player.set_experience_points(0).await;
    player.send_health();
}

async fn dyed_leather_piece(item: &str, color: i32) -> ItemStack {
    let stack = ItemStack::of(item, 1);
    stack
        .set_component(DataComponent::DyedColor, color.to_be_bytes().to_vec())
        .await;
    stack
}

/// Clears the player and equips one dyed leather piece in every armor slot.
pub async fn apply_team_loadout(player: &Player, team: Team) {
    reset_player_state(player).await;

    let color = team.armor_color();
    let boots = dyed_leather_piece("leather_boots", color).await;
    let leggings = dyed_leather_piece("leather_leggings", color).await;
    let chestplate = dyed_leather_piece("leather_chestplate", color).await;
    let helmet = dyed_leather_piece("leather_helmet", color).await;

    // The API order for armor contents is [boots, leggings, chestplate, helmet].
    let inventory = player.get_inventory();
    inventory
        .set_armor_contents(vec![
            Some(boots),
            Some(leggings),
            Some(chestplate),
            Some(helmet),
        ])
        .await;

    // Also broadcast the equipment (and apply armor modifiers) to nearby players.
    if let Some(living) = player.as_entity().as_living() {
        for (slot, item) in [
            (EquipmentSlot::Feet, inventory.get_boots()),
            (EquipmentSlot::Legs, inventory.get_leggings()),
            (EquipmentSlot::Chest, inventory.get_chestplate()),
            (EquipmentSlot::Head, inventory.get_helmet()),
        ] {
            if let Some(item) = item {
                living.set_equipment(slot, Some(item)).await;
            }
        }
    }
}

async fn lobby_item(item: &str, display_name: &str) -> ItemStack {
    let stack = ItemStack::of(item, 1);
    stack
        .set_custom_name(Some(text::item_name_component(display_name)))
        .await;
    stack
}

/// Clears the player and gives the configured lobby team selection items in hotbar slots 4 and 6.
pub async fn apply_wait_loadout(player: &Player, texts: &Texts) {
    reset_player_state(player).await;

    let blue = lobby_item("blue_concrete", &texts.items.blue).await;
    let red = lobby_item("red_concrete", &texts.items.red).await;

    // Blue goes in hotbar slot 4 and red in slot 6; players are free to move them later.
    player
        .set_inventory_item(Team::Blue.lobby_slot(), Some(blue))
        .await;
    player
        .set_inventory_item(Team::Red.lobby_slot(), Some(red))
        .await;
}

/// Applies the wait-area kit for unassigned players or team armor for assigned players.
pub async fn apply_loadout(player: &Player, team: Option<Team>, texts: &Texts) {
    match team {
        Some(team) => apply_team_loadout(player, team).await,
        None => apply_wait_loadout(player, texts).await,
    }
}

/// Clears, resets, equips the matching loadout and teleports the player to `target`.
pub async fn reset_player_at_spawn(
    player: &Player,
    team: Option<Team>,
    target: TeleportTarget,
    texts: &Texts,
) {
    apply_loadout(player, team, texts).await;
    teleport_player(player, target).await;
}

/// Captures the current `game.area` and overwrites the saved snapshot file.
///
/// When a match is in progress, its in-memory snapshot is updated as well so the final
/// restore uses the newly saved area.
pub fn save_game_area_snapshot(
    state: &PluginState,
    world: &World,
) -> Result<SavedSnapshot, String> {
    let area = {
        let config = state.config.read().expect("config lock poisoned");

        config.game.area
    };

    let mut game = state.game.lock().expect("game lock poisoned");

    if game.is_restoring_map() {
        return Err("the map is being restored".into());
    }

    let snapshot = MapSnapshot::capture(world, area)?;
    let report = SavedSnapshot {
        blocks: snapshot.block_count(),
        block_entities: snapshot.block_entity_count(),
    };

    save_snapshot_file(&state.data_folder, &snapshot)?;

    if game.has_map_snapshot() {
        game.set_map_snapshot(snapshot);
    }

    Ok(report)
}

/// Loads the persisted snapshot for a new match, restoring the world from it.
///
/// If no snapshot file exists yet, the current state of `game_area` is captured and
/// written to the plugin data folder so future matches can restore it.
async fn prepare_match_snapshot(
    state: &PluginState,
    server: &Server,
    world: &World,
    game_area: Cuboid,
) -> Result<MapSnapshot, String> {
    match load_snapshot_file(&state.data_folder)? {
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

            restore_snapshot(&snapshot, server).await?;

            Ok(snapshot)
        }

        None => {
            let snapshot = MapSnapshot::capture(world, game_area)?;

            save_snapshot_file(&state.data_folder, &snapshot)?;

            info!(
                "Created saved game.area snapshot: {} blocks, {} block entities",
                snapshot.block_count(),
                snapshot.block_entity_count()
            );

            Ok(snapshot)
        }
    }
}

/// Joins a team and prepares the player, loading or creating the map snapshot on the first join.
pub async fn join_team(
    state: &PluginState,
    server: &Server,
    player: &Player,
    team: Team,
) -> Result<JoinOutcome, JoinError> {
    let (target, game_area) = {
        let config = state.config.read().expect("config lock poisoned");

        if !config.game.enabled {
            return Err(JoinError::Disabled);
        }

        (team_spawn_target(&config, team), config.game.area)
    };

    let player_name = player.get_name();
    let world = player.get_world();

    let prepare_snapshot = {
        let mut game = state.game.lock().expect("game lock poisoned");

        if game.is_restoring_map() {
            return Err(JoinError::RestoringMap);
        }

        match game.team_of(&player_name) {
            Some(current_team) if current_team == team => {
                return Ok(JoinOutcome::AlreadyOnTeam(current_team));
            }

            Some(current_team) => {
                return Err(JoinError::TeamChangeNotAllowed(current_team));
            }

            None => {}
        }

        if game.has_map_snapshot() {
            false
        } else {
            // Reserve snapshot preparation so another join cannot start a second one.
            game.set_restoring_map(true);
            true
        }
    };

    let prepared_snapshot = if prepare_snapshot {
        match prepare_match_snapshot(state, server, &world, game_area).await {
            Ok(snapshot) => Some(snapshot),

            Err(err) => {
                state
                    .game
                    .lock()
                    .expect("game lock poisoned")
                    .set_restoring_map(false);
                error!("Failed to prepare game.area snapshot for the new match: {err}");

                return Err(JoinError::SnapshotFailed(err));
            }
        }
    } else {
        None
    };

    let join_result = {
        let mut game = state.game.lock().expect("game lock poisoned");

        if !prepare_snapshot && game.is_restoring_map() {
            return Err(JoinError::RestoringMap);
        }

        if let Some(snapshot) = prepared_snapshot {
            game.set_map_snapshot(snapshot);
        }

        let result = match game.join_team(&player_name, team) {
            Ok(()) => Ok(JoinOutcome::Joined),
            Err(current_team) if current_team == team => {
                Ok(JoinOutcome::AlreadyOnTeam(current_team))
            }
            Err(current_team) => Err(JoinError::TeamChangeNotAllowed(current_team)),
        };

        if prepare_snapshot {
            game.set_restoring_map(false);
        }

        result
    }?;

    if join_result == JoinOutcome::Joined {
        let texts = state.texts.read().expect("texts lock poisoned").clone();

        reset_player_at_spawn(player, Some(team), target, &texts).await;
        refresh_all_scoreboards(state, server);
    }

    Ok(join_result)
}

/// Computes the current team and spawn for a player respawning after death.
///
/// Returns `None` while the game is disabled so vanilla death handling stays untouched.
pub fn respawn_target(
    state: &PluginState,
    player: &Player,
) -> Option<(Option<Team>, TeleportTarget)> {
    let config = state.config.read().expect("config lock poisoned");

    if !config.game.enabled {
        return None;
    }

    let team = {
        let game = state.game.lock().expect("game lock poisoned");

        game.team_of(&player.get_name())
    };

    let target = match team {
        Some(team) => team_spawn_target(&config, team),
        None => wait_spawn_target(&config),
    };

    Some((team, target))
}

/// Respawns the player immediately with the same cleanup/teleport/equip flow as leaving
/// `game.area`.
pub async fn respawn_player(
    player: &Player,
    team: Option<Team>,
    target: TeleportTarget,
    texts: &Texts,
) {
    player.respawn().await;
    reset_player_at_spawn(player, team, target, texts).await;
}

/// Keeps a waiting-area player at full health, food and saturation.
pub async fn keep_wait_player_full(player: &Player) {
    let max_health = player.get_max_health();
    let mut changed = false;

    if player.get_health() < max_health {
        player.set_health(max_health);
        changed = true;
    }

    if player.get_food_level() < 20 {
        player.set_food_level(20).await;
        changed = true;
    }

    if player.get_saturation() < 20.0 {
        player.set_saturation(20.0);
        changed = true;
    }

    if player.get_exhaustion() > 0.0 {
        player.set_exhaustion(0.0);
        changed = true;
    }

    if changed {
        player.send_health();
    }
}

/// Refreshes the sidebar scoreboard for one player.
pub fn refresh_scoreboard(state: &PluginState, player: &Player) {
    let name = player.get_name();
    let enabled = state
        .config
        .read()
        .expect("config lock poisoned")
        .game
        .enabled;
    let texts = state.texts.read().expect("texts lock poisoned").clone();
    let (scores, team) = {
        let game = state.game.lock().expect("game lock poisoned");

        (game.scores(), game.team_of(&name))
    };

    refresh_player_scoreboard(player, enabled, &texts, scores, team);
}

/// Refreshes the sidebar scoreboard for every online player.
pub fn refresh_all_scoreboards(state: &PluginState, server: &Server) {
    let enabled = state
        .config
        .read()
        .expect("config lock poisoned")
        .game
        .enabled;
    let texts = state.texts.read().expect("texts lock poisoned").clone();
    let (scores, teams) = {
        let game = state.game.lock().expect("game lock poisoned");

        game.snapshot()
    };

    for player in server.get_all_players() {
        let name = player.get_name();
        let team = teams.get(&name).copied();

        refresh_player_scoreboard(&player, enabled, &texts, scores, team);
    }
}

/// Teleports a player in their current world with the given orientation.
///
/// Fall distance and velocity are cleared before and after the teleport so a player who
/// was falling does not receive fall damage at the destination.
pub async fn teleport_player(player: &Player, target: TeleportTarget) {
    let world = player.get_world();
    let entity = player.as_entity();

    entity.set_velocity((0.0, 0.0, 0.0));
    entity.set_fall_distance(0.0);

    player
        .teleport(
            (target.position.x, target.position.y, target.position.z),
            Some(target.yaw),
            Some(target.pitch),
            world,
        )
        .await;

    entity.set_velocity((0.0, 0.0, 0.0));
    entity.set_fall_distance(0.0);
}

/// Restores a saved snapshot into its world and removes non-player entities.
pub async fn restore_snapshot(snapshot: &MapSnapshot, server: &Server) -> Result<(), String> {
    let world = server.get_world_by_name(snapshot.world_name()).or_else(|| {
        server
            .get_all_players()
            .first()
            .map(|player| player.get_world())
    });

    let world =
        world.ok_or_else(|| format!("world '{}' is not available", snapshot.world_name()))?;

    let report = snapshot.restore(&world).await?;

    info!(
        "Restored game.area from snapshot: {} changed blocks, {} block entities restored",
        report.changed_blocks, report.restored_block_entities
    );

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
        "Removed {removed_entities} non-player entities from world '{}' while restoring game.area",
        snapshot.world_name()
    );

    Ok(())
}

/// Sends the score notification to the scoring player and the other online players.
pub fn announce_score(server: &Server, scorer: &Player, team: Team, scores: Scores, texts: &Texts) {
    let player_name = scorer.get_name();
    let blue = scores.get(Team::Blue).to_string();
    let red = scores.get(Team::Red).to_string();
    let team_name = team.display_name();

    let personal = texts.format_message(
        &texts.messages.scored_point,
        &[("team", team_name), ("blue", &blue), ("red", &red)],
    );
    scorer.send_system_message(text::component(&personal), false);

    let broadcast = texts.format_message(
        &texts.messages.team_scored,
        &[
            ("player", &player_name),
            ("team", team_name),
            ("blue", &blue),
            ("red", &red),
        ],
    );

    for player in server.get_all_players() {
        if player.get_name() == player_name {
            continue;
        }

        player.send_system_message(text::component(&broadcast), false);
    }
}

/// Announces the winner and final score, restores `game.area`, teleports everyone to the
/// waiting spawn and refreshes scores.
pub async fn finish_game(state: &PluginState, server: &Server, winner: Team, final_scores: Scores) {
    let snapshot = {
        let mut game = state.game.lock().expect("game lock poisoned");
        let snapshot = game.take_map_snapshot();

        if snapshot.is_some() {
            game.set_restoring_map(true);
        }

        snapshot
    };

    let (wait_target, texts) = {
        let config = state.config.read().expect("config lock poisoned");
        let texts = state.texts.read().expect("texts lock poisoned").clone();

        (wait_spawn_target(&config), texts)
    };

    let blue = final_scores.get(Team::Blue).to_string();
    let red = final_scores.get(Team::Red).to_string();

    let winner_message = texts.format_message(
        &texts.messages.winner,
        &[
            ("team", winner.display_name()),
            ("blue", &blue),
            ("red", &red),
        ],
    );

    for player in server.get_all_players() {
        player.send_system_message(text::component(&winner_message), false);
    }

    // Move everyone out of the arena and restore the lobby kit before restoring blocks.
    for player in server.get_all_players() {
        reset_player_at_spawn(&player, None, wait_target, &texts).await;
    }

    if let Some(snapshot) = snapshot {
        if let Err(err) = restore_snapshot(&snapshot, server).await {
            error!("Failed to restore game.area from snapshot: {err}");
        }

        state
            .game
            .lock()
            .expect("game lock poisoned")
            .set_restoring_map(false);
    }

    refresh_all_scoreboards(state, server);
}

/// Resets the match when no player remains on either team, restoring `game.area`.
pub async fn reset_if_no_team_players(state: &PluginState, server: &Server) {
    let snapshot = {
        let mut game = state.game.lock().expect("game lock poisoned");

        if !game.should_reset_without_team_players() {
            return;
        }

        let snapshot = game.take_map_snapshot();

        if snapshot.is_some() {
            game.set_restoring_map(true);
        }

        game.reset();

        snapshot
    };

    info!("No players remain on either team; resetting the match");

    if let Some(snapshot) = snapshot {
        if let Err(err) = restore_snapshot(&snapshot, server).await {
            error!("Failed to restore game.area while resetting the match: {err}");
        }

        state
            .game
            .lock()
            .expect("game lock poisoned")
            .set_restoring_map(false);
    }

    refresh_all_scoreboards(state, server);
}
