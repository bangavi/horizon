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

/// `DebugLevelSource.spawnOriginalMobs` places its mobs once: they are saved with their chunk.
#[test]
#[ignore = "daily"]
fn a_debug_worlds_mobs_are_placed_once_and_saved() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("world");
    let create = WorldOptions {
        world_type: WorldPreset::Debug,
        ..Default::default()
    };
    for create in [Some(&create), None] {
        native_entity_refs::tests::with_game(|game| {
            open(game, &root, create);
            assert!(game.load_full_chunk("minecraft:overworld", (-5, -2)));
            game.spawn_loaded_entities();
            let mut mobs: Vec<_> = (game.mobs.iter())
                .filter(|m| {
                    (-80.0..-64.0).contains(&m.position.x) && (-32.0..-16.0).contains(&m.position.z)
                })
                .map(|m| {
                    assert!(m.no_ai && m.invulnerable_flag);
                    let at = [m.position.x, m.position.y, m.position.z].map(|v| v as i32);
                    (at, m.kind.id.clone(), m.extra.age < 0)
                })
                .collect();
            mobs.sort();
            // The entity types 106, 107, 119 and 120 of 163, on a grid 13 wide.
            let mob = |at, name: &str, baby| (at, format!("minecraft:{name}"), baby);
            assert_eq!(
                mobs,
                [
                    mob([-80, 70, -32], "skeleton", false),
                    mob([-80, 70, -24], "silverfish", false),
                    mob([-72, 70, -32], "polar_bear", false),
                    mob([-72, 70, -24], "pillager", false),
                    mob([-72, 76, -32], "polar_bear", true),
                ]
            );
            game.save_game_with(true).unwrap();
        });
    }
}
