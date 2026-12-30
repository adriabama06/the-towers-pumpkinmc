//! Pumpkin event handlers. Each module adapts host events and delegates to game logic.

mod combat;
mod connection;
mod lobby;
mod movement;
mod protection;

use std::sync::Arc;

use pumpkin_plugin_api::{
    Context, EventPriority,
    events::{PlayerJoinEvent, PlayerLeaveEvent, PlayerMoveEvent},
};

use crate::state::PluginState;

use connection::{JoinHandler, LeaveHandler};
use movement::MoveHandler;

/// Registers all game event handlers.
///
/// Pumpkin runs blocking handlers in registration order, so registration order and the
/// blocking flag (`true` for blocking handlers) must be preserved.
pub fn register(context: &Context, state: &Arc<PluginState>) {
    context.register_event_handler::<PlayerJoinEvent, _>(
        JoinHandler::new(Arc::clone(state)),
        EventPriority::Normal,
        false,
    );
    context.register_event_handler::<PlayerLeaveEvent, _>(
        LeaveHandler::new(Arc::clone(state)),
        EventPriority::Normal,
        false,
    );
    context.register_event_handler::<PlayerMoveEvent, _>(
        MoveHandler::new(Arc::clone(state)),
        EventPriority::Normal,
        true,
    );

    combat::register(context, state);
    lobby::register(context, state);
    protection::register(context, state);
}
