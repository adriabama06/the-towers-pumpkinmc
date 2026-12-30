//! `/towers` configuration commands.

use std::sync::Arc;

use pumpkin_plugin_api::{
    Server,
    command::{
        Arg, ArgumentType, Command, CommandError, CommandNode, CommandSender, ConsumedArgs,
        StringType,
    },
    commands::CommandHandler,
};
use tracing::{error, info};

use crate::{config, sounds, state::PluginState, text};

/// Permission required to run `/towers`.
pub const PERMISSION_NODE: &str = "thetowers:command.towers";

pub fn command(state: Arc<PluginState>) -> Command {
    let config_node = CommandNode::literal("config").execute(TowersConfigCommand {
        state: Arc::clone(&state),
    });

    let reload = CommandNode::literal("reload").execute(TowersReloadCommand {
        state: Arc::clone(&state),
    });

    let save = CommandNode::literal("save").execute(TowersSaveCommand {
        state: Arc::clone(&state),
    });

    let set = CommandNode::literal("set").then(
        CommandNode::argument("key", &ArgumentType::String(StringType::SingleWord)).then(
            CommandNode::argument("value", &ArgumentType::String(StringType::Greedy)).execute(
                TowersSetCommand {
                    state: Arc::clone(&state),
                },
            ),
        ),
    );

    Command::new(&["towers".to_string()], "The Towers plugin commands.")
        .execute(TowersVersionCommand {
            state: Arc::clone(&state),
        })
        .then(config_node)
        .then(reload)
        .then(save)
        .then(set)
}

struct TowersVersionCommand {
    state: Arc<PluginState>,
}

impl CommandHandler for TowersVersionCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let texts = self
            .state
            .texts
            .read()
            .expect("texts lock poisoned")
            .clone();
        let message = texts.format_message(
            &texts.messages.version,
            &[("version", env!("CARGO_PKG_VERSION"))],
        );

        sender.send_message(text::component(&message));

        Ok(1)
    }
}

struct TowersConfigCommand {
    state: Arc<PluginState>,
}

impl CommandHandler for TowersConfigCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let config = self.state.config.read().expect("config lock poisoned");
        let texts = self
            .state
            .texts
            .read()
            .expect("texts lock poisoned")
            .clone();

        for line in config.summary().split(" | ") {
            sender.send_message(texts.prefixed_component(line));
        }

        Ok(1)
    }
}

struct TowersSetCommand {
    state: Arc<PluginState>,
}

impl CommandHandler for TowersSetCommand {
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

        let key = match args.get_value("key") {
            Arg::Simple(value) => value,

            _ => {
                return Err(CommandError::CommandFailed(
                    texts.message_component(&texts.messages.missing_key, &[]),
                ));
            }
        };

        let mut value = match args.get_value("value") {
            Arg::Simple(value) => value,

            _ => {
                return Err(CommandError::CommandFailed(
                    texts.message_component(&texts.messages.missing_value, &[]),
                ));
            }
        };

        if value.contains("player.position") {
            let Some(player) = sender.as_player() else {
                return Err(CommandError::CommandFailed(
                    texts.message_component(&texts.messages.player_position_only, &[]),
                ));
            };

            let (x, y, z) = player.get_position();

            let replacement = if config::uses_integer_coordinates(&key) {
                format!(
                    "{} {} {}",
                    x.floor() as i64,
                    y.floor() as i64,
                    z.floor() as i64
                )
            } else {
                format!("{x} {y} {z}")
            };

            value = value.replace("player.position", &replacement);
        }

        let data_folder = &self.state.data_folder;

        match config::set_value(data_folder, &key, &value) {
            Ok(new_config) => {
                let summary = new_config.summary();

                *self.state.config.write().expect("config lock poisoned") = new_config;

                crate::game::refresh_all_scoreboards(&self.state, &server);

                info!("Updated configuration '{key}' to '{value}'");

                let message = texts
                    .format_message(&texts.messages.updated, &[("key", &key), ("value", &value)]);
                sender.send_message(text::component(&message));

                for line in summary.split(" | ") {
                    sender.send_message(texts.prefixed_component(line));
                }

                Ok(1)
            }

            Err(err) => {
                error!("Failed to update configuration: {err}");

                let message =
                    texts.format_message(&texts.messages.update_failed, &[("error", &err)]);
                Err(CommandError::CommandFailed(text::component(&message)))
            }
        }
    }
}

struct TowersSaveCommand {
    state: Arc<PluginState>,
}

impl CommandHandler for TowersSaveCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let texts = self
            .state
            .texts
            .read()
            .expect("texts lock poisoned")
            .clone();

        let world = match sender.as_player() {
            Some(player) => Some(player.get_world()),
            None => server.get_all_worlds().into_iter().next(),
        };

        let Some(world) = world else {
            let error = "no world is available";
            error!("Failed to save game.area snapshot: {error}");

            let message = texts.format_message(&texts.messages.save_failed, &[("error", error)]);
            return Err(CommandError::CommandFailed(text::component(&message)));
        };

        match self
            .state
            .matches
            .save_game_area_snapshot(&self.state, &world)
        {
            Ok(report) => {
                let blocks = report.blocks.to_string();
                let entities = report.block_entities.to_string();

                info!("Saved game.area snapshot: {blocks} blocks, {entities} block entities");

                let message = texts.format_message(
                    &texts.messages.saved,
                    &[("blocks", &blocks), ("entities", &entities)],
                );
                sender.send_message(text::component(&message));

                Ok(1)
            }

            Err(err) => {
                error!("Failed to save game.area snapshot: {err}");

                let message = texts.format_message(&texts.messages.save_failed, &[("error", &err)]);
                Err(CommandError::CommandFailed(text::component(&message)))
            }
        }
    }
}

struct TowersReloadCommand {
    state: Arc<PluginState>,
}

impl CommandHandler for TowersReloadCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let data_folder = &self.state.data_folder;
        let previous_texts = self
            .state
            .texts
            .read()
            .expect("texts lock poisoned")
            .clone();
        let config_result = config::load(data_folder);
        let text_result = text::load(data_folder);
        let sounds_result = sounds::load(data_folder);

        match (config_result, text_result, sounds_result) {
            (Ok(new_config), Ok(new_texts), Ok(new_sounds)) => {
                let summary = new_config.summary();

                *self.state.config.write().expect("config lock poisoned") = new_config;
                *self.state.texts.write().expect("texts lock poisoned") = new_texts.clone();
                *self.state.sounds.write().expect("sounds lock poisoned") = new_sounds;

                crate::game::refresh_all_scoreboards(&self.state, &server);

                info!(
                    "Reloaded configuration, texts and sounds from {data_folder}/{}, {} and {}: {summary}",
                    config::CONFIG_FILE_NAME,
                    text::TEXT_FILE_NAME,
                    sounds::SOUNDS_FILE_NAME
                );

                sender.send_message(
                    new_texts.message_component(&new_texts.messages.config_reloaded, &[]),
                );

                for line in summary.split(" | ") {
                    sender.send_message(new_texts.prefixed_component(line));
                }

                Ok(1)
            }

            (Err(err), _, _) | (_, Err(err), _) | (_, _, Err(err)) => {
                error!("Failed to reload configuration, texts or sounds: {err}");

                let message = previous_texts
                    .format_message(&previous_texts.messages.reload_failed, &[("error", &err)]);
                Err(CommandError::CommandFailed(text::component(&message)))
            }
        }
    }
}
