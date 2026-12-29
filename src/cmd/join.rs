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

use crate::{
    game::{JoinOutcome, Team, join_team},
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

        match join_team(&self.state, &server, &player, team).await {
            Ok(JoinOutcome::Joined) => {
                sender.send_message(TextComponent::text(&format!(
                    "You joined the {} team.",
                    team.display_name()
                )));

                Ok(1)
            }

            Ok(JoinOutcome::AlreadyOnTeam(current_team)) => {
                sender.send_message(TextComponent::text(&format!(
                    "You are already on the {} team.",
                    current_team.display_name()
                )));

                Ok(1)
            }

            Err(err) => Err(CommandError::CommandFailed(TextComponent::text(
                &err.message(),
            ))),
        }
    }
}
