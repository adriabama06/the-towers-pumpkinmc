//! Server-side actions: teleports, scoreboard refreshes and winner handling.

use std::collections::BTreeSet;

use pumpkin_plugin_api::{Player, Server, TextComponent};
use tracing::{error, info};

use crate::state::PluginState;

use super::{
    rules::{TeleportTarget, wait_spawn_target},
    scoreboard::refresh_player_scoreboard,
    snapshot::MapSnapshot,
    team::Team,
};

/// Clears the player's inventory and resets health, hunger and experience.
pub async fn reset_player_state(player: &Player) {
    let inventory = player.get_inventory();
    inventory.clear_all().await;
    inventory.set_cursor_item(None).await;

    player.set_health(player.get_max_health());
    player.set_food_level(20).await;
    player.set_saturation(20.0);
    player.set_exhaustion(0.0);
    player.set_experience_level(0).await;
    player.set_experience_progress(0.0).await;
    player.set_experience_points(0).await;
    player.send_health();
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

    let (enabled, scores, team) = {
        let config = state.config.read().expect("config lock poisoned");
        let game = state.game.lock().expect("game lock poisoned");

        (config.game.enabled, game.scores(), game.team_of(&name))
    };

    refresh_player_scoreboard(player, enabled, scores, team);
}

/// Refreshes the sidebar scoreboard for every online player.
pub fn refresh_all_scoreboards(state: &PluginState, server: &Server) {
    let (enabled, scores, teams) = {
        let config = state.config.read().expect("config lock poisoned");
        let game = state.game.lock().expect("game lock poisoned");
        let (scores, teams) = game.snapshot();

        (config.game.enabled, scores, teams)
    };

    for player in server.get_all_players() {
        let name = player.get_name();
        let team = teams.get(&name).copied();

        refresh_player_scoreboard(&player, enabled, scores, team);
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
pub async fn restore_snapshot(snapshot: &MapSnapshot, server: &Server) {
    let world = server.get_world_by_name(snapshot.world_name()).or_else(|| {
        server
            .get_all_players()
            .first()
            .map(|player| player.get_world())
    });

    let Some(world) = world else {
        error!(
            "Failed to restore game.area: world '{}' is not available",
            snapshot.world_name()
        );
        return;
    };

    match snapshot.restore(&world).await {
        Ok(report) => {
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
        }
        Err(err) => error!("Failed to restore game.area from snapshot: {err}"),
    }
}

/// Announces the winner, restores `game.area`, teleports everyone to the waiting spawn
/// and refreshes scores.
pub async fn finish_game(state: &PluginState, server: &Server, winner: Team) {
    let snapshot = {
        let mut game = state.game.lock().expect("game lock poisoned");
        let snapshot = game.take_map_snapshot();

        if snapshot.is_some() {
            game.set_restoring_map(true);
        }

        snapshot
    };

    server
        .broadcast_message(
            TextComponent::text(&format!("Team {} won the game!", winner.display_name())),
            TextComponent::text("The Towers"),
        )
        .await;

    let wait_target = {
        let config = state.config.read().expect("config lock poisoned");

        wait_spawn_target(&config)
    };

    // Move everyone out of the arena before restoring blocks.
    for player in server.get_all_players() {
        teleport_player(&player, wait_target).await;
    }

    if let Some(snapshot) = snapshot {
        restore_snapshot(&snapshot, server).await;

        state
            .game
            .lock()
            .expect("game lock poisoned")
            .set_restoring_map(false);
    }

    refresh_all_scoreboards(state, server);
}
