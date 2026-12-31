//! Player-facing text and item names loaded from TOML.
//!
//! Messages support Minecraft legacy formatting codes written with either `&` or `§`.
//! Placeholders such as `{team}` are replaced at render time.

use serde::Deserialize;

use pumpkin_plugin_api::TextComponent;

pub const TEXT_FILE_NAME: &str = "text.toml";

/// Default text file written to the plugin data folder on first start.
pub const DEFAULT_TEXT: &str = r#"# The Towers text and messages
#
# Messages support Minecraft color and style codes with '&' or '§':
#   &0-&f colors, &l bold, &o italic, &n underline, &m strikethrough, &k obfuscated, &r reset
#   &x&R&R&G&G&B&B hex colors (or §x§R§R§G§G§B§B)
# Placeholders such as {team}, {player}, {killer}, {blue}, {red}, {version}, {key}, {value} and {error}
# are replaced at runtime.

[items]
# Display name of the blue team selection item.
blue = "&9Join Blue Team"
# Display name of the red team selection item.
red = "&cJoin Red Team"

[messages]
# Prefix prepended to every plugin chat message.
prefix = "&6[The Towers]&r "

# Team joining.
joined_team = "&aYou joined the {team} team."
already_on_team = "&eYou are already on the {team} team."
team_change_not_allowed = "&cYou are already on the {team} team and cannot change teams."
missing_team = "&cMissing or invalid team."
unknown_team = "&cUnknown team. Use '/join blue' or '/join red'."
players_only = "&cOnly players can join a team."

# Game state and errors.
game_disabled = "&cThe game is currently disabled."
restoring_map = "&eThe map is being restored. Try again in a moment."
snapshot_failed = "&cFailed to snapshot game.area: {error}"
own_cage = "&cYou cannot enter your own cage"
left_map = "&c{player} fell out of the map!"
player_killed = "&c{player} was killed by {killer}!"
player_suicide = "&c{player} committed suicide!"
team_scored = "&6{player} scored a point for the {team} team! &7Score: &9Blue {blue} &7- &cRed {red}"
winner = "&6Team {team} won the game! &7Final score: &9Blue {blue} &7- &cRed {red}"

# /towers command feedback.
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

[scoreboard]
# Sidebar title (supports '&' and '§' color codes).
title = "&6&lThe Towers"
# Text shown by {team} while the player is not on a team.
waiting = "Not on a team"
# Sidebar lines (up to 15). Placeholders: {blue}, {red} and {team}.
lines = [
    "&9Blue: &f{blue}",
    "&cRed: &f{red}",
    "&7Team: &f{team}",
]
"#;

/// Text configuration loaded from `text.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Texts {
    pub items: ItemTexts,
    pub messages: Messages,
    pub scoreboard: ScoreboardTexts,
}

/// Display names for the lobby team selection items.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ItemTexts {
    pub blue: String,
    pub red: String,
}

/// Chat messages sent to players.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Messages {
    pub prefix: String,
    pub joined_team: String,
    pub already_on_team: String,
    pub team_change_not_allowed: String,
    pub missing_team: String,
    pub unknown_team: String,
    pub players_only: String,
    pub game_disabled: String,
    pub restoring_map: String,
    pub snapshot_failed: String,
    pub own_cage: String,
    pub left_map: String,
    pub player_killed: String,
    pub player_suicide: String,
    #[allow(dead_code)]
    pub scored_point: String,
    pub team_scored: String,
    pub winner: String,
    pub version: String,
    pub missing_key: String,
    pub missing_value: String,
    pub player_position_only: String,
    pub updated: String,
    pub update_failed: String,
    pub saved: String,
    pub save_failed: String,
    pub config_reloaded: String,
    pub reload_failed: String,
}

/// Configurable sidebar scoreboard title, waiting text and lines.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScoreboardTexts {
    pub title: String,
    pub waiting: String,
    pub lines: Vec<String>,
}

impl Default for ItemTexts {
    fn default() -> Self {
        Self {
            blue: "&9Join Blue Team".into(),
            red: "&cJoin Red Team".into(),
        }
    }
}

impl Default for Messages {
    fn default() -> Self {
        Self {
            prefix: "&6[The Towers]&r ".into(),
            joined_team: "&aYou joined the {team} team.".into(),
            already_on_team: "&eYou are already on the {team} team.".into(),
            team_change_not_allowed:
                "&cYou are already on the {team} team and cannot change teams.".into(),
            missing_team: "&cMissing or invalid team.".into(),
            unknown_team: "&cUnknown team. Use '/join blue' or '/join red'.".into(),
            players_only: "&cOnly players can join a team.".into(),
            game_disabled: "&cThe game is currently disabled.".into(),
            restoring_map: "&eThe map is being restored. Try again in a moment.".into(),
            snapshot_failed: "&cFailed to snapshot game.area: {error}".into(),
            own_cage: "&cYou cannot enter your own cage".into(),
            left_map: "&c{player} fell out of the map!".into(),
            player_killed: "&c{player} was killed by {killer}!".into(),
            player_suicide: "&c{player} committed suicide!".into(),
            scored_point:
                "&aYou scored a point for the {team} team! &7Score: &9Blue {blue} &7- &cRed {red}"
                    .into(),
            team_scored:
                "&6{player} scored a point for the {team} team! &7Score: &9Blue {blue} &7- &cRed {red}"
                    .into(),
            winner:
                "&6Team {team} won the game! &7Final score: &9Blue {blue} &7- &cRed {red}".into(),
            version: "&fThe Towers plugin version: {version}".into(),
            missing_key: "&cMissing or invalid key.".into(),
            missing_value: "&cMissing or invalid value.".into(),
            player_position_only: "&cplayer.position can only be used by a player.".into(),
            updated: "&aUpdated {key} = {value}".into(),
            update_failed: "&cFailed to update configuration: {error}".into(),
            saved: "&aSaved game.area snapshot: {blocks} blocks, {entities} block entities.".into(),
            save_failed: "&cFailed to save game.area snapshot: {error}".into(),
            config_reloaded: "&aConfiguration and texts reloaded:".into(),
            reload_failed: "&cFailed to reload configuration or texts: {error}".into(),
        }
    }
}

impl Default for ScoreboardTexts {
    fn default() -> Self {
        Self {
            title: "&6&lThe Towers".into(),
            waiting: "Not on a team".into(),
            lines: vec![
                "&9Blue: &f{blue}".into(),
                "&cRed: &f{red}".into(),
                "&7Team: &f{team}".into(),
            ],
        }
    }
}

impl Default for Texts {
    fn default() -> Self {
        Self {
            items: ItemTexts::default(),
            messages: Messages::default(),
            scoreboard: ScoreboardTexts::default(),
        }
    }
}

pub fn parse(contents: &str) -> Result<Texts, String> {
    let texts: Texts = toml::from_str(contents).map_err(|err| err.to_string())?;

    if texts.scoreboard.lines.len() > 15 {
        return Err("scoreboard.lines supports at most 15 lines".into());
    }

    Ok(texts)
}

/// Reads `text.toml` from the plugin data folder, writing the default one if it is missing.
pub fn load(data_folder: &str) -> Result<Texts, String> {
    let path = format!("{data_folder}/{TEXT_FILE_NAME}");

    match std::fs::read_to_string(&path) {
        Ok(contents) => {
            parse(&contents).map_err(|err| format!("Invalid text file '{path}': {err}"))
        }

        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            std::fs::write(&path, DEFAULT_TEXT)
                .map_err(|err| format!("Failed to create default text file '{path}': {err}"))?;

            parse(DEFAULT_TEXT).map_err(|err| format!("Invalid built-in default text: {err}"))
        }

        Err(err) => Err(format!("Failed to read text file '{path}': {err}")),
    }
}

/// Converts `&` formatting codes to `§` codes accepted by the text parser.
///
/// Both `&` and `§` stay supported, and literal ampersands not followed by a valid code are kept.
pub fn normalize_legacy_codes(input: &str) -> String {
    fn is_code(c: char) -> bool {
        matches!(
            c,
            '0'..='9'
                | 'a'..='f'
                | 'A'..='F'
                | 'k'..='o'
                | 'K'..='O'
                | 'r'
                | 'R'
                | 'x'
                | 'X'
        )
    }

    let mut output = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '&' {
            if let Some(next) = chars.peek().copied() {
                if is_code(next) {
                    output.push('§');
                    output.push(next);
                    chars.next();
                    continue;
                }
            }
        }

        output.push(c);
    }

    output
}

/// Replaces `{name}` placeholders with the supplied values.
pub fn render_message(template: &str, replacements: &[(&str, &str)]) -> String {
    let mut rendered = template.to_string();

    for (key, value) in replacements {
        rendered = rendered.replace(&format!("{{{key}}}"), value);
    }

    rendered
}

/// Parses a configured string into a colored Minecraft text component.
pub fn component(raw: &str) -> TextComponent {
    TextComponent::from_legacy_string(&normalize_legacy_codes(raw))
}

impl Texts {
    /// Prepends the configured chat prefix to an already-rendered message body.
    pub fn prefixed_message(&self, body: &str) -> String {
        format!("{}{}", self.messages.prefix, body)
    }

    /// Renders a message template with placeholders and prepends the configured prefix.
    pub fn format_message(&self, template: &str, replacements: &[(&str, &str)]) -> String {
        self.prefixed_message(&render_message(template, replacements))
    }

    /// Renders a message template as a colored component with the configured prefix.
    pub fn message_component(
        &self,
        template: &str,
        replacements: &[(&str, &str)],
    ) -> TextComponent {
        component(&self.format_message(template, replacements))
    }

    /// Parses a pre-rendered message body as a component with the configured prefix.
    pub fn prefixed_component(&self, body: &str) -> TextComponent {
        component(&self.prefixed_message(body))
    }
}

/// Parses an item display name and disables the default italic custom-name style.
pub fn item_name_component(raw: &str) -> TextComponent {
    component(raw).italic(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_toml_parses_to_defaults() {
        let parsed = parse(DEFAULT_TEXT).expect("default text should parse");

        assert_eq!(parsed, Texts::default());
    }

    #[test]
    fn rejects_unknown_fields() {
        let text = format!("{DEFAULT_TEXT}\nextra_option = true\n");

        assert!(
            parse(&text)
                .expect_err("unknown fields should be rejected")
                .contains("extra_option")
        );
    }

    #[test]
    fn missing_fields_use_defaults() {
        let parsed = parse("[messages]\njoined_team = \"&aJoined {team}\"\n")
            .expect("partial text should parse");

        assert_eq!(parsed.items, ItemTexts::default());
        assert_eq!(parsed.messages.joined_team, "&aJoined {team}");
        assert_eq!(parsed.messages.winner, Messages::default().winner);
        assert_eq!(parsed.messages.prefix, Messages::default().prefix);
        assert_eq!(parsed.scoreboard, ScoreboardTexts::default());
    }

    #[test]
    fn rejects_more_than_fifteen_scoreboard_lines() {
        let lines = (0..16).map(|_| "\"line\"").collect::<Vec<_>>().join(", ");
        let text = format!("[scoreboard]\nlines = [{lines}]\n");

        assert!(
            parse(&text)
                .expect_err("too many scoreboard lines should be rejected")
                .contains("at most 15")
        );
    }

    #[test]
    fn formats_messages_with_prefix() {
        let texts = Texts {
            messages: Messages {
                prefix: "&6[Test]&r ".into(),
                joined_team: "&aJoined {team}".into(),
                ..Messages::default()
            },
            ..Texts::default()
        };

        assert_eq!(
            texts.format_message(&texts.messages.joined_team, &[("team", "Blue")]),
            "&6[Test]&r &aJoined Blue"
        );
    }

    #[test]
    fn normalizes_ampersand_and_section_codes() {
        assert_eq!(normalize_legacy_codes("&9Blue &lTeam"), "§9Blue §lTeam");
        assert_eq!(normalize_legacy_codes("§cRed &rReset"), "§cRed §rReset");
        assert_eq!(normalize_legacy_codes("Tom & Jerry"), "Tom & Jerry");
        assert_eq!(
            normalize_legacy_codes("&x&f&c&0&0&0&0Hex"),
            "§x§f§c§0§0§0§0Hex"
        );
    }

    #[test]
    fn renders_placeholders() {
        let template = "&aYou joined the &9{team} &ateam, {team}!";

        assert_eq!(
            render_message(template, &[("team", "Blue")]),
            "&aYou joined the &9Blue &ateam, Blue!"
        );
    }
}
