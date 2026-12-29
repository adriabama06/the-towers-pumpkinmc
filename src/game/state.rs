//! Runtime state for the current match.

use std::collections::BTreeMap;

use super::team::{Scores, Team};

/// Runtime state for the current match.
#[derive(Debug, Default)]
pub struct GameState {
    teams: BTreeMap<String, Team>,
    scores: Scores,
}

impl GameState {
    pub fn team_of(&self, player_name: &str) -> Option<Team> {
        self.teams.get(player_name).copied()
    }

    /// Adds a player to a team, unless they are already on one.
    ///
    /// Returns the player's current team when they cannot switch teams.
    pub fn join_team(&mut self, player_name: &str, team: Team) -> Result<(), Team> {
        if let Some(current_team) = self.team_of(player_name) {
            return Err(current_team);
        }

        self.teams.insert(player_name.to_string(), team);
        Ok(())
    }

    pub fn remove_player(&mut self, player_name: &str) {
        self.teams.remove(player_name);
    }

    pub const fn scores(&self) -> Scores {
        self.scores
    }

    pub(super) fn add_point(&mut self, team: Team) -> u32 {
        self.scores.add_point(team)
    }

    pub(super) fn snapshot(&self) -> (Scores, BTreeMap<String, Team>) {
        (self.scores, self.teams.clone())
    }

    /// Removes everyone from their team and resets scores.
    pub fn reset(&mut self) {
        self.teams.clear();
        self.scores.reset();
    }
}
