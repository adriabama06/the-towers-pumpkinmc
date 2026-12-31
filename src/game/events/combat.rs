//! Combat restrictions and waiting-area invulnerability.

use std::sync::Arc;

use pumpkin_plugin_api::{
    Context, EventPriority, Player, Server,
    events::{
        EntityDamageByBlockEvent, EntityDamageByEntityEvent, EntityDamageEvent,
        EntityExhaustionEvent, EventHandler, EventRef, FoodLevelChangeEvent, PlayerDeathEvent,
        ServerTickEndEvent,
    },
};

use crate::{geometry::Vec3, state::PluginState};

use super::super::{
    lifecycle::broadcast_message,
    player::{drop_death_items, keep_wait_player_full, respawn_player, respawn_target},
    rules::{are_teammates, is_wait_area_position},
};

/// Applies waiting-area protection and friendly-fire restrictions.
pub(super) struct CombatHandler {
    state: Arc<PluginState>,
}

impl CombatHandler {
    pub(super) fn new(state: Arc<PluginState>) -> Self {
        Self { state }
    }

    fn player_in_wait_area(&self, player: &Player) -> bool {
        let config = self.state.config.read().expect("config lock poisoned");

        is_wait_area_position(&config, player_position(player))
    }

    fn same_team_players(&self, first: &Player, second: &Player) -> bool {
        let enabled = self
            .state
            .config
            .read()
            .expect("config lock poisoned")
            .game
            .enabled;

        if !enabled {
            return false;
        }

        are_teammates(
            self.state.matches.team_of(&first.get_name()),
            self.state.matches.team_of(&second.get_name()),
        )
    }
}

fn player_position(player: &Player) -> Vec3<f64> {
    let (x, y, z) = player.get_position();

    Vec3::new(x, y, z)
}

fn find_player_by_entity_id(server: &Server, entity_id: i32) -> Option<Player> {
    server
        .get_all_players()
        .into_iter()
        .find(|player| player.as_entity().get_id() as i32 == entity_id)
}

impl EventHandler<EntityDamageEvent> for CombatHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, EntityDamageEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        if let Some(player) = find_player_by_entity_id(&server, data.entity_id) {
            if self.player_in_wait_area(&player) {
                let _ = event.update(|event| event.cancelled = true);
            }
        }
    }
}

impl EventHandler<EntityDamageByBlockEvent> for CombatHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, EntityDamageByBlockEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        if let Some(player) = find_player_by_entity_id(&server, data.entity_id) {
            if self.player_in_wait_area(&player) {
                let _ = event.update(|event| event.cancelled = true);
            }
        }
    }
}

impl EventHandler<EntityDamageByEntityEvent> for CombatHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, EntityDamageByEntityEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let Some(target) = find_player_by_entity_id(&server, data.entity_id) else {
            return;
        };

        if self.player_in_wait_area(&target) {
            let _ = event.update(|event| event.cancelled = true);
            return;
        }

        let attacker = find_player_by_entity_id(&server, data.damager_id).or_else(|| {
            data.shooter_uuid
                .and_then(|id| server.get_player_by_uuid(id))
        });

        if let Some(attacker) = attacker {
            if self.same_team_players(&target, &attacker) {
                let _ = event.update(|event| event.cancelled = true);
                return;
            }

            let enabled = self
                .state
                .config
                .read()
                .expect("config lock poisoned")
                .game
                .enabled;
            let target_name = target.get_name();
            let attacker_name = attacker.get_name();

            if enabled && !data.cancelled && attacker_name != target_name {
                self.state
                    .matches
                    .record_attacker(&target_name, &attacker_name);
            }
        }
    }
}

impl EventHandler<PlayerDeathEvent> for CombatHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, PlayerDeathEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        let Some((team, target)) = respawn_target(&self.state, &data.player) else {
            return;
        };

        let texts = self
            .state
            .texts
            .read()
            .expect("texts lock poisoned")
            .clone();
        let kill_sound = self
            .state
            .sounds
            .read()
            .expect("sounds lock poisoned")
            .kill
            .clone();
        let victim_name = data.player.get_name();
        let killer_name = self.state.matches.take_last_attacker(&victim_name);

        // Cancelling the event skips the death screen, vanilla drops and vanilla death message.
        let _ = event.update(|event| event.cancelled = true);

        if let Some(team) = team {
            drop_death_items(&data.player, team).await;
        }

        respawn_player(&data.player, team, target, &texts).await;

        if team.is_some() {
            let message = match &killer_name {
                Some(killer_name) => {
                    if let Some(killer) = server
                        .get_all_players()
                        .into_iter()
                        .find(|player| player.get_name() == *killer_name)
                    {
                        kill_sound.play(&killer);
                    }

                    texts.format_message(
                        &texts.messages.player_killed,
                        &[("player", &victim_name), ("killer", killer_name)],
                    )
                }

                None => texts
                    .format_message(&texts.messages.player_suicide, &[("player", &victim_name)]),
            };

            broadcast_message(&server, &message);
        }
    }
}

impl EventHandler<FoodLevelChangeEvent> for CombatHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, FoodLevelChangeEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        // Allow our own resets to restore full hunger; only block hunger loss.
        if data.food_level >= 20 {
            return;
        }

        if let Some(player) = find_player_by_entity_id(&server, data.entity_id) {
            if self.player_in_wait_area(&player) {
                let _ = event.update(|event| event.cancelled = true);
            }
        }
    }
}

impl EventHandler<EntityExhaustionEvent> for CombatHandler {
    async fn handle(&self, server: Server, event: EventRef<'_, EntityExhaustionEvent>) {
        let Ok(data) = event.get() else {
            return;
        };

        if let Some(player) = find_player_by_entity_id(&server, data.entity_id) {
            if self.player_in_wait_area(&player) {
                let _ = event.update(|event| event.cancelled = true);
            }
        }
    }
}

impl EventHandler<ServerTickEndEvent> for CombatHandler {
    async fn handle(&self, server: Server, _event: EventRef<'_, ServerTickEndEvent>) {
        let wait_area = {
            let config = self.state.config.read().expect("config lock poisoned");

            if !config.game.enabled {
                return;
            }

            config.wait.area
        };

        for player in server.get_all_players() {
            if wait_area.contains(player_position(&player)) {
                keep_wait_player_full(&player).await;
            }
        }
    }
}

/// Registers waiting-area protection and friendly-fire handlers.
pub(super) fn register(context: &Context, state: &Arc<PluginState>) {
    macro_rules! register_blocking {
        ($($event:ty),* $(,)?) => {
            $(
                context.register_event_handler::<$event, _>(
                    CombatHandler::new(Arc::clone(state)),
                    EventPriority::Normal,
                    true,
                );
            )*
        };
    }

    register_blocking!(
        EntityDamageEvent,
        EntityDamageByBlockEvent,
        EntityDamageByEntityEvent,
        PlayerDeathEvent,
        FoodLevelChangeEvent,
        EntityExhaustionEvent,
    );

    context.register_event_handler::<ServerTickEndEvent, _>(
        CombatHandler::new(Arc::clone(state)),
        EventPriority::Normal,
        false,
    );
}
