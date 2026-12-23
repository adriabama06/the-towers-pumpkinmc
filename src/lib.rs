//! Example Pumpkin plugin: adds the `/prueba` command, which replies to the
//! player with their coordinates and logs a message to the server console.

use pumpkin_plugin_api::{
    Context, Plugin, PluginMetadata, Server,
    command::{Command, CommandError, CommandSender, ConsumedArgs},
    commands::CommandHandler,
    permission::{Permission, PermissionDefault},
    text::TextComponent,
};
use tracing::info;

/// Permission required to run `/prueba`.
const PERMISSION_NODE: &str = "prueba:command.prueba";

struct PruebaCommand;

impl CommandHandler for PruebaCommand {
    async fn handle(
        &self,
        sender: CommandSender,
        _server: Server,
        _args: ConsumedArgs,
    ) -> Result<i32, CommandError> {
        let Some(player) = sender.as_player() else {
            return Err(CommandError::CommandFailed(TextComponent::text(
                "Only players can use /prueba.",
            )));
        };

        let name = player.get_name();
        let (x, y, z) = player.get_position();

        sender.send_message(TextComponent::text(&format!(
            "Your coordinates are: X: {x:.2}, Y: {y:.2}, Z: {z:.2}"
        )));

        info!("Player {name} is at X: {x:.2}, Y: {y:.2}, Z: {z:.2}");

        Ok(1)
    }
}

struct PruebaPlugin;

impl Plugin for PruebaPlugin {
    fn new() -> Self {
        Self
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "prueba".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            authors: vec!["the-towers-pumpkinmc".into()],
            description: "Adds the /prueba command to show the player's coordinates.".into(),
            dependencies: vec![],
            permissions: vec![],
        }
    }

    async fn on_load(&self, context: Context) -> pumpkin_plugin_api::Result<()> {
        context.register_permission(&Permission {
            node: PERMISSION_NODE.into(),
            description: "Allows running the /prueba command".into(),
            default: PermissionDefault::Allow,
            children: Vec::new(),
        })?;

        let command = Command::new(
            &["prueba".to_string()],
            "Shows your current coordinates (X, Y, Z).",
        )
        .execute(PruebaCommand);

        context
            .register_command(command, PERMISSION_NODE.to_string())
            .await;

        info!("Prueba plugin loaded: /prueba command available.");
        Ok(())
    }

    async fn on_unload(&self, _context: Context) -> pumpkin_plugin_api::Result<()> {
        info!("Prueba plugin unloaded.");
        Ok(())
    }
}

pumpkin_plugin_api::register_plugin!(PruebaPlugin);
