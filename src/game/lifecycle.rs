//! Match lifecycle owner: coordinates teams, scores, map phases and match resets.

use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex},
};

use pumpkin_plugin_api::{ItemStack, ItemStackExt, Player, Server, scheduler, world::World};
use tracing::{error, info, warn};

use crate::{
    config::{Config, EventsConfig},
    geometry::Vec3,
    state::PluginState,
    text::{self, Texts},
};

use super::{
    player::reset_player_at_spawn,
    rules::{
        MoveDecision, MoveMessage, MoveSound, TeleportTarget, evaluate_move, team_spawn_target,
        wait_spawn_target,
    },
    scoreboard::refresh_all_scoreboards,
    snapshot::{
        MapSnapshot, SavedChest, SavedSnapshot, clear_arena_dirty, mark_arena_dirty,
        prepare_match_snapshot, resolve_world, restore_chests, restore_dirty_snapshot,
        save_snapshot_file,
    },
    state::{DueMatchEvents, MatchState},
    team::{Scores, Team},
};

/// Result of asking to join a team.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinResult {
    Joined,
    AlreadyOnTeam(Team),
}

/// Reasons a player cannot join a team right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinError {
    Disabled,
    RestoringMap,
    TeamChangeNotAllowed(Team),
    SnapshotFailed(String),
}

impl JoinError {
    pub fn message(&self, texts: &Texts) -> String {
        match self {
            Self::Disabled => texts.format_message(&texts.messages.game_disabled, &[]),
            Self::RestoringMap => texts.format_message(&texts.messages.restoring_map, &[]),
            Self::TeamChangeNotAllowed(team) => texts.format_message(
                &texts.messages.team_change_not_allowed,
                &[("team", team.display_name())],
            ),
            Self::SnapshotFailed(err) => {
                texts.format_message(&texts.messages.snapshot_failed, &[("error", err)])
            }
        }
    }
}

/// Effect to run on a player after the match manager processes a movement.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum MoveEffect {
    Allow,
    ReturnToSpawn {
        target: TeleportTarget,
        team: Option<Team>,
        reset_loadout: bool,
        message: Option<MoveMessage>,
        sound: Option<MoveSound>,
    },
    Score {
        team: Team,
        scores: Scores,
        return_to: TeleportTarget,
    },
    Win {
        winner: Team,
        final_scores: Scores,
        snapshot: Arc<MapSnapshot>,
        dirty_blocks: BTreeSet<Vec3<i32>>,
    },
}

/// Result of reserving a team-join transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum JoinStart {
    /// Caller must prepare the map (optionally reusing a cached snapshot) and then call
    /// `finish_preparation` or `fail_preparation`.
    Prepare(Option<Arc<MapSnapshot>>),
    /// Player was added to an already active match.
    Active,
    AlreadyOnTeam(Team),
}

enum MatchPhase {
    /// No match in progress; teams and scores are clear.
    Idle {
        cached_snapshot: Option<Arc<MapSnapshot>>,
    },
    /// The first join reserved the arena and is loading/creating the map snapshot.
    Preparing,
    Active {
        state: MatchState,
        snapshot: Arc<MapSnapshot>,
        original_chests: Arc<Vec<SavedChest>>,
    },
    /// Match ended (win or empty teams); blocks are being restored before returning to `Idle`.
    Restoring,
}

struct ScheduledMatchAction {
    world_name: String,
    due: DueMatchEvents,
    chests: Option<Arc<Vec<SavedChest>>>,
}

/// Single owner of the active match. Only this type transitions `MatchPhase`.
pub struct MatchManager {
    phase: Mutex<MatchPhase>,
    event_task: Mutex<Option<u32>>,
    restore_task: Mutex<Option<u32>>,
}

impl Default for MatchManager {
    fn default() -> Self {
        Self::new()
    }
}

impl MatchManager {
    pub fn new() -> Self {
        Self {
            phase: Mutex::new(MatchPhase::Idle {
                cached_snapshot: None,
            }),
            event_task: Mutex::new(None),
            restore_task: Mutex::new(None),
        }
    }

    pub fn team_of(&self, player_name: &str) -> Option<Team> {
        let phase = self.phase.lock().expect("match phase lock poisoned");

        match &*phase {
            MatchPhase::Active { state, .. } => state.team_of(player_name),
            _ => None,
        }
    }

    pub fn scores(&self) -> Scores {
        let phase = self.phase.lock().expect("match phase lock poisoned");

        match &*phase {
            MatchPhase::Active { state, .. } => state.scores(),
            _ => Scores::default(),
        }
    }

    pub(super) fn begin_join(&self, player_name: &str, team: Team) -> Result<JoinStart, JoinError> {
        let mut phase = self.phase.lock().expect("match phase lock poisoned");

        match &mut *phase {
            MatchPhase::Idle { cached_snapshot } => {
                let cached = cached_snapshot.take();
                *phase = MatchPhase::Preparing;
                Ok(JoinStart::Prepare(cached))
            }

            MatchPhase::Preparing | MatchPhase::Restoring => Err(JoinError::RestoringMap),

            MatchPhase::Active { state, .. } => match state.team_of(player_name) {
                Some(current) if current == team => Ok(JoinStart::AlreadyOnTeam(current)),
                Some(current) => Err(JoinError::TeamChangeNotAllowed(current)),
                None => {
                    state
                        .join_team(player_name, team)
                        .map_err(JoinError::TeamChangeNotAllowed)?;
                    Ok(JoinStart::Active)
                }
            },
        }
    }

    pub(super) fn finish_preparation(
        &self,
        player_name: &str,
        team: Team,
        snapshot: Arc<MapSnapshot>,
        original_chests: Vec<SavedChest>,
    ) {
        let mut phase = self.phase.lock().expect("match phase lock poisoned");

        if matches!(*phase, MatchPhase::Preparing) {
            let mut state = MatchState::default();
            let _ = state.join_team(player_name, team);
            *phase = MatchPhase::Active {
                state,
                snapshot,
                original_chests: Arc::new(original_chests),
            };
        }
    }

    pub(super) fn fail_preparation(&self) {
        let mut phase = self.phase.lock().expect("match phase lock poisoned");

        if matches!(*phase, MatchPhase::Preparing) {
            *phase = MatchPhase::Idle {
                cached_snapshot: None,
            };
        }
    }

    /// Marks `pos` as modified during an active match if it falls inside the snapshot area.
    pub(super) fn record_dirty_block(&self, pos: Vec3<i32>) {
        let mut phase = self.phase.lock().expect("match phase lock poisoned");

        if let MatchPhase::Active {
            state, snapshot, ..
        } = &mut *phase
        {
            if snapshot.area().contains_block(pos) {
                state.record_dirty_block(pos);
            }
        }
    }

    /// Marks all `positions` inside the snapshot area as modified during an active match.
    pub(super) fn record_dirty_blocks(&self, positions: impl IntoIterator<Item = Vec3<i32>>) {
        let mut phase = self.phase.lock().expect("match phase lock poisoned");

        if let MatchPhase::Active {
            state, snapshot, ..
        } = &mut *phase
        {
            let area = snapshot.area();
            for pos in positions {
                if area.contains_block(pos) {
                    state.record_dirty_block(pos);
                }
            }
        }
    }

    /// Removes a player from the active match without restoring the map by itself.
    pub fn remove_player(&self, player_name: &str) {
        let mut phase = self.phase.lock().expect("match phase lock poisoned");

        if let MatchPhase::Active { state, .. } = &mut *phase {
            state.remove_player(player_name);
        }
    }

    /// Records the most recent player who damaged `victim` during an active match.
    pub(super) fn record_attacker(&self, victim: &str, attacker: &str) {
        let mut phase = self.phase.lock().expect("match phase lock poisoned");

        if let MatchPhase::Active { state, .. } = &mut *phase {
            state.record_attacker(victim, attacker);
        }
    }

    /// Consumes the most recent attacker of `victim` if within the kill-credit window.
    pub(super) fn take_last_attacker(&self, victim: &str) -> Option<String> {
        let mut phase = self.phase.lock().expect("match phase lock poisoned");

        match &mut *phase {
            MatchPhase::Active { state, .. } => state.take_last_attacker(victim),
            _ => None,
        }
    }

    /// Evaluates a movement and applies score/phase transitions atomically.
    pub(super) fn process_move(
        &self,
        config: &Config,
        player_name: &str,
        from: Vec3<f64>,
        to: Vec3<f64>,
    ) -> MoveEffect {
        let mut phase = self.phase.lock().expect("match phase lock poisoned");
        let team = match &*phase {
            MatchPhase::Active { state, .. } => state.team_of(player_name),
            _ => None,
        };

        match evaluate_move(config, team, from, to) {
            MoveDecision::Allow => MoveEffect::Allow,

            MoveDecision::ReturnToSpawn {
                target,
                reset_loadout,
                message,
                sound,
            } => MoveEffect::ReturnToSpawn {
                target,
                team,
                reset_loadout,
                message,
                sound,
            },

            MoveDecision::Score { team, return_to } => {
                let MatchPhase::Active { state, .. } = &mut *phase else {
                    return MoveEffect::Allow;
                };
                let score = state.add_point(team);
                let scores = state.scores();

                if score >= config.win_points {
                    // Move to `Restoring` before releasing the lock so joins and resets
                    // cannot start another match while the arena is being restored.
                    let previous = std::mem::replace(&mut *phase, MatchPhase::Restoring);
                    let MatchPhase::Active {
                        mut state,
                        snapshot,
                        ..
                    } = previous
                    else {
                        unreachable!("phase was Active");
                    };
                    let dirty_blocks = state.take_dirty_blocks();

                    MoveEffect::Win {
                        winner: team,
                        final_scores: scores,
                        snapshot,
                        dirty_blocks,
                    }
                } else {
                    MoveEffect::Score {
                        team,
                        scores,
                        return_to,
                    }
                }
            }
        }
    }

    pub(super) fn begin_reset_without_players(
        &self,
    ) -> Option<(Arc<MapSnapshot>, BTreeSet<Vec3<i32>>)> {
        let mut phase = self.phase.lock().expect("match phase lock poisoned");
        let is_empty_active = matches!(
            &*phase,
            MatchPhase::Active { state, .. } if !state.has_team_players()
        );

        if !is_empty_active {
            return None;
        }

        match std::mem::replace(&mut *phase, MatchPhase::Restoring) {
            MatchPhase::Active {
                mut state,
                snapshot,
                ..
            } => {
                let dirty_blocks = state.take_dirty_blocks();
                Some((snapshot, dirty_blocks))
            }
            _ => unreachable!("phase was Active"),
        }
    }

    pub(super) fn finish_restore(&self, cached_snapshot: Option<Arc<MapSnapshot>>) {
        let mut phase = self.phase.lock().expect("match phase lock poisoned");

        if matches!(*phase, MatchPhase::Restoring) {
            *phase = MatchPhase::Idle { cached_snapshot };
        }
    }

    fn start_event_task(&self, state: Arc<PluginState>) {
        self.stop_event_task();

        let task_id = scheduler::schedule_repeating_task(20, 20, move |server| {
            let state = Arc::clone(&state);
            async move {
                run_scheduled_match_events(&state, &server).await;
            }
        });

        let mut slot = self.event_task.lock().expect("event task lock poisoned");
        *slot = Some(task_id);
    }

    /// Cancels the active match's periodic event task, if one is running.
    pub fn stop_event_task(&self) {
        let task_id = self
            .event_task
            .lock()
            .expect("event task lock poisoned")
            .take();

        if let Some(task_id) = task_id {
            scheduler::cancel_task(task_id);
        }
    }

    fn set_restore_task(&self, task_id: u32) {
        let previous = self
            .restore_task
            .lock()
            .expect("restore task lock poisoned")
            .replace(task_id);

        if let Some(previous) = previous {
            scheduler::cancel_task(previous);
        }
    }

    fn clear_restore_task(&self) {
        *self
            .restore_task
            .lock()
            .expect("restore task lock poisoned") = None;
    }

    /// Cancels any scheduled in-memory tasks owned by the match manager.
    pub fn stop_scheduled_tasks(&self) {
        self.stop_event_task();

        let task_id = self
            .restore_task
            .lock()
            .expect("restore task lock poisoned")
            .take();

        if let Some(task_id) = task_id {
            scheduler::cancel_task(task_id);
        }
    }

    fn tick_match_events(&self, events_config: &EventsConfig) -> Option<ScheduledMatchAction> {
        let mut phase = self.phase.lock().expect("match phase lock poisoned");

        let MatchPhase::Active {
            state,
            snapshot,
            original_chests,
        } = &mut *phase
        else {
            return None;
        };

        let due = state.tick_events(events_config);
        if due.is_empty() {
            return None;
        }

        let chests = due.chest_refill.then(|| Arc::clone(original_chests));

        Some(ScheduledMatchAction {
            world_name: snapshot.world_name().to_string(),
            due,
            chests,
        })
    }

    /// Captures the current `game.area` and overwrites the saved snapshot file.
    ///
    /// When a match is active, its in-memory snapshot is updated as well so the final
    /// restore uses the newly saved area.
    pub fn save_game_area_snapshot(
        &self,
        state: &PluginState,
        world: &World,
    ) -> Result<SavedSnapshot, String> {
        let area = {
            let config = state.config.read().expect("config lock poisoned");
            config.game.area
        };

        let mut phase = self.phase.lock().expect("match phase lock poisoned");

        if matches!(*phase, MatchPhase::Preparing | MatchPhase::Restoring) {
            return Err("the map is being restored".into());
        }

        let snapshot = MapSnapshot::capture(world, area)?;
        let report = SavedSnapshot {
            blocks: snapshot.block_count(),
            block_entities: snapshot.block_entity_count(),
        };

        save_snapshot_file(&state.data_folder, &snapshot)?;

        let snapshot = Arc::new(snapshot);

        match &mut *phase {
            MatchPhase::Idle { cached_snapshot } => {
                *cached_snapshot = Some(snapshot);
                if let Err(err) = clear_arena_dirty(&state.data_folder) {
                    warn!("{err}");
                }
            }

            MatchPhase::Active {
                state: match_state,
                snapshot: active_snapshot,
                original_chests,
            } => {
                *original_chests = Arc::new(snapshot.saved_chests());
                *active_snapshot = snapshot;
                match_state.clear_dirty_blocks();
            }

            MatchPhase::Preparing | MatchPhase::Restoring => {
                unreachable!("checked above")
            }
        }

        Ok(report)
    }

    /// Joins a team and prepares the player, loading or creating the map snapshot on the first join.
    pub async fn join_team(
        &self,
        state: &Arc<PluginState>,
        server: &Server,
        player: &Player,
        team: Team,
    ) -> Result<JoinResult, JoinError> {
        let (game_area, target) = {
            let config = state.config.read().expect("config lock poisoned");

            if !config.game.enabled {
                return Err(JoinError::Disabled);
            }

            (config.game.area, team_spawn_target(&config, team))
        };

        let player_name = player.get_name();

        match self.begin_join(&player_name, team)? {
            JoinStart::AlreadyOnTeam(current_team) => {
                return Ok(JoinResult::AlreadyOnTeam(current_team));
            }

            JoinStart::Active => {}

            JoinStart::Prepare(cached_snapshot) => {
                let world = player.get_world();
                match prepare_match_snapshot(
                    &state.data_folder,
                    server,
                    &world,
                    game_area,
                    cached_snapshot,
                )
                .await
                {
                    Ok(snapshot) => {
                        if let Err(err) = mark_arena_dirty(&state.data_folder) {
                            warn!("{err}");
                        }

                        let original_chests = snapshot.saved_chests();
                        self.finish_preparation(&player_name, team, snapshot, original_chests);
                        self.start_event_task(Arc::clone(state));
                    }

                    Err(err) => {
                        self.fail_preparation();
                        error!("Failed to prepare game.area snapshot for the new match: {err}");
                        return Err(JoinError::SnapshotFailed(err));
                    }
                }
            }
        }

        let texts = state.texts.read().expect("texts lock poisoned").clone();

        reset_player_at_spawn(player, Some(team), target, &texts).await;
        refresh_all_scoreboards(state, server);

        Ok(JoinResult::Joined)
    }

    /// Teleports everyone to the waiting spawn, announces the winner with the match-end
    /// sound, and then schedules restoring `game.area` on a later tick before returning
    /// the manager to `Idle`.
    pub async fn finish_game(
        &self,
        state: &Arc<PluginState>,
        server: &Server,
        winner: Team,
        final_scores: Scores,
        snapshot: Arc<MapSnapshot>,
        dirty_blocks: BTreeSet<Vec3<i32>>,
    ) {
        self.stop_event_task();

        let (wait_target, texts, match_end_sound) = {
            let config = state.config.read().expect("config lock poisoned");
            let texts = state.texts.read().expect("texts lock poisoned").clone();
            let match_end_sound = state
                .sounds
                .read()
                .expect("sounds lock poisoned")
                .match_end
                .clone();
            (wait_spawn_target(&config), texts, match_end_sound)
        };

        let blue = final_scores.get(Team::Blue).to_string();
        let red = final_scores.get(Team::Red).to_string();
        let winner_message = texts.format_message(
            &texts.messages.winner,
            &[
                ("team", winner.display_name()),
                ("blue", &blue),
                ("red", &red),
            ],
        );

        let players = server.get_all_players();

        // Move everyone out of the arena and restore the lobby kit first so the match-end
        // sound plays at the waiting spawn and packets flush before restoring blocks.
        for player in &players {
            reset_player_at_spawn(player, None, wait_target, &texts).await;
        }

        for player in &players {
            player.send_system_message(text::component(&winner_message), false);
            match_end_sound.play(player);
        }

        refresh_all_scoreboards(state, server);

        // Defer the map restoration to a later tick so the current PlayerMoveEvent
        // finishes and clients receive the teleport, kit, chat message and sound first.
        let state = Arc::clone(state);
        let task_id = scheduler::schedule_delayed_task(2, move |server| async move {
            state.matches.clear_restore_task();

            match restore_dirty_snapshot(&snapshot, &dirty_blocks, &server).await {
                Ok(()) => {
                    if let Err(err) = clear_arena_dirty(&state.data_folder) {
                        warn!("{err}");
                    }
                }
                Err(err) => {
                    error!("Failed to restore game.area from snapshot: {err}");
                }
            }

            state.matches.finish_restore(Some(snapshot));
            refresh_all_scoreboards(&state, &server);
        });

        self.set_restore_task(task_id);
    }

    /// Resets the match when no player remains on either team, restoring `game.area`.
    pub async fn reset_if_no_team_players(&self, state: &PluginState, server: &Server) {
        let Some((snapshot, dirty_blocks)) = self.begin_reset_without_players() else {
            return;
        };

        self.stop_event_task();

        info!("No players remain on either team; resetting the match");

        match restore_dirty_snapshot(&snapshot, &dirty_blocks, server).await {
            Ok(()) => {
                if let Err(err) = clear_arena_dirty(&state.data_folder) {
                    warn!("{err}");
                }
            }
            Err(err) => {
                error!("Failed to restore game.area while resetting the match: {err}");
            }
        }

        self.finish_restore(Some(snapshot));
        refresh_all_scoreboards(state, server);
    }
}

/// Broadcasts an already-formatted chat message to every online player.
pub(super) fn broadcast_message(server: &Server, message: &str) {
    for player in server.get_all_players() {
        player.send_system_message(text::component(message), false);
    }
}

/// Broadcasts the score notification to every online player.
pub(super) fn announce_score(
    server: &Server,
    scorer: &Player,
    team: Team,
    scores: Scores,
    texts: &Texts,
) {
    let player_name = scorer.get_name();
    let blue = scores.get(Team::Blue).to_string();
    let red = scores.get(Team::Red).to_string();
    let team_name = team.display_name();

    let broadcast = texts.format_message(
        &texts.messages.team_scored,
        &[
            ("player", &player_name),
            ("team", team_name),
            ("blue", &blue),
            ("red", &red),
        ],
    );

    broadcast_message(server, &broadcast);
}

async fn run_scheduled_match_events(state: &PluginState, server: &Server) {
    let (enabled, events_config) = {
        let config = state.config.read().expect("config lock poisoned");
        (config.game.enabled, config.events.clone())
    };

    if !enabled {
        return;
    }

    let Some(action) = state.matches.tick_match_events(&events_config) else {
        return;
    };

    let Some(world) = resolve_world(server, &action.world_name) else {
        return;
    };

    if let Some((positions, amount)) = action.due.xp_orb {
        for pos in positions {
            world
                .spawn_experience_orb((pos.x, pos.y, pos.z), amount)
                .await;
        }
    }

    if let Some((positions, amount)) = action.due.iron_ingot {
        for pos in positions {
            let stack = ItemStack::of("iron_ingot", amount);
            let _ = world.drop_item((pos.x, pos.y, pos.z), stack).await;
        }
    }

    if let Some(chests) = action.chests {
        let restored = restore_chests(&world, &chests).await;
        info!(
            "Regenerated {restored} original map chests in world '{}'",
            action.world_name
        );
    }
}
