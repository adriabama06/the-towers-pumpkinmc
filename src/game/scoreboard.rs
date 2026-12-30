//! Sidebar scoreboard lines and Java/Bedrock rendering.

use pumpkin_plugin_api::{
    Player, Server,
    scoreboard::{BedrockDisplaySlot, BedrockSortOrder, DisplaySlot, RenderType, Scoreboard},
};

use crate::{
    state::PluginState,
    text::{self, Texts},
};

use super::team::{Scores, Team};

const SCOREBOARD_OBJECTIVE: &str = "thetowers";

/// Lines displayed on the sidebar scoreboard.
pub fn scoreboard_lines(texts: &Texts, scores: Scores, team: Option<Team>) -> Vec<String> {
    let blue = scores.get(Team::Blue).to_string();
    let red = scores.get(Team::Red).to_string();
    let team_name = match team {
        Some(team) => team.display_name(),
        None => texts.scoreboard.waiting.as_str(),
    };

    texts
        .scoreboard
        .lines
        .iter()
        .map(|line| {
            text::render_message(line, &[("blue", &blue), ("red", &red), ("team", team_name)])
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

fn refresh_java_scoreboard(
    scoreboard: &Scoreboard,
    texts: &Texts,
    scores: Scores,
    team: Option<Team>,
) {
    let title = text::component(&texts.scoreboard.title);

    if scoreboard.has_objective(SCOREBOARD_OBJECTIVE) {
        scoreboard.update_objective(SCOREBOARD_OBJECTIVE, title, RenderType::Integer, None);
    } else {
        scoreboard.add_objective(SCOREBOARD_OBJECTIVE, title, RenderType::Integer, None);
    }

    scoreboard.set_display_slot(DisplaySlot::Sidebar, SCOREBOARD_OBJECTIVE);

    for (entry, _) in scoreboard.get_objective_scores(SCOREBOARD_OBJECTIVE) {
        scoreboard.remove_score(&entry, SCOREBOARD_OBJECTIVE);
    }

    let lines = scoreboard_lines(texts, scores, team);

    for (index, line) in lines.iter().enumerate() {
        let score = (lines.len() - index) as i32;
        scoreboard.update_score(
            &text::normalize_legacy_codes(line),
            SCOREBOARD_OBJECTIVE,
            score,
            None,
        );
    }
}

fn refresh_bedrock_scoreboard(
    scoreboard: &pumpkin_plugin_api::scoreboard::BedrockScoreboard,
    texts: &Texts,
    scores: Scores,
    team: Option<Team>,
) {
    let title = text::normalize_legacy_codes(&texts.scoreboard.title);

    if scoreboard.has_objective(SCOREBOARD_OBJECTIVE) {
        scoreboard.update_objective(SCOREBOARD_OBJECTIVE, &title, BedrockSortOrder::Descending);
    } else {
        scoreboard.add_objective(SCOREBOARD_OBJECTIVE, &title, BedrockSortOrder::Descending);
    }

    scoreboard.set_display_slot(BedrockDisplaySlot::Sidebar, SCOREBOARD_OBJECTIVE);

    for (entry, _) in scoreboard.get_objective_scores(SCOREBOARD_OBJECTIVE) {
        scoreboard.remove_score(&entry, SCOREBOARD_OBJECTIVE);
    }

    let lines = scoreboard_lines(texts, scores, team);

    for (index, line) in lines.iter().enumerate() {
        let score = (lines.len() - index) as i32;
        scoreboard.update_score(
            &text::normalize_legacy_codes(line),
            SCOREBOARD_OBJECTIVE,
            score,
        );
    }
}

pub(super) fn refresh_player_scoreboard(
    player: &Player,
    enabled: bool,
    texts: &Texts,
    scores: Scores,
    team: Option<Team>,
) {
    if let Some(java) = player.as_java() {
        let scoreboard = java.get_scoreboard();

        if enabled {
            refresh_java_scoreboard(&scoreboard, texts, scores, team);
        } else {
            clear_java_scoreboard(&scoreboard);
        }
    } else if let Some(bedrock) = player.as_bedrock() {
        let scoreboard = bedrock.get_scoreboard();

        if enabled {
            refresh_bedrock_scoreboard(&scoreboard, texts, scores, team);
        } else if scoreboard.has_objective(SCOREBOARD_OBJECTIVE) {
            scoreboard.clear_display_slot(BedrockDisplaySlot::Sidebar);
            scoreboard.remove_objective(SCOREBOARD_OBJECTIVE);
        }
    }
}

/// Refreshes the sidebar scoreboard for one player.
pub fn refresh_scoreboard(state: &PluginState, player: &Player) {
    let name = player.get_name();
    let enabled = state
        .config
        .read()
        .expect("config lock poisoned")
        .game
        .enabled;
    let texts = state.texts.read().expect("texts lock poisoned").clone();
    let team = state.matches.team_of(&name);
    let scores = state.matches.scores();

    refresh_player_scoreboard(player, enabled, &texts, scores, team);
}

/// Refreshes the sidebar scoreboard for every online player.
pub fn refresh_all_scoreboards(state: &PluginState, server: &Server) {
    let enabled = state
        .config
        .read()
        .expect("config lock poisoned")
        .game
        .enabled;
    let texts = state.texts.read().expect("texts lock poisoned").clone();
    let scores = state.matches.scores();

    for player in server.get_all_players() {
        let team = state.matches.team_of(&player.get_name());
        refresh_player_scoreboard(&player, enabled, &texts, scores, team);
    }
}
