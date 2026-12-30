//! Shared plugin state used by commands, event handlers and scoreboard updates.

use std::sync::RwLock;

use crate::{config::Config, game::MatchManager, text::Texts};

/// State shared by the commands, event handlers and scoreboard updates.
pub struct PluginState {
    pub config: RwLock<Config>,
    pub texts: RwLock<Texts>,
    pub matches: MatchManager,
    pub data_folder: String,
}
