//! Per-match player assignments, scores and recent attacker credit (no map or lifecycle state).

use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use super::team::{Scores, Team};

const KILL_CREDIT_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug)]
struct LastAttacker {
    name: String,
    at: Instant,
}

/// Teams and scores of an active match.
///
/// Kept inside `MatchPhase::Active` and managed by `MatchManager`.
#[derive(Debug, Default)]
pub(super) struct MatchState {
    teams: BTreeMap<String, Team>,
    scores: Scores,
    last_attackers: BTreeMap<String, LastAttacker>,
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
        self.last_attackers.remove(player_name);
    }

    /// Records the most recent player who damaged `victim`.
    pub fn record_attacker(&mut self, victim: &str, attacker: &str) {
        self.last_attackers.insert(
            victim.to_string(),
            LastAttacker {
                name: attacker.to_string(),
                at: Instant::now(),
            },
        );
    }

    /// Consumes the most recent attacker of `victim` if the hit happened within the credit window.
    pub fn take_last_attacker(&mut self, victim: &str) -> Option<String> {
        let entry = self.last_attackers.remove(victim)?;

        if entry.at.elapsed() <= KILL_CREDIT_TIMEOUT {
            Some(entry.name)
        } else {
            None
        }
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
