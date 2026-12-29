//! Pumpkin event handlers for joining, leaving and movement.

use std::sync::Arc;

use pumpkin_plugin_api::{
    Player, Server,
    events::{EventHandler, EventRef, PlayerJoinEvent, PlayerLeaveEvent, PlayerMoveEvent},
};

use crate::{geometry::Vec3, state::PluginState};

use super::{
    actions::{
        announce_score, apply_loadout, finish_game, refresh_all_scoreboards, refresh_scoreboard,
        reset_if_no_team_players, reset_player_at_spawn, teleport_player,
    },
    rules::{MoveMessage, evaluate_move, wait_spawn_target},
};

/// Handles players joining the server.
pub struct JoinHandler {
    state: Arc<PluginState>,
}

impl JoinHandler {
    pub fn new(state: Arc<PluginState>) -> Self {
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

        self.state
            .game
            .lock()
            .expect("game lock poisoned")
            .remove_player(&name);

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
pub struct LeaveHandler {
    state: Arc<PluginState>,
}

impl LeaveHandler {
    pub fn new(state: Arc<PluginState>) -> Self {
        Self { state }
    }
}

impl EventHandler<PlayerLeaveEvent> for LeaveHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerLeaveEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let name = data.player.get_name();

        self.state
            .game
            .lock()
            .expect("game lock poisoned")
            .remove_player(&name);

        reset_if_no_team_players(&self.state, &server).await;
    }
}

/// Handles player movement restrictions and cage scoring.
pub struct MoveHandler {
    state: Arc<PluginState>,
}

impl MoveHandler {
    pub fn new(state: Arc<PluginState>) -> Self {
        Self { state }
    }
}

impl EventHandler<PlayerMoveEvent> for MoveHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerMoveEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let from = Vec3::<f64>::new(
            data.from_position.0,
            data.from_position.1,
            data.from_position.2,
        );
        let to = Vec3::<f64>::new(data.to_position.0, data.to_position.1, data.to_position.2);
        let player: Player = data.player;
        let name = player.get_name();

        let (outcome, team, texts) = {
            let config = self.state.config.read().expect("config lock poisoned");

            if !config.game.enabled {
                return;
            }

            let texts = self
                .state
                .texts
                .read()
                .expect("texts lock poisoned")
                .clone();
            let mut game = self.state.game.lock().expect("game lock poisoned");
            let team = game.team_of(&name);
            let outcome = evaluate_move(&config, &mut game, &name, from, to);

            (outcome, team, texts)
        };

        if outcome.reset_player || outcome.teleport_to.is_some() || outcome.winner.is_some() {
            let _ = event.update(|event| event.cancelled = true);
        }

        if outcome.scored.is_some() {
            refresh_all_scoreboards(&self.state, &server);
        }

        if let (Some(team), Some(scores)) = (outcome.scored, outcome.scores) {
            announce_score(&server, &player, team, scores, &texts);
        }

        if let (Some(winner), Some(final_scores)) = (outcome.winner, outcome.scores) {
            finish_game(&self.state, &server, winner, final_scores).await;
            return;
        }

        if outcome.reset_player {
            apply_loadout(&player, team, &texts).await;
        }

        if let Some(target) = outcome.teleport_to {
            teleport_player(&player, target).await;
        }

        if let Some(message) = outcome.message {
            let template = match message {
                MoveMessage::OwnCage => &texts.messages.own_cage,
            };

            player.send_system_message(texts.message_component(template, &[]), false);
        }
    }
}
