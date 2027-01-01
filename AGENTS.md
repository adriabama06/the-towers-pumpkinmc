# AGENTS.md

## Project

- PumpkinMC plugin in Rust compiled to WebAssembly (`wasm32-wasip3`); from-scratch rewrite of **The Towers** (see `README.md`).
- Current state: playable core loop — TOML config and `/towers`, `/join`, lobby kits/concrete team selection, wait-area guards, team leather armor, instant respawn, cage scoring, block protection, scoreboard and match snapshot/restoration.
- Crate/package, plugin metadata name, permission namespace and data folder are all `thetowers`. Keep `PluginMetadata.name = "thetowers"` and keep scripts, permissions, config path and output `.wasm` in sync if it ever changes.
- Keep repository docs, comments, command output, log messages and player-facing texts in English.

## Build and checks

- Requires a Rust toolchain with the `wasm32-wasip3` target (Rust 1.100+; 1.97.1 lacks it): `rustup target add wasm32-wasip3`.
- `.cargo/config.toml` defaults to `wasm32-wasip3`; release output is `target/wasm32-wasip3/release/thetowers.wasm`.
- Verify changes with `cargo fmt --check`, `cargo test --target x86_64-unknown-linux-gnu --lib`, then `cargo build --release`.
- Tests need the explicit host target because the default target is wasm. Focused test example: `cargo test --target x86_64-unknown-linux-gnu --lib game::tests::leaving_game_area...`.
- Pure logic tests live in `src/game/tests.rs`, `src/config/tests.rs` and `src/text.rs`; add rule/config/text coverage there instead of trying to unit-test host event plumbing.

## Local Pumpkin testing

- `./run-server.sh` downloads Pumpkin `0.3.0+26.4-26.70` into ignored `.pumpkin/`, patches `pumpkin.toml` (hot reload, Java online mode on `0.0.0.0:${PUMPKIN_PORT:-25566}` unless `ONLINE_MODE=false`, Bedrock off), pre-approves `fs.read.data`/`fs.write.data` via `[plugins.overrides.thetowers]`, builds/copies the plugin and starts the server. Requires `python3` and `curl`.
- Port `25565` is commonly occupied on the dev machine; the script defaults to `25566`.
- While the server runs, `./scripts/build-plugin.sh` rebuilds and copies `thetowers.wasm` to `.pumpkin/plugins/`; Pumpkin hot-reloads it automatically. Local plugin config is `.pumpkin/plugins/data/thetowers/config.toml`.
- Do not commit `.pumpkin/` or `target/`.

## Architecture and conventions

- `src/lib.rs`: plugin lifecycle (`on_load`/`on_unload`, async), state creation and handler/command registration. `on_unload` only cancels in-memory scheduled tasks and logs, and must not restore match snapshots: graceful `stop` invokes it. The persistent `game.area` snapshot lives in `<data_folder>/game_area.snapshot` (created on the first match start if missing, updated by `/towers save`, restored on match start and match/end reset; survives crashes and restarts).
- `src/config/`: `model.rs` schema/defaults/validation (`#[serde(deny_unknown_fields)]`), `edit.rs` comment-preserving `toml_edit` updates, `mod.rs` file load/save. Legacy root key `game_enabled` is rejected; `game.enabled` (default `false`) must bypass all kits, restrictions, death handling, scoring, periodic match events and scoreboard updates.
- Team cages (`teams.blue.cage` and `teams.red.cage`): each team's `cage` is **that team's own cage to defend** at its own base, NOT its target cage. `Team::own_cage` maps `Blue -> teams.blue.cage` and `Red -> teams.red.cage` (entering your own cage blocks/returns to spawn with no score); `Team::enemy_cage` maps `Blue -> teams.red.cage` and `Red -> teams.blue.cage` (entering the opposing team's cage scores a point). Do not invert this mapping.
- `src/sounds.rs`: `sounds.toml` schema/defaults (`match_end`, `blocked`, `kill`). Sound entries intentionally have **no `enabled` field**: setting `name = ""` disables a sound.
- `src/text.rs`: `text.toml` schema/defaults, `&`/`§` legacy color parsing (`TextComponent::from_legacy_string` after normalizing `&`), `{placeholder}` rendering, custom lobby item names, chat prefix and customizable scoreboard title/lines. Keep all player-facing chat messages in `text.toml` via `PluginState::texts` and render them through `Texts::format_message`/`message_component` (or `prefixed_component`) so the prefix is always included; `/towers reload` reloads `config.toml`, `text.toml` and `sounds.toml`.
- `src/game/lifecycle.rs` owns the match via `MatchManager` (`PluginState.matches`, a `Mutex<MatchPhase>` with phases `Idle`, `Preparing`, `Active { state, snapshot, original_chests }` and `Restoring`); `state.rs` holds per-match `MatchState` (teams, scores, kill-credit and periodic event timers). Periodic `[events]` (`xp_orb` and `iron_ingot` with multi-coordinate `positions` lists, and `chest_refill` which regenerates only original snapshot chests and never player-placed chests) and deferred restore tasks are owned by `src/game/scheduled.rs` (`MatchTasks`) and run on a 20-tick repeating scheduler task while `Active`, stopping on match end/reset or `on_unload`. `rules.rs` holds pure movement/scoring/protection/facing rules (`evaluate_move` returns `MoveDecision` without mutating state; `MatchManager::process_move` applies scores/phase changes). `player.rs` holds loadouts/resets/respawn/teleports, `scoreboard.rs` scoreboard lines/refreshes/rendering, and `src/game/snapshot/` (`mod.rs`, `codec.rs`, `storage.rs`, `world.rs`) holds `MapSnapshot`, binary codec, disk persistence/dirty marker, `prepare_match_snapshot`, `restore_chests` and `restore_snapshot`. Event adapters live in `src/game/events/` (`connection.rs`, `movement.rs`, `lobby.rs`, `combat.rs`, `protection.rs`) and are registered in order by `game::register_handlers` (`events::register`). `PluginState` (`src/state.rs`) wraps `Config`, `Texts` and `Sounds` in `RwLock<Arc<...>>` with accessor/setter methods so handlers avoid cloning strings across `.await`.
- `MatchManager` never holds its phase mutex across `.await` or while locking `config`/`texts`. First-join map preparation and post-match map restoration switch the phase to `Preparing`/`Restoring` under the lock before running async work, then commit to `Active` (or back to `Idle` on failure) / back to `Idle` when finished. Event handlers cancel cancellable events before running async effects.
- `/join` and right-clicking lobby concrete both go through `state.matches.join_team` in `src/game/lifecycle.rs`; keep them sharing team-change checks, snapshot capture, teleport and loadout behavior.
- Every new game event handler must respect the `game.enabled = false` bypass (config/admin commands and scoreboard refresh are separate).
- Wait-area item dropping requires both `PlayerDropItemEvent` and `InventoryClickEvent`: `PlayerDropItemEvent` does not fire for inventory-screen drops. Block `Drop`/`ControlDrop` and clicks outside the inventory (`slot == -999`). While in `wait.area`, also block inventory clicks that would move a team selection item (clicked item, cursor item or number-key hotbar target) and cancel `PlayerSwapHandsEvent`, so lobby concrete stays in hotbar slots 4 and 6 (0-based indices 3 and 5) via `player.set_inventory_item`.
- Player resets/loadouts go through `player::reset_player_state` / `apply_loadout` / `reset_player_at_spawn` (`src/game/player.rs`). `PlayerInventory::clear_all()` does not clear the screen cursor (also call `set_cursor_item(None)`). Team armor must update both player inventory slots (client container packets) and `LivingEntity::set_equipment` (tracking players and armor modifiers). Dyed leather uses `DataComponent::DyedColor` with a big-endian `i32` RGB payload.
- `player.set_food_level` fires a blocking `FoodLevelChangeEvent`; the wait-area food guard must allow target level `20` so resets and `keep_wait_player_full` can restore hunger.
- Instant respawn cancels `PlayerDeathEvent` (skipping death screen, inventory drops and death message), then calls `player.respawn()` and reapplies the same loadout/teleport as leaving `game.area`. Keep vanilla death behavior while the game is disabled.
- Snapshot restoration removes every non-player entity; restore on match start, match finish and automatic reset when both teams are empty, never on shutdown.

## Pumpkin plugin API constraints

- `pumpkin-plugin-api = "0.3.0"` targets Pumpkin `0.3.0+26.4-26.70`. Register handlers/commands in `on_load` and export with `pumpkin_plugin_api::register_plugin!`.
- Permission node namespace must exactly match lowercase `PluginMetadata.name` (`thetowers`); otherwise loading fails with `Permission thetowers:... must use the plugin's namespace`.
- Do NOT list command permission nodes (`thetowers:command.towers`, `thetowers:command.join`) in `PluginMetadata.permissions`. That field requests host capabilities; listing command nodes triggers an interactive permission prompt and makes non-interactive test servers skip loading the plugin. Keep only `FS_READ_DATA` and `FS_WRITE_DATA`.
- A command needs both `context.register_permission(...)` and `context.register_command(command, PERMISSION_NODE.into()).await`.
- Only blocking event handlers may call `event.update`/`event.set`; notification handlers such as `PlayerJoinEvent` and `PlayerLeaveEvent` cannot edit events.
- Pumpkin 0.3.0 runs blocking handlers sequentially in registration order and does not reorder them by `EventPriority`; later blocking handlers still run after an earlier handler cancels an event.
- Plugin logging uses `tracing` macros (`info!`, `error!`, etc.); the SDK forwards them to the server console.
