//! Pumpkin event handler for player movement restrictions and cage scoring.

use std::sync::Arc;

use pumpkin_plugin_api::{
    Server,
    events::{EventHandler, EventRef, PlayerMoveEvent},
};

use crate::{geometry::Vec3, state::PluginState};

use super::super::{
    lifecycle::{MoveEffect, announce_score, broadcast_message},
    player::{apply_loadout, teleport_player},
    rules::{MoveMessage, MoveSound},
    scoreboard::refresh_all_scoreboards,
};

/// Handles player movement restrictions and cage scoring.
pub(super) struct MoveHandler {
    state: Arc<PluginState>,
}

impl MoveHandler {
    pub(super) fn new(state: Arc<PluginState>) -> Self {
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
        let player = data.player;
        let name = player.get_name();

        let (effect, texts, blocked_sound) = {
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
            let blocked_sound = self
                .state
                .sounds
                .read()
                .expect("sounds lock poisoned")
                .blocked
                .clone();
            let effect = self.state.matches.process_move(&config, &name, from, to);

            (effect, texts, blocked_sound)
        };

        if matches!(effect, MoveEffect::Allow) {
            return;
        }

        // Cancel the movement before running any async effect.
        let _ = event.update(|event| event.cancelled = true);

        match effect {
            MoveEffect::Allow => {}

            MoveEffect::ReturnToSpawn {
                target,
                team,
                reset_loadout,
                message,
                sound,
            } => {
                if reset_loadout {
                    apply_loadout(&player, team, &texts).await;
                }

                teleport_player(&player, target).await;

                if let Some(MoveSound::Blocked) = sound {
                    blocked_sound.play(&player);
                }

                if let Some(message) = message {
                    match message {
                        MoveMessage::OwnCage => {
                            player.send_system_message(
                                texts.message_component(&texts.messages.own_cage, &[]),
                                false,
                            );
                        }

                        MoveMessage::LeftMap => {
                            let _ = self.state.matches.take_last_attacker(&name);
                            let broadcast = texts
                                .format_message(&texts.messages.left_map, &[("player", &name)]);
                            broadcast_message(&server, &broadcast);
                        }
                    }
                }
            }

            MoveEffect::Score {
                team,
                scores,
                return_to,
            } => {
                refresh_all_scoreboards(&self.state, &server);
                announce_score(&server, &player, team, scores, &texts);
                teleport_player(&player, return_to).await;
            }

            MoveEffect::Win {
                winner,
                final_scores,
                snapshot,
                dirty_blocks,
            } => {
                self.state
                    .matches
                    .finish_game(
                        &self.state,
                        &server,
                        winner,
                        final_scores,
                        snapshot,
                        dirty_blocks,
                    )
                    .await;
            }
        }
    }
}
