//! Pumpkin event handlers for players joining and leaving the server.

use std::sync::Arc;

use pumpkin_plugin_api::{
    Context, EventPriority, Server,
    events::{EventHandler, EventRef, PlayerJoinEvent, PlayerLeaveEvent},
};

use crate::state::PluginState;

use super::super::{
    player::reset_player_at_spawn,
    rules::wait_spawn_target,
    scoreboard::{refresh_all_scoreboards, refresh_scoreboard},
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

        let config = self.state.config();
        let wait_target = config.game.enabled.then(|| wait_spawn_target(&config));

        if let Some(target) = wait_target {
            let texts = self.state.texts();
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

        let removed = self.state.matches.remove_player(&name);
        self.state
            .matches
            .reset_if_no_team_players(&self.state, &server)
            .await;

        if removed {
            refresh_all_scoreboards(&self.state, &server);
        }
    }
}

pub(super) fn register(context: &Context, state: &Arc<PluginState>) {
    context.register_event_handler::<PlayerJoinEvent, _>(
        JoinHandler::new(Arc::clone(state)),
        EventPriority::Normal,
        false,
    );
    context.register_event_handler::<PlayerLeaveEvent, _>(
        LeaveHandler::new(Arc::clone(state)),
        EventPriority::Normal,
        false,
    );
}
