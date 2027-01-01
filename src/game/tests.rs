use super::{
    lifecycle::{JoinError, JoinStart, MatchManager, MoveEffect},
    rules::{
        MoveDecision, MoveMessage, MoveSound, are_teammates, evaluate_move, is_protected_position,
        is_wait_area_position, team_spawn_target, wait_spawn_target,
    },
    scoreboard::{ScoreboardData, format_elapsed_time, scoreboard_lines},
    snapshot::MapSnapshot,
    state::{DueMatchEvents, MatchState},
    team::{JoinTarget, RANDOM_LOBBY_SLOT, Scores, Team, TeamCounts, select_balanced_team},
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

fn active_manager(config: &Config) -> MatchManager {
    let manager = MatchManager::new();
    assert_eq!(
        manager.begin_join("alice", JoinTarget::Team(Team::Blue)),
        Ok(JoinStart::Prepare {
            team: Team::Blue,
            cached_snapshot: None,
        })
    );
    manager.finish_preparation(
        "alice",
        Team::Blue,
        std::sync::Arc::new(MapSnapshot::synthetic(config.game.area)),
        Vec::new(),
    );
    manager
}

#[test]
fn parses_team_names_case_insensitively() {
    assert_eq!(Team::parse("blue"), Some(Team::Blue));
    assert_eq!(Team::parse("BLUE"), Some(Team::Blue));
    assert_eq!(Team::parse("Red"), Some(Team::Red));
    assert_eq!(Team::parse("green"), None);

    assert_eq!(
        JoinTarget::parse("blue"),
        Some(JoinTarget::Team(Team::Blue))
    );
    assert_eq!(JoinTarget::parse("RED"), Some(JoinTarget::Team(Team::Red)));
    assert_eq!(JoinTarget::parse("Random"), Some(JoinTarget::Random));
    assert_eq!(JoinTarget::parse("green"), None);
}

#[test]
fn maps_lobby_items_to_join_targets() {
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

    assert_eq!(
        JoinTarget::from_lobby_item("minecraft:blue_concrete"),
        Some(JoinTarget::Team(Team::Blue))
    );
    assert_eq!(
        JoinTarget::from_lobby_item("minecraft:nether_star"),
        Some(JoinTarget::Random)
    );
    assert_eq!(
        JoinTarget::from_lobby_item("nether_star"),
        Some(JoinTarget::Random)
    );
    assert_eq!(
        JoinTarget::from_lobby_item("minecraft:red_concrete"),
        Some(JoinTarget::Team(Team::Red))
    );
    assert_eq!(JoinTarget::from_lobby_item("minecraft:stone"), None);
}

#[test]
fn lobby_items_use_hotbar_slots_four_five_and_six() {
    assert_eq!(Team::Blue.lobby_slot(), 3);
    assert_eq!(RANDOM_LOBBY_SLOT, 4);
    assert_eq!(Team::Red.lobby_slot(), 5);
}

#[test]
fn random_team_selection_prefers_fewer_players_then_fewer_points_then_random() {
    // Fewer players wins regardless of score.
    assert_eq!(
        select_balanced_team(
            TeamCounts { blue: 1, red: 2 },
            Scores { blue: 5, red: 0 },
            false
        ),
        Team::Blue
    );
    assert_eq!(
        select_balanced_team(
            TeamCounts { blue: 3, red: 2 },
            Scores { blue: 0, red: 5 },
            true
        ),
        Team::Red
    );

    // Equal players -> fewer points wins.
    assert_eq!(
        select_balanced_team(
            TeamCounts { blue: 2, red: 2 },
            Scores { blue: 1, red: 3 },
            false
        ),
        Team::Blue
    );
    assert_eq!(
        select_balanced_team(
            TeamCounts { blue: 2, red: 2 },
            Scores { blue: 4, red: 2 },
            true
        ),
        Team::Red
    );

    // Equal players and equal points -> uses the random tie-breaker.
    assert_eq!(
        select_balanced_team(
            TeamCounts { blue: 2, red: 2 },
            Scores { blue: 3, red: 3 },
            true
        ),
        Team::Blue
    );
    assert_eq!(
        select_balanced_team(
            TeamCounts { blue: 2, red: 2 },
            Scores { blue: 3, red: 3 },
            false
        ),
        Team::Red
    );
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
fn match_state_accumulates_scores() {
    let mut state = MatchState::default();
    state.join_team("alice", Team::Blue).unwrap();
    state.join_team("bob", Team::Red).unwrap();

    assert_eq!(state.add_point(Team::Blue), 1);
    assert_eq!(state.add_point(Team::Blue), 2);
    assert_eq!(state.add_point(Team::Red), 1);
    assert_eq!(state.scores().blue, 2);
    assert_eq!(state.scores().red, 1);
}

#[test]
fn players_cannot_switch_teams() {
    let mut state = MatchState::default();

    assert_eq!(state.join_team("alice", Team::Blue), Ok(()));
    assert_eq!(state.join_team("alice", Team::Red), Err(Team::Blue));
    assert_eq!(state.join_team("alice", Team::Blue), Err(Team::Blue));
    assert_eq!(state.team_of("alice"), Some(Team::Blue));
}

#[test]
fn unassigned_player_is_kept_in_wait_area() {
    let config = test_config();

    let decision = evaluate_move(
        &config,
        None,
        config.wait.spawn,
        Vec3::<f64>::new(50.0, 64.0, 0.0),
    );

    assert_eq!(
        decision,
        MoveDecision::ReturnToSpawn {
            target: wait_spawn_target(&config),
            reset_loadout: true,
            message: None,
            sound: Some(MoveSound::Blocked),
        }
    );

    let decision = evaluate_move(
        &config,
        None,
        Vec3::<f64>::new(0.0, 64.0, 0.0),
        Vec3::<f64>::new(1.0, 64.0, 0.0),
    );

    assert_eq!(decision, MoveDecision::Allow);
}

#[test]
fn team_player_entering_wait_area_returns_to_team_spawn() {
    let config = test_config();

    let decision = evaluate_move(
        &config,
        Some(Team::Blue),
        config.teams.blue.spawn,
        Vec3::<f64>::new(0.0, 64.0, 0.0),
    );

    assert_eq!(
        decision,
        MoveDecision::ReturnToSpawn {
            target: team_spawn_target(&config, Team::Blue),
            reset_loadout: false,
            message: None,
            sound: Some(MoveSound::Blocked),
        }
    );
}

#[test]
fn leaving_game_area_resets_player_and_returns_to_spawn() {
    let config = test_config();
    let outside_game = Vec3::<f64>::new(500.0, 64.0, 0.0);

    let unassigned = evaluate_move(&config, None, config.wait.spawn, outside_game);
    assert_eq!(
        unassigned,
        MoveDecision::ReturnToSpawn {
            target: wait_spawn_target(&config),
            reset_loadout: true,
            message: None,
            sound: None,
        }
    );

    let assigned = evaluate_move(
        &config,
        Some(Team::Blue),
        config.teams.blue.spawn,
        outside_game,
    );
    assert_eq!(
        assigned,
        MoveDecision::ReturnToSpawn {
            target: team_spawn_target(&config, Team::Blue),
            reset_loadout: true,
            message: Some(MoveMessage::LeftMap),
            sound: None,
        }
    );
}

#[test]
fn disabled_game_does_not_restrict_movement() {
    let mut config = test_config();
    config.game.enabled = false;

    let decision = evaluate_move(
        &config,
        None,
        config.wait.spawn,
        Vec3::<f64>::new(500.0, 64.0, 0.0),
    );

    assert_eq!(decision, MoveDecision::Allow);
}

#[test]
fn entering_enemy_cage_scores_and_returns_to_spawn() {
    let config = test_config();
    let enemy_cage = config.teams.red.cage;
    let outside_cage = outside(enemy_cage);
    let inside_cage = inside(enemy_cage);
    let spawn = team_spawn_target(&config, Team::Blue);

    let decision = evaluate_move(&config, Some(Team::Blue), outside_cage, inside_cage);
    assert_eq!(
        decision,
        MoveDecision::Score {
            team: Team::Blue,
            return_to: spawn,
        }
    );

    // Staying inside or leaving the cage does not produce another score decision.
    assert_eq!(
        evaluate_move(&config, Some(Team::Blue), inside_cage, inside(enemy_cage)),
        MoveDecision::Allow
    );
    assert_eq!(
        evaluate_move(&config, Some(Team::Blue), inside_cage, outside_cage),
        MoveDecision::Allow
    );
}

#[test]
fn manager_scores_on_entry_only_once_and_teleports_scorer_back() {
    let config = test_config();
    let manager = active_manager(&config);
    let enemy_cage = config.teams.red.cage;
    let outside_cage = outside(enemy_cage);
    let inside_cage = inside(enemy_cage);
    let spawn = team_spawn_target(&config, Team::Blue);

    assert_eq!(
        manager.process_move(&config, "alice", outside_cage, inside_cage),
        MoveEffect::Score {
            team: Team::Blue,
            scores: Scores { blue: 1, red: 0 },
            return_to: spawn,
        }
    );
    assert_eq!(manager.scores(), Scores { blue: 1, red: 0 });

    // Staying inside the cage does not score again.
    assert_eq!(
        manager.process_move(&config, "alice", inside_cage, inside(enemy_cage)),
        MoveEffect::Allow
    );

    // Leaving and entering again scores another point.
    assert_eq!(
        manager.process_move(&config, "alice", inside_cage, outside_cage),
        MoveEffect::Allow
    );
    assert_eq!(
        manager.process_move(&config, "alice", outside_cage, inside_cage),
        MoveEffect::Score {
            team: Team::Blue,
            scores: Scores { blue: 2, red: 0 },
            return_to: spawn,
        }
    );
}

#[test]
fn manager_keeps_unassigned_players_in_wait_area_during_active_and_idle() {
    let config = test_config();
    let idle = MatchManager::new();
    let outside_wait = Vec3::<f64>::new(50.0, 64.0, 0.0);

    for manager in [&idle, &active_manager(&config)] {
        assert_eq!(
            manager.process_move(&config, "unassigned", config.wait.spawn, outside_wait),
            MoveEffect::ReturnToSpawn {
                target: wait_spawn_target(&config),
                team: None,
                reset_loadout: true,
                message: None,
                sound: Some(MoveSound::Blocked),
            }
        );
    }
}

#[test]
fn entering_own_team_cage_returns_to_spawn_without_scoring() {
    let config = test_config();
    let manager = active_manager(&config);
    let own_cage = config.teams.blue.cage;
    let outside_cage = outside(own_cage);
    let inside_cage = inside(own_cage);

    assert_eq!(
        manager.process_move(&config, "alice", outside_cage, inside_cage),
        MoveEffect::ReturnToSpawn {
            target: team_spawn_target(&config, Team::Blue),
            team: Some(Team::Blue),
            reset_loadout: false,
            message: Some(MoveMessage::OwnCage),
            sound: Some(MoveSound::Blocked),
        }
    );
    assert_eq!(manager.scores(), Scores::default());
}

#[test]
fn reaching_win_points_enters_restoring_and_blocks_joins_until_restored() {
    let mut config = test_config();
    config.win_points = 2;

    let manager = active_manager(&config);
    assert_eq!(
        manager.begin_join("bob", JoinTarget::Team(Team::Red)),
        Ok(JoinStart::Active(Team::Red))
    );

    let enemy_cage = config.teams.red.cage;
    let outside_cage = outside(enemy_cage);
    let inside_cage = inside(enemy_cage);

    assert!(matches!(
        manager.process_move(&config, "alice", outside_cage, inside_cage),
        MoveEffect::Score { .. }
    ));
    assert_eq!(
        manager.process_move(&config, "alice", inside_cage, outside_cage),
        MoveEffect::Allow
    );

    let dirty_inside = Vec3::new(0, 64, 0);
    let dirty_outside = Vec3::new(500, 64, 0);
    manager.record_dirty_blocks([dirty_inside, dirty_outside]);

    let effect = manager.process_move(&config, "alice", outside_cage, inside_cage);
    let expected_snapshot = std::sync::Arc::new(MapSnapshot::synthetic(config.game.area));
    let expected_dirty = std::collections::BTreeSet::from([dirty_inside]);
    assert_eq!(
        effect,
        MoveEffect::Win {
            winner: Team::Blue,
            final_scores: Scores { blue: 2, red: 0 },
            snapshot: std::sync::Arc::clone(&expected_snapshot),
            dirty_blocks: expected_dirty,
        }
    );

    // The manager is already in `Restoring` before any async restore runs:
    // teams and scores look empty, and nobody can join or trigger a second restore.
    assert_eq!(manager.team_of("alice"), None);
    assert_eq!(manager.scores(), Scores::default());
    assert_eq!(
        manager.begin_join("carol", JoinTarget::Team(Team::Red)),
        Err(JoinError::RestoringMap)
    );
    assert_eq!(manager.begin_reset_without_players(), None);

    manager.finish_restore(Some(std::sync::Arc::clone(&expected_snapshot)));

    // Once restoration finishes, a new match can be prepared from `Idle` and reuses
    // the cached snapshot without re-reading it from disk.
    assert_eq!(
        manager.begin_join("carol", JoinTarget::Team(Team::Red)),
        Ok(JoinStart::Prepare {
            team: Team::Red,
            cached_snapshot: Some(expected_snapshot),
        })
    );
}

#[test]
fn first_join_prepares_match_and_failed_preparation_rolls_back() {
    let config = test_config();
    let manager = MatchManager::new();

    assert_eq!(manager.scores(), Scores::default());
    assert_eq!(
        manager.begin_join("alice", JoinTarget::Team(Team::Blue)),
        Ok(JoinStart::Prepare {
            team: Team::Blue,
            cached_snapshot: None,
        })
    );

    // While preparing, a second join sees the arena as busy.
    assert_eq!(
        manager.begin_join("bob", JoinTarget::Team(Team::Red)),
        Err(JoinError::RestoringMap)
    );

    manager.fail_preparation();

    // Failed preparation leaves no half-initialized match behind.
    assert_eq!(
        manager.begin_join("alice", JoinTarget::Team(Team::Blue)),
        Ok(JoinStart::Prepare {
            team: Team::Blue,
            cached_snapshot: None,
        })
    );
    manager.finish_preparation(
        "alice",
        Team::Blue,
        std::sync::Arc::new(MapSnapshot::synthetic(config.game.area)),
        Vec::new(),
    );

    assert_eq!(manager.team_of("alice"), Some(Team::Blue));
    assert_eq!(
        manager.begin_join("alice", JoinTarget::Team(Team::Blue)),
        Ok(JoinStart::AlreadyOnTeam(Team::Blue))
    );
    assert_eq!(
        manager.begin_join("alice", JoinTarget::Random),
        Ok(JoinStart::AlreadyOnTeam(Team::Blue))
    );
    assert_eq!(
        manager.begin_join("alice", JoinTarget::Team(Team::Red)),
        Err(JoinError::TeamChangeNotAllowed(Team::Blue))
    );
    // Blue has 1 player and Red has 0, so `/join random` places Bob on Red.
    assert_eq!(
        manager.begin_join("bob", JoinTarget::Random),
        Ok(JoinStart::Active(Team::Red))
    );
    assert_eq!(manager.team_of("bob"), Some(Team::Red));
}

#[test]
fn team_spawn_faces_away_from_own_cage() {
    let mut config = test_config();
    config.teams.blue.spawn = Vec3::<f64>::new(0.0, 64.0, 0.0);
    config.teams.blue.cage = crate::geometry::Cuboid::from_corners(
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
    assert!(are_teammates(Some(Team::Blue), Some(Team::Blue)));
    assert!(!are_teammates(Some(Team::Blue), Some(Team::Red)));
    assert!(!are_teammates(None, Some(Team::Blue)));
    assert!(!are_teammates(None, None));
}

#[test]
fn empty_teams_trigger_match_reset_only_while_a_match_is_active() {
    let config = test_config();
    let manager = MatchManager::new();

    assert!(manager.begin_reset_without_players().is_none());

    assert_eq!(
        manager.begin_join("alice", JoinTarget::Team(Team::Blue)),
        Ok(JoinStart::Prepare {
            team: Team::Blue,
            cached_snapshot: None,
        })
    );
    let snapshot = std::sync::Arc::new(MapSnapshot::synthetic(config.game.area));
    manager.finish_preparation(
        "alice",
        Team::Blue,
        std::sync::Arc::clone(&snapshot),
        Vec::new(),
    );
    assert_eq!(
        manager.begin_join("bob", JoinTarget::Team(Team::Red)),
        Ok(JoinStart::Active(Team::Red))
    );

    manager.record_dirty_block(Vec3::new(1, 65, 2));

    manager.remove_player("alice");
    assert!(manager.begin_reset_without_players().is_none());

    manager.remove_player("bob");
    let (reset_snapshot, dirty_blocks) = manager
        .begin_reset_without_players()
        .expect("empty active match should start restore");
    assert_eq!(reset_snapshot, snapshot);
    assert_eq!(
        dirty_blocks,
        std::collections::BTreeSet::from([Vec3::new(1, 65, 2)])
    );

    // Already restoring: a second reset must not start concurrently.
    assert!(manager.begin_reset_without_players().is_none());

    manager.finish_restore(Some(reset_snapshot));
    assert!(manager.begin_reset_without_players().is_none());
}

#[test]
fn formats_elapsed_time_with_unbounded_minutes() {
    assert_eq!(format_elapsed_time(0), "00:00");
    assert_eq!(format_elapsed_time(9), "00:09");
    assert_eq!(format_elapsed_time(330), "05:30");
    assert_eq!(format_elapsed_time(3920), "65:20");
    assert_eq!(format_elapsed_time(6000), "100:00");
}

#[test]
fn scoreboard_shows_scores_players_goal_time_and_current_team() {
    let texts = Texts::default();
    let data = ScoreboardData {
        scores: Scores { blue: 3, red: 5 },
        players: TeamCounts { blue: 4, red: 2 },
        win_points: 8,
        elapsed_seconds: 3920,
        team: None,
    };

    assert_eq!(
        scoreboard_lines(&texts, data),
        [
            "&9Blue: &f3/8 &7(4)".to_string(),
            "&cRed: &f5/8 &7(2)".to_string(),
            "&7Time: &f65:20".to_string(),
            "&7Team: &fNot on a team".to_string(),
        ]
    );
    assert_eq!(
        scoreboard_lines(
            &texts,
            ScoreboardData {
                team: Some(Team::Red),
                ..data
            }
        ),
        [
            "&9Blue: &f3/8 &7(4)".to_string(),
            "&cRed: &f5/8 &7(2)".to_string(),
            "&7Time: &f65:20".to_string(),
            "&7Team: &fRed".to_string(),
        ]
    );
}

#[test]
fn scoreboard_lines_use_custom_texts_and_placeholders() {
    let mut texts = Texts::default();
    texts.scoreboard.waiting = "Waiting".into();
    texts.scoreboard.lines = vec![
        "B={blue}/{win_points}({blue_players}) R={red}/{win_points}({red_players})".into(),
        "T={time} You: {team}".into(),
    ];
    let data = ScoreboardData {
        scores: Scores { blue: 1, red: 7 },
        players: TeamCounts { blue: 3, red: 4 },
        win_points: 10,
        elapsed_seconds: 125,
        team: None,
    };

    assert_eq!(
        scoreboard_lines(&texts, data),
        [
            "B=1/10(3) R=7/10(4)".to_string(),
            "T=02:05 You: Waiting".to_string(),
        ]
    );
    assert_eq!(
        scoreboard_lines(
            &texts,
            ScoreboardData {
                team: Some(Team::Blue),
                ..data
            }
        ),
        [
            "B=1/10(3) R=7/10(4)".to_string(),
            "T=02:05 You: Blue".to_string(),
        ]
    );
}

#[test]
fn last_attacker_is_tracked_consumed_and_cleared_on_leave() {
    let config = test_config();
    let manager = active_manager(&config);

    assert_eq!(manager.take_last_attacker("bob"), None);

    manager.record_attacker("bob", "alice");
    assert_eq!(manager.take_last_attacker("bob").as_deref(), Some("alice"));
    assert_eq!(manager.take_last_attacker("bob"), None);

    manager.record_attacker("bob", "alice");
    manager.remove_player("bob");
    assert_eq!(manager.take_last_attacker("bob"), None);
}

#[test]
fn periodic_match_events_fire_on_configured_intervals() {
    let mut state = MatchState::default();
    let mut events = crate::config::EventsConfig::default();
    events.xp_orb.interval_seconds = 10;
    events.xp_orb.positions = vec![Vec3::new(1.5, 65.0, -2.5), Vec3::new(-1.5, 65.0, 2.5)];
    events.xp_orb.amount = 15;
    events.iron_ingot.interval_seconds = 30;
    events.iron_ingot.positions = vec![Vec3::new(-4.5, 66.0, 3.5), Vec3::new(4.5, 66.0, -3.5)];
    events.iron_ingot.amount = 2;
    events.chest_refill.interval_seconds = 300;

    for second in 1..=300 {
        let due = state.tick_events(&events);
        let expected = DueMatchEvents {
            xp_orb: (second % 10 == 0).then(|| (events.xp_orb.positions.clone(), 15)),
            iron_ingot: (second % 30 == 0).then(|| (events.iron_ingot.positions.clone(), 2)),
            chest_refill: second % 300 == 0,
        };
        assert_eq!(due, expected, "mismatch at second {second}");
    }
}

#[test]
fn zero_interval_disables_periodic_match_events() {
    let mut state = MatchState::default();
    let mut events = crate::config::EventsConfig::default();
    events.xp_orb.interval_seconds = 0;
    events.iron_ingot.interval_seconds = 0;
    events.chest_refill.interval_seconds = 0;

    for _ in 0..400 {
        assert!(state.tick_events(&events).is_empty());
    }
}

#[test]
fn identifies_team_leather_armor_keys_and_colors() {
    use super::player::{is_leather_armor_key, is_team_armor_color};

    for key in [
        "leather_helmet",
        "minecraft:leather_chestplate",
        "leather_leggings",
        "minecraft:leather_boots",
    ] {
        assert!(is_leather_armor_key(key));
    }

    for key in [
        "minecraft:iron_chestplate",
        "diamond_boots",
        "minecraft:leather",
        "minecraft:blue_concrete",
    ] {
        assert!(!is_leather_armor_key(key));
    }

    let blue_bytes = Team::Blue.armor_color().to_be_bytes();
    let red_bytes = Team::Red.armor_color().to_be_bytes();

    assert!(is_team_armor_color(&blue_bytes, Team::Blue));
    assert!(!is_team_armor_color(&blue_bytes, Team::Red));
    assert!(is_team_armor_color(&red_bytes, Team::Red));
    assert!(!is_team_armor_color(&red_bytes, Team::Blue));
    assert!(!is_team_armor_color(&[0, 0, 0, 0], Team::Blue));
}
