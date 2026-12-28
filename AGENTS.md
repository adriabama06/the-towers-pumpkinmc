# AGENTS.md

## Project

- PumpkinMC plugin in Rust compiled to WebAssembly (`wasm32-wasip3`).
- Long-term goal: from-scratch rewrite of the classic Minecraft minigame **The Towers**; see `README.md`.
- Current state: only the diagnostic `/prueba` command (`src/lib.rs`); game logic is not implemented yet.
- Keep repository docs, comments, command output and log messages in English.

## Build and checks

- Requires a Rust toolchain whose stable manifest ships the `wasm32-wasip3` target (Rust 1.100+; 1.97.1 lacks it):
  `rustup target add wasm32-wasip3`
- `.cargo/config.toml` already selects `wasm32-wasip3`, so plain `cargo build --release` works.
- Output: `target/wasm32-wasip3/release/prueba.wasm` (package/crate name is `prueba`).
- No automated tests exist. Verify changes with `cargo fmt --check` and `cargo build --release`.

## Local Pumpkin testing

- `./run-server.sh` downloads Pumpkin `0.3.0+26.4-26.70` into ignored `.pumpkin/`, patches the TOML config (hot reload, offline mode, Java bind `0.0.0.0:${PUMPKIN_PORT:-25566}`, Bedrock off), builds/copies the plugin and starts the server.
- Requires `python3` (the script uses it to edit `pumpkin.toml`) and `curl`.
- While the server runs, use `./scripts/build-plugin.sh` to rebuild and copy the `.wasm`; Pumpkin hot-reloads it automatically. Do not commit `.pumpkin/` or `target/`.
- Port `25565` is commonly already occupied on the dev machine; the script defaults to `25566`.

## Pumpkin plugin API constraints

- `pumpkin-plugin-api = "0.3.0"` targets Pumpkin `0.3.0+26.4-26.70`. `Plugin::on_load`/`on_unload` are async; register handlers in `on_load` and export the plugin with `pumpkin_plugin_api::register_plugin!`.
- The permission node namespace must exactly match lowercase `PluginMetadata.name` (`prueba`). Renaming the plugin metadata breaks loading with: `Permission prueba:command.prueba must use the plugin's namespace (...)`.
- Do NOT list the command permission node in `PluginMetadata.permissions`. That field requests host capabilities; listing the command node there triggers an interactive permission prompt and causes non-interactive test servers to skip loading the plugin.
- A command needs both `context.register_permission(...)` and `context.register_command(command, PERMISSION_NODE.into()).await`.
- Logging in plugins uses the `tracing` macros (`info!`, etc.); the SDK forwards them to the server console.
