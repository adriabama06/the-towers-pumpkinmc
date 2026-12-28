# The Towers — rewrite for PumpkinMC

A from-scratch rewrite of the classic Minecraft minigame **The Towers** for modern Minecraft versions, implemented as a Rust plugin for [PumpkinMC](https://pumpkinmc.org/).

> Current status: **project foundation**. The game mode itself is not implemented yet; for now the plugin only includes TOML configuration support, the `/towers` configuration commands and a quick Pumpkin test server setup.

---

## What is The Towers?

**The Towers** is a tactical team PvP minigame that became popular on French servers in the early 2010s. The classic map by **Quijx** (originally for Minecraft 1.5.2 and later updated to 1.8) pits two or more teams against each other on islands/bases separated by the void, with towers and a contested central area.

### Core idea

- Each team has its own **base/tower** and a **pool** (a basin or funnel) inside it.
- To **score a point**, you must enter the enemy base and jump into their pool. The scoring player is usually sent back to their own base immediately.
- The first team to reach the target score (classically **10 points**) wins the game.
- In between, players must **fight, build bridges, break defenses, loot chests and control the resources in the center**.
- The center usually has **three towers** or a central island with resources: iron ingots, lapis lazuli, XP bottles, a beacon that can be stolen, and so on.

### Classic map rules

- Blocks can be placed and destroyed freely.
- Enemy chests can be looted, but **not destroyed**.
- Base chests and the pool area are usually protected.
- Destroying enemy chests with TNT minecarts is forbidden.
- Crafting and normal Minecraft mechanics are allowed.
- Falling into the void kills you; if you are about to die, sometimes it is better to jump into the void than to give your gear to the enemy.
- Teams are usually **3 to 5 players** (4 to 8 in some versions), and the map is meant to be played over repeated rounds.

### Modern variants and adaptations

Over the years several revisions of the game mode have appeared:

- **2 to 4 teams** (Red, Blue, Yellow, Green).
- **Resource generators** that spawn items periodically (iron, diamonds, XP bottles, etc.).
- **Unlockable kits/classes** (Archer, Builder, Miner, Warrior, Tank, etc.).
- **Instant respawning** at your base, with temporary spawn protection.
- **Time limit** (for example, 40 minutes); if time runs out, the team with the most points wins, and on a tie it goes to sudden death: the next point wins.
- **Spectator mode**, statistics, leaderboards, team chat, reconnecting to ongoing games and automatic map regeneration.
- **Multi-arena**: several maps/games running at once on the same server.

Versions of the concept include the [Nucleoid](https://github.com/NucleoidMC/TheTowers) Fabric mod, Spigot/Paper plugins such as [xLaugh's The Towers](https://www.spigotmc.org/resources/the-towers-1-8-8-26-3.138988/), as well as the original maps published on [Minecraft-France](https://minecraft-france.fr/map-the-towers-1-5-2/).

---

## Goal of this repository

I want to **rewrite The Towers from scratch**, without porting the old Bukkit/Spigot plugin or map code, with these goals:

1. **Play it on modern Minecraft versions**: take advantage of current Minecraft versions and their protocol, without relying on old maps or command blocks.
2. **Run on PumpkinMC**: Pumpkin is a Minecraft server written in Rust; the game mode will be implemented as a native Pumpkin plugin in Rust compiled to WebAssembly.
3. **Original, clean code**: start from a new, organized and maintainable codebase instead of adapting legacy code.
4. **Keep the essence**: score by jumping into the enemy pool, build/break, control the center, gather resources and fight as a team.
5. **Make it configurable and modern**: configurable arenas, teams, scores, time, generators, kits, zone protection, statistics and support for multiple arenas.

### Roadmap ideas

- [ ] Define the structure of an arena and its base map.
- [ ] Room/lobby system, teams and game start.
- [ ] Team spawn zones, pools and block protection.
- [ ] Scoring detection when entering the enemy pool.
- [ ] Resource generators and team chests.
- [ ] Kits/classes and respawn system.
- [ ] Time limit, sudden death and win conditions.
- [ ] Team chat, scoreboard, messages and sounds.
- [ ] Statistics and persistence.
- [ ] Admin commands and arena configuration.
- [ ] Automatic map regeneration between games.

---

## Current plugin status

The base plugin already works and focuses on configuration and development diagnostics:

### Configuration

Pumpkin plugins are sandboxed WebAssembly components, so configuration is handled with native Rust file I/O and **TOML** instead of Bukkit's YAML API. On first load the plugin creates `plugins/data/prueba/config.toml` (inside `.pumpkin/` for the local test server):

```toml
win_points = 8

[wait]
spawn = [0.0, 64.0, 0.0]
area = [[-10.0, 60.0, -10.0], [10.0, 80.0, 10.0]]

[teams.blue]
spawn = [100.0, 64.0, 0.0]
# Blue team's cage: red players scoring here give a point to red.
cage = [[95.0, 60.0, -5.0], [105.0, 80.0, 5.0]]

[teams.red]
spawn = [-100.0, 64.0, 0.0]
# Red team's cage: blue players scoring here give a point to blue.
cage = [[-105.0, 60.0, -5.0], [-95.0, 80.0, 5.0]]
```

- Points are `[x, y, z]` coordinates.
- Areas are cuboids defined by two opposite corners, in any order; they are normalized to `min` and `max`.
- `win_points` must be greater than 0.
- Unknown fields and invalid coordinates are rejected with a clear error.
- Reading/writing the config requires the `fs.read.data` and `fs.write.data` plugin permissions. `./run-server.sh` pre-approves them for the local test server via `[plugins.overrides.prueba]`.

### Commands

- `/towers`: shows the current plugin version.
- `/towers config`: shows the currently loaded configuration, one entry per line.
- `/towers set <key> <value>`: updates a value in `config.toml`, validates it, saves the file and applies it immediately. Comments in the file are preserved.
- `/towers reload`: reloads `config.toml` at runtime; keeps the previous config if the new file is invalid.

Valid keys for `/towers set`:

- `win_points` — positive integer, e.g. `8`.
- `wait.spawn`, `teams.blue.spawn`, `teams.red.spawn` — three coordinates, e.g. `100 64 0` or `100,64,0`.
- `wait.area`, `teams.blue.cage`, `teams.red.cage` — either two corners (six coordinates), e.g. `100 60 0 120 80 20`, or a corner index (`0` or `1`) followed by three coordinates to edit only that corner, e.g. `0 100 60 0`.

Anywhere a point is expected, `player.position` is replaced with the executing player's current coordinates:

```text
/towers set teams.blue.spawn player.position
/towers set wait.area 0 player.position
/towers set wait.area 1 player.position
```

`/towers set` accepts spaces, commas and optional brackets/parentheses around coordinates. `player.position` can only be used by a player, not from the server console.

They use the permission node `prueba:command.towers`.

### Quickly testing the plugin

Requirements: Rust with the `wasm32-wasip3` target.

```bash
rustup target add wasm32-wasip3
```

Start the local test server:

```bash
./run-server.sh
```

The script:

1. Downloads the Pumpkin binary (`0.3.0+26.4-26.70`) into `.pumpkin/` if missing.
2. Generates `.pumpkin/pumpkin.toml` and enables `hot_reload = true`, offline mode, disables Bedrock, sets port `25566` (can be changed with `PUMPKIN_PORT=25567 ./run-server.sh`) and pre-approves the plugin's data-folder permissions.
3. Builds the plugin in release mode and copies `prueba.wasm` to `.pumpkin/plugins/`.
4. Starts the server in `.pumpkin/` (connect to `localhost:25566`).

While the server is running, after changing the code you can rebuild and copy the plugin without restarting:

```bash
./scripts/build-plugin.sh
```

Pumpkin detects the new `.wasm` and hot-reloads it automatically thanks to `hot_reload`.

### Building only the plugin

```bash
cargo build --release
```

The output is written to `target/wasm32-wasip3/release/prueba.wasm`.

---

## Project structure

```text
.
├── .cargo/config.toml        # Default wasm32-wasip3 target
├── Cargo.toml                # Plugin crate (cdylib)
├── src/lib.rs                # Plugin lifecycle and module wiring
├── src/cmd/mod.rs            # Commands module
├── src/cmd/towers.rs         # /towers and /towers reload commands
├── src/config.rs             # TOML config schema, defaults, validation and loading
├── src/geometry.rs           # Vec3 and Cuboid helpers
├── run-server.sh             # Builds and starts Pumpkin locally
├── scripts/build-plugin.sh   # Rebuilds and copies the .wasm for hot reload
├── .gitignore                # Rust.gitignore + local server
└── README.md
```

---

## References

- [PumpkinMC](https://pumpkinmc.org/) — Minecraft server written in Rust.
- [Pumpkin plugin documentation](https://docs.pumpkinmc.org/plugin-dev/introduction)
- [The Towers — classic map by Quijx (1.5.2)](https://minecraft-france.fr/map-the-towers-1-5-2/)
- [The Towers — map revision (1.8)](https://minecraft-france.fr/map-the-towers-1-8/)
- [TheTowers by Nucleoid (Fabric)](https://github.com/NucleoidMC/TheTowers)
- [The Towers (Spigot/Paper plugin)](https://www.spigotmc.org/resources/the-towers-1-8-8-26-3.138988/)

> Unofficial project, not affiliated with Mojang, Microsoft, PumpkinMC or the original authors of The Towers.
