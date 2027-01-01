//! Player effects: inventory cleanup, loadouts, respawn and teleports.

use pumpkin_plugin_api::{
    ItemStack, ItemStackExt, Player, data_components::DataComponent, world::EquipmentSlot,
};

use crate::{
    state::PluginState,
    text::{self, Texts},
};

use super::{
    rules::{TeleportTarget, spawn_target},
    team::{RANDOM_LOBBY_SLOT, Team},
};

/// Clears the player's inventory, equipment and status, restoring full health and hunger.
pub async fn reset_player_state(player: &Player) {
    // Clear equipped items first so tracking players receive the equipment update too.
    if let Some(living) = player.as_entity().as_living() {
        living.clear_equipment();
    }

    let inventory = player.get_inventory();
    inventory.clear_all().await;
    inventory.set_cursor_item(None).await;

    player.set_health(player.get_max_health());
    player.set_absorption(0.0);
    player.set_food_level(20).await;
    player.set_saturation(20.0);
    player.set_exhaustion(0.0);
    player.set_experience_level(0).await;
    player.set_experience_progress(0.0).await;
    player.set_experience_points(0).await;
    player.send_health();
}

async fn dyed_leather_piece(item: &str, color: i32) -> ItemStack {
    let stack = ItemStack::of(item, 1);
    stack
        .set_component(DataComponent::DyedColor, color.to_be_bytes().to_vec())
        .await;
    stack.set_unbreakable(true).await;
    stack
}

pub(crate) fn is_leather_armor_key(registry_key: &str) -> bool {
    let key = registry_key
        .strip_prefix("minecraft:")
        .unwrap_or(registry_key);

    matches!(
        key,
        "leather_helmet" | "leather_chestplate" | "leather_leggings" | "leather_boots"
    )
}

pub(crate) fn is_team_armor_color(dyed_color_bytes: &[u8], team: Team) -> bool {
    dyed_color_bytes == team.armor_color().to_be_bytes()
}

async fn is_team_leather_armor(item: &ItemStack, team: Team) -> bool {
    let key = item.get_registry_key().await;

    if !is_leather_armor_key(&key) {
        return false;
    }

    item.get_components().await.into_iter().any(|entry| {
        entry.component == DataComponent::DyedColor && is_team_armor_color(&entry.value, team)
    })
}

/// Drops all items from `player`'s inventory at their current position except their
/// team's dyed leather armor.
pub async fn drop_death_items(player: &Player, team: Team) {
    let world = player.get_world();
    let pos = player.get_position();
    let inventory = player.get_inventory();

    let items = inventory
        .get_storage_contents()
        .into_iter()
        .chain(inventory.get_armor_contents())
        .chain([inventory.get_off_hand(), inventory.get_cursor_item()])
        .flatten();

    for item in items {
        if item.get_count().await == 0 || is_team_leather_armor(&item, team).await {
            continue;
        }

        let _ = world.drop_item_naturally(pos, item).await;
    }
}

/// Clears the player and equips one dyed leather piece in every armor slot.
pub async fn apply_team_loadout(player: &Player, team: Team) {
    reset_player_state(player).await;

    let color = team.armor_color();
    let boots = dyed_leather_piece("leather_boots", color).await;
    let leggings = dyed_leather_piece("leather_leggings", color).await;
    let chestplate = dyed_leather_piece("leather_chestplate", color).await;
    let helmet = dyed_leather_piece("leather_helmet", color).await;

    // The API order for armor contents is [boots, leggings, chestplate, helmet].
    let inventory = player.get_inventory();
    inventory
        .set_armor_contents(vec![
            Some(boots),
            Some(leggings),
            Some(chestplate),
            Some(helmet),
        ])
        .await;

    // Also broadcast the equipment (and apply armor modifiers) to nearby players.
    if let Some(living) = player.as_entity().as_living() {
        for (slot, item) in [
            (EquipmentSlot::Feet, inventory.get_boots()),
            (EquipmentSlot::Legs, inventory.get_leggings()),
            (EquipmentSlot::Chest, inventory.get_chestplate()),
            (EquipmentSlot::Head, inventory.get_helmet()),
        ] {
            if let Some(item) = item {
                living.set_equipment(slot, Some(item)).await;
            }
        }
    }
}

async fn lobby_item(item: &str, display_name: &str) -> ItemStack {
    let stack = ItemStack::of(item, 1);
    stack
        .set_custom_name(Some(text::item_name_component(display_name)))
        .await;
    stack
}

/// Clears the player and gives the configured lobby team selection items in hotbar slots 4, 5 and 6.
pub async fn apply_wait_loadout(player: &Player, texts: &Texts) {
    reset_player_state(player).await;

    let blue = lobby_item("blue_concrete", &texts.items.blue).await;
    let random = lobby_item("nether_star", &texts.items.random).await;
    let red = lobby_item("red_concrete", &texts.items.red).await;

    // Blue goes in hotbar slot 4, random Nether Star in slot 5 and red in slot 6.
    player
        .set_inventory_item(Team::Blue.lobby_slot(), Some(blue))
        .await;
    player
        .set_inventory_item(RANDOM_LOBBY_SLOT, Some(random))
        .await;
    player
        .set_inventory_item(Team::Red.lobby_slot(), Some(red))
        .await;
}

/// Applies the wait-area kit for unassigned players or team armor for assigned players.
pub async fn apply_loadout(player: &Player, team: Option<Team>, texts: &Texts) {
    match team {
        Some(team) => apply_team_loadout(player, team).await,
        None => apply_wait_loadout(player, texts).await,
    }
}

/// Clears, resets, equips the matching loadout and teleports the player to `target`.
pub async fn reset_player_at_spawn(
    player: &Player,
    team: Option<Team>,
    target: TeleportTarget,
    texts: &Texts,
) {
    apply_loadout(player, team, texts).await;
    teleport_player(player, target).await;
}

/// Teleports a player in their current world with the given orientation.
///
/// Fall distance and velocity are cleared before and after the teleport so a player who
/// was falling does not receive fall damage at the destination.
pub async fn teleport_player(player: &Player, target: TeleportTarget) {
    let world = player.get_world();
    let entity = player.as_entity();

    entity.set_velocity((0.0, 0.0, 0.0));
    entity.set_fall_distance(0.0);

    player
        .teleport(
            (target.position.x, target.position.y, target.position.z),
            Some(target.yaw),
            Some(target.pitch),
            world,
        )
        .await;

    entity.set_velocity((0.0, 0.0, 0.0));
    entity.set_fall_distance(0.0);
}

/// Computes the current team and spawn for a player respawning after death.
///
/// Returns `None` while the game is disabled so vanilla death handling stays untouched.
pub fn respawn_target(
    state: &PluginState,
    player: &Player,
) -> Option<(Option<Team>, TeleportTarget)> {
    let config = state.config();

    if !config.game.enabled {
        return None;
    }

    let team = state.matches.team_of(&player.get_name());
    let target = spawn_target(&config, team);

    Some((team, target))
}

/// Respawns the player immediately with the same cleanup/teleport/equip flow as leaving
/// `game.area`.
pub async fn respawn_player(
    player: &Player,
    team: Option<Team>,
    target: TeleportTarget,
    texts: &Texts,
) {
    player.respawn().await;
    reset_player_at_spawn(player, team, target, texts).await;
}

/// Keeps a waiting-area player at full health, food and saturation.
pub async fn keep_wait_player_full(player: &Player) {
    let max_health = player.get_max_health();
    let mut changed = false;

    if player.get_health() < max_health {
        player.set_health(max_health);
        changed = true;
    }

    if player.get_food_level() < 20 {
        player.set_food_level(20).await;
        changed = true;
    }

    if player.get_saturation() < 20.0 {
        player.set_saturation(20.0);
        changed = true;
    }

    if player.get_exhaustion() > 0.0 {
        player.set_exhaustion(0.0);
        changed = true;
    }

    if changed {
        player.send_health();
    }
}
