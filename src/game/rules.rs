//! Pure movement, restriction, scoring and orientation rules.

use crate::{
    config::Config,
    geometry::{BlockPos, Vec3},
};

use super::{state::GameState, team::Team};

/// Result of evaluating a player's movement against the current game rules.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MoveOutcome {
    /// Spawn and orientation the moving player has to be teleported to, if any.
    pub teleport_to: Option<TeleportTarget>,
    /// Team that scored a point with this movement.
    pub scored: Option<Team>,
    /// Team that won the game, which resets the match and teleports everyone.
    pub winner: Option<Team>,
}

/// Where to teleport a player and which way they should face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TeleportTarget {
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
}

fn yaw_towards(from: Vec3, to: Vec3) -> f32 {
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

/// Returns whether blocks at `pos` cannot be modified while the game is enabled.
pub fn is_protected_position(config: &Config, pos: BlockPos) -> bool {
    config.game_enabled
        && (config.wait.area.contains_block(pos)
            || config.teams.blue.cage.contains_block(pos)
            || config.teams.red.cage.contains_block(pos))
}

/// Evaluates a move and updates the game state accordingly.
///
/// This contains all movement-related game logic so it can be tested without a running server.
pub fn evaluate_move(
    config: &Config,
    game: &mut GameState,
    player_name: &str,
    from: Vec3,
    to: Vec3,
) -> MoveOutcome {
    if !config.game_enabled {
        return MoveOutcome::default();
    }

    let team = game.team_of(player_name);

    if !config.game_area.contains(to) {
        let target = match team {
            Some(team) => team_spawn_target(config, team),
            None => wait_spawn_target(config),
        };

        return MoveOutcome {
            teleport_to: Some(target),
            ..MoveOutcome::default()
        };
    }

    let Some(team) = team else {
        if !config.wait.area.contains(to) {
            return MoveOutcome {
                teleport_to: Some(wait_spawn_target(config)),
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

        if score >= config.win_points {
            game.reset();

            return MoveOutcome {
                teleport_to: None,
                scored: Some(team),
                winner: Some(team),
            };
        }

        return MoveOutcome {
            teleport_to: Some(team_spawn_target(config, team)),
            scored: Some(team),
            winner: None,
        };
    }

    let own_cage = team.own_cage(config);

    if !own_cage.contains(from) && own_cage.contains(to) {
        return MoveOutcome {
            teleport_to: Some(team_spawn_target(config, team)),
            ..MoveOutcome::default()
        };
    }

    MoveOutcome::default()
}
