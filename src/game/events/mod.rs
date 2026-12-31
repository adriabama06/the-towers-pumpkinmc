//! Pumpkin event handlers. Each module adapts host events and delegates to game logic.

mod combat;
mod connection;
mod lobby;
mod movement;
mod protection;

use std::sync::Arc;

use pumpkin_plugin_api::{Context, Player};

use crate::{geometry::Vec3, state::PluginState};

use super::rules::is_wait_area_position;

/// Returns the player's current position as a `Vec3<f64>`.
pub(super) fn player_position(player: &Player) -> Vec3<f64> {
    let (x, y, z) = player.get_position();

    Vec3::new(x, y, z)
}

/// Returns whether the player is inside the configured waiting area while the game is enabled.
pub(super) fn in_wait_area(state: &PluginState, player: &Player) -> bool {
    let config = state.config();

    is_wait_area_position(&config, player_position(player))
}

/// Registers all game event handlers.
///
/// Pumpkin runs blocking handlers in registration order, so registration order and the
/// blocking flag (`true` for blocking handlers) must be preserved.
pub fn register(context: &Context, state: &Arc<PluginState>) {
    connection::register(context, state);
    movement::register(context, state);
    combat::register(context, state);
    lobby::register(context, state);
    protection::register(context, state);
}
