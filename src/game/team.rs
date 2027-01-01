//! Teams, team selection targets, player counts and match scores.

use std::{cmp::Ordering, collections::hash_map::RandomState, hash::BuildHasher};

use crate::{
    config::Config,
    geometry::{Cuboid, Vec3},
};

/// Hotbar slot (0-8) where the random-team Nether Star is placed (hotbar slot 5).
pub const RANDOM_LOBBY_SLOT: u8 = 4;

/// Target requested by `/join <team|random>` or a lobby selection item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinTarget {
    Team(Team),
    Random,
}

impl JoinTarget {
    pub fn parse(input: &str) -> Option<Self> {
        if let Some(team) = Team::parse(input) {
            return Some(Self::Team(team));
        }

        match input.trim().to_ascii_lowercase().as_str() {
            "random" => Some(Self::Random),
            _ => None,
        }
    }

    /// Returns the join target selected by a lobby item.
    pub fn from_lobby_item(registry_key: &str) -> Option<Self> {
        if let Some(team) = Team::from_lobby_item(registry_key) {
            return Some(Self::Team(team));
        }

        let key = registry_key
            .strip_prefix("minecraft:")
            .unwrap_or(registry_key);

        match key {
            "nether_star" => Some(Self::Random),
            _ => None,
        }
    }
}

/// Number of players currently assigned to each team.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TeamCounts {
    pub blue: usize,
    pub red: usize,
}

impl TeamCounts {
    pub const fn get(self, team: Team) -> usize {
        match team {
            Team::Blue => self.blue,
            Team::Red => self.red,
        }
    }
}

/// Selects a team for `/join random`:
/// 1. The team with fewer players.
/// 2. On a tie, the team with fewer points.
/// 3. On a full tie, `Team::Blue` if `blue_on_tie` is true, otherwise `Team::Red`.
pub fn select_balanced_team(counts: TeamCounts, scores: Scores, blue_on_tie: bool) -> Team {
    match counts.blue.cmp(&counts.red) {
        Ordering::Less => Team::Blue,
        Ordering::Greater => Team::Red,
        Ordering::Equal => match scores.blue.cmp(&scores.red) {
            Ordering::Less => Team::Blue,
            Ordering::Greater => Team::Red,
            Ordering::Equal => {
                if blue_on_tie {
                    Team::Blue
                } else {
                    Team::Red
                }
            }
        },
    }
}

/// Returns a pseudo-random boolean seeded from the runtime's random state.
pub fn random_bool() -> bool {
    RandomState::new().hash_one(0u8) & 1 == 0
}

/// The two teams available in the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Team {
    Blue,
    Red,
}

impl Team {
    pub fn parse(input: &str) -> Option<Self> {
        match input.trim().to_ascii_lowercase().as_str() {
            "blue" => Some(Self::Blue),
            "red" => Some(Self::Red),
            _ => None,
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Blue => "Blue",
            Self::Red => "Red",
        }
    }

    /// Returns the team selected by a lobby concrete item.
    pub fn from_lobby_item(registry_key: &str) -> Option<Self> {
        let key = registry_key
            .strip_prefix("minecraft:")
            .unwrap_or(registry_key);

        match key {
            "blue_concrete" => Some(Self::Blue),
            "red_concrete" => Some(Self::Red),
            _ => None,
        }
    }

    /// Hotbar slot (0-8) where this team's lobby concrete is placed.
    ///
    /// Hotbar slots 4 and 6 (keys 4 and 6) correspond to indices 3 and 5.
    pub const fn lobby_slot(self) -> u8 {
        match self {
            Self::Blue => 3,
            Self::Red => 5,
        }
    }

    /// RGB color used to dye this team's leather armor.
    pub const fn armor_color(self) -> i32 {
        match self {
            Self::Blue => 0x3C_44_AA,
            Self::Red => 0xB0_2E_26,
        }
    }

    pub fn spawn(self, config: &Config) -> Vec3<f64> {
        match self {
            Self::Blue => config.teams.blue.spawn,
            Self::Red => config.teams.red.spawn,
        }
    }

    /// Enemy cage this team must enter to score a point.
    pub fn enemy_cage(self, config: &Config) -> Cuboid {
        match self {
            Self::Blue => config.teams.red.cage,
            Self::Red => config.teams.blue.cage,
        }
    }

    /// Cage located at this team's own base. Entering it returns the player to spawn
    /// without scoring.
    pub fn own_cage(self, config: &Config) -> Cuboid {
        match self {
            Self::Blue => config.teams.blue.cage,
            Self::Red => config.teams.red.cage,
        }
    }
}

/// Current match score for both teams.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Scores {
    pub blue: u32,
    pub red: u32,
}

impl Scores {
    pub const fn get(self, team: Team) -> u32 {
        match team {
            Team::Blue => self.blue,
            Team::Red => self.red,
        }
    }

    pub fn add_point(&mut self, team: Team) -> u32 {
        let score = match team {
            Team::Blue => &mut self.blue,
            Team::Red => &mut self.red,
        };

        *score += 1;
        *score
    }
}
