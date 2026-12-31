//! Runtime editing of `config.toml` preserving comments and formatting.

use toml_edit::{Array, DocumentMut, Item, Table, Value};

use crate::geometry::Vec3;

/// Configuration keys that can be changed from `/towers set`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigKey {
    GameEnabled,
    GameArea,
    GameSpawnProtection,
    WinPoints,
    WaitSpawn,
    WaitArea,
    BlueSpawn,
    BlueCage,
    RedSpawn,
    RedCage,
    XpOrbIntervalSeconds,
    XpOrbPositions,
    XpOrbAmount,
    IronIngotIntervalSeconds,
    IronIngotPositions,
    IronIngotAmount,
    ChestRefillIntervalSeconds,
}

impl ConfigKey {
    const ALL: &'static [Self] = &[
        Self::GameEnabled,
        Self::GameArea,
        Self::GameSpawnProtection,
        Self::WinPoints,
        Self::WaitSpawn,
        Self::WaitArea,
        Self::BlueSpawn,
        Self::BlueCage,
        Self::RedSpawn,
        Self::RedCage,
        Self::XpOrbIntervalSeconds,
        Self::XpOrbPositions,
        Self::XpOrbAmount,
        Self::IronIngotIntervalSeconds,
        Self::IronIngotPositions,
        Self::IronIngotAmount,
        Self::ChestRefillIntervalSeconds,
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::GameEnabled => "game.enabled",
            Self::GameArea => "game.area",
            Self::GameSpawnProtection => "game.spawn_protection",
            Self::WinPoints => "win_points",
            Self::WaitSpawn => "wait.spawn",
            Self::WaitArea => "wait.area",
            Self::BlueSpawn => "teams.blue.spawn",
            Self::BlueCage => "teams.blue.cage",
            Self::RedSpawn => "teams.red.spawn",
            Self::RedCage => "teams.red.cage",
            Self::XpOrbIntervalSeconds => "events.xp_orb.interval_seconds",
            Self::XpOrbPositions => "events.xp_orb.positions",
            Self::XpOrbAmount => "events.xp_orb.amount",
            Self::IronIngotIntervalSeconds => "events.iron_ingot.interval_seconds",
            Self::IronIngotPositions => "events.iron_ingot.positions",
            Self::IronIngotAmount => "events.iron_ingot.amount",
            Self::ChestRefillIntervalSeconds => "events.chest_refill.interval_seconds",
        }
    }

    const fn path(self) -> &'static [&'static str] {
        match self {
            Self::GameEnabled => &["game", "enabled"],
            Self::GameArea => &["game", "area"],
            Self::GameSpawnProtection => &["game", "spawn_protection"],
            Self::WinPoints => &["win_points"],
            Self::WaitSpawn => &["wait", "spawn"],
            Self::WaitArea => &["wait", "area"],
            Self::BlueSpawn => &["teams", "blue", "spawn"],
            Self::BlueCage => &["teams", "blue", "cage"],
            Self::RedSpawn => &["teams", "red", "spawn"],
            Self::RedCage => &["teams", "red", "cage"],
            Self::XpOrbIntervalSeconds => &["events", "xp_orb", "interval_seconds"],
            Self::XpOrbPositions => &["events", "xp_orb", "positions"],
            Self::XpOrbAmount => &["events", "xp_orb", "amount"],
            Self::IronIngotIntervalSeconds => &["events", "iron_ingot", "interval_seconds"],
            Self::IronIngotPositions => &["events", "iron_ingot", "positions"],
            Self::IronIngotAmount => &["events", "iron_ingot", "amount"],
            Self::ChestRefillIntervalSeconds => &["events", "chest_refill", "interval_seconds"],
        }
    }

    const fn uses_integer_coordinates(self) -> bool {
        matches!(
            self,
            Self::GameArea | Self::WaitArea | Self::BlueCage | Self::RedCage
        )
    }

    fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        Self::ALL.iter().copied().find(|key| key.name() == trimmed)
    }

    fn valid_keys_list() -> String {
        Self::ALL
            .iter()
            .map(|key| key.name())
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn apply(self, document: &mut DocumentMut, raw_value: &str) -> Result<(), String> {
        let path = self.path();

        match self {
            Self::GameEnabled => {
                let enabled = parse_enabled(raw_value)?;
                set_path(document, path, Value::from(enabled))
            }

            Self::GameArea | Self::WaitArea | Self::BlueCage | Self::RedCage => {
                update_cuboid(document, path, raw_value)
            }

            Self::GameSpawnProtection => {
                let radius = parse_spawn_protection(raw_value)?;
                set_path(document, path, Value::from(i64::from(radius)))
            }

            Self::WinPoints => {
                let points = parse_win_points(raw_value)?;
                set_path(document, path, Value::from(i64::from(points)))
            }

            Self::WaitSpawn | Self::BlueSpawn | Self::RedSpawn => {
                let point = parse_point(raw_value)?;
                set_path(document, path, Value::Array(point_array(point)))
            }

            Self::XpOrbIntervalSeconds
            | Self::IronIngotIntervalSeconds
            | Self::ChestRefillIntervalSeconds => {
                let seconds = parse_interval_seconds(self.name(), raw_value)?;
                set_or_insert_path(document, path, Value::from(seconds))
            }

            Self::XpOrbPositions | Self::IronIngotPositions => {
                update_point_list(document, path, raw_value)
            }

            Self::XpOrbAmount => {
                let amount = parse_xp_amount(raw_value)?;
                set_or_insert_path(document, path, Value::from(i64::from(amount)))
            }

            Self::IronIngotAmount => {
                let amount = parse_iron_amount(raw_value)?;
                set_or_insert_path(document, path, Value::from(i64::from(amount)))
            }
        }
    }
}

/// Returns whether a config key expects integer block coordinates.
pub fn uses_integer_coordinates(key: &str) -> bool {
    ConfigKey::parse(key).is_some_and(ConfigKey::uses_integer_coordinates)
}

/// Applies a `/towers set` change to the config text, preserving comments and formatting.
pub fn update_config_text(contents: &str, key: &str, raw_value: &str) -> Result<String, String> {
    let mut document: DocumentMut = contents
        .parse()
        .map_err(|err| format!("Invalid config file: {err}"))?;

    let Some(parsed_key) = ConfigKey::parse(key) else {
        return Err(format!(
            "Unknown config key '{}'. Valid keys: {}",
            key.trim(),
            ConfigKey::valid_keys_list()
        ));
    };

    parsed_key.apply(&mut document, raw_value)?;

    Ok(document.to_string())
}

fn parse_enabled(raw_value: &str) -> Result<bool, String> {
    match raw_value.trim() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err("game.enabled must be true or false".into()),
    }
}

fn parse_spawn_protection(raw_value: &str) -> Result<u32, String> {
    raw_value
        .trim()
        .parse()
        .map_err(|_| "game.spawn_protection must be a non-negative integer".to_string())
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

fn parse_interval_seconds(key: &str, raw_value: &str) -> Result<i64, String> {
    let seconds: i64 = raw_value
        .trim()
        .parse()
        .map_err(|_| format!("{key} must be a non-negative integer"))?;

    if seconds < 0 {
        return Err(format!("{key} must be a non-negative integer"));
    }

    Ok(seconds)
}

fn parse_xp_amount(raw_value: &str) -> Result<u32, String> {
    let amount: u32 = raw_value
        .trim()
        .parse()
        .map_err(|_| "events.xp_orb.amount must be a positive integer".to_string())?;

    if amount == 0 {
        return Err("events.xp_orb.amount must be greater than 0".into());
    }

    Ok(amount)
}

fn parse_iron_amount(raw_value: &str) -> Result<u8, String> {
    let amount: u8 = raw_value
        .trim()
        .parse()
        .map_err(|_| "events.iron_ingot.amount must be an integer between 1 and 64".to_string())?;

    if amount == 0 || amount > 64 {
        return Err("events.iron_ingot.amount must be between 1 and 64".into());
    }

    Ok(amount)
}

fn split_number_list(raw_value: &str) -> impl Iterator<Item = &str> {
    raw_value
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '[' | ']' | '(' | ')'))
        .filter(|part| !part.is_empty())
}

fn parse_number_list(raw_value: &str) -> Result<Vec<f64>, String> {
    let numbers: Result<Vec<f64>, String> = split_number_list(raw_value)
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

fn parse_integer_list(raw_value: &str) -> Result<Vec<i32>, String> {
    let numbers: Result<Vec<i32>, String> = split_number_list(raw_value)
        .map(|part| {
            part.parse::<i32>()
                .map_err(|_| format!("Invalid integer coordinate '{part}'"))
        })
        .collect();

    let numbers = numbers?;

    if numbers.is_empty() {
        return Err("Value cannot be empty".into());
    }

    Ok(numbers)
}

fn parse_point(raw_value: &str) -> Result<Vec3<f64>, String> {
    let numbers = parse_number_list(raw_value)?;

    let [x, y, z] = numbers.as_slice() else {
        return Err("A point needs exactly 3 coordinates: x y z".into());
    };

    make_point(*x, *y, *z)
}

fn make_point(x: f64, y: f64, z: f64) -> Result<Vec3<f64>, String> {
    let point = Vec3::<f64>::new(x, y, z);

    if !point.is_finite() {
        return Err("Point coordinates must be finite numbers".into());
    }

    Ok(point)
}

fn parse_point_list(raw_value: &str) -> Result<Vec<Vec3<f64>>, String> {
    let trimmed = raw_value.trim();

    if trimmed == "[]"
        || trimmed.eq_ignore_ascii_case("clear")
        || trimmed.eq_ignore_ascii_case("none")
    {
        return Ok(Vec::new());
    }

    let numbers = parse_number_list(trimmed)?;

    if numbers.len() % 3 != 0 {
        return Err(
            "A position list needs groups of 3 coordinates (x y z ...), 'add x y z', or 'clear'"
                .into(),
        );
    }

    numbers
        .chunks_exact(3)
        .map(|chunk| make_point(chunk[0], chunk[1], chunk[2]))
        .collect()
}

fn update_point_list(
    document: &mut DocumentMut,
    path: &[&str],
    raw_value: &str,
) -> Result<(), String> {
    let trimmed = raw_value.trim();
    let points = if let Some(rest) = trimmed
        .strip_prefix("add")
        .filter(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
    {
        let mut current = get_point_list(document, path)?;
        current.push(parse_point(rest)?);
        current
    } else {
        parse_point_list(trimmed)?
    };

    set_or_insert_path(document, path, Value::Array(point_list_array(&points)))
}

fn get_point_list(document: &DocumentMut, path: &[&str]) -> Result<Vec<Vec3<f64>>, String> {
    let key_path = path.join(".");

    let Ok(value) = get_value(document, path) else {
        return Ok(Vec::new());
    };

    let array = value
        .as_array()
        .ok_or_else(|| format!("'{key_path}' must be an array of coordinates"))?;

    let mut points = Vec::with_capacity(array.len());

    for (index, item) in array.iter().enumerate() {
        let inner = item.as_array().ok_or_else(|| {
            format!("Entry {index} of '{key_path}' must be an array of 3 coordinates")
        })?;

        if inner.len() != 3 {
            return Err(format!(
                "Entry {index} of '{key_path}' must have 3 coordinates"
            ));
        }

        let mut numbers = [0.0; 3];

        for (coordinate, value) in inner.iter().enumerate() {
            numbers[coordinate] = value
                .as_float()
                .or_else(|| value.as_integer().map(|integer| integer as f64))
                .ok_or_else(|| format!("Entry {index} of '{key_path}' must contain numbers"))?;
        }

        points.push(make_point(numbers[0], numbers[1], numbers[2])?);
    }

    Ok(points)
}

fn point_list_array(points: &[Vec3<f64>]) -> Array {
    let mut array = Array::new();

    for &point in points {
        array.push(Value::Array(point_array(point)));
    }

    array
}

fn update_cuboid(document: &mut DocumentMut, path: &[&str], raw_value: &str) -> Result<(), String> {
    let current = get_cuboid_corners(document, path)?;

    let corners = parse_cuboid_corners(raw_value, current)?;

    set_path(document, path, Value::Array(cuboid_array(corners)))
}

fn get_cuboid_corners(document: &DocumentMut, path: &[&str]) -> Result<[Vec3<i32>; 2], String> {
    let key_path = path.join(".");

    let value = get_value(document, path)?;

    let array = value
        .as_array()
        .ok_or_else(|| format!("'{key_path}' must be an array of two corners"))?;

    if array.len() != 2 {
        return Err(format!("'{key_path}' must contain two corners"));
    }

    let mut corners = [Vec3::<i32>::new(0, 0, 0); 2];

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

        corners[index] = Vec3::<i32>::try_from(numbers)
            .map_err(|err| format!("Corner {index} of '{key_path}': {err}"))?;
    }

    Ok(corners)
}

fn parse_cuboid_corners(
    raw_value: &str,
    current: [Vec3<i32>; 2],
) -> Result<[Vec3<i32>; 2], String> {
    let numbers = parse_integer_list(raw_value)?;

    match numbers.as_slice() {
        [x1, y1, z1, x2, y2, z2] => Ok([
            Vec3::<i32>::new(*x1, *y1, *z1),
            Vec3::<i32>::new(*x2, *y2, *z2),
        ]),

        [index, x, y, z] => {
            let point = Vec3::<i32>::new(*x, *y, *z);

            if *index == 0 {
                Ok([point, current[1]])
            } else if *index == 1 {
                Ok([current[0], point])
            } else {
                Err("Corner index must be 0 or 1".into())
            }
        }

        _ => Err(
            "A cuboid needs either 6 integer coordinates (x1 y1 z1 x2 y2 z2) or a corner index (0 or 1) followed by 3 integer coordinates"
                .into(),
        ),
    }
}

fn point_array(point: Vec3<f64>) -> Array {
    let mut array = Array::new();

    array.push(point.x);
    array.push(point.y);
    array.push(point.z);

    array
}

fn cuboid_array(corners: [Vec3<i32>; 2]) -> Array {
    let mut array = Array::new();

    array.push(Value::Array(block_pos_array(corners[0])));
    array.push(Value::Array(block_pos_array(corners[1])));

    array
}

fn block_pos_array(point: Vec3<i32>) -> Array {
    let mut array = Array::new();

    array.push(i64::from(point.x));
    array.push(i64::from(point.y));
    array.push(i64::from(point.z));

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

fn set_or_insert_path(
    document: &mut DocumentMut,
    path: &[&str],
    value: Value,
) -> Result<(), String> {
    let Some((last, sections)) = path.split_last() else {
        return Err("Empty config key".into());
    };

    let mut table: &mut Table = document.as_table_mut();

    for section in sections {
        let entry = table
            .entry(section)
            .or_insert_with(|| Item::Table(Table::new()));
        table = entry
            .as_table_mut()
            .ok_or_else(|| format!("'{section}' must be a table in config file"))?;
    }

    table[last] = Item::Value(value);

    Ok(())
}
