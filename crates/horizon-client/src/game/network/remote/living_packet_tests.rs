//! What `ClientPacketListener` and the entities do with a server's packets about living entities:
//! the death event, synced health and pickups.
use super::super::native_client_session::tests::logged_client;
use super::super::native_entity_refs::tests::with_client_game;
use super::*;
use horizon_protocol::{
    entity_data::serializer,
    packets::play::{self, Clientbound as C},
};

/// `LivingEntity.handleEntityEvent(3)` sets the health to 0 only when the entity is not a
/// `Player`: another player stays up until its synced health says otherwise.
#[test]
#[ignore = "daily"]
fn the_death_event_kills_a_mob_but_not_another_player() {
    with_client_game(|game| {
        let _server = logged_client(game);
        game.spawn_entity(40, 40, "minecraft:player", [3.0, 64.0, 3.0], [0.0; 3]);
        game.spawn_entity(41, 41, "minecraft:zombie", [4.0, 64.0, 3.0], [0.0; 3]);
        for id in [40, 41] {
            game.handle_packet(C::EntityEvent(play::EntityEvent { id, event: 3 }))
                .unwrap();
        }
        let alive = |game: &Game<'_>, id| game.mob_index.get(&game.mobs, id).unwrap().alive();
        assert!(alive(game, 40), "the player");
        assert!(!alive(game, 41), "the zombie");

        game.handle_packet(C::SetEntityData(play::SetEntityData {
            id: 40,
            values: vec![(9, serializer::FLOAT, Value::Float(0.0))],
        }))
        .unwrap();
        assert!(!alive(game, 40), "the player's synced health of 0");
    });
}

fn own_health_data(health: f32) -> C {
    C::SetEntityData(play::SetEntityData {
        id: 7,
        values: vec![(9, serializer::FLOAT, Value::Float(health))],
    })
}

fn set_health(health: f32) -> C {
    C::SetHealth(play::SetHealth {
        health,
        food: 20,
        saturation: 5.0,
    })
}

/// The player's health, `hurtTime` and `damageCooldownTime`.
fn hurt_state(game: &Game<'_>) -> (f32, i32, i32) {
    let health = &game.player.as_ref().unwrap().health;
    (health.health(), health.hurt.hurt_time, health.hurt.cooldown)
}

/// `LocalPlayer.hurtTo` compares a SetHealth with the health the player's own entity data
/// (`LivingEntity.DATA_HEALTH_ID`) already set, which a server sends first for a change made
/// before its `sendEntityChanges`. Only a drop SetHealth itself brings starts the hurt
/// animation; a real hit has it from its damage event (`handleDamageEvent`).
#[test]
#[ignore = "daily"]
fn health_already_in_the_players_data_does_not_hurt_it_again() {
    with_client_game(|game| {
        let _server = logged_client(game);
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
        game.handle_packet(set_health(20.0)).unwrap();

        // Lowered or raised without damage: no tilt and no blink.
        for health in [14.0, 16.0] {
            game.handle_packet(own_health_data(health)).unwrap();
            assert_eq!(hurt_state(game), (health, 0, 0));
            game.handle_packet(set_health(health)).unwrap();
            assert_eq!(hurt_state(game), (health, 0, 0));
        }

        // A hit: the damage event, then the data, then SetHealth.
        game.handle_packet(C::DamageEvent(play::DamageEvent {
            id: 7,
            source_type: 0,
            cause: None,
            direct: None,
            position: None,
        }))
        .unwrap();
        game.handle_packet(own_health_data(10.0)).unwrap();
        game.handle_packet(set_health(10.0)).unwrap();
        assert_eq!(hurt_state(game), (10.0, 10, 20));
    });
}

/// A death and a cancelled death whose health comes in the player's data before SetHealth still
/// open and close the death screen.
#[test]
#[ignore = "daily"]
fn health_in_the_players_data_first_still_dies_and_revives() {
    with_client_game(|game| {
        let _server = logged_client(game);
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
        game.handle_packet(set_health(20.0)).unwrap();

        game.handle_packet(own_health_data(0.0)).unwrap();
        game.handle_packet(set_health(0.0)).unwrap();
        assert_eq!(game.screen, Screen::Dead);
        game.handle_packet(own_health_data(5.0)).unwrap();
        game.handle_packet(set_health(5.0)).unwrap();
        assert_eq!(game.screen, Screen::Playing);
        assert_eq!(hurt_state(game).0, 5.0);
    });
}
