//! Plugin configuration loaded from TOML.
//!
//! [`model`] defines the schema and defaults, [`edit`] handles runtime changes
//! while preserving comments, and this module provides file loading and saving.

mod edit;
mod model;
#[cfg(test)]
mod tests;

pub use edit::{update_config_text, uses_integer_coordinates};
pub use model::{Config, DEFAULT_CONFIG, EventsConfig};

pub const CONFIG_FILE_NAME: &str = "config.toml";

pub fn parse(contents: &str) -> Result<Config, String> {
    let config: Config = toml::from_str(contents).map_err(|err| err.to_string())?;

    config.validate()?;

    Ok(config)
}

/// Reads `config.toml` from the plugin data folder, writing the default one if it is missing.
pub fn load(data_folder: &str) -> Result<Config, String> {
    let path = format!("{data_folder}/{CONFIG_FILE_NAME}");

    match std::fs::read_to_string(&path) {
        Ok(contents) => {
            parse(&contents).map_err(|err| format!("Invalid config file '{path}': {err}"))
        }

        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            std::fs::write(&path, DEFAULT_CONFIG)
                .map_err(|err| format!("Failed to create default config file '{path}': {err}"))?;

            parse(DEFAULT_CONFIG).map_err(|err| format!("Invalid built-in default config: {err}"))
        }

        Err(err) => Err(format!("Failed to read config file '{path}': {err}")),
    }
}

/// Updates a key in `config.toml`, validates the result and returns the new config.
pub fn set_value(data_folder: &str, key: &str, raw_value: &str) -> Result<Config, String> {
    let path = format!("{data_folder}/{CONFIG_FILE_NAME}");

    let contents = match std::fs::read_to_string(&path) {
        Ok(contents) => contents,

        Err(err) if err.kind() == std::io::ErrorKind::NotFound => DEFAULT_CONFIG.to_string(),

        Err(err) => return Err(format!("Failed to read config file '{path}': {err}")),
    };

    let updated = update_config_text(&contents, key, raw_value)?;

    let config = parse(&updated).map_err(|err| format!("Invalid config file '{path}': {err}"))?;

    std::fs::write(&path, updated)
        .map_err(|err| format!("Failed to write config file '{path}': {err}"))?;

    Ok(config)
}
