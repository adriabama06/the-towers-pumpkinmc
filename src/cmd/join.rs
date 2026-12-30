//! `/join` team command.

use std::sync::Arc;

use pumpkin_plugin_api::{
    Server,
    command::{
        Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs,
        StringType,
    },
    commands::CommandHandler,
};

use crate::{
    game::{JoinResult, Team},
    state::PluginState,
    text,
};

/// Permission required to run `/join`.
pub const PERMISSION_NODE: &str = "thetowers:command.join";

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
        let texts = self
            .state
            .texts
            .read()
            .expect("texts lock poisoned")
            .clone();

        let team_name = match args.get_value("team") {
            Arg::Simple(value) => value,

            _ => {
                return Err(CommandError::CommandFailed(
                    texts.message_component(&texts.messages.missing_team, &[]),
                ));
            }
        };

        let Some(team) = Team::parse(&team_name) else {
            return Err(CommandError::CommandFailed(
                texts.message_component(&texts.messages.unknown_team, &[]),
            ));
        };

        let Some(player) = sender.as_player() else {
            return Err(CommandError::CommandFailed(
                texts.message_component(&texts.messages.players_only, &[]),
            ));
        };

        match self
            .state
            .matches
            .join_team(&self.state, &server, &player, team)
            .await
        {
            Ok(JoinResult::Joined) => {
                let message = texts.format_message(
                    &texts.messages.joined_team,
                    &[("team", team.display_name())],
                );

                sender.send_message(text::component(&message));

                Ok(1)
            }

            Ok(JoinResult::AlreadyOnTeam(current_team)) => {
                let message = texts.format_message(
                    &texts.messages.already_on_team,
                    &[("team", current_team.display_name())],
                );

                sender.send_message(text::component(&message));

                Ok(1)
            }

            Err(err) => Err(CommandError::CommandFailed(text::component(
                &err.message(&texts),
            ))),
        }
    }
}
