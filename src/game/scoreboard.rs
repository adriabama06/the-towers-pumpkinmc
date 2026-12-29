//! Sidebar scoreboard lines and Java/Bedrock rendering.

use pumpkin_plugin_api::{
    Player, TextComponent,
    scoreboard::{BedrockDisplaySlot, BedrockSortOrder, DisplaySlot, RenderType, Scoreboard},
};

use super::team::{Scores, Team};

const SCOREBOARD_OBJECTIVE: &str = "thetowers";
const SCOREBOARD_TITLE: &str = "The Towers";

/// Lines displayed on the sidebar scoreboard.
pub fn scoreboard_lines(scores: Scores, team: Option<Team>) -> [String; 3] {
    [
        format!("Blue: {}", scores.get(Team::Blue)),
        format!("Red: {}", scores.get(Team::Red)),
        format!("Team: {}", team.map_or("Esperando...", Team::display_name)),
    ]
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

fn refresh_java_scoreboard(scoreboard: &Scoreboard, scores: Scores, team: Option<Team>) {
    if scoreboard.has_objective(SCOREBOARD_OBJECTIVE) {
        scoreboard.update_objective(
            SCOREBOARD_OBJECTIVE,
            TextComponent::text(SCOREBOARD_TITLE),
            RenderType::Integer,
            None,
        );
    } else {
        scoreboard.add_objective(
            SCOREBOARD_OBJECTIVE,
            TextComponent::text(SCOREBOARD_TITLE),
            RenderType::Integer,
            None,
        );
    }

    scoreboard.set_display_slot(DisplaySlot::Sidebar, SCOREBOARD_OBJECTIVE);

    for (entry, _) in scoreboard.get_objective_scores(SCOREBOARD_OBJECTIVE) {
        scoreboard.remove_score(&entry, SCOREBOARD_OBJECTIVE);
    }

    let lines = scoreboard_lines(scores, team);

    for (index, line) in lines.iter().enumerate() {
        let score = (lines.len() - index) as i32;
        scoreboard.update_score(line, SCOREBOARD_OBJECTIVE, score, None);
    }
}

fn refresh_bedrock_scoreboard(
    scoreboard: &pumpkin_plugin_api::scoreboard::BedrockScoreboard,
    scores: Scores,
    team: Option<Team>,
) {
    if scoreboard.has_objective(SCOREBOARD_OBJECTIVE) {
        scoreboard.update_objective(
            SCOREBOARD_OBJECTIVE,
            SCOREBOARD_TITLE,
            BedrockSortOrder::Descending,
        );
    } else {
        scoreboard.add_objective(
            SCOREBOARD_OBJECTIVE,
            SCOREBOARD_TITLE,
            BedrockSortOrder::Descending,
        );
    }

    scoreboard.set_display_slot(BedrockDisplaySlot::Sidebar, SCOREBOARD_OBJECTIVE);

    for (entry, _) in scoreboard.get_objective_scores(SCOREBOARD_OBJECTIVE) {
        scoreboard.remove_score(&entry, SCOREBOARD_OBJECTIVE);
    }

    let lines = scoreboard_lines(scores, team);

    for (index, line) in lines.iter().enumerate() {
        let score = (lines.len() - index) as i32;
        scoreboard.update_score(line, SCOREBOARD_OBJECTIVE, score);
    }
}

pub(super) fn refresh_player_scoreboard(
    player: &Player,
    enabled: bool,
    scores: Scores,
    team: Option<Team>,
) {
    if let Some(java) = player.as_java() {
        let scoreboard = java.get_scoreboard();

        if enabled {
            refresh_java_scoreboard(&scoreboard, scores, team);
        } else {
            clear_java_scoreboard(&scoreboard);
        }
    } else if let Some(bedrock) = player.as_bedrock() {
        let scoreboard = bedrock.get_scoreboard();

        if enabled {
            refresh_bedrock_scoreboard(&scoreboard, scores, team);
        } else if scoreboard.has_objective(SCOREBOARD_OBJECTIVE) {
            scoreboard.clear_display_slot(BedrockDisplaySlot::Sidebar);
            scoreboard.remove_objective(SCOREBOARD_OBJECTIVE);
        }
    }
}
