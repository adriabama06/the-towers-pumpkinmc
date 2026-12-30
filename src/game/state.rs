//! Per-match player assignments and scores (no map or lifecycle state).

use std::collections::BTreeMap;

use super::team::{Scores, Team};

/// Teams and scores of an active match.
///
/// Kept inside `MatchPhase::Active` and managed by `MatchManager`.
#[derive(Debug, Default)]
pub(super) struct MatchState {
    teams: BTreeMap<String, Team>,
    scores: Scores,
}

impl MatchState {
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

    /// Returns whether any player is currently assigned to a team.
    pub fn has_team_players(&self) -> bool {
        !self.teams.is_empty()
    }

    pub const fn scores(&self) -> Scores {
        self.scores
    }

    pub fn add_point(&mut self, team: Team) -> u32 {
        self.scores.add_point(team)
    }
}
