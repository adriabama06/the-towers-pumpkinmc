//! The Towers plugin for Pumpkin.
//!
//! Currently provides the TOML configuration infrastructure and the `/towers`
//! commands, including `/towers reload` to reload the config at runtime.

mod cmd;
mod config;
mod geometry;

use std::sync::{Arc, RwLock};

use config::Config;
use pumpkin_plugin_api::{
    Context, Plugin, PluginMetadata,
    permission::{Permission, PermissionDefault},
    permissions::{FS_READ_DATA, FS_WRITE_DATA},
};
use tracing::{error, info};

/// State shared by the commands that read or reload the configuration.
pub(crate) struct PluginState {
    pub(crate) config: RwLock<Config>,
    pub(crate) data_folder: String,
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
            description: "The Towers minigame plugin.".into(),
            dependencies: vec![],
            permissions: vec![FS_READ_DATA.into(), FS_WRITE_DATA.into()],
        }
    }

    async fn on_load(&self, context: Context) -> pumpkin_plugin_api::Result<()> {
        let data_folder = context.get_data_folder();

        let loaded_config = config::load(&data_folder).map_err(|err| {
            error!("Failed to load configuration: {err}");
            err
        })?;

        info!(
            "Loaded configuration from {data_folder}/{}: {}",
            config::CONFIG_FILE_NAME,
            loaded_config.summary()
        );

        let state = Arc::new(PluginState {
            config: RwLock::new(loaded_config),
            data_folder,
        });

        context.register_permission(&Permission {
            node: cmd::towers::PERMISSION_NODE.into(),
            description: "Allows running the /towers command".into(),
            default: PermissionDefault::Allow,
            children: Vec::new(),
        })?;

        context
            .register_command(
                cmd::towers::command(state),
                cmd::towers::PERMISSION_NODE.to_string(),
            )
            .await;

        info!("Prueba plugin loaded: /towers command available.");

        Ok(())
    }

    async fn on_unload(&self, _context: Context) -> pumpkin_plugin_api::Result<()> {
        info!("Prueba plugin unloaded.");

        Ok(())
    }
}

pumpkin_plugin_api::register_plugin!(PruebaPlugin);
