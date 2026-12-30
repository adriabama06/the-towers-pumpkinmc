//! Lobby item handlers: wait-area drop blocking and concrete team selection.

use std::sync::Arc;

use pumpkin_plugin_api::{
    Context, EventPriority, ItemStack, Player, Server,
    events::{
        EventHandler, EventRef, InventoryClickEvent, PlayerDropItemEvent, PlayerInteractEvent,
        PlayerSwapHandsEvent,
    },
    events_wit::{ClickType, InteractAction},
};

use crate::{geometry::Vec3, state::PluginState, text};

use super::super::{lifecycle::JoinResult, rules::is_wait_area_position, team::Team};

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

fn in_wait_area(state: &PluginState, player: &Player) -> bool {
    let config = state.config.read().expect("config lock poisoned");

    is_wait_area_position(&config, player_position(player))
}

async fn is_lobby_selection_item(item: &ItemStack) -> bool {
    let item_key = item.get_registry_key().await;

    Team::from_lobby_item(&item_key).is_some()
}

impl EventHandler<PlayerDropItemEvent> for LobbyHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerDropItemEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        if in_wait_area(&self.state, &data.player) {
            let _ = event.update(|event| event.cancelled = true);
        }
    }
}

impl EventHandler<InventoryClickEvent> for LobbyHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, InventoryClickEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        if !in_wait_area(&self.state, &data.player) {
            return;
        }

        let is_drop = match data.click_type {
            ClickType::Drop | ClickType::ControlDrop => true,
            ClickType::Left | ClickType::Right => data.slot == -999,
            _ => false,
        };

        if is_drop {
            let _ = event.update(|event| event.cancelled = true);
            return;
        }

        // Team selection items must stay in their original slots: block clicks that pick
        // them up, place them, swap them (including number keys) or act on them.
        let mut moves_selection_item = false;

        if let Some(item) = data.clicked_item.as_ref() {
            moves_selection_item = is_lobby_selection_item(item).await;
        }

        if !moves_selection_item {
            if let Some(item) = data.cursor.as_ref() {
                moves_selection_item = is_lobby_selection_item(item).await;
            }
        }

        if !moves_selection_item && matches!(data.click_type, ClickType::NumberKey) {
            if (0..=8).contains(&data.hotbar_button) {
                let inventory = data.player.get_inventory().as_inventory();

                if let Some(item) = inventory.get_item(data.hotbar_button as u32) {
                    moves_selection_item = is_lobby_selection_item(&item).await;
                }
            }
        }

        if moves_selection_item {
            let _ = event.update(|event| event.cancelled = true);
        }
    }
}

impl EventHandler<PlayerSwapHandsEvent> for LobbyHandler {
    async fn handle(&self, _server: Server, event: EventRef<'_, PlayerSwapHandsEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        // Swapping hands would move a team selection item into the offhand slot.
        if in_wait_area(&self.state, &data.player) {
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
        let message = match self
            .state
            .matches
            .join_team(&self.state, &server, player, team)
            .await
        {
            Ok(JoinResult::Joined) => texts.format_message(
                &texts.messages.joined_team,
                &[("team", team.display_name())],
            ),

            Ok(JoinResult::AlreadyOnTeam(current_team)) => texts.format_message(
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
    context.register_event_handler::<PlayerSwapHandsEvent, _>(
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
