//! Configuration model, defaults and validation.

use serde::Deserialize;

use crate::geometry::{Cuboid, Vec3};

/// Default config written to the plugin data folder on first start.
pub const DEFAULT_CONFIG: &str = r#"# The Towers configuration
#
# Coordinates are written as [x, y, z].
# Spawn points accept decimals, while areas and cages use integer block coordinates.
# Areas are cuboids defined by two opposite corners, in any order:
#   [[x1, y1, z1], [x2, y2, z2]]

# First team to reach this score wins the game.
win_points = 8

[game]
# Enables the game mechanics and area restrictions.
# Set to false while editing the world so nothing is restricted.
enabled = false
# Cuboid players must stay inside and can modify while the game is enabled.
# Everything in this area is snapshotted when a match starts and restored when a team wins.
area = [[-150, 0, -150], [150, 120, 150]]
# Radius in blocks around both team spawns where blocks cannot be modified.
# The waiting spawn is already protected by wait.area. Set to 0 to disable.
spawn_protection = 5

[wait]
# Spawn point where players wait before the game starts.
spawn = [0.0, 64.0, 0.0]
# Cuboid of the waiting area. Blocks inside it cannot be modified while the game is enabled.
area = [[-10, 60, -10], [10, 80, 10]]

[teams.blue]
# Blue team's spawn point.
spawn = [100.0, 64.0, 0.0]
# Enemy cage Blue must enter to score a point (located at the red base).
# Blue players entering it are sent back to their spawn and score a point.
cage = [[-105, 60, 5], [-95, 80, 15]]

[teams.red]
# Red team's spawn point.
spawn = [-100.0, 64.0, 0.0]
# Enemy cage Red must enter to score a point (located at the blue base).
# Red players entering it are sent back to their spawn and score a point.
cage = [[95, 60, -15], [105, 80, -5]]
"#;

/// Main plugin configuration.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub game: GameConfig,
    pub win_points: u32,
    pub wait: WaitConfig,
    pub teams: TeamsConfig,
}

/// Configuration for the playable game area.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct GameConfig {
    pub enabled: bool,
    pub area: Cuboid,
    pub spawn_protection: u32,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            area: Cuboid::default(),
            spawn_protection: 5,
        }
    }
}

/// Configuration for the waiting/lobby area.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaitConfig {
    pub spawn: Vec3<f64>,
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
    pub spawn: Vec3<f64>,
    pub cage: Cuboid,
}

impl Default for Config {
    fn default() -> Self {
        let zero = Vec3::<f64>::new(0.0, 0.0, 0.0);
        let zero_team = TeamConfig {
            spawn: zero,
            cage: Cuboid::default(),
        };

        Self {
            game: GameConfig::default(),
            win_points: 0,
            wait: WaitConfig {
                spawn: zero,
                area: Cuboid::default(),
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
        check_point("teams.blue.spawn", self.teams.blue.spawn)?;
        check_point("teams.red.spawn", self.teams.red.spawn)?;

        Ok(())
    }

    pub fn summary(&self) -> String {
        format!(
            "game.enabled={} | game area={}..{} spawn_protection={} | win_points={} | wait spawn={} area={}..{} | blue spawn={} cage={}..{} | red spawn={} cage={}..{}",
            self.game.enabled,
            self.game.area.min,
            self.game.area.max,
            self.game.spawn_protection,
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

fn check_point(name: &str, point: Vec3<f64>) -> Result<(), String> {
    if point.is_finite() {
        Ok(())
    } else {
        Err(format!("{name} must contain finite coordinates"))
    }
}
