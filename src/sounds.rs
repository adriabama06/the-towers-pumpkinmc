//! Sound configuration loaded from `sounds.toml`.
//!
//! Each sound entry accepts any Minecraft sound identifier (such as
//! `minecraft:ui.toast.challenge_complete`) or custom resource-pack sound name.

use pumpkin_plugin_api::{Player, host::sounds::SoundCategory};
use serde::Deserialize;

pub const SOUNDS_FILE_NAME: &str = "sounds.toml";

/// Default sound file written to the plugin data folder on first start.
pub const DEFAULT_SOUNDS: &str = r#"# The Towers sound effects
#
# Each entry accepts any Minecraft sound identifier (for example
# "minecraft:ui.toast.challenge_complete") or custom resource-pack sound name.
# Set name = "" to disable a sound.
#
# Valid categories:
#   master, music, records, weather, blocks, hostile, neutral, players, ambient, voice, ui

[match_end]
# Played to every online player when a match finishes (winners and losers).
name = "minecraft:ui.toast.challenge_complete"
category = "master"
volume = 1.0
pitch = 1.0

[blocked]
# Played when a player enters their own cage or tries to leave/enter wait.area.
name = "minecraft:entity.villager.no"
category = "players"
volume = 1.0
pitch = 1.0

[kill]
# Played to the killer when they kill another player.
name = "minecraft:entity.experience_orb.pickup"
category = "players"
volume = 1.0
pitch = 1.0
"#;

/// Sound categories supported by Pumpkin's sound API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SoundCategoryConfig {
    Master,
    Music,
    Records,
    Weather,
    Blocks,
    Hostile,
    Neutral,
    Players,
    Ambient,
    Voice,
    Ui,
}

impl SoundCategoryConfig {
    pub const fn to_api(self) -> SoundCategory {
        match self {
            Self::Master => SoundCategory::Master,
            Self::Music => SoundCategory::Music,
            Self::Records => SoundCategory::Records,
            Self::Weather => SoundCategory::Weather,
            Self::Blocks => SoundCategory::Blocks,
            Self::Hostile => SoundCategory::Hostile,
            Self::Neutral => SoundCategory::Neutral,
            Self::Players => SoundCategory::Players,
            Self::Ambient => SoundCategory::Ambient,
            Self::Voice => SoundCategory::Voice,
            Self::Ui => SoundCategory::Ui,
        }
    }
}

/// Configuration for a single sound effect.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SoundConfig {
    pub name: String,
    pub category: SoundCategoryConfig,
    pub volume: f32,
    pub pitch: f32,
}

impl Default for SoundConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            category: SoundCategoryConfig::Master,
            volume: 1.0,
            pitch: 1.0,
        }
    }
}

impl SoundConfig {
    fn validate(&self, section: &str) -> Result<(), String> {
        if !self.volume.is_finite() || self.volume < 0.0 {
            return Err(format!(
                "{section}.volume must be a non-negative finite number"
            ));
        }

        if !self.pitch.is_finite() || self.pitch <= 0.0 {
            return Err(format!("{section}.pitch must be a positive finite number"));
        }

        Ok(())
    }

    /// Plays this sound at the player's current location when `name` is non-empty.
    pub fn play(&self, player: &Player) {
        let name = self.name.trim();

        if name.is_empty() {
            return;
        }

        player.play_custom_sound(name, self.category.to_api(), self.volume, self.pitch);
    }
}

/// Sound configuration loaded from `sounds.toml`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sounds {
    pub match_end: SoundConfig,
    pub blocked: SoundConfig,
    pub kill: SoundConfig,
}

impl Default for Sounds {
    fn default() -> Self {
        Self {
            match_end: SoundConfig {
                name: "minecraft:ui.toast.challenge_complete".into(),
                category: SoundCategoryConfig::Master,
                volume: 1.0,
                pitch: 1.0,
            },
            blocked: SoundConfig {
                name: "minecraft:entity.villager.no".into(),
                category: SoundCategoryConfig::Players,
                volume: 1.0,
                pitch: 1.0,
            },
            kill: SoundConfig {
                name: "minecraft:entity.experience_orb.pickup".into(),
                category: SoundCategoryConfig::Players,
                volume: 1.0,
                pitch: 1.0,
            },
        }
    }
}

pub fn parse(contents: &str) -> Result<Sounds, String> {
    let sounds: Sounds = toml::from_str(contents).map_err(|err| err.to_string())?;

    sounds.match_end.validate("match_end")?;
    sounds.blocked.validate("blocked")?;
    sounds.kill.validate("kill")?;

    Ok(sounds)
}

/// Reads `sounds.toml` from the plugin data folder, writing the default one if it is missing.
pub fn load(data_folder: &str) -> Result<Sounds, String> {
    let path = format!("{data_folder}/{SOUNDS_FILE_NAME}");

    match std::fs::read_to_string(&path) {
        Ok(contents) => {
            parse(&contents).map_err(|err| format!("Invalid sound file '{path}': {err}"))
        }

        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            std::fs::write(&path, DEFAULT_SOUNDS)
                .map_err(|err| format!("Failed to create default sound file '{path}': {err}"))?;

            parse(DEFAULT_SOUNDS).map_err(|err| format!("Invalid built-in default sounds: {err}"))
        }

        Err(err) => Err(format!("Failed to read sound file '{path}': {err}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_toml_parses_to_defaults() {
        let parsed = parse(DEFAULT_SOUNDS).expect("default sounds should parse");

        assert_eq!(parsed, Sounds::default());
    }

    #[test]
    fn rejects_unknown_fields() {
        let text = format!("{DEFAULT_SOUNDS}\nextra_option = true\n");

        assert!(
            parse(&text)
                .expect_err("unknown fields should be rejected")
                .contains("extra_option")
        );
    }

    #[test]
    fn missing_fields_use_defaults() {
        let parsed = parse(
            r#"[kill]
name = "minecraft:entity.arrow.hit_player"
pitch = 1.5
"#,
        )
        .expect("partial sounds should parse");

        assert_eq!(parsed.match_end, Sounds::default().match_end);
        assert_eq!(parsed.blocked, Sounds::default().blocked);
        assert_eq!(parsed.kill.name, "minecraft:entity.arrow.hit_player");
        assert_eq!(parsed.kill.category, SoundCategoryConfig::Master);
        assert_eq!(parsed.kill.volume, 1.0);
        assert_eq!(parsed.kill.pitch, 1.5);
    }

    #[test]
    fn rejects_legacy_enabled_field_and_allows_empty_name() {
        assert!(
            parse("[kill]\nenabled = false\n")
                .expect_err("enabled field should be rejected")
                .contains("enabled")
        );

        let parsed = parse("[kill]\nname = \"\"\n").expect("empty name should parse");
        assert_eq!(parsed.kill.name, "");
    }

    #[test]
    fn rejects_invalid_volume_and_pitch() {
        assert!(
            parse("[kill]\nvolume = -0.5\n")
                .expect_err("negative volume should be rejected")
                .contains("volume")
        );
        assert!(
            parse("[blocked]\npitch = 0.0\n")
                .expect_err("zero pitch should be rejected")
                .contains("pitch")
        );
    }

    #[test]
    fn parses_all_categories() {
        let parsed = parse(
            r#"[match_end]
category = "ui"
[blocked]
category = "blocks"
[kill]
category = "players"
"#,
        )
        .expect("categories should parse");

        assert_eq!(parsed.match_end.category, SoundCategoryConfig::Ui);
        assert_eq!(parsed.blocked.category, SoundCategoryConfig::Blocks);
        assert_eq!(parsed.kill.category, SoundCategoryConfig::Players);
    }
}
