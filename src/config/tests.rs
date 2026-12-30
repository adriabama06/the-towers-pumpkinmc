use super::*;

use crate::geometry::{Cuboid, Vec3};

#[test]
fn zeroed_default_config_is_all_zero() {
    let config = Config::default();

    assert!(!config.game.enabled);
    assert_eq!(config.game.area, Cuboid::default());
    assert_eq!(config.game.spawn_protection, 5);
    assert_eq!(config.win_points, 0);
    assert_eq!(config.wait.spawn, Vec3::<f64>::new(0.0, 0.0, 0.0));
    assert_eq!(config.wait.area, Cuboid::default());
    assert_eq!(config.teams.blue.spawn, Vec3::<f64>::new(0.0, 0.0, 0.0));
    assert_eq!(config.teams.red.spawn, Vec3::<f64>::new(0.0, 0.0, 0.0));
}

#[test]
fn default_toml_parses_and_validates() {
    let parsed = parse(DEFAULT_CONFIG).expect("default config should parse");

    assert!(!parsed.game.enabled);
    assert_eq!(parsed.win_points, 8);
    assert_eq!(parsed.game.spawn_protection, 5);
    assert_eq!(parsed.events.xp_orb.interval_seconds, 10);
    assert_eq!(
        parsed.events.xp_orb.positions,
        vec![Vec3::new(0.0, 64.0, 0.0)]
    );
    assert_eq!(parsed.events.xp_orb.amount, 10);
    assert_eq!(parsed.events.iron_ingot.interval_seconds, 30);
    assert_eq!(
        parsed.events.iron_ingot.positions,
        vec![Vec3::new(0.0, 64.0, 0.0)]
    );
    assert_eq!(parsed.events.iron_ingot.amount, 1);
    assert_eq!(parsed.events.chest_refill.interval_seconds, 300);
}

#[test]
fn updates_game_switch_and_area() {
    let updated = update_config_text(DEFAULT_CONFIG, "game.enabled", "true")
        .expect("game.enabled should be updated");

    let config = parse(&updated).expect("updated config should parse");
    assert!(config.game.enabled);

    let updated = update_config_text(&updated, "game.area", "10 20 30 -10 -20 -30")
        .expect("game.area should be updated");

    let config = parse(&updated).expect("updated config should parse");
    assert_eq!(
        config.game.area,
        Cuboid::from_corners(
            Vec3::<i32>::new(-10, -20, -30),
            Vec3::<i32>::new(10, 20, 30)
        )
    );
}

#[test]
fn missing_game_fields_default_to_disabled() {
    let text = r#"
win_points = 8

[wait]
spawn = [0, 64, 0]
area = [[-10, 60, -10], [10, 80, 10]]

[teams.blue]
spawn = [100, 64, 0]
cage = [[95, 60, -5], [105, 80, 5]]

[teams.red]
spawn = [-100, 64, 0]
cage = [[-105, 60, -5], [-95, 80, 5]]
"#;

    let config = parse(text).expect("old config should still parse");

    assert!(!config.game.enabled);
    assert_eq!(config.game.area, Cuboid::default());
    assert_eq!(config.game.spawn_protection, 5);
    assert_eq!(config.events.xp_orb.interval_seconds, 10);
    assert_eq!(config.events.iron_ingot.interval_seconds, 30);
    assert_eq!(config.events.chest_refill.interval_seconds, 300);
}

#[test]
fn parses_integer_coordinates_and_normalizes_corners() {
    let text = r#"
win_points = 8

[game]
enabled = false
area = [[-200, 0, -200], [200, 150, 200]]

[wait]
spawn = [0, 64, 0]
area = [[10, 80, 10], [-10, 60, -10]]

[teams.blue]
spawn = [100, 64, 0]
cage = [[105, 80, 5], [95, 60, -5]]

[teams.red]
spawn = [-100, 64, 0]
cage = [[-105, 60, -5], [-95, 80, 5]]
"#;

    let config = parse(text).expect("config with integer coordinates should parse");

    assert_eq!(config.game.spawn_protection, 5);
    assert_eq!(config.wait.spawn, Vec3::<f64>::new(0.0, 64.0, 0.0));
    assert_eq!(
        config.wait.area,
        Cuboid::from_corners(Vec3::<i32>::new(-10, 60, -10), Vec3::<i32>::new(10, 80, 10))
    );
    assert_eq!(
        config.teams.blue.cage,
        Cuboid::from_corners(Vec3::<i32>::new(95, 60, -5), Vec3::<i32>::new(105, 80, 5))
    );
}

#[test]
fn rejects_zero_win_points() {
    let text = DEFAULT_CONFIG.replace("win_points = 8", "win_points = 0");

    assert!(
        parse(&text)
            .expect_err("zero win_points should be rejected")
            .contains("win_points")
    );
}

#[test]
fn rejects_unknown_fields() {
    let text = format!("{DEFAULT_CONFIG}\nextra_option = true\n");

    assert!(
        parse(&text)
            .expect_err("unknown fields should be rejected")
            .contains("extra_option")
    );
}

#[test]
fn rejects_legacy_game_area_key() {
    let text = DEFAULT_CONFIG.replace("[game]\n", "").replace(
        "# Cuboid players must stay inside and can modify while the game is enabled.\n# Everything in this area is snapshotted when a match starts and restored when a team wins.\narea =",
        "game_area =",
    );

    assert!(parse(&text).is_err());
}

#[test]
fn rejects_legacy_game_enabled_key() {
    let text = DEFAULT_CONFIG.replace(
        "[game]
",
        "game_enabled = false

[game]
",
    );

    assert!(parse(&text).is_err());
}

#[test]
fn updates_game_spawn_protection() {
    let updated = update_config_text(DEFAULT_CONFIG, "game.spawn_protection", "8")
        .expect("game.spawn_protection should be updated");

    let config = parse(&updated).expect("updated config should parse");

    assert_eq!(config.game.spawn_protection, 8);
}

#[test]
fn updates_win_points_and_preserves_comments() {
    let updated = update_config_text(DEFAULT_CONFIG, "win_points", "12")
        .expect("win_points should be updated");

    assert!(updated.contains("# The Towers configuration"));

    let config = parse(&updated).expect("updated config should parse");

    assert_eq!(config.win_points, 12);
}

#[test]
fn updates_spawn_from_comma_separated_coordinates() {
    let updated = update_config_text(DEFAULT_CONFIG, "teams.blue.spawn", "10,70,-5")
        .expect("spawn should be updated");

    let config = parse(&updated).expect("updated config should parse");

    assert_eq!(config.teams.blue.spawn, Vec3::<f64>::new(10.0, 70.0, -5.0));
}

#[test]
fn updates_cuboid_and_normalizes_corners() {
    let updated = update_config_text(DEFAULT_CONFIG, "wait.area", "[10, 80, 10], [-10, 60, -10]")
        .expect("cuboid should be updated");

    let config = parse(&updated).expect("updated config should parse");

    assert_eq!(
        config.wait.area,
        Cuboid::from_corners(Vec3::<i32>::new(-10, 60, -10), Vec3::<i32>::new(10, 80, 10))
    );
}

#[test]
fn updates_only_the_selected_cuboid_corner() {
    let updated = update_config_text(DEFAULT_CONFIG, "wait.area", "0 100 70 20")
        .expect("corner 0 should be updated");

    let config = parse(&updated).expect("updated config should parse");

    assert_eq!(
        config.wait.area,
        Cuboid::from_corners(Vec3::<i32>::new(100, 70, 20), Vec3::<i32>::new(10, 80, 10))
    );

    let updated = update_config_text(DEFAULT_CONFIG, "wait.area", "1 5 65 5")
        .expect("corner 1 should be updated");

    let config = parse(&updated).expect("updated config should parse");

    assert_eq!(
        config.wait.area,
        Cuboid::from_corners(Vec3::<i32>::new(-10, 60, -10), Vec3::<i32>::new(5, 65, 5))
    );
}

#[test]
fn rejects_invalid_set_values() {
    assert!(update_config_text(DEFAULT_CONFIG, "game.enabled", "maybe").is_err());
    assert!(update_config_text(DEFAULT_CONFIG, "game_enabled", "true").is_err());
    assert!(update_config_text(DEFAULT_CONFIG, "win_points", "0").is_err());
    assert!(update_config_text(DEFAULT_CONFIG, "win_points", "eight").is_err());
    assert!(update_config_text(DEFAULT_CONFIG, "wait.spawn", "1 2").is_err());
    assert!(update_config_text(DEFAULT_CONFIG, "wait.area", "1 2 3 4 5").is_err());
    assert!(update_config_text(DEFAULT_CONFIG, "wait.area", "2 1 2 3").is_err());
    assert!(update_config_text(DEFAULT_CONFIG, "wait.area", "1.5 2 3 4 5 6").is_err());
    assert!(update_config_text(DEFAULT_CONFIG, "game.area", "1.5 2 3 4 5 6").is_err());
    assert!(update_config_text(DEFAULT_CONFIG, "game_area", "1 2 3 4 5 6").is_err());
    assert!(update_config_text(DEFAULT_CONFIG, "game.spawn_protection", "-1").is_err());
    assert!(update_config_text(DEFAULT_CONFIG, "game.spawn_protection", "five").is_err());
    assert!(update_config_text(DEFAULT_CONFIG, "events.xp_orb.interval_seconds", "-1").is_err());
    assert!(update_config_text(DEFAULT_CONFIG, "events.xp_orb.amount", "0").is_err());
    assert!(update_config_text(DEFAULT_CONFIG, "events.iron_ingot.amount", "0").is_err());
    assert!(update_config_text(DEFAULT_CONFIG, "events.iron_ingot.amount", "65").is_err());
    assert!(
        update_config_text(DEFAULT_CONFIG, "events.chest_refill.interval_seconds", "-5").is_err()
    );
    assert!(update_config_text(DEFAULT_CONFIG, "unknown", "1").is_err());
}

#[test]
fn updates_event_settings() {
    let updated = update_config_text(DEFAULT_CONFIG, "events.xp_orb.interval_seconds", "15")
        .expect("xp interval");
    let updated = update_config_text(
        &updated,
        "events.xp_orb.positions",
        "1.5 70.25 -2.5 5.0 70.0 2.5",
    )
    .expect("xp positions");
    let updated = update_config_text(&updated, "events.xp_orb.positions", "add 8.0 64.0 0.0")
        .expect("add xp position");
    let updated = update_config_text(&updated, "events.xp_orb.amount", "25").expect("xp amount");
    let updated = update_config_text(&updated, "events.iron_ingot.interval_seconds", "45")
        .expect("iron interval");
    let updated = update_config_text(&updated, "events.iron_ingot.positions", "-3.5 65.0 4.5")
        .expect("iron positions");
    let updated =
        update_config_text(&updated, "events.iron_ingot.amount", "3").expect("iron amount");
    let updated = update_config_text(&updated, "events.chest_refill.interval_seconds", "0")
        .expect("chest refill interval");

    let config = parse(&updated).expect("updated config should parse");
    assert_eq!(config.events.xp_orb.interval_seconds, 15);
    assert_eq!(
        config.events.xp_orb.positions,
        vec![
            Vec3::new(1.5, 70.25, -2.5),
            Vec3::new(5.0, 70.0, 2.5),
            Vec3::new(8.0, 64.0, 0.0),
        ]
    );
    assert_eq!(config.events.xp_orb.amount, 25);
    assert_eq!(config.events.iron_ingot.interval_seconds, 45);
    assert_eq!(
        config.events.iron_ingot.positions,
        vec![Vec3::new(-3.5, 65.0, 4.5)]
    );
    assert_eq!(config.events.iron_ingot.amount, 3);
    assert_eq!(config.events.chest_refill.interval_seconds, 0);

    let cleared = update_config_text(&updated, "events.iron_ingot.positions", "clear")
        .expect("clear iron positions");
    let cleared_config = parse(&cleared).expect("cleared config should parse");
    assert!(cleared_config.events.iron_ingot.positions.is_empty());
}

#[test]
fn rejects_invalid_event_amounts() {
    let bad_xp = DEFAULT_CONFIG.replace("amount = 10", "amount = 0");
    assert!(
        parse(&bad_xp)
            .expect_err("zero xp amount should be rejected")
            .contains("events.xp_orb.amount")
    );

    let bad_iron = DEFAULT_CONFIG.replace("amount = 1", "amount = 65");
    assert!(
        parse(&bad_iron)
            .expect_err("iron amount > 64 should be rejected")
            .contains("events.iron_ingot.amount")
    );
}

#[test]
fn cuboid_contains_blocks_and_positions_including_boundaries() {
    let cuboid = Cuboid::from_corners(Vec3::<i32>::new(10, 20, 30), Vec3::<i32>::new(0, 0, 0));

    assert!(cuboid.contains_block(Vec3::<i32>::new(0, 0, 0)));
    assert!(cuboid.contains_block(Vec3::<i32>::new(10, 20, 30)));
    assert!(cuboid.contains_block(Vec3::<i32>::new(5, 10, 15)));
    assert!(!cuboid.contains_block(Vec3::<i32>::new(11, 10, 15)));

    assert!(cuboid.contains(Vec3::<f64>::new(0.0, 0.0, 0.0)));
    assert!(cuboid.contains(Vec3::<f64>::new(10.9, 20.9, 30.9)));
    assert!(!cuboid.contains(Vec3::<f64>::new(11.0, 10.0, 15.0)));
}
