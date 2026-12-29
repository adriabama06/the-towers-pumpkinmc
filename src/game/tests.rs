use super::{
    rules::{
        MoveMessage, MoveOutcome, are_teammates, evaluate_move, is_protected_position,
        is_wait_area_position, team_spawn_target, wait_spawn_target,
    },
    scoreboard::scoreboard_lines,
    snapshot::MapSnapshot,
    state::GameState,
    team::{Scores, Team},
};

use crate::{config::Config, geometry::Vec3, text::Texts};

fn test_config() -> Config {
    let mut config = crate::config::parse(crate::config::DEFAULT_CONFIG).expect("default config");
    config.game.enabled = true;
    config
}

fn inside(cuboid: crate::geometry::Cuboid) -> Vec3<f64> {
    Vec3::<f64>::new(
        f64::from(cuboid.min.x) + 0.5,
        f64::from(cuboid.min.y) + 0.5,
        f64::from(cuboid.min.z) + 0.5,
    )
}

fn outside(cuboid: crate::geometry::Cuboid) -> Vec3<f64> {
    Vec3::<f64>::new(
        f64::from(cuboid.max.x) + 1.5,
        f64::from(cuboid.min.y) + 0.5,
        f64::from(cuboid.min.z) + 0.5,
    )
}

#[test]
fn parses_team_names_case_insensitively() {
    assert_eq!(Team::parse("blue"), Some(Team::Blue));
    assert_eq!(Team::parse("BLUE"), Some(Team::Blue));
    assert_eq!(Team::parse("Red"), Some(Team::Red));
    assert_eq!(Team::parse("green"), None);
}

#[test]
fn maps_lobby_concrete_items_to_teams() {
    assert_eq!(
        Team::from_lobby_item("minecraft:blue_concrete"),
        Some(Team::Blue)
    );
    assert_eq!(
        Team::from_lobby_item("minecraft:red_concrete"),
        Some(Team::Red)
    );
    assert_eq!(Team::from_lobby_item("blue_concrete"), Some(Team::Blue));
    assert_eq!(Team::from_lobby_item("minecraft:stone"), None);
}

#[test]
fn lobby_items_use_hotbar_slots_four_and_six() {
    assert_eq!(Team::Blue.lobby_slot(), 3);
    assert_eq!(Team::Red.lobby_slot(), 5);
}

#[test]
fn team_armor_uses_vanilla_dye_colors() {
    assert_eq!(Team::Blue.armor_color(), 0x3C_44_AA);
    assert_eq!(Team::Red.armor_color(), 0xB0_2E_26);
    assert_eq!(
        Team::Blue.armor_color().to_be_bytes(),
        [0x00, 0x3C, 0x44, 0xAA]
    );
    assert_eq!(
        Team::Red.armor_color().to_be_bytes(),
        [0x00, 0xB0, 0x2E, 0x26]
    );
}

#[test]
fn scores_accumulate_and_reset_clears_teams() {
    let mut state = GameState::default();
    state.join_team("alice", Team::Blue).unwrap();
    state.join_team("bob", Team::Red).unwrap();

    assert_eq!(state.add_point(Team::Blue), 1);
    assert_eq!(state.add_point(Team::Blue), 2);
    assert_eq!(state.add_point(Team::Red), 1);
    assert_eq!(state.scores().blue, 2);
    assert_eq!(state.scores().red, 1);

    state.reset();

    assert_eq!(state.scores(), Scores::default());
    assert_eq!(state.team_of("alice"), None);
    assert_eq!(state.team_of("bob"), None);

    // Everyone can join a team again after the match resets.
    assert_eq!(state.join_team("alice", Team::Red), Ok(()));
    assert_eq!(state.team_of("alice"), Some(Team::Red));
}

#[test]
fn players_cannot_switch_teams() {
    let mut state = GameState::default();

    assert_eq!(state.join_team("alice", Team::Blue), Ok(()));
    assert_eq!(state.join_team("alice", Team::Red), Err(Team::Blue));
    assert_eq!(state.join_team("alice", Team::Blue), Err(Team::Blue));
    assert_eq!(state.team_of("alice"), Some(Team::Blue));
}

#[test]
fn unassigned_player_is_kept_in_wait_area() {
    let config = test_config();
    let mut state = GameState::default();

    let outcome = evaluate_move(
        &config,
        &mut state,
        "alice",
        config.wait.spawn,
        Vec3::<f64>::new(50.0, 64.0, 0.0),
    );

    assert_eq!(
        outcome.teleport_to.map(|target| target.position),
        Some(config.wait.spawn)
    );
    assert!(outcome.reset_player);
    assert_eq!(outcome.scored, None);
    assert_eq!(outcome.winner, None);

    let outcome = evaluate_move(
        &config,
        &mut state,
        "alice",
        Vec3::<f64>::new(0.0, 64.0, 0.0),
        Vec3::<f64>::new(1.0, 64.0, 0.0),
    );

    assert_eq!(outcome, MoveOutcome::default());
}

#[test]
fn team_player_entering_wait_area_returns_to_team_spawn() {
    let config = test_config();
    let mut state = GameState::default();
    state.join_team("alice", Team::Blue).unwrap();

    let outcome = evaluate_move(
        &config,
        &mut state,
        "alice",
        config.teams.blue.spawn,
        Vec3::<f64>::new(0.0, 64.0, 0.0),
    );

    assert_eq!(
        outcome.teleport_to,
        Some(team_spawn_target(&config, Team::Blue))
    );
    assert!(!outcome.reset_player);
}

#[test]
fn leaving_game_area_resets_player_and_returns_to_spawn() {
    let config = test_config();
    let mut state = GameState::default();

    let outcome = evaluate_move(
        &config,
        &mut state,
        "alice",
        config.wait.spawn,
        Vec3::<f64>::new(500.0, 64.0, 0.0),
    );
    assert!(outcome.reset_player);
    assert_eq!(
        outcome.teleport_to.map(|target| target.position),
        Some(config.wait.spawn)
    );

    state.join_team("alice", Team::Blue).unwrap();

    let outcome = evaluate_move(
        &config,
        &mut state,
        "alice",
        config.teams.blue.spawn,
        Vec3::<f64>::new(500.0, 64.0, 0.0),
    );
    assert!(outcome.reset_player);
    assert_eq!(
        outcome.teleport_to,
        Some(team_spawn_target(&config, Team::Blue))
    );
}

#[test]
fn disabled_game_does_not_restrict_movement() {
    let mut config = test_config();
    config.game.enabled = false;
    let mut state = GameState::default();

    let outcome = evaluate_move(
        &config,
        &mut state,
        "alice",
        config.wait.spawn,
        Vec3::<f64>::new(500.0, 64.0, 0.0),
    );

    assert_eq!(outcome, MoveOutcome::default());
}

#[test]
fn entering_enemy_cage_scores_and_returns_to_spawn() {
    let config = test_config();
    let mut state = GameState::default();
    state.join_team("alice", Team::Blue).unwrap();

    let enemy_cage = config.teams.blue.cage;
    let outside_cage = outside(enemy_cage);
    let inside_cage = inside(enemy_cage);

    let outcome = evaluate_move(&config, &mut state, "alice", outside_cage, inside_cage);
    assert_eq!(outcome.scored, Some(Team::Blue));
    assert_eq!(outcome.scores, Some(Scores { blue: 1, red: 0 }));
    assert_eq!(outcome.winner, None);
    assert_eq!(
        outcome.teleport_to,
        Some(team_spawn_target(&config, Team::Blue))
    );
    assert_eq!(state.scores().blue, 1);

    // Staying inside the cage does not score again.
    let outcome = evaluate_move(
        &config,
        &mut state,
        "alice",
        inside_cage,
        inside(enemy_cage),
    );
    assert_eq!(outcome, MoveOutcome::default());
    assert_eq!(state.scores().blue, 1);

    // Leave the cage and enter again.
    let outcome = evaluate_move(&config, &mut state, "alice", inside_cage, outside_cage);
    assert_eq!(outcome, MoveOutcome::default());

    let outcome = evaluate_move(&config, &mut state, "alice", outside_cage, inside_cage);
    assert_eq!(outcome.scored, Some(Team::Blue));
    assert_eq!(
        outcome.teleport_to,
        Some(team_spawn_target(&config, Team::Blue))
    );
    assert_eq!(state.scores().blue, 2);
}

#[test]
fn entering_own_team_cage_returns_to_spawn_without_scoring() {
    let config = test_config();
    let mut state = GameState::default();
    state.join_team("alice", Team::Blue).unwrap();

    let own_cage = config.teams.red.cage;
    let outside_cage = outside(own_cage);
    let inside_cage = inside(own_cage);

    let outcome = evaluate_move(&config, &mut state, "alice", outside_cage, inside_cage);

    assert_eq!(outcome.scored, None);
    assert_eq!(outcome.winner, None);
    assert_eq!(
        outcome.teleport_to,
        Some(team_spawn_target(&config, Team::Blue))
    );
    assert_eq!(outcome.message, Some(MoveMessage::OwnCage));
    assert_eq!(state.scores(), Scores::default());
}

#[test]
fn reaching_win_points_resets_the_match() {
    let mut config = test_config();
    config.win_points = 2;
    let mut state = GameState::default();
    state.join_team("alice", Team::Blue).unwrap();
    state.join_team("bob", Team::Red).unwrap();

    let enemy_cage = config.teams.blue.cage;
    let outside_cage = outside(enemy_cage);
    let inside_cage = inside(enemy_cage);

    let outcome = evaluate_move(&config, &mut state, "alice", outside_cage, inside_cage);
    assert_eq!(outcome.scored, Some(Team::Blue));
    assert_eq!(outcome.winner, None);

    evaluate_move(&config, &mut state, "alice", inside_cage, outside_cage);

    let outcome = evaluate_move(&config, &mut state, "alice", outside_cage, inside_cage);

    assert_eq!(outcome.scored, Some(Team::Blue));
    assert_eq!(outcome.scores, Some(Scores { blue: 2, red: 0 }));
    assert_eq!(outcome.winner, Some(Team::Blue));
    assert_eq!(outcome.teleport_to, None);
    assert_eq!(state.scores(), Scores::default());
    assert_eq!(state.team_of("alice"), None);
    assert_eq!(state.team_of("bob"), None);
}

#[test]
fn team_spawn_faces_away_from_own_cage() {
    let mut config = test_config();
    config.teams.blue.spawn = Vec3::<f64>::new(0.0, 64.0, 0.0);
    config.teams.red.cage = crate::geometry::Cuboid::from_corners(
        Vec3::<i32>::new(-1, 60, -11),
        Vec3::<i32>::new(0, 80, -10),
    );

    let target = team_spawn_target(&config, Team::Blue);

    assert_eq!(target.position, config.teams.blue.spawn);
    assert_eq!(target.pitch, 0.0);
    assert!(target.yaw.abs() < 0.001);
}

#[test]
fn wait_spawn_faces_midpoint_between_team_spawns() {
    let mut config = test_config();
    config.wait.spawn = Vec3::<f64>::new(0.0, 64.0, 0.0);
    config.teams.blue.spawn = Vec3::<f64>::new(10.0, 64.0, 0.0);
    config.teams.red.spawn = Vec3::<f64>::new(10.0, 64.0, 10.0);

    let target = wait_spawn_target(&config);

    assert_eq!(target.position, config.wait.spawn);
    assert_eq!(target.pitch, 0.0);
    assert!((target.yaw - (-63.4349)).abs() < 0.01);
}

#[test]
fn block_protection_covers_outside_game_area_wait_area_and_cages() {
    let mut config = test_config();
    config.game.spawn_protection = 0;

    assert!(is_protected_position(
        &config,
        Vec3::<i32>::from_position(config.wait.spawn)
    ));
    assert!(is_protected_position(&config, config.teams.blue.cage.min));
    assert!(is_protected_position(&config, config.teams.red.cage.min));
    assert!(is_protected_position(
        &config,
        Vec3::<i32>::new(200, 64, 200)
    ));
    assert!(!is_protected_position(
        &config,
        Vec3::<i32>::from_position(config.teams.blue.spawn)
    ));
    assert!(!is_protected_position(&config, Vec3::<i32>::new(0, 10, 0)));

    config.game.enabled = false;
    assert!(!is_protected_position(
        &config,
        Vec3::<i32>::from_position(config.wait.spawn)
    ));
    assert!(!is_protected_position(
        &config,
        Vec3::<i32>::new(200, 64, 200)
    ));
}

#[test]
fn spawn_protection_covers_blocks_around_team_spawns() {
    let mut config = test_config();

    assert!(is_protected_position(
        &config,
        Vec3::<i32>::from_position(config.teams.blue.spawn)
    ));
    assert!(is_protected_position(
        &config,
        Vec3::<i32>::from_position(config.teams.red.spawn)
    ));
    assert!(is_protected_position(&config, Vec3::<i32>::new(104, 64, 0)));
    assert!(!is_protected_position(
        &config,
        Vec3::<i32>::new(106, 64, 0)
    ));

    config.game.spawn_protection = 0;
    assert!(!is_protected_position(
        &config,
        Vec3::<i32>::from_position(config.teams.blue.spawn)
    ));
}

#[test]
fn spawn_protection_does_not_cover_wait_spawn_outside_wait_area() {
    let mut config = test_config();
    config.wait.area = crate::geometry::Cuboid::from_corners(
        Vec3::<i32>::new(50, 60, 50),
        Vec3::<i32>::new(60, 80, 60),
    );

    assert!(!is_protected_position(
        &config,
        Vec3::<i32>::from_position(config.wait.spawn)
    ));
    assert!(is_protected_position(
        &config,
        Vec3::<i32>::from_position(config.teams.blue.spawn)
    ));
}

#[test]
fn wait_area_is_only_active_while_game_is_enabled() {
    let mut config = test_config();

    assert!(is_wait_area_position(&config, config.wait.spawn));
    assert!(!is_wait_area_position(&config, config.teams.blue.spawn));

    config.game.enabled = false;
    assert!(!is_wait_area_position(&config, config.wait.spawn));
}

#[test]
fn detects_players_on_the_same_team() {
    let mut state = GameState::default();
    state.join_team("alice", Team::Blue).unwrap();
    state.join_team("bob", Team::Blue).unwrap();
    state.join_team("carol", Team::Red).unwrap();

    assert!(are_teammates(&state, "alice", "bob"));
    assert!(!are_teammates(&state, "alice", "carol"));
    assert!(!are_teammates(&state, "alice", "dave"));
}

#[test]
fn empty_teams_trigger_match_reset_only_while_a_match_is_active() {
    let config = test_config();
    let mut state = GameState::default();

    assert!(!state.should_reset_without_team_players());

    state.join_team("alice", Team::Blue).unwrap();
    state.join_team("bob", Team::Red).unwrap();
    state.add_point(Team::Blue);
    state.set_map_snapshot(MapSnapshot::synthetic(config.game.area));

    assert!(!state.should_reset_without_team_players());

    state.remove_player("alice");
    assert!(!state.should_reset_without_team_players());
    assert!(state.has_team_players());

    state.remove_player("bob");
    assert!(!state.has_team_players());
    assert!(state.should_reset_without_team_players());

    state.set_restoring_map(true);
    assert!(!state.should_reset_without_team_players());
}

#[test]
fn scoreboard_shows_scores_and_current_team() {
    let texts = Texts::default();
    let scores = Scores { blue: 3, red: 5 };

    assert_eq!(
        scoreboard_lines(&texts, scores, None),
        [
            "&9Blue: &f3".to_string(),
            "&cRed: &f5".to_string(),
            "&7Team: &fNot on a team".to_string(),
        ]
    );
    assert_eq!(
        scoreboard_lines(&texts, scores, Some(Team::Red)),
        [
            "&9Blue: &f3".to_string(),
            "&cRed: &f5".to_string(),
            "&7Team: &fRed".to_string(),
        ]
    );
}

#[test]
fn scoreboard_lines_use_custom_texts_and_placeholders() {
    let mut texts = Texts::default();
    texts.scoreboard.waiting = "Waiting".into();
    texts.scoreboard.lines = vec!["B={blue} R={red}".into(), "You: {team}".into()];
    let scores = Scores { blue: 1, red: 7 };

    assert_eq!(
        scoreboard_lines(&texts, scores, None),
        ["B=1 R=7".to_string(), "You: Waiting".to_string()]
    );
    assert_eq!(
        scoreboard_lines(&texts, scores, Some(Team::Blue)),
        ["B=1 R=7".to_string(), "You: Blue".to_string()]
    );
}
