//! Teams and match scores.

use crate::{
    config::Config,
    geometry::{Cuboid, Vec3},
};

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

    pub fn spawn(self, config: &Config) -> Vec3<f64> {
        match self {
            Self::Blue => config.teams.blue.spawn,
            Self::Red => config.teams.red.spawn,
        }
    }

    /// Enemy cage this team must enter to score a point.
    pub fn enemy_cage(self, config: &Config) -> Cuboid {
        match self {
            Self::Blue => config.teams.blue.cage,
            Self::Red => config.teams.red.cage,
        }
    }

    /// Cage located at this team's own base. Entering it returns the player to spawn
    /// without scoring.
    pub fn own_cage(self, config: &Config) -> Cuboid {
        match self {
            Self::Blue => config.teams.red.cage,
            Self::Red => config.teams.blue.cage,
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

    pub(super) fn add_point(&mut self, team: Team) -> u32 {
        let score = match team {
            Team::Blue => &mut self.blue,
            Team::Red => &mut self.red,
        };

        *score += 1;
        *score
    }

    pub(super) fn reset(&mut self) {
        self.blue = 0;
        self.red = 0;
    }
}
