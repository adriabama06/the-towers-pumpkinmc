//! Pure movement, restriction, scoring and orientation rules.

use crate::{config::Config, geometry::Vec3};

use super::{
    state::GameState,
    team::{Scores, Team},
};

/// Player-facing message produced by a movement rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveMessage {
    OwnCage,
}

/// Result of evaluating a player's movement against the current game rules.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MoveOutcome {
    /// Spawn and orientation the moving player has to be teleported to, if any.
    pub teleport_to: Option<TeleportTarget>,
    /// Team that scored a point with this movement.
    pub scored: Option<Team>,
    /// Scores after this movement scored a point, before any match reset.
    pub scores: Option<Scores>,
    /// Team that won the game, which resets the match and teleports everyone.
    pub winner: Option<Team>,
    /// Whether the moving player must be reset and receive a fresh loadout.
    pub reset_player: bool,
    /// Optional system message to send to the moving player.
    pub message: Option<MoveMessage>,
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
pub fn are_teammates(game: &GameState, first: &str, second: &str) -> bool {
    matches!(
        (game.team_of(first), game.team_of(second)),
        (Some(first_team), Some(second_team)) if first_team == second_team
    )
}

/// Evaluates a move and updates the game state accordingly.
///
/// This contains all movement-related game logic so it can be tested without a running server.
pub fn evaluate_move(
    config: &Config,
    game: &mut GameState,
    player_name: &str,
    from: Vec3<f64>,
    to: Vec3<f64>,
) -> MoveOutcome {
    if !config.game.enabled {
        return MoveOutcome::default();
    }

    let team = game.team_of(player_name);

    if !config.game.area.contains(to) {
        let target = match team {
            Some(team) => team_spawn_target(config, team),
            None => wait_spawn_target(config),
        };

        return MoveOutcome {
            teleport_to: Some(target),
            reset_player: true,
            ..MoveOutcome::default()
        };
    }

    let Some(team) = team else {
        if !config.wait.area.contains(to) {
            return MoveOutcome {
                teleport_to: Some(wait_spawn_target(config)),
                reset_player: true,
                ..MoveOutcome::default()
            };
        }

        return MoveOutcome::default();
    };

    if config.wait.area.contains(to) {
        return MoveOutcome {
            teleport_to: Some(team_spawn_target(config, team)),
            ..MoveOutcome::default()
        };
    }

    let enemy_cage = team.enemy_cage(config);

    // A point is only awarded when entering the enemy cage, and the player is sent back
    // to their spawn immediately afterwards.
    if !enemy_cage.contains(from) && enemy_cage.contains(to) {
        let score = game.add_point(team);
        let scores = game.scores();

        if score >= config.win_points {
            game.reset();

            return MoveOutcome {
                teleport_to: None,
                scored: Some(team),
                scores: Some(scores),
                winner: Some(team),
                ..MoveOutcome::default()
            };
        }

        return MoveOutcome {
            teleport_to: Some(team_spawn_target(config, team)),
            scored: Some(team),
            scores: Some(scores),
            ..MoveOutcome::default()
        };
    }

    let own_cage = team.own_cage(config);

    if !own_cage.contains(from) && own_cage.contains(to) {
        return MoveOutcome {
            teleport_to: Some(team_spawn_target(config, team)),
            message: Some(MoveMessage::OwnCage),
            ..MoveOutcome::default()
        };
    }

    MoveOutcome::default()
}
