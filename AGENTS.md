# AGENTS.md

## Project

- PumpkinMC plugin in Rust compiled to WebAssembly (`wasm32-wasip3`); from-scratch rewrite of **The Towers** (see `README.md`).
- Current state: playable core loop — TOML config and `/towers`, `/join`, lobby kits/concrete team selection, wait-area guards, team leather armor, instant respawn, cage scoring, block protection, scoreboard and match snapshot/restoration.
- Crate/package, plugin metadata name, permission namespace and data folder are all `prueba`. Keep `PluginMetadata.name = "prueba"` and do not rename the crate casually: scripts, permissions, config path and output `.wasm` depend on it.
- Keep repository docs, comments, command output and log messages in English. The only deliberate non-English output is the scoreboard text `Esperando...`.

## Build and checks

- Requires a Rust toolchain with the `wasm32-wasip3` target (Rust 1.100+; 1.97.1 lacks it): `rustup target add wasm32-wasip3`.
- `.cargo/config.toml` defaults to `wasm32-wasip3`; release output is `target/wasm32-wasip3/release/prueba.wasm`.
- Verify changes with `cargo fmt --check`, `cargo test --target x86_64-unknown-linux-gnu --lib`, then `cargo build --release`.
- Tests need the explicit host target because the default target is wasm. Focused test example: `cargo test --target x86_64-unknown-linux-gnu --lib game::tests::leaving_game_area...`.
- Pure logic tests live in `src/game/tests.rs`, `src/config/tests.rs` and `src/text.rs`; add rule/config/text coverage there instead of trying to unit-test host event plumbing.

## Local Pumpkin testing

- `./run-server.sh` downloads Pumpkin `0.3.0+26.4-26.70` into ignored `.pumpkin/`, patches `pumpkin.toml` (hot reload, offline Java on `0.0.0.0:${PUMPKIN_PORT:-25566}`, Bedrock off), pre-approves `fs.read.data`/`fs.write.data` via `[plugins.overrides.prueba]`, builds/copies the plugin and starts the server. Requires `python3` and `curl`.
- Port `25565` is commonly occupied on the dev machine; the script defaults to `25566`.
- While the server runs, `./scripts/build-plugin.sh` rebuilds and copies `prueba.wasm` to `.pumpkin/plugins/`; Pumpkin hot-reloads it automatically. Local plugin config is `.pumpkin/plugins/data/prueba/config.toml`.
- Do not commit `.pumpkin/` or `target/`.

## Architecture and conventions

- `src/lib.rs`: plugin lifecycle (`on_load`/`on_unload`, async), state creation and handler/command registration. `on_unload` only logs and must not restore match snapshots: graceful `stop` invokes it, while snapshots are restored only on match finish; crash recovery is a TODO.
- `src/config/`: `model.rs` schema/defaults/validation (`#[serde(deny_unknown_fields)]`), `edit.rs` comment-preserving `toml_edit` updates, `mod.rs` file load/save. Legacy root key `game_enabled` is rejected; `game.enabled` (default `false`) must bypass all kits, restrictions, death handling, scoring and scoreboard updates.
- `src/text.rs`: `text.toml` schema/defaults, `&`/`§` legacy color parsing (`TextComponent::from_legacy_string` after normalizing `&`), `{placeholder}` rendering, and custom lobby item names. Keep all player-facing chat messages in `text.toml` via `PluginState::texts`; `/towers reload` reloads both `config.toml` and `text.toml`.
- `src/game/rules.rs` holds pure movement/scoring/protection/facing rules; `state.rs` match state; `actions.rs` shared server actions (`reset_player_state`, `apply_loadout`, `join_team`, `respawn_player`, snapshot restore, `finish_game`); `events.rs`, `lobby.rs`, `combat.rs` and `protection.rs` are event adapters registered in `game::register_handlers`.
- `/join` and right-clicking lobby concrete both go through `game::join_team` in `actions.rs`; keep them sharing team-change checks, snapshot capture, teleport and loadout behavior.
- Every new game event handler must respect the `game.enabled = false` bypass (config/admin commands and scoreboard refresh are separate).
- Wait-area item dropping requires both `PlayerDropItemEvent` and `InventoryClickEvent`: `PlayerDropItemEvent` does not fire for inventory-screen drops. Block `Drop`/`ControlDrop` and clicks outside the inventory (`slot == -999`), but keep normal inventory moves allowed. Lobby concrete spawn in hotbar slots 4 and 6 (0-based indices 3 and 5) via `player.set_inventory_item`.
- Player resets/loadouts go through `actions::reset_player_state` / `apply_loadout` / `reset_player_at_spawn`. `PlayerInventory::clear_all()` does not clear the screen cursor (also call `set_cursor_item(None)`). Team armor must update both player inventory slots (client container packets) and `LivingEntity::set_equipment` (tracking players and armor modifiers). Dyed leather uses `DataComponent::DyedColor` with a big-endian `i32` RGB payload.
- `player.set_food_level` fires a blocking `FoodLevelChangeEvent`; the wait-area food guard must allow target level `20` so resets and `keep_wait_player_full` can restore hunger.
- Instant respawn cancels `PlayerDeathEvent` (skipping death screen, inventory drops and death message), then calls `player.respawn()` and reapplies the same loadout/teleport as leaving `game.area`. Keep vanilla death behavior while the game is disabled.
- Snapshot restoration removes every non-player entity; restore only on match finish, never on shutdown.

## Pumpkin plugin API constraints

- `pumpkin-plugin-api = "0.3.0"` targets Pumpkin `0.3.0+26.4-26.70`. Register handlers/commands in `on_load` and export with `pumpkin_plugin_api::register_plugin!`.
- Permission node namespace must exactly match lowercase `PluginMetadata.name` (`prueba`); otherwise loading fails with `Permission prueba:... must use the plugin's namespace`.
- Do NOT list command permission nodes (`prueba:command.towers`, `prueba:command.join`) in `PluginMetadata.permissions`. That field requests host capabilities; listing command nodes triggers an interactive permission prompt and makes non-interactive test servers skip loading the plugin. Keep only `FS_READ_DATA` and `FS_WRITE_DATA`.
- A command needs both `context.register_permission(...)` and `context.register_command(command, PERMISSION_NODE.into()).await`.
- Only blocking event handlers may call `event.update`/`event.set`; notification handlers such as `PlayerJoinEvent` and `PlayerLeaveEvent` cannot edit events.
- Pumpkin 0.3.0 runs blocking handlers sequentially in registration order and does not reorder them by `EventPriority`; later blocking handlers still run after an earlier handler cancels an event.
- Plugin logging uses `tracing` macros (`info!`, `error!`, etc.); the SDK forwards them to the server console.
