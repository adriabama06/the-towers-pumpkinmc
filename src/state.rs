//! Shared plugin state used by commands, events and scoreboard updates.

use std::sync::{Mutex, RwLock};

use crate::{config::Config, game::GameState, text::Texts};

/// State shared by the commands, event handlers and scoreboard updates.
pub struct PluginState {
    pub config: RwLock<Config>,
    pub texts: RwLock<Texts>,
    pub game: Mutex<GameState>,
    pub data_folder: String,
}
