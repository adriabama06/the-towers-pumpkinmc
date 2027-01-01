//! Sidebar scoreboard lines and Java/Bedrock rendering.

use std::collections::HashMap;

use pumpkin_plugin_api::{
    Player, Server,
    scoreboard::{BedrockDisplaySlot, BedrockSortOrder, DisplaySlot, RenderType, Scoreboard},
};

use crate::{
    state::PluginState,
    text::{self, Texts},
};

use super::team::{Scores, Team, TeamCounts};

const SCOREBOARD_OBJECTIVE: &str = "thetowers";

/// Snapshot of match and player state rendered on the sidebar scoreboard.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScoreboardData {
    pub scores: Scores,
    pub players: TeamCounts,
    pub win_points: u32,
    pub elapsed_seconds: u64,
    pub team: Option<Team>,
}

/// Formats elapsed match time as `MM:SS`, allowing minutes to exceed 60 (e.g. `65:20`).
pub fn format_elapsed_time(elapsed_seconds: u64) -> String {
    let minutes = elapsed_seconds / 60;
    let seconds = elapsed_seconds % 60;
    format!("{minutes:02}:{seconds:02}")
}

/// Lines displayed on the sidebar scoreboard.
pub fn scoreboard_lines(texts: &Texts, data: ScoreboardData) -> Vec<String> {
    let blue = data.scores.get(Team::Blue).to_string();
    let red = data.scores.get(Team::Red).to_string();
    let blue_players = data.players.get(Team::Blue).to_string();
    let red_players = data.players.get(Team::Red).to_string();
    let win_points = data.win_points.to_string();
    let time = format_elapsed_time(data.elapsed_seconds);
    let team_name = match data.team {
        Some(team) => team.display_name(),
        None => texts.scoreboard.waiting.as_str(),
    };

    texts
        .scoreboard
        .lines
        .iter()
        .map(|line| {
            text::render_message(
                line,
                &[
                    ("blue", &blue),
                    ("red", &red),
                    ("blue_players", &blue_players),
                    ("red_players", &red_players),
                    ("win_points", &win_points),
                    ("time", &time),
                    ("team", team_name),
                ],
            )
        })
        .collect()
}

fn clear_java_scoreboard(scoreboard: &Scoreboard) {
    if scoreboard
        .get_objective_at_slot(DisplaySlot::Sidebar)
        .as_deref()
        == Some(SCOREBOARD_OBJECTIVE)
    {
        scoreboard.clear_display_slot(DisplaySlot::Sidebar);
    }

    if scoreboard.has_objective(SCOREBOARD_OBJECTIVE) {
        scoreboard.remove_objective(SCOREBOARD_OBJECTIVE);
    }
}

fn refresh_java_scoreboard(scoreboard: &Scoreboard, texts: &Texts, data: ScoreboardData) {
    let title = text::component(&texts.scoreboard.title);

    if scoreboard.has_objective(SCOREBOARD_OBJECTIVE) {
        scoreboard.update_objective(SCOREBOARD_OBJECTIVE, title, RenderType::Integer, None);
    } else {
        scoreboard.add_objective(SCOREBOARD_OBJECTIVE, title, RenderType::Integer, None);
    }

    scoreboard.set_display_slot(DisplaySlot::Sidebar, SCOREBOARD_OBJECTIVE);

    let lines = scoreboard_lines(texts, data);
    let desired: Vec<(String, i32)> = lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            (
                text::normalize_legacy_codes(line),
                (lines.len() - index) as i32,
            )
        })
        .collect();
    let desired_map: HashMap<&str, i32> = desired
        .iter()
        .map(|(entry, score)| (entry.as_str(), *score))
        .collect();

    let existing: HashMap<String, i32> = scoreboard
        .get_objective_scores(SCOREBOARD_OBJECTIVE)
        .into_iter()
        .collect();

    for entry in existing.keys() {
        if !desired_map.contains_key(entry.as_str()) {
            scoreboard.remove_score(entry, SCOREBOARD_OBJECTIVE);
        }
    }

    for (entry, score) in &desired {
        if existing.get(entry.as_str()) != Some(score) {
            scoreboard.update_score(entry, SCOREBOARD_OBJECTIVE, *score, None);
        }
    }
}

fn refresh_bedrock_scoreboard(
    scoreboard: &pumpkin_plugin_api::scoreboard::BedrockScoreboard,
    texts: &Texts,
    data: ScoreboardData,
) {
    let title = text::normalize_legacy_codes(&texts.scoreboard.title);

    if scoreboard.has_objective(SCOREBOARD_OBJECTIVE) {
        scoreboard.update_objective(SCOREBOARD_OBJECTIVE, &title, BedrockSortOrder::Descending);
    } else {
        scoreboard.add_objective(SCOREBOARD_OBJECTIVE, &title, BedrockSortOrder::Descending);
    }

    scoreboard.set_display_slot(BedrockDisplaySlot::Sidebar, SCOREBOARD_OBJECTIVE);

    let lines = scoreboard_lines(texts, data);
    let desired: Vec<(String, i32)> = lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            (
                text::normalize_legacy_codes(line),
                (lines.len() - index) as i32,
            )
        })
        .collect();
    let desired_map: HashMap<&str, i32> = desired
        .iter()
        .map(|(entry, score)| (entry.as_str(), *score))
        .collect();

    let existing: HashMap<String, i32> = scoreboard
        .get_objective_scores(SCOREBOARD_OBJECTIVE)
        .into_iter()
        .collect();

    for entry in existing.keys() {
        if !desired_map.contains_key(entry.as_str()) {
            scoreboard.remove_score(entry, SCOREBOARD_OBJECTIVE);
        }
    }

    for (entry, score) in &desired {
        if existing.get(entry.as_str()) != Some(score) {
            scoreboard.update_score(entry, SCOREBOARD_OBJECTIVE, *score);
        }
    }
}

pub(super) fn refresh_player_scoreboard(
    player: &Player,
    enabled: bool,
    texts: &Texts,
    data: ScoreboardData,
) {
    if let Some(java) = player.as_java() {
        let scoreboard = java.get_scoreboard();

        if enabled {
            refresh_java_scoreboard(&scoreboard, texts, data);
        } else {
            clear_java_scoreboard(&scoreboard);
        }
    } else if let Some(bedrock) = player.as_bedrock() {
        let scoreboard = bedrock.get_scoreboard();

        if enabled {
            refresh_bedrock_scoreboard(&scoreboard, texts, data);
        } else if scoreboard.has_objective(SCOREBOARD_OBJECTIVE) {
            scoreboard.clear_display_slot(BedrockDisplaySlot::Sidebar);
            scoreboard.remove_objective(SCOREBOARD_OBJECTIVE);
        }
    }
}

/// Refreshes the sidebar scoreboard for one player.
pub fn refresh_scoreboard(state: &PluginState, player: &Player) {
    let name = player.get_name();
    let config = state.config();
    let texts = state.texts();
    let team = state.matches.team_of(&name);
    let (scores, players, elapsed_seconds) = state.matches.scoreboard_snapshot();

    let data = ScoreboardData {
        scores,
        players,
        win_points: config.win_points,
        elapsed_seconds,
        team,
    };

    refresh_player_scoreboard(player, config.game.enabled, &texts, data);
}

/// Refreshes the sidebar scoreboard for every online player.
pub fn refresh_all_scoreboards(state: &PluginState, server: &Server) {
    let config = state.config();
    let texts = state.texts();
    let (scores, players, elapsed_seconds) = state.matches.scoreboard_snapshot();

    for player in server.get_all_players() {
        let team = state.matches.team_of(&player.get_name());
        let data = ScoreboardData {
            scores,
            players,
            win_points: config.win_points,
            elapsed_seconds,
            team,
        };
        refresh_player_scoreboard(&player, config.game.enabled, &texts, data);
    }
}
