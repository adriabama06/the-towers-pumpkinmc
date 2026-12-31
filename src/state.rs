//! Shared plugin state used by commands, event handlers and scoreboard updates.

use std::sync::{Arc, RwLock};

use crate::{config::Config, game::MatchManager, sounds::Sounds, text::Texts};

/// State shared by the commands, event handlers and scoreboard updates.
pub struct PluginState {
    config: RwLock<Arc<Config>>,
    texts: RwLock<Arc<Texts>>,
    sounds: RwLock<Arc<Sounds>>,
    pub matches: MatchManager,
    pub data_folder: String,
}

impl PluginState {
    pub fn new(config: Config, texts: Texts, sounds: Sounds, data_folder: String) -> Self {
        Self {
            config: RwLock::new(Arc::new(config)),
            texts: RwLock::new(Arc::new(texts)),
            sounds: RwLock::new(Arc::new(sounds)),
            matches: MatchManager::new(),
            data_folder,
        }
    }

    pub fn config(&self) -> Arc<Config> {
        Arc::clone(&self.config.read().expect("config lock poisoned"))
    }

    pub fn texts(&self) -> Arc<Texts> {
        Arc::clone(&self.texts.read().expect("texts lock poisoned"))
    }

    pub fn sounds(&self) -> Arc<Sounds> {
        Arc::clone(&self.sounds.read().expect("sounds lock poisoned"))
    }

    pub fn set_config(&self, config: Config) {
        *self.config.write().expect("config lock poisoned") = Arc::new(config);
    }

    pub fn set_texts(&self, texts: Texts) -> Arc<Texts> {
        let texts = Arc::new(texts);
        *self.texts.write().expect("texts lock poisoned") = Arc::clone(&texts);
        texts
    }

    pub fn set_sounds(&self, sounds: Sounds) {
        *self.sounds.write().expect("sounds lock poisoned") = Arc::new(sounds);
    }
}
