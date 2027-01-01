//! Per-match player assignments, scores and recent attacker credit (no map or lifecycle state).

use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};

use crate::{config::EventsConfig, geometry::Vec3};

use super::team::{Scores, Team};

const KILL_CREDIT_TIMEOUT: Duration = Duration::from_secs(10);

/// Periodic match events due on a 1-second tick.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct DueMatchEvents {
    pub xp_orb: Option<(Vec<Vec3<f64>>, u32)>,
    pub iron_ingot: Option<(Vec<Vec3<f64>>, u8)>,
    pub chest_refill: bool,
}

impl DueMatchEvents {
    pub const fn is_empty(&self) -> bool {
        self.xp_orb.is_none() && self.iron_ingot.is_none() && !self.chest_refill
    }
}

/// Elapsed-second counters for periodic match events.
#[derive(Debug, Default)]
struct MatchEventTimers {
    xp_orb_elapsed: u64,
    iron_ingot_elapsed: u64,
    chest_refill_elapsed: u64,
}

impl MatchEventTimers {
    fn tick(&mut self, config: &EventsConfig) -> DueMatchEvents {
        let xp_orb = (!config.xp_orb.positions.is_empty()
            && tick_interval(&mut self.xp_orb_elapsed, config.xp_orb.interval_seconds))
        .then(|| (config.xp_orb.positions.clone(), config.xp_orb.amount));

        let iron_ingot = (!config.iron_ingot.positions.is_empty()
            && tick_interval(
                &mut self.iron_ingot_elapsed,
                config.iron_ingot.interval_seconds,
            ))
        .then(|| {
            (
                config.iron_ingot.positions.clone(),
                config.iron_ingot.amount,
            )
        });

        let chest_refill = tick_interval(
            &mut self.chest_refill_elapsed,
            config.chest_refill.interval_seconds,
        );

        DueMatchEvents {
            xp_orb,
            iron_ingot,
            chest_refill,
        }
    }
}

fn tick_interval(elapsed: &mut u64, interval_seconds: u64) -> bool {
    if interval_seconds == 0 {
        *elapsed = 0;
        return false;
    }

    *elapsed += 1;

    if *elapsed >= interval_seconds {
        *elapsed = 0;
        true
    } else {
        false
    }
}

#[derive(Debug)]
struct LastAttacker {
    name: String,
    at: Instant,
}

/// Teams, scores and elapsed time of an active match.
///
/// Kept inside `MatchPhase::Active` and managed by `MatchManager`.
#[derive(Debug)]
pub(super) struct MatchState {
    teams: BTreeMap<String, Team>,
    scores: Scores,
    started_at: Instant,
    last_attackers: BTreeMap<String, LastAttacker>,
    dirty_blocks: BTreeSet<Vec3<i32>>,
    event_timers: MatchEventTimers,
}

impl Default for MatchState {
    fn default() -> Self {
        Self {
            teams: BTreeMap::new(),
            scores: Scores::default(),
            started_at: Instant::now(),
            last_attackers: BTreeMap::new(),
            dirty_blocks: BTreeSet::new(),
            event_timers: MatchEventTimers::default(),
        }
    }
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

    pub fn remove_player(&mut self, player_name: &str) -> bool {
        self.last_attackers.remove(player_name);
        self.teams.remove(player_name).is_some()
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

    /// Returns the current number of players on each team.
    pub fn team_counts(&self) -> super::team::TeamCounts {
        let mut counts = super::team::TeamCounts::default();

        for &team in self.teams.values() {
            match team {
                Team::Blue => counts.blue += 1,
                Team::Red => counts.red += 1,
            }
        }

        counts
    }

    /// Returns the elapsed match time in whole seconds since this match started.
    pub fn elapsed_seconds(&self) -> u64 {
        self.started_at.elapsed().as_secs()
    }

    pub const fn scores(&self) -> Scores {
        self.scores
    }

    pub fn add_point(&mut self, team: Team) -> u32 {
        self.scores.add_point(team)
    }

    /// Advances periodic match event timers by one second and returns any due events.
    pub fn tick_events(&mut self, config: &EventsConfig) -> DueMatchEvents {
        self.event_timers.tick(config)
    }

    /// Marks `pos` as modified during the active match so it will be restored on match end.
    pub fn record_dirty_block(&mut self, pos: Vec3<i32>) {
        self.dirty_blocks.insert(pos);
    }

    /// Clears all tracked dirty block positions (for example after `/towers save`).
    pub fn clear_dirty_blocks(&mut self) {
        self.dirty_blocks.clear();
    }

    /// Consumes and returns all block positions modified during the active match.
    pub fn take_dirty_blocks(&mut self) -> BTreeSet<Vec3<i32>> {
        std::mem::take(&mut self.dirty_blocks)
    }
}
