//! The Towers plugin for Pumpkin.
//!
//! Provides the TOML configuration infrastructure, the `/towers` and `/join`
//! commands, player restrictions, cage scoring and the sidebar scoreboard.

mod cmd;
mod config;
mod game;
mod geometry;
mod sounds;
mod state;
mod text;

use std::sync::{Arc, OnceLock, RwLock};

use pumpkin_plugin_api::{
    Context, Plugin, PluginMetadata,
    permissions::{FS_READ_DATA, FS_WRITE_DATA},
};
use state::PluginState;
use tracing::{error, info};

struct TheTowersPlugin {
    state: OnceLock<Arc<PluginState>>,
}

impl Plugin for TheTowersPlugin {
    fn new() -> Self {
        Self {
            state: OnceLock::new(),
        }
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "thetowers".into(),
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

        let loaded_texts = text::load(&data_folder).map_err(|err| {
            error!("Failed to load texts: {err}");
            err
        })?;

        info!("Loaded texts from {data_folder}/{}", text::TEXT_FILE_NAME);

        let loaded_sounds = sounds::load(&data_folder).map_err(|err| {
            error!("Failed to load sounds: {err}");
            err
        })?;

        info!(
            "Loaded sounds from {data_folder}/{}",
            sounds::SOUNDS_FILE_NAME
        );

        let state = Arc::new(PluginState {
            config: RwLock::new(loaded_config),
            texts: RwLock::new(loaded_texts),
            sounds: RwLock::new(loaded_sounds),
            matches: game::MatchManager::new(),
            data_folder,
        });

        let _ = self.state.set(Arc::clone(&state));

        cmd::register(&context, Arc::clone(&state)).await?;
        game::register_handlers(&context, state);

        info!("The Towers plugin loaded: /towers and /join commands available.");

        Ok(())
    }

    async fn on_unload(&self, _context: Context) -> pumpkin_plugin_api::Result<()> {
        if let Some(state) = self.state.get() {
            state.matches.stop_scheduled_tasks();
        }

        // The saved game.area snapshot stays on disk and is restored when the next match
        // starts, so plugin shutdown does not restore or delete anything here.
        info!("The Towers plugin unloaded.");

        Ok(())
    }
}

pumpkin_plugin_api::register_plugin!(TheTowersPlugin);
