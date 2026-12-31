//! Plugin configuration loaded from TOML.
//!
//! [`model`] defines the schema and defaults, [`edit`] handles runtime changes
//! while preserving comments, and this module provides file loading and saving.

mod edit;
mod model;
#[cfg(test)]
mod tests;

use std::path::Path;

pub use edit::{update_config_text, uses_integer_coordinates};
pub use model::{Config, DEFAULT_CONFIG, EventsConfig};

pub const CONFIG_FILE_NAME: &str = "config.toml";

/// Reads a TOML file from `data_folder`, writing `default_contents` if it does not exist,
/// then parses and validates it with `parse`.
pub(crate) fn load_or_create_toml<T>(
    data_folder: &str,
    file_name: &str,
    kind: &str,
    default_contents: &str,
    parse: impl Fn(&str) -> Result<T, String>,
) -> Result<T, String> {
    let path = Path::new(data_folder).join(file_name);
    let display = path.display();

    match std::fs::read_to_string(&path) {
        Ok(contents) => {
            parse(&contents).map_err(|err| format!("Invalid {kind} file '{display}': {err}"))
        }

        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            std::fs::write(&path, default_contents).map_err(|err| {
                format!("Failed to create default {kind} file '{display}': {err}")
            })?;

            parse(default_contents).map_err(|err| format!("Invalid built-in default {kind}: {err}"))
        }

        Err(err) => Err(format!("Failed to read {kind} file '{display}': {err}")),
    }
}

pub fn parse(contents: &str) -> Result<Config, String> {
    let config: Config = toml::from_str(contents).map_err(|err| err.to_string())?;

    config.validate()?;

    Ok(config)
}

/// Reads `config.toml` from the plugin data folder, writing the default one if it is missing.
pub fn load(data_folder: &str) -> Result<Config, String> {
    load_or_create_toml(
        data_folder,
        CONFIG_FILE_NAME,
        "config",
        DEFAULT_CONFIG,
        parse,
    )
}

/// Updates a key in `config.toml`, validates the result and returns the new config.
pub fn set_value(data_folder: &str, key: &str, raw_value: &str) -> Result<Config, String> {
    let path = Path::new(data_folder).join(CONFIG_FILE_NAME);
    let display = path.display();

    let contents = match std::fs::read_to_string(&path) {
        Ok(contents) => contents,

        Err(err) if err.kind() == std::io::ErrorKind::NotFound => DEFAULT_CONFIG.to_string(),

        Err(err) => return Err(format!("Failed to read config file '{display}': {err}")),
    };

    let updated = update_config_text(&contents, key, raw_value)?;

    let config =
        parse(&updated).map_err(|err| format!("Invalid config file '{display}': {err}"))?;

    std::fs::write(&path, updated)
        .map_err(|err| format!("Failed to write config file '{display}': {err}"))?;

    Ok(config)
}
