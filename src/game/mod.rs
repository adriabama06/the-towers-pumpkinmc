//! Match lifecycle, rules, player effects, map snapshots and Pumpkin event adapters.
//!
//! [`lifecycle::MatchManager`] owns the active match and its phase transitions. Pure
//! rules live in [`rules`], [`state`] and [`team`]; Pumpkin effects live in [`player`],
//! [`scoreboard`], [`snapshot`] and [`events`].

mod events;
mod lifecycle;
mod player;
mod rules;
mod scheduled;
mod scoreboard;
mod snapshot;
mod state;
mod team;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use pumpkin_plugin_api::Context;

use crate::state::PluginState;

pub use lifecycle::{JoinResult, MatchManager};
pub use scoreboard::refresh_all_scoreboards;
pub use team::JoinTarget;

/// Registers all game event handlers.
pub fn register_handlers(context: &Context, state: Arc<PluginState>) {
    events::register(context, &state);
}
