//! Plugin configuration loaded from TOML.

use serde::Deserialize;
use toml_edit::{Array, DocumentMut, Item, Table, Value};

use crate::geometry::{Cuboid, Vec3};

pub const CONFIG_FILE_NAME: &str = "config.toml";

/// Keys that can be changed from the `/towers set` command.
pub const SETTABLE_KEYS: &[&str] = &[
    "win_points",
    "wait.spawn",
    "wait.area",
    "teams.blue.spawn",
    "teams.blue.cage",
    "teams.red.spawn",
    "teams.red.cage",
];

/// Default config written to the plugin data folder on first start.
pub const DEFAULT_CONFIG: &str = r#"# The Towers configuration
#
# Coordinates are written as [x, y, z].
# Areas are cuboids defined by two opposite corners, in any order:
#   [[x1, y1, z1], [x2, y2, z2]]

# First team to reach this score wins the game.
win_points = 8

[wait]
# Spawn point where players wait before the game starts.
spawn = [0.0, 64.0, 0.0]
# Cuboid of the waiting area.
area = [[-10.0, 60.0, -10.0], [10.0, 80.0, 10.0]]

[teams.blue]
# Blue team's spawn point.
spawn = [100.0, 64.0, 0.0]
# Blue team's cage. Red players entering this cuboid score a point for red.
cage = [[95.0, 60.0, -5.0], [105.0, 80.0, 5.0]]

[teams.red]
# Red team's spawn point.
spawn = [-100.0, 64.0, 0.0]
# Red team's cage. Blue players entering this cuboid score a point for blue.
cage = [[-105.0, 60.0, -5.0], [-95.0, 80.0, 5.0]]
"#;

/// Main plugin configuration.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub win_points: u32,
    pub wait: WaitConfig,
    pub teams: TeamsConfig,
}

/// Configuration for the waiting/lobby area.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaitConfig {
    pub spawn: Vec3,
    pub area: Cuboid,
}

/// Configuration for both teams.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TeamsConfig {
    pub blue: TeamConfig,
    pub red: TeamConfig,
}

/// Configuration for a single team.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TeamConfig {
    pub spawn: Vec3,
    pub cage: Cuboid,
}

impl Default for Config {
    fn default() -> Self {
        let zero = Vec3::new(0.0, 0.0, 0.0);
        let zero_cuboid = Cuboid::from_corners(zero, zero);

        let zero_team = TeamConfig {
            spawn: zero,
            cage: zero_cuboid,
        };

        Self {
            win_points: 0,
            wait: WaitConfig {
                spawn: zero,
                area: zero_cuboid,
            },
            teams: TeamsConfig {
                blue: zero_team.clone(),
                red: zero_team,
            },
        }
    }
}

impl Config {
    pub fn validate(&self) -> Result<(), String> {
        if self.win_points == 0 {
            return Err("win_points must be greater than 0".into());
        }

        check_point("wait.spawn", self.wait.spawn)?;
        check_cuboid("wait.area", self.wait.area)?;

        check_point("teams.blue.spawn", self.teams.blue.spawn)?;
        check_cuboid("teams.blue.cage", self.teams.blue.cage)?;

        check_point("teams.red.spawn", self.teams.red.spawn)?;
        check_cuboid("teams.red.cage", self.teams.red.cage)?;

        Ok(())
    }

    pub fn summary(&self) -> String {
        format!(
            "win_points={} | wait spawn={} area={}..{} | blue spawn={} cage={}..{} | red spawn={} cage={}..{}",
            self.win_points,
            self.wait.spawn,
            self.wait.area.min,
            self.wait.area.max,
            self.teams.blue.spawn,
            self.teams.blue.cage.min,
            self.teams.blue.cage.max,
            self.teams.red.spawn,
            self.teams.red.cage.min,
            self.teams.red.cage.max,
        )
    }
}

fn check_point(name: &str, point: Vec3) -> Result<(), String> {
    if point.is_finite() {
        Ok(())
    } else {
        Err(format!("{name} must contain finite coordinates"))
    }
}

fn check_cuboid(name: &str, cuboid: Cuboid) -> Result<(), String> {
    if cuboid.is_finite() {
        Ok(())
    } else {
        Err(format!("{name} must contain finite coordinates"))
    }
}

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

/// Applies a `/towers set` change to the config text, preserving comments and formatting.
pub fn update_config_text(contents: &str, key: &str, raw_value: &str) -> Result<String, String> {
    let mut document: DocumentMut = contents
        .parse()
        .map_err(|err| format!("Invalid config file: {err}"))?;

    match key.trim() {
        "win_points" => {
            let points = parse_win_points(raw_value)?;

            set_path(
                &mut document,
                &["win_points"],
                Value::from(i64::from(points)),
            )?;
        }

        "wait.spawn" => {
            let point = parse_point(raw_value)?;

            set_path(
                &mut document,
                &["wait", "spawn"],
                Value::Array(point_array(point)),
            )?;
        }

        "wait.area" => {
            update_cuboid(&mut document, &["wait", "area"], raw_value)?;
        }

        "teams.blue.spawn" => {
            let point = parse_point(raw_value)?;

            set_path(
                &mut document,
                &["teams", "blue", "spawn"],
                Value::Array(point_array(point)),
            )?;
        }

        "teams.blue.cage" => {
            update_cuboid(&mut document, &["teams", "blue", "cage"], raw_value)?;
        }

        "teams.red.spawn" => {
            let point = parse_point(raw_value)?;

            set_path(
                &mut document,
                &["teams", "red", "spawn"],
                Value::Array(point_array(point)),
            )?;
        }

        "teams.red.cage" => {
            update_cuboid(&mut document, &["teams", "red", "cage"], raw_value)?;
        }

        other => {
            return Err(format!(
                "Unknown config key '{other}'. Valid keys: {}",
                SETTABLE_KEYS.join(", ")
            ));
        }
    }

    Ok(document.to_string())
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

fn parse_win_points(raw_value: &str) -> Result<u32, String> {
    let points: u32 = raw_value
        .trim()
        .parse()
        .map_err(|_| "win_points must be a positive integer".to_string())?;

    if points == 0 {
        return Err("win_points must be greater than 0".into());
    }

    Ok(points)
}

fn parse_number_list(raw_value: &str) -> Result<Vec<f64>, String> {
    let numbers: Result<Vec<f64>, String> = raw_value
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '[' | ']' | '(' | ')'))
        .filter(|part| !part.is_empty())
        .map(|part| {
            part.parse::<f64>()
                .map_err(|_| format!("Invalid coordinate '{part}'"))
        })
        .collect();

    let numbers = numbers?;

    if numbers.is_empty() {
        return Err("Value cannot be empty".into());
    }

    Ok(numbers)
}

fn parse_point(raw_value: &str) -> Result<Vec3, String> {
    let numbers = parse_number_list(raw_value)?;

    let [x, y, z] = numbers.as_slice() else {
        return Err("A point needs exactly 3 coordinates: x y z".into());
    };

    make_point(*x, *y, *z)
}

fn make_point(x: f64, y: f64, z: f64) -> Result<Vec3, String> {
    let point = Vec3::new(x, y, z);

    if !point.is_finite() {
        return Err("Point coordinates must be finite numbers".into());
    }

    Ok(point)
}

fn update_cuboid(document: &mut DocumentMut, path: &[&str], raw_value: &str) -> Result<(), String> {
    let current = get_cuboid_corners(document, path)?;

    let corners = parse_cuboid_corners(raw_value, current)?;

    set_path(document, path, Value::Array(cuboid_array(corners)))
}

fn get_cuboid_corners(document: &DocumentMut, path: &[&str]) -> Result<[Vec3; 2], String> {
    let key_path = path.join(".");

    let value = get_value(document, path)?;

    let array = value
        .as_array()
        .ok_or_else(|| format!("'{key_path}' must be an array of two corners"))?;

    if array.len() != 2 {
        return Err(format!("'{key_path}' must contain two corners"));
    }

    let mut corners = [Vec3::new(0.0, 0.0, 0.0); 2];

    for (index, item) in array.iter().enumerate() {
        let inner = item.as_array().ok_or_else(|| {
            format!("Corner {index} of '{key_path}' must be an array of 3 coordinates")
        })?;

        if inner.len() != 3 {
            return Err(format!(
                "Corner {index} of '{key_path}' must have 3 coordinates"
            ));
        }

        let mut numbers = [0.0; 3];

        for (coordinate, value) in inner.iter().enumerate() {
            numbers[coordinate] = value
                .as_float()
                .or_else(|| value.as_integer().map(|integer| integer as f64))
                .ok_or_else(|| format!("Corner {index} of '{key_path}' must contain numbers"))?;
        }

        corners[index] = make_point(numbers[0], numbers[1], numbers[2])?;
    }

    Ok(corners)
}

fn parse_cuboid_corners(raw_value: &str, current: [Vec3; 2]) -> Result<[Vec3; 2], String> {
    let numbers = parse_number_list(raw_value)?;

    match numbers.as_slice() {
        [x1, y1, z1, x2, y2, z2] => Ok([
            make_point(*x1, *y1, *z1)?,
            make_point(*x2, *y2, *z2)?,
        ]),

        [index, x, y, z] => {
            let point = make_point(*x, *y, *z)?;

            if *index == 0.0 {
                Ok([point, current[1]])
            } else if *index == 1.0 {
                Ok([current[0], point])
            } else {
                Err("Corner index must be 0 or 1".into())
            }
        }

        _ => Err(
            "A cuboid needs either 6 coordinates (x1 y1 z1 x2 y2 z2) or a corner index (0 or 1) followed by 3 coordinates"
                .into(),
        ),
    }
}

fn point_array(point: Vec3) -> Array {
    let mut array = Array::new();

    array.push(point.x);
    array.push(point.y);
    array.push(point.z);

    array
}

fn cuboid_array(corners: [Vec3; 2]) -> Array {
    let mut array = Array::new();

    array.push(Value::Array(point_array(corners[0])));
    array.push(Value::Array(point_array(corners[1])));

    array
}

fn get_value<'a>(document: &'a DocumentMut, path: &[&str]) -> Result<&'a Value, String> {
    let Some((last, sections)) = path.split_last() else {
        return Err("Empty config key".into());
    };

    let key_path = path.join(".");

    let mut table: &Table = document.as_table();

    for section in sections {
        table = table
            .get(section)
            .and_then(Item::as_table)
            .ok_or_else(|| format!("Missing [{section}] table in config file"))?;
    }

    table
        .get(last)
        .and_then(Item::as_value)
        .ok_or_else(|| format!("Missing '{key_path}' in config file"))
}

fn set_path(document: &mut DocumentMut, path: &[&str], value: Value) -> Result<(), String> {
    let Some((last, sections)) = path.split_last() else {
        return Err("Empty config key".into());
    };

    let key_path = path.join(".");

    let mut table: &mut Table = document.as_table_mut();

    for section in sections {
        table = table
            .get_mut(section)
            .and_then(Item::as_table_mut)
            .ok_or_else(|| format!("Missing [{section}] table in config file"))?;
    }

    let item = table
        .get_mut(last)
        .ok_or_else(|| format!("Missing '{key_path}' in config file"))?;

    *item = Item::Value(value);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeroed_default_config_is_all_zero() {
        let config = Config::default();

        assert_eq!(config.win_points, 0);
        assert_eq!(config.wait.spawn, Vec3::new(0.0, 0.0, 0.0));
        assert_eq!(
            config.wait.area,
            Cuboid::from_corners(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 0.0))
        );
        assert_eq!(config.teams.blue.spawn, Vec3::new(0.0, 0.0, 0.0));
        assert_eq!(config.teams.red.spawn, Vec3::new(0.0, 0.0, 0.0));
    }

    #[test]
    fn default_toml_parses_and_validates() {
        let parsed = parse(DEFAULT_CONFIG).expect("default config should parse");

        assert_eq!(parsed.win_points, 8);
    }

    #[test]
    fn parses_integer_coordinates_and_normalizes_corners() {
        let text = r#"
win_points = 8

[wait]
spawn = [0, 64, 0]
area = [[10, 80, 10], [-10, 60, -10]]

[teams.blue]
spawn = [100, 64, 0]
cage = [[105, 80, 5], [95, 60, -5]]

[teams.red]
spawn = [-100, 64, 0]
cage = [[-105, 60, -5], [-95, 80, 5]]
"#;

        let config = parse(text).expect("config with integer coordinates should parse");

        assert_eq!(config.wait.spawn, Vec3::new(0.0, 64.0, 0.0));
        assert_eq!(
            config.wait.area,
            Cuboid::from_corners(Vec3::new(-10.0, 60.0, -10.0), Vec3::new(10.0, 80.0, 10.0))
        );
        assert_eq!(
            config.teams.blue.cage,
            Cuboid::from_corners(Vec3::new(95.0, 60.0, -5.0), Vec3::new(105.0, 80.0, 5.0))
        );
    }

    #[test]
    fn rejects_zero_win_points() {
        let text = DEFAULT_CONFIG.replace("win_points = 8", "win_points = 0");

        assert!(
            parse(&text)
                .expect_err("zero win_points should be rejected")
                .contains("win_points")
        );
    }

    #[test]
    fn rejects_unknown_fields() {
        let text = format!("{DEFAULT_CONFIG}\nextra_option = true\n");

        assert!(
            parse(&text)
                .expect_err("unknown fields should be rejected")
                .contains("extra_option")
        );
    }

    #[test]
    fn updates_win_points_and_preserves_comments() {
        let updated = update_config_text(DEFAULT_CONFIG, "win_points", "12")
            .expect("win_points should be updated");

        assert!(updated.contains("# The Towers configuration"));

        let config = parse(&updated).expect("updated config should parse");

        assert_eq!(config.win_points, 12);
    }

    #[test]
    fn updates_spawn_from_comma_separated_coordinates() {
        let updated = update_config_text(DEFAULT_CONFIG, "teams.blue.spawn", "10,70,-5")
            .expect("spawn should be updated");

        let config = parse(&updated).expect("updated config should parse");

        assert_eq!(config.teams.blue.spawn, Vec3::new(10.0, 70.0, -5.0));
    }

    #[test]
    fn updates_cuboid_and_normalizes_corners() {
        let updated =
            update_config_text(DEFAULT_CONFIG, "wait.area", "[10, 80, 10], [-10, 60, -10]")
                .expect("cuboid should be updated");

        let config = parse(&updated).expect("updated config should parse");

        assert_eq!(
            config.wait.area,
            Cuboid::from_corners(Vec3::new(-10.0, 60.0, -10.0), Vec3::new(10.0, 80.0, 10.0))
        );
    }

    #[test]
    fn updates_only_the_selected_cuboid_corner() {
        let updated = update_config_text(DEFAULT_CONFIG, "wait.area", "0 100 70 20")
            .expect("corner 0 should be updated");

        let config = parse(&updated).expect("updated config should parse");

        assert_eq!(
            config.wait.area,
            Cuboid::from_corners(Vec3::new(100.0, 70.0, 20.0), Vec3::new(10.0, 80.0, 10.0))
        );

        let updated = update_config_text(DEFAULT_CONFIG, "wait.area", "1 5 65 5")
            .expect("corner 1 should be updated");

        let config = parse(&updated).expect("updated config should parse");

        assert_eq!(
            config.wait.area,
            Cuboid::from_corners(Vec3::new(-10.0, 60.0, -10.0), Vec3::new(5.0, 65.0, 5.0))
        );
    }

    #[test]
    fn rejects_invalid_set_values() {
        assert!(update_config_text(DEFAULT_CONFIG, "win_points", "0").is_err());
        assert!(update_config_text(DEFAULT_CONFIG, "win_points", "eight").is_err());
        assert!(update_config_text(DEFAULT_CONFIG, "wait.spawn", "1 2").is_err());
        assert!(update_config_text(DEFAULT_CONFIG, "wait.area", "1 2 3 4 5").is_err());
        assert!(update_config_text(DEFAULT_CONFIG, "wait.area", "2 1 2 3").is_err());
        assert!(update_config_text(DEFAULT_CONFIG, "unknown", "1").is_err());
    }

    #[test]
    fn cuboid_contains_points_including_boundaries() {
        let cuboid = Cuboid::from_corners(Vec3::new(10.0, 20.0, 30.0), Vec3::new(0.0, 0.0, 0.0));

        assert!(cuboid.contains(Vec3::new(0.0, 0.0, 0.0)));
        assert!(cuboid.contains(Vec3::new(10.0, 20.0, 30.0)));
        assert!(cuboid.contains(Vec3::new(5.0, 10.0, 15.0)));
        assert!(!cuboid.contains(Vec3::new(11.0, 10.0, 15.0)));
    }
}
