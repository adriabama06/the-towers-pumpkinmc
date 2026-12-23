//! Plugin de ejemplo para Pumpkin: añade el comando `/prueba`, que responde al
//! jugador con sus coordenadas y deja un aviso en la consola del servidor.

use pumpkin_plugin_api::{
    Context, Plugin, PluginMetadata, Server,
    command::{Command, CommandError, CommandSender, ConsumedArgs},
    commands::CommandHandler,
    permission::{Permission, PermissionDefault},
    text::TextComponent,
};
use tracing::info;

/// Permiso necesario para ejecutar `/prueba`.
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
                "Solo los jugadores pueden usar /prueba.",
            )));
        };

        let name = player.get_name();
        let (x, y, z) = player.get_position();

        sender.send_message(TextComponent::text(&format!(
            "Tus coordenadas son: X: {x:.2}, Y: {y:.2}, Z: {z:.2}"
        )));

        info!("Jugador {name} esta en X: {x:.2}, Y: {y:.2}, Z: {z:.2}");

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
            description: "Añade el comando /prueba para mostrar las coordenadas del jugador."
                .into(),
            dependencies: vec![],
            permissions: vec![],
        }
    }

    async fn on_load(&self, context: Context) -> pumpkin_plugin_api::Result<()> {
        context.register_permission(&Permission {
            node: PERMISSION_NODE.into(),
            description: "Permite ejecutar el comando /prueba".into(),
            default: PermissionDefault::Allow,
            children: Vec::new(),
        })?;

        let command = Command::new(
            &["prueba".to_string()],
            "Muestra tus coordenadas actuales (X, Y, Z).",
        )
        .execute(PruebaCommand);

        context
            .register_command(command, PERMISSION_NODE.to_string())
            .await;

        info!("Plugin Prueba cargado: comando /prueba disponible.");
        Ok(())
    }

    async fn on_unload(&self, _context: Context) -> pumpkin_plugin_api::Result<()> {
        info!("Plugin Prueba descargado.");
        Ok(())
    }
}

pumpkin_plugin_api::register_plugin!(PruebaPlugin);
