//! Game state, rules, scoreboard and Pumpkin event handlers.
//!
//! The pure logic lives in [`team`], [`state`] and [`rules`]; the remaining modules
//! integrate that logic with the Pumpkin plugin API.

mod actions;
mod combat;
mod events;
mod lobby;
mod protection;
mod rules;
mod scoreboard;
mod snapshot;
mod state;
mod team;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use pumpkin_plugin_api::{
    Context, EventPriority,
    events::{PlayerJoinEvent, PlayerLeaveEvent, PlayerMoveEvent},
};

use crate::state::PluginState;

pub use actions::{JoinOutcome, join_team, refresh_all_scoreboards, save_game_area_snapshot};
pub use state::GameState;
pub use team::Team;

use events::{JoinHandler, LeaveHandler, MoveHandler};

/// Registers all game event handlers.
pub fn register_handlers(context: &Context, state: Arc<PluginState>) {
    context.register_event_handler::<PlayerJoinEvent, _>(
        JoinHandler::new(Arc::clone(&state)),
        EventPriority::Normal,
        false,
    );
    context.register_event_handler::<PlayerLeaveEvent, _>(
        LeaveHandler::new(Arc::clone(&state)),
        EventPriority::Normal,
        false,
    );
    context.register_event_handler::<PlayerMoveEvent, _>(
        MoveHandler::new(Arc::clone(&state)),
        EventPriority::Normal,
        true,
    );

    combat::register(context, &state);
    lobby::register(context, &state);
    protection::register(context, &state);
}
