//! Pure movement, restriction, scoring and orientation rules.

use crate::{config::Config, geometry::Vec3};

use super::team::Team;

/// Player-facing message produced by a movement rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveMessage {
    OwnCage,
    LeftMap,
}

/// Sound effect produced by a movement rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveSound {
    Blocked,
}

/// Decision produced by evaluating a movement against the game rules.
///
/// Applying the decision (mutating scores, teleporting, sending messages) is left to
/// the match manager and the event handlers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MoveDecision {
    /// Do not interfere with the movement.
    Allow,
    /// Send the player back to a spawn point, optionally refreshing their loadout.
    ReturnToSpawn {
        target: TeleportTarget,
        reset_loadout: bool,
        message: Option<MoveMessage>,
        sound: Option<MoveSound>,
    },
    /// Award a point to `team` and send the scorer back to their spawn.
    Score {
        team: Team,
        return_to: TeleportTarget,
    },
}

/// Where to teleport a player and which way they should face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TeleportTarget {
    pub position: Vec3<f64>,
    pub yaw: f32,
    pub pitch: f32,
}

fn yaw_towards(from: Vec3<f64>, to: Vec3<f64>) -> f32 {
    let dx = to.x - from.x;
    let dz = to.z - from.z;

    (-dx).atan2(dz).to_degrees() as f32
}

/// Target at the waiting spawn, facing horizontally toward the midpoint between team spawns.
pub fn wait_spawn_target(config: &Config) -> TeleportTarget {
    let blue = config.teams.blue.spawn;
    let red = config.teams.red.spawn;
    let midpoint = Vec3::new(
        (blue.x + red.x) / 2.0,
        (blue.y + red.y) / 2.0,
        (blue.z + red.z) / 2.0,
    );

    TeleportTarget {
        position: config.wait.spawn,
        yaw: yaw_towards(config.wait.spawn, midpoint),
        pitch: 0.0,
    }
}

/// Target at a team spawn, facing horizontally away from the team's own cage.
pub fn team_spawn_target(config: &Config, team: Team) -> TeleportTarget {
    let spawn = team.spawn(config);
    let cage_center = team.own_cage(config).center();
    let dx = spawn.x - cage_center.x;
    let dz = spawn.z - cage_center.z;

    TeleportTarget {
        position: spawn,
        yaw: (-dx).atan2(dz).to_degrees() as f32,
        pitch: 0.0,
    }
}

/// Spawn target for a player's team, or the waiting spawn when they are unassigned.
pub fn spawn_target(config: &Config, team: Option<Team>) -> TeleportTarget {
    match team {
        Some(team) => team_spawn_target(config, team),
        None => wait_spawn_target(config),
    }
}

fn is_within_spawn_protection(config: &Config, pos: Vec3<i32>) -> bool {
    let radius = f64::from(config.game.spawn_protection);

    if radius <= 0.0 {
        return false;
    }

    let center = Vec3::new(
        f64::from(pos.x) + 0.5,
        f64::from(pos.y) + 0.5,
        f64::from(pos.z) + 0.5,
    );
    let radius_squared = radius * radius;

    // `wait.spawn` is already protected by `wait.area`, so spawn protection only needs
    // to cover the two team spawns.
    [config.teams.blue.spawn, config.teams.red.spawn]
        .into_iter()
        .any(|spawn| {
            let dx = center.x - spawn.x;
            let dy = center.y - spawn.y;
            let dz = center.z - spawn.z;

            dx * dx + dy * dy + dz * dz <= radius_squared
        })
}

/// Returns whether blocks at `pos` cannot be modified while the game is enabled.
///
/// Blocks can only be modified inside `game.area`, and never inside the waiting area,
/// either team cage, or the spawn protection radius around either team spawn.
pub fn is_protected_position(config: &Config, pos: Vec3<i32>) -> bool {
    config.game.enabled
        && (!config.game.area.contains_block(pos)
            || config.wait.area.contains_block(pos)
            || config.teams.blue.cage.contains_block(pos)
            || config.teams.red.cage.contains_block(pos)
            || is_within_spawn_protection(config, pos))
}

/// Returns whether a player at `pos` is protected by the waiting area rules.
pub fn is_wait_area_position(config: &Config, pos: Vec3<f64>) -> bool {
    config.game.enabled && config.wait.area.contains(pos)
}

/// Returns whether both players belong to the same team in the current match.
pub fn are_teammates(first: Option<Team>, second: Option<Team>) -> bool {
    matches!((first, second), (Some(a), Some(b)) if a == b)
}

/// Evaluates a movement for a player on `team` (or unassigned) without mutating any state.
pub fn evaluate_move(
    config: &Config,
    team: Option<Team>,
    from: Vec3<f64>,
    to: Vec3<f64>,
) -> MoveDecision {
    if !config.game.enabled {
        return MoveDecision::Allow;
    }

    if !config.game.area.contains(to) {
        return MoveDecision::ReturnToSpawn {
            target: spawn_target(config, team),
            reset_loadout: true,
            message: team.map(|_| MoveMessage::LeftMap),
            sound: None,
        };
    }

    let Some(team) = team else {
        if !config.wait.area.contains(to) {
            return MoveDecision::ReturnToSpawn {
                target: wait_spawn_target(config),
                reset_loadout: true,
                message: None,
                sound: Some(MoveSound::Blocked),
            };
        }

        return MoveDecision::Allow;
    };

    if config.wait.area.contains(to) {
        return MoveDecision::ReturnToSpawn {
            target: team_spawn_target(config, team),
            reset_loadout: false,
            message: None,
            sound: Some(MoveSound::Blocked),
        };
    }

    let enemy_cage = team.enemy_cage(config);

    // A point is only awarded when entering the enemy cage, and the player is sent back
    // to their spawn immediately afterwards.
    if !enemy_cage.contains(from) && enemy_cage.contains(to) {
        return MoveDecision::Score {
            team,
            return_to: team_spawn_target(config, team),
        };
    }

    let own_cage = team.own_cage(config);

    if !own_cage.contains(from) && own_cage.contains(to) {
        return MoveDecision::ReturnToSpawn {
            target: team_spawn_target(config, team),
            reset_loadout: false,
            message: Some(MoveMessage::OwnCage),
            sound: Some(MoveSound::Blocked),
        };
    }

    MoveDecision::Allow
}
