# The Towers — rewrite for PumpkinMC

A from-scratch rewrite of the classic Minecraft minigame **The Towers** for modern Minecraft versions, implemented as a Rust plugin for [PumpkinMC](https://pumpkinmc.org/).

> Current status: **project foundation**. The game mode itself is not implemented yet; for now the plugin only includes the `/prueba` diagnostic command and a quick Pumpkin test server setup.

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

The base plugin already works and is meant to verify the development workflow:

### `/prueba` command

- Replies to the player who runs it with their current coordinates: `X`, `Y`, `Z`.
- Logs to the server console: `Player <name> is at X: ..., Y: ..., Z: ...`.
- If run by the console or any other non-player sender, returns an error saying only players can use it.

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
2. Generates `.pumpkin/pumpkin.toml` and enables `hot_reload = true`, offline mode, disables Bedrock and sets port `25566` (can be changed with `PUMPKIN_PORT=25567 ./run-server.sh`).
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
├── src/lib.rs                # Plugin and /prueba command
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
