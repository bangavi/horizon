//! A Debug Mode world, made and opened as `MinecraftServer.createLevels` does.
use super::*;
use horizon_client::{gamerules::Value, save::WorldPreset, title::WorldOptions};

fn open(game: &mut Game<'_>, root: &std::path::Path, create: Option<&WorldOptions>) {
    let mut request = world_loading::WorldRequest::new(
        "debug",
        Some("debug"),
        Some(1),
        true,
        create,
        game.level.rule_registry.clone(),
    )
    .unwrap();
    request.save_root = root.to_path_buf();
    game.load_world(request).unwrap();
}

/// `setupDebugLevel` runs for the new world alone; `createLevels` freezes it at every open.
#[test]
#[ignore = "daily"]
fn a_debug_world_is_set_up_once_and_frozen_at_every_open() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("world");
    native_entity_refs::tests::with_game(|game| {
        let create = WorldOptions {
            world_type: WorldPreset::Debug,
            hardcore: true,
            ..Default::default()
        };
        open(game, &root, Some(&create));
        assert!(game.clock.frozen());
        assert_eq!(game.find_world_spawn().unwrap(), Some([0, 80, 0]));
        assert_eq!(game.world.day_time, 6000);
        let level = &game.level;
        // Spectator, and Normal.
        assert_eq!((level.mode(), level.difficulty_id()), (3, 2));
        assert!(level.difficulty_locked && !level.hardcore);
        assert_eq!(level.allow_commands, Some(true));
        for rule in [
            "advance_weather",
            "advance_time",
            "spawn_wandering_traders",
            "tnt_explodes",
        ] {
            assert_eq!(game.ui.rules.get(rule), Some(Value::Bool(false)), "{rule}");
        }
        game.clock.set_frozen(false);
        assert!(game.ui.rules.set("tnt_explodes", Value::Bool(true)));
        game.save_game_with(true).unwrap();
    });
    native_entity_refs::tests::with_game(|game| {
        open(game, &root, None);
        assert!(game.clock.frozen());
        assert_eq!(game.level.mode(), 3);
        for (rule, on) in [("tnt_explodes", true), ("advance_time", false)] {
            assert_eq!(game.ui.rules.get(rule), Some(Value::Bool(on)), "{rule}");
        }
    });
}
