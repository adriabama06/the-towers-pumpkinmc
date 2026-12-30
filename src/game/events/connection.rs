//! Pumpkin event handlers for players joining and leaving the server.

use std::sync::Arc;

use pumpkin_plugin_api::{
    Server,
    events::{EventHandler, EventRef, PlayerJoinEvent, PlayerLeaveEvent},
};

use crate::state::PluginState;

use super::super::{
    player::reset_player_at_spawn, rules::wait_spawn_target, scoreboard::refresh_scoreboard,
};

/// Handles players joining the server.
pub(super) struct JoinHandler {
    state: Arc<PluginState>,
}

impl JoinHandler {
    pub(super) fn new(state: Arc<PluginState>) -> Self {
        Self { state }
    }
}

impl EventHandler<PlayerJoinEvent> for JoinHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerJoinEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let player = data.player;
        let name = player.get_name();

        self.state.matches.remove_player(&name);

        let (wait_target, texts) = {
            let config = self.state.config.read().expect("config lock poisoned");
            let texts = self
                .state
                .texts
                .read()
                .expect("texts lock poisoned")
                .clone();

            (
                config.game.enabled.then(|| wait_spawn_target(&config)),
                texts,
            )
        };

        if let Some(target) = wait_target {
            reset_player_at_spawn(&player, None, target, &texts).await;
        }

        refresh_scoreboard(&self.state, &player);
    }
}

/// Handles players leaving the server.
pub(super) struct LeaveHandler {
    state: Arc<PluginState>,
}

impl LeaveHandler {
    pub(super) fn new(state: Arc<PluginState>) -> Self {
        Self { state }
    }
}

impl EventHandler<PlayerLeaveEvent> for LeaveHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let name = data.player.get_name();

        self.state.matches.remove_player(&name);
        self.state
            .matches
            .reset_if_no_team_players(&self.state, &server)
            .await;
    }
}
