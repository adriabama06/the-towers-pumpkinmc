//! Server-side actions: teleports, scoreboard refreshes and winner handling.

use pumpkin_plugin_api::{Player, Server, TextComponent};

use crate::state::PluginState;

use super::{
    rules::{TeleportTarget, wait_spawn_target},
    scoreboard::refresh_player_scoreboard,
    team::Team,
};

/// Refreshes the sidebar scoreboard for one player.
pub fn refresh_scoreboard(state: &PluginState, player: &Player) {
    let name = player.get_name();

    let (enabled, scores, team) = {
        let config = state.config.read().expect("config lock poisoned");
        let game = state.game.lock().expect("game lock poisoned");

        (config.game_enabled, game.scores(), game.team_of(&name))
    };

    refresh_player_scoreboard(player, enabled, scores, team);
}

/// Refreshes the sidebar scoreboard for every online player.
pub fn refresh_all_scoreboards(state: &PluginState, server: &Server) {
    let (enabled, scores, teams) = {
        let config = state.config.read().expect("config lock poisoned");
        let game = state.game.lock().expect("game lock poisoned");
        let (scores, teams) = game.snapshot();

        (config.game_enabled, scores, teams)
    };

    for player in server.get_all_players() {
        let name = player.get_name();
        let team = teams.get(&name).copied();

        refresh_player_scoreboard(&player, enabled, scores, team);
    }
}

/// Teleports a player in their current world with the given orientation.
pub async fn teleport_player(player: &Player, target: TeleportTarget) {
    let world = player.get_world();

    player
        .teleport(
            (target.position.x, target.position.y, target.position.z),
            Some(target.yaw),
            Some(target.pitch),
            world,
        )
        .await;
}

/// Announces the winning team, teleports everyone to the waiting spawn and refreshes scores.
pub async fn finish_game(state: &PluginState, server: &Server, winner: Team) {
    let wait_target = {
        let config = state.config.read().expect("config lock poisoned");

        wait_spawn_target(&config)
    };

    server
        .broadcast_message(
            TextComponent::text(&format!("Team {} won the game!", winner.display_name())),
            TextComponent::text("The Towers"),
        )
        .await;

    for player in server.get_all_players() {
        teleport_player(&player, wait_target).await;
    }

    refresh_all_scoreboards(state, server);
}
