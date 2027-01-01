# The Towers — rewrite for PumpkinMC

A from-scratch rewrite of the classic Minecraft minigame **The Towers** for modern Minecraft versions, implemented as a Rust plugin for [PumpkinMC](https://pumpkinmc.org/).

> Current status: **playable core game loop**. The plugin includes TOML configuration support, team joins, lobby kits with right-click team selection, colored leather team armor, instant respawn without the death screen, lobby/arena restrictions, cage scoring, a sidebar scoreboard, automatic `game.area` snapshot/restoration on match end and a quick Pumpkin test server setup.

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

Pumpkin plugins are sandboxed WebAssembly components, so configuration is handled with native Rust file I/O and **TOML** instead of Bukkit's YAML API. On first load the plugin creates `plugins/data/thetowers/config.toml` (inside `.pumpkin/` for the local test server):

```toml
# First team to reach this score wins the game.
win_points = 8

[game]
# Enables the game mechanics and area restrictions.
# Set to false while editing the world so nothing is restricted.
enabled = false
# Cuboid players must stay inside and can modify while the game is enabled.
# Its saved snapshot is restored when a match starts and when the match resets.
area = [[-150, 0, -150], [150, 120, 150]]
# Radius in blocks around both team spawns where blocks cannot be modified.
# The waiting spawn is already protected by wait.area. Set to 0 to disable spawn protection.
spawn_protection = 5

[wait]
spawn = [0.0, 64.0, 0.0]
area = [[-10, 60, -10], [10, 80, 10]]

[teams.blue]
spawn = [100.0, 64.0, 0.0]
# Blue team's cage to defend (located at the blue base); Red enters it to score.
cage = [[95, 60, -15], [105, 80, -5]]

[teams.red]
spawn = [-100.0, 64.0, 0.0]
# Red team's cage to defend (located at the red base); Blue enters it to score.
cage = [[-105, 60, 5], [-95, 80, 15]]
```

- Spawn points are floating-point `[x, y, z]` coordinates.
- `game.area`, `wait.area` and both cages are integer cuboids defined by two opposite block corners, in any order; they are normalized to `min` and `max`. Decimal values in older config files are converted to block coordinates on load.
- `game.spawn_protection` is the block radius around both team spawns (`teams.blue.spawn`, `teams.red.spawn`) where blocks cannot be modified. The waiting spawn is already covered by `wait.area`. It defaults to `5`; set it to `0` to disable spawn protection.
- `win_points` must be greater than 0.
- `game.enabled` is `false` by default: while disabled, no game restrictions, scoring or scoreboard updates are applied so admins can edit the world freely.
- `game.area` is only enforced while `game.enabled` is `true`.
- Unknown fields and invalid coordinates are rejected with a clear error.
- Reading/writing the config requires the `fs.read.data` and `fs.write.data` plugin permissions. `./run-server.sh` pre-approves them for the local test server via `[plugins.overrides.thetowers]`.

### Texts and messages

On first load the plugin also creates `plugins/data/thetowers/text.toml` with the item names and player messages:

```toml
[items]
blue = "&9Join Blue Team"
random = "&eJoin Random Team"
red = "&cJoin Red Team"

[scoreboard]
title = "&6&lThe Towers"
waiting = "Not on a team"
lines = [
    "&9Blue: &f{blue}/{win_points} &7({blue_players})",
    "&cRed: &f{red}/{win_points} &7({red_players})",
    "&7Time: &f{time}",
    "&7Team: &f{team}",
]

[messages]
prefix = "&6[The Towers]&r "
joined_team = "&aYou joined the {team} team."
already_on_team = "&eYou are already on the {team} team."
team_change_not_allowed = "&cYou are already on the {team} team and cannot change teams."
missing_team = "&cMissing or invalid team."
unknown_team = "&cUnknown team. Use '/join blue', '/join red', or '/join random'."
players_only = "&cOnly players can join a team."
game_disabled = "&cThe game is currently disabled."
restoring_map = "&eThe map is being restored. Try again in a moment."
snapshot_failed = "&cFailed to snapshot game.area: {error}"
own_cage = "&cYou cannot enter your own cage"
scored_point = "&aYou scored a point for the {team} team! &7Score: &9Blue {blue} &7- &cRed {red}"
team_scored = "&6{player} scored a point for the {team} team! &7Score: &9Blue {blue} &7- &cRed {red}"
winner = "&6Team {team} won the game! &7Final score: &9Blue {blue} &7- &cRed {red}"
version = "&fThe Towers plugin version: {version}"
missing_key = "&cMissing or invalid key."
missing_value = "&cMissing or invalid value."
player_position_only = "&cplayer.position can only be used by a player."
updated = "&aUpdated {key} = {value}"
update_failed = "&cFailed to update configuration: {error}"
saved = "&aSaved game.area snapshot: {blocks} blocks, {entities} block entities."
save_failed = "&cFailed to save game.area snapshot: {error}"
config_reloaded = "&aConfiguration and texts reloaded:"
reload_failed = "&cFailed to reload configuration or texts: {error}"
```

- `items.blue`, `items.random` and `items.red` are the display names of the three lobby selection items (blue concrete, Nether Star and red concrete).
- `messages.prefix` is prepended to every plugin chat message and defaults to `&6[The Towers]&r `.
- `scoreboard.title`, `scoreboard.waiting` and `scoreboard.lines` customize the sidebar. The title and lines support Minecraft color/style codes with `&` or `§`; the lines support `{blue}`, `{red}`, `{blue_players}`, `{red_players}`, `{win_points}`, `{time}` (`MM:SS`, minutes can exceed 60) and `{team}` placeholders (`{team}` falls back to `scoreboard.waiting` when the player has no team) and at most 15 lines.
- All messages are in English and support Minecraft color/style codes with either `&` or `§` (`&0`-`&f`, `&l`, `&o`, `&n`, `&m`, `&k`, `&r`, and `&x&R&R&G&G&B&B` hex colors).
- Placeholders such as `{team}`, `{player}`, `{blue}`, `{red}`, `{version}`, `{key}`, `{value}`, `{blocks}`, `{entities}` and `{error}` are replaced at runtime.
- Unknown fields are rejected; missing fields fall back to the built-in defaults.

### Commands

- `/join <blue|red|random>`: adds the player to the selected team (or balances into the team with fewer players, then fewer points, then random on a tie) and teleports them to its spawn (while the game is enabled). Players cannot switch teams after joining; teams reset after a game ends.
- `/towers`: shows the current plugin version.
- `/towers config`: shows the currently loaded configuration, one entry per line.
- `/towers set <key> <value>`: updates a value in `config.toml`, validates it, saves the file and applies it immediately. Comments in the file are preserved.
- `/towers reload`: reloads `config.toml` and `text.toml` at runtime; keeps the previous files if either one is invalid.
- `/towers save`: captures the current `game.area` and saves it to `plugins/data/thetowers/game_area.snapshot`, replacing any previous save.

Valid keys for `/towers set`:

- `game.enabled` — `true` or `false`.
- `game.area` — same integer cuboid format as the areas below.
- `game.spawn_protection` — non-negative integer radius in blocks, e.g. `5` (`0` disables it).
- `win_points` — positive integer, e.g. `8`.
- `wait.spawn`, `teams.blue.spawn`, `teams.red.spawn` — three coordinates (decimals allowed), e.g. `100 64 0` or `100,64,0`.
- `wait.area`, `teams.blue.cage`, `teams.red.cage` — integer block coordinates: either two corners (six integers), e.g. `100 60 0 120 80 20`, or a corner index (`0` or `1`) followed by three integers to edit only that corner, e.g. `0 100 60 0`.

Anywhere a point is expected, `player.position` is replaced with the executing player's current coordinates (floored to integer block coordinates for `game.area`, areas and cages):

```text
/towers set teams.blue.spawn player.position
/towers set wait.area 0 player.position
/towers set wait.area 1 player.position
```

`/towers set` accepts spaces, commas and optional brackets/parentheses around coordinates. `player.position` can only be used by a player, not from the server console.

`/towers` uses the permission node `thetowers:command.towers`; `/join` uses `thetowers:command.join`.

### Game rules and scoreboard

While `game.enabled = true`:

- Joining the server teleports the player to `wait.spawn`, clears their inventory and gives them one `blue_concrete` in hotbar slot 4, one `nether_star` in hotbar slot 5 and one `red_concrete` in hotbar slot 6. While in `wait.area`, team selection items cannot be moved to other inventory slots, swapped to the offhand or dropped.
- Spawn teleports face horizontally (pitch `0`): at a team spawn the player looks away from the center of their own cage, and at `wait.spawn` the player looks toward the midpoint between the blue and red spawns.
- Players without a team are sent back to `wait.spawn` with a fresh wait inventory when they leave `wait.area`.
- Right-clicking with `blue_concrete` joins the blue team, `nether_star` runs random/balanced team selection (`/join random`), and `red_concrete` joins the red team (same behavior as `/join blue`, `/join random` and `/join red`).
- When a player joins a team, their inventory is cleared and they receive a full set of team-colored leather armor already equipped (helmet, chestplate, leggings and boots).
- Players on a team are sent to their team spawn when they enter `wait.area`.
- Players inside `wait.area` cannot take damage or die, their health and hunger are kept at 100%, and they cannot drop any item (including drops from the inventory screen).
- Players cannot damage players on their own team.
- Players cannot leave `game.area`; leaving resets their inventory, health, hunger and experience, teleports them to their team spawn (or `wait.spawn` if they are not on a team) and gives them the matching loadout: team leather armor for assigned players or the wait inventory for unassigned players.
- Dying while the game is enabled skips the death screen and immediately performs the same reset, loadout and teleport as leaving `game.area`, with no inventory drops.
- Entering the enemy team's cage (the opposing team's configured cage) awards one point to the player's team and teleports them back to their team spawn. The scorer receives a personal message and other players receive a broadcast with the updated score. Entering the team's own cage teleports them back to their team spawn without scoring and shows `You cannot enter your own cage`. Staying inside a cage does not award extra points.
- When the first player joins a team and no match is in progress, the plugin loads `game_area.snapshot` from its data folder and restores `game.area` from it. If no snapshot file exists yet, the current block states and block entities in `game.area` are captured and saved to that file first. `/towers save` updates that file while the game is disabled or between matches.
- While the game is enabled, players cannot place, break, interact with, or otherwise modify blocks outside `game.area`, inside `wait.area`, inside either team cage, or within `game.spawn_protection` blocks of either team spawn.
- Players cannot change teams after joining.
- The right-side scoreboard shows the configured title and lines (by default the blue and red scores and the player's team, or `Not on a team` when they have no team).
- Reaching `win_points` broadcasts the winner and final score in chat, restores `game.area` to its saved snapshot, removes every non-player entity (such as dropped items) from the world, teleports everyone back to `wait.spawn` with the wait inventory, removes everyone from their teams and resets the scores for the next match.
- If no player remains on either team, the match resets automatically: `game.area` is restored from its saved snapshot and scores and teams are cleared for the next match.
- The saved `game_area.snapshot` survives server stops and crashes, so the next match start restores `game.area` from the file created with `/towers save` (or the snapshot created automatically on the first match).

While `game.enabled = false`, all of the above lobby kits, restrictions, scoring, death handling and scoreboard updates are bypassed.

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
2. Generates `.pumpkin/pumpkin.toml` and enables `hot_reload = true`, Java online mode (disable with `ONLINE_MODE=false ./run-server.sh`), disables Bedrock, sets port `25566` (can be changed with `PUMPKIN_PORT=25567 ./run-server.sh`) and pre-approves the plugin's data-folder permissions.
3. Builds the plugin in release mode and copies `thetowers.wasm` to `.pumpkin/plugins/`.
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

The output is written to `target/wasm32-wasip3/release/thetowers.wasm`.

---

## Project structure

```text
.
├── .cargo/config.toml        # Default wasm32-wasip3 target
├── Cargo.toml                # Plugin crate (cdylib)
├── src/lib.rs                # Plugin lifecycle and module wiring
├── src/state.rs              # Shared plugin state
├── src/cmd/mod.rs            # Permission and command registration
├── src/cmd/join.rs           # /join team command
├── src/cmd/towers.rs         # /towers commands (version, config, set, reload)
├── src/config/mod.rs         # Config loading, saving and public API
├── src/config/model.rs       # TOML schema, defaults and validation
├── src/config/edit.rs        # Runtime editing preserving formatting
├── src/config/tests.rs       # Config tests
├── src/text.rs               # text.toml schema, defaults, colors and placeholders
├── src/game/mod.rs           # Game module API and handler registration entry point
├── src/game/team.rs          # Teams and scores
├── src/game/state.rs         # MatchState (per-match teams and scores, inside Active phase)
├── src/game/lifecycle.rs     # MatchManager, match phases, join/win/reset orchestration
├── src/game/rules.rs         # Pure MoveDecision rules, protection and facing rules
├── src/game/player.rs        # Loadouts, inventory cleanup, respawn and teleports
├── src/game/snapshot.rs      # Map snapshot capture, persistence and restoration for game.area
├── src/game/scoreboard.rs    # Sidebar lines, refresh and Java/Bedrock rendering
├── src/game/events/mod.rs    # Game event handler registration (order preserved)
├── src/game/events/connection.rs # Pumpkin server join/leave handlers
├── src/game/events/movement.rs # Pumpkin move, restriction and scoring handler
├── src/game/events/lobby.rs  # Wait-area drop restrictions and concrete team selection
├── src/game/events/combat.rs # Wait-area protection, friendly-fire and instant respawn handlers
├── src/game/events/protection.rs # Block protection event handlers
├── src/game/tests.rs         # Game logic tests
├── src/geometry.rs           # Generic Vec3<T> and Cuboid helpers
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
