//! Runtime state for the current match.

use std::collections::BTreeMap;

use super::{
    snapshot::MapSnapshot,
    team::{Scores, Team},
};

/// Runtime state for the current match.
#[derive(Debug, Default)]
pub struct GameState {
    teams: BTreeMap<String, Team>,
    scores: Scores,
    map_snapshot: Option<MapSnapshot>,
    restoring_map: bool,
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

    /// Returns whether any player is currently assigned to a team.
    pub fn has_team_players(&self) -> bool {
        !self.teams.is_empty()
    }

    /// Returns whether the match must reset because no player remains on either team.
    pub fn should_reset_without_team_players(&self) -> bool {
        !self.has_team_players()
            && !self.restoring_map
            && (self.map_snapshot.is_some() || self.scores != Scores::default())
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

    pub fn has_map_snapshot(&self) -> bool {
        self.map_snapshot.is_some()
    }

    pub fn set_map_snapshot(&mut self, snapshot: MapSnapshot) {
        self.map_snapshot = Some(snapshot);
    }

    pub fn take_map_snapshot(&mut self) -> Option<MapSnapshot> {
        self.map_snapshot.take()
    }

    pub fn is_restoring_map(&self) -> bool {
        self.restoring_map
    }

    pub fn set_restoring_map(&mut self, restoring: bool) {
        self.restoring_map = restoring;
    }

    /// Removes everyone from their team and resets scores.
    ///
    /// The map snapshot is kept until it has been restored by the winner handling.
    pub fn reset(&mut self) {
        self.teams.clear();
        self.scores.reset();
    }
}
