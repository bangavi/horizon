//! What `ClientPacketListener` and the entities do with a server's packets about living entities:
//! the death event, synced health and pickups.
use super::super::native_client_session::tests::logged_client;
use super::super::native_entity_refs::tests::with_client_game;
use super::*;
use horizon_protocol::packets::play::{self, Clientbound as C};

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
