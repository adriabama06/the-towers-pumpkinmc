//! Scheduled match tasks: periodic arena events and deferred post-match map restoration.

use std::sync::{Arc, Mutex};

use pumpkin_plugin_api::{ItemStack, ItemStackExt, Server, scheduler};
use tracing::info;

use crate::state::PluginState;

use super::{
    scoreboard::refresh_all_scoreboards,
    snapshot::{SavedChest, resolve_world, restore_chests},
    state::DueMatchEvents,
};

/// Work produced by advancing periodic match timers by one second.
pub(super) struct ScheduledMatchAction {
    pub(super) world_name: String,
    pub(super) due: DueMatchEvents,
    pub(super) chests: Option<Arc<Vec<SavedChest>>>,
}

/// Tracks the in-memory Pumpkin scheduler task IDs owned by [`super::MatchManager`].
#[derive(Default)]
pub(super) struct MatchTasks {
    event_task: Mutex<Option<u32>>,
    restore_task: Mutex<Option<u32>>,
}

impl MatchTasks {
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// Starts the 20-tick repeating task that drives periodic match events.
    pub(super) fn start_event_task(&self, state: Arc<PluginState>) {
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
    pub(super) fn stop_event_task(&self) {
        let task_id = self
            .event_task
            .lock()
            .expect("event task lock poisoned")
            .take();

        if let Some(task_id) = task_id {
            scheduler::cancel_task(task_id);
        }
    }

    pub(super) fn set_restore_task(&self, task_id: u32) {
        let previous = self
            .restore_task
            .lock()
            .expect("restore task lock poisoned")
            .replace(task_id);

        if let Some(previous) = previous {
            scheduler::cancel_task(previous);
        }
    }

    pub(super) fn clear_restore_task(&self) {
        *self
            .restore_task
            .lock()
            .expect("restore task lock poisoned") = None;
    }

    /// Cancels every scheduled in-memory task owned by the match manager.
    pub(super) fn stop_all(&self) {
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
}

async fn run_scheduled_match_events(state: &PluginState, server: &Server) {
    let config = state.config();

    if !config.game.enabled {
        return;
    }

    let Some(action) = state.matches.tick_match_events(&config.events) else {
        return;
    };

    refresh_all_scoreboards(state, server);

    if action.due.is_empty() {
        return;
    }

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
