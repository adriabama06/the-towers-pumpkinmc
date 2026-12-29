//! `/join` team command.

use std::sync::Arc;

use pumpkin_plugin_api::{
    Server,
    command::{
        Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs,
        StringType,
    },
    commands::CommandHandler,
    text::TextComponent,
};
use tracing::{error, info};

use crate::{
    game::{MapSnapshot, Team, team_spawn_target, teleport_player},
    state::PluginState,
};

/// Permission required to run `/join`.
pub const PERMISSION_NODE: &str = "prueba:command.join";

pub fn command(state: Arc<PluginState>) -> Command {
    Command::new(&["join".to_string()], "Join a team.").then(
        CommandNode::argument("team", &ArgumentType::String(StringType::SingleWord))
            .execute(JoinCommand { state }),
    )
}

struct JoinCommand {
    state: Arc<PluginState>,
}

impl CommandHandler for JoinCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let team_name = match args.get_value("team") {
            Arg::Simple(value) => value,

            _ => {
                return Err(CommandError::CommandFailed(TextComponent::text(
                    "Missing or invalid team.",
                )));
            }
        };

        let Some(team) = Team::parse(&team_name) else {
            return Err(CommandError::CommandFailed(TextComponent::text(
                "Unknown team. Use '/join blue' or '/join red'.",
            )));
        };

        let Some(player) = sender.as_player() else {
            return Err(CommandError::CommandFailed(TextComponent::text(
                "Only players can join a team.",
            )));
        };

        let (target, game_area) = {
            let config = self.state.config.read().expect("config lock poisoned");

            if !config.game.enabled {
                return Err(CommandError::CommandFailed(TextComponent::text(
                    "The game is currently disabled.",
                )));
            }

            (team_spawn_target(&config, team), config.game.area)
        };

        let player_name = player.get_name();
        let world = player.get_world();

        let join_result = {
            let mut game = self.state.game.lock().expect("game lock poisoned");

            if game.is_restoring_map() {
                return Err(CommandError::CommandFailed(TextComponent::text(
                    "The map is being restored. Try again in a moment.",
                )));
            }

            match game.join_team(&player_name, team) {
                Ok(()) => {
                    // The first team join of a match captures the original state of game.area.
                    if !game.has_map_snapshot() {
                        match MapSnapshot::capture(&world, game_area) {
                            Ok(snapshot) => {
                                info!(
                                    "Saved game.area snapshot: {} blocks, {} block entities",
                                    snapshot.block_count(),
                                    snapshot.block_entity_count()
                                );

                                game.set_map_snapshot(snapshot);
                            }

                            Err(err) => {
                                game.remove_player(&player_name);

                                error!("Failed to snapshot game.area for the new match: {err}");

                                return Err(CommandError::CommandFailed(TextComponent::text(
                                    &format!("Failed to snapshot game.area: {err}"),
                                )));
                            }
                        }
                    }

                    Ok(())
                }

                Err(current_team) => Err(current_team),
            }
        };

        if let Err(current_team) = join_result {
            if current_team == team {
                sender.send_message(TextComponent::text(&format!(
                    "You are already on the {} team.",
                    current_team.display_name()
                )));

                return Ok(1);
            }

            return Err(CommandError::CommandFailed(TextComponent::text(&format!(
                "You are already on the {} team and cannot change teams.",
                current_team.display_name()
            ))));
        }

        teleport_player(&player, target).await;
        crate::game::refresh_all_scoreboards(&self.state, &server);

        sender.send_message(TextComponent::text(&format!(
            "You joined the {} team.",
            team.display_name()
        )));

        Ok(1)
    }
}
