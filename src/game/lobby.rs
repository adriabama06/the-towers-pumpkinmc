//! Lobby item handlers: wait-area drop blocking and concrete team selection.

use std::sync::Arc;

use pumpkin_plugin_api::{
    Context, EventPriority, Player, Server,
    events::{
        EventHandler, EventRef, InventoryClickEvent, PlayerDropItemEvent, PlayerInteractEvent,
    },
    events_wit::{ClickType, InteractAction},
};

use crate::{geometry::Vec3, state::PluginState, text};

use super::{
    actions::{JoinOutcome, join_team},
    rules::is_wait_area_position,
    team::Team,
};

/// Handles wait-area item drops and right-clicking the team selection concrete.
pub(super) struct LobbyHandler {
    state: Arc<PluginState>,
}

impl LobbyHandler {
    fn new(state: Arc<PluginState>) -> Self {
        Self { state }
    }
}

fn player_position(player: &Player) -> Vec3<f64> {
    let (x, y, z) = player.get_position();

    Vec3::new(x, y, z)
}

impl EventHandler<PlayerDropItemEvent> for LobbyHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerDropItemEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let in_wait_area = {
            let config = self.state.config.read().expect("config lock poisoned");

            is_wait_area_position(&config, player_position(&data.player))
        };

        if in_wait_area {
            let _ = event.update(|event| event.cancelled = true);
        }
    }
}

impl EventHandler<InventoryClickEvent> for LobbyHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryClickEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let is_drop = match data.click_type {
            ClickType::Drop | ClickType::ControlDrop => true,
            ClickType::Left | ClickType::Right => data.slot == -999,
            _ => false,
        };

        if !is_drop {
            return;
        }

        let in_wait_area = {
            let config = self.state.config.read().expect("config lock poisoned");

            is_wait_area_position(&config, player_position(&data.player))
        };

        if in_wait_area {
            let _ = event.update(|event| event.cancelled = true);
        }
    }
}

impl EventHandler<PlayerInteractEvent> for LobbyHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerInteractEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        if !matches!(
            data.action,
            InteractAction::RightClickAir | InteractAction::RightClickBlock
        ) {
            return;
        }

        let enabled = {
            let config = self.state.config.read().expect("config lock poisoned");

            config.game.enabled
        };

        if !enabled {
            return;
        }

        let player = &data.player;
        let Some(item) = player.get_inventory().get_item_in_hand(data.hand) else {
            return;
        };
        let item_key = item.get_registry_key().await;
        drop(item);

        let Some(team) = Team::from_lobby_item(&item_key) else {
            return;
        };

        let _ = event.update(|event| event.cancelled = true);

        let texts = self
            .state
            .texts
            .read()
            .expect("texts lock poisoned")
            .clone();
        let message = match join_team(&self.state, &server, player, team).await {
            Ok(JoinOutcome::Joined) => text::render_message(
                &texts.messages.joined_team,
                &[("team", team.display_name())],
            ),

            Ok(JoinOutcome::AlreadyOnTeam(current_team)) => text::render_message(
                &texts.messages.already_on_team,
                &[("team", current_team.display_name())],
            ),

            Err(err) => err.message(&texts),
        };

        player.send_system_message(text::component(&message), false);
    }
}

pub(super) fn register(context: &Context, state: &Arc<PluginState>) {
    context.register_event_handler::<PlayerDropItemEvent, _>(
        LobbyHandler::new(Arc::clone(state)),
        EventPriority::Normal,
        true,
    );
    context.register_event_handler::<InventoryClickEvent, _>(
        LobbyHandler::new(Arc::clone(state)),
        EventPriority::Normal,
        true,
    );
    context.register_event_handler::<PlayerInteractEvent, _>(
        LobbyHandler::new(Arc::clone(state)),
        EventPriority::Normal,
        true,
    );
}
