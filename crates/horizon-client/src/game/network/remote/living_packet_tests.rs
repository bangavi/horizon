//! What `ClientPacketListener` and the entities do with a server's packets about entities: the
//! death event, synced health, pickups and teleports; and about the local player's items.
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
        let alive = |game: &Game<'_>, id| game.mobs.iter().any(|m| m.id == id && m.alive());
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

        // Only the data says it died: `Gui.tick` opens the screen and the revival closes it.
        game.handle_packet(own_health_data(0.0)).unwrap();
        game.set_screen(Screen::Dead);
        game.handle_packet(set_health(5.0)).unwrap();
        assert_eq!(game.screen, Screen::Playing);
    });
}

/// `ClientPacketListener.handleTakeItemEntity` plays the pickup sound at the taken entity, and
/// only when this client knows that entity and neither it nor its collector `isSilent`.
#[test]
#[ignore = "daily"]
fn a_silent_or_unknown_pickup_makes_no_sound() {
    with_client_game(|game| {
        let _server = logged_client(game);
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
        let silence = |game: &mut Game<'_>, id: i32, silent: bool| {
            game.handle_packet(C::SetEntityData(play::SetEntityData {
                id,
                values: vec![(4, serializer::BOOLEAN, Value::Bool(silent))],
            }))
            .unwrap();
        };
        let heard = |game: &mut Game<'_>, item: i32| {
            game.audio.capture = Some(Vec::new());
            game.handle_packet(C::TakeItemEntity(play::TakeItemEntity {
                item,
                player: 7,
                amount: 1,
            }))
            .unwrap();
            let sounds = game.audio.capture.take().unwrap();
            (sounds.into_iter())
                .map(|s| (s.event, s.position))
                .collect::<Vec<_>>()
        };
        // An orb stays after a pickup, so one serves every case.
        let at = [3.0, 64.0, 3.0];
        game.spawn_entity(40, 40, "minecraft:experience_orb", at, [0.0; 3]);
        let pickup = ("minecraft:entity.experience_orb.pickup".into(), at);
        assert_eq!(heard(game, 40), std::slice::from_ref(&pickup));
        silence(game, 40, true);
        assert!(heard(game, 40).is_empty(), "a silent orb");
        silence(game, 40, false);
        silence(game, 7, true);
        assert!(heard(game, 40).is_empty(), "a silent collector");
        silence(game, 7, false);
        assert_eq!(heard(game, 40), [pickup]);

        game.audio.capture = Some(Vec::new());
        game.handle_packet(C::TakeItemEntity(play::TakeItemEntity {
            item: 99,
            player: 7,
            amount: 1,
        }))
        .unwrap();
        let sounds = game.audio.capture.take().unwrap();
        assert!(sounds.is_empty(), "an entity this client doesn't know");
    });
}

/// `ClientPacketListener.setValuesFromPositionPacket` gives a teleported entity the packet's
/// motion, and counts a relative axis, angle or motion from the entity's own
/// (`PositionMoveRotation.calculateAbsolute`).
#[test]
#[ignore = "daily"]
fn a_teleport_sets_the_motion_and_adds_relative_angles() {
    with_client_game(|game| {
        let _server = logged_client(game);
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
        for (id, kind) in [
            (50, "minecraft:tnt"),
            (51, "minecraft:zombie"),
            (52, "minecraft:splash_potion"),
            (53, "minecraft:arrow"),
        ] {
            let kinds = &game.remote.as_ref().unwrap().builtin;
            let kind = kinds
                .get("minecraft:entity_type")
                .unwrap()
                .id(kind)
                .unwrap();
            game.handle_packet(C::AddEntity(play::AddEntity {
                id,
                uuid: id as u128,
                kind,
                position: [3.0, 80.0, 3.0],
                velocity: [0.25, -0.5, 0.0],
                pitch: 0,
                yaw: 0,
                head_yaw: 0,
                data: 0,
            }))
            .unwrap();
        }
        // An absolute `/tp` stops what falls.
        game.handle_packet(C::TeleportEntity(play::TeleportEntity {
            id: 50,
            position: [5.0, 90.0, 5.0],
            delta: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            relatives: 0,
            on_ground: false,
        }))
        .unwrap();
        let tnt = game.tnts.iter().find(|t| t.id == 50).unwrap();
        assert_eq!(tnt.position, Vec3::new(5.0, 90.0, 5.0));
        assert_eq!(tnt.velocity, Vec3::ZERO);

        use play::relative as rel;
        // A potion's own motion counts too, which no entity list walk reaches.
        assert_eq!(
            game.potions.thrown_velocity(52),
            Some(Vec3::new(0.25, -0.5, 0.0))
        );
        // `setDeltaMovement`, unlike `AbstractArrow.lerpMotion`, leaves an arrow in its block.
        game.creatures.projectiles.update(0, |arrow| {
            arrow.stuck = true;
            let state = arrow.arrow.as_mut().unwrap();
            (state.in_ground, state.life) = (true, 700);
        });
        for id in [52, 53] {
            game.handle_packet(C::TeleportEntity(play::TeleportEntity {
                id,
                position: [0.0; 3],
                delta: [0.0, 1.0, 0.0],
                yaw: 0.0,
                pitch: 0.0,
                relatives: rel::X | rel::Y | rel::Z | rel::DELTA_X | rel::DELTA_Y | rel::DELTA_Z,
                on_ground: false,
            }))
            .unwrap();
        }
        let moved = Vec3::new(0.25, 0.5, 0.0);
        assert_eq!(game.potions.thrown_velocity(52), Some(moved));
        let arrow = &game.creatures.projectiles[0];
        assert_eq!((arrow.id, arrow.velocity), (53, moved));
        let state = arrow.arrow.as_ref().unwrap();
        assert!(arrow.stuck && state.in_ground && state.life == 700);

        let turn = |game: &mut Game<'_>| {
            game.handle_packet(C::TeleportEntity(play::TeleportEntity {
                id: 51,
                position: [1.0, 0.0, 0.0],
                delta: [0.5, 0.125, 0.0],
                yaw: 30.0,
                pitch: 10.0,
                relatives: rel::X | rel::Y | rel::Z | rel::Y_ROT | rel::X_ROT | rel::DELTA_X,
                on_ground: false,
            }))
            .unwrap();
        };
        turn(game);
        turn(game);
        let mob = game.mobs.iter().find(|m| m.id == 51).unwrap();
        assert_eq!(mob.velocity, Vec3::new(1.25, 0.125, 0.0));
        let at = PosRot {
            position: mob.position.components(),
            yaw: mob.yaw,
            pitch: mob.head_pitch,
        };
        let heading = game.remote.as_ref().unwrap().vehicle_heading(51, at);
        assert_eq!(
            heading,
            PosRot {
                position: [5.0, 80.0, 3.0],
                yaw: 60.0,
                pitch: 20.0,
            }
        );
    });
}

/// `ClientPacketListener.handleSetCursorItem` leaves the cursor alone while a
/// `CreativeModeInventoryScreen` is open.
#[test]
#[ignore = "daily"]
fn the_creative_screen_keeps_its_cursor_item() {
    with_client_game(|game| {
        let _server = logged_client(game);
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
        game.carried = Some(ItemStack::new("minecraft:stone", 5));
        let empty = || C::SetCursorItem(play::SetCursorItem { item: None });
        game.screen = Screen::Creative;
        game.handle_packet(empty()).unwrap();
        assert_eq!(game.carried.as_ref().map(|s| s.count), Some(5));
        // A pack prompt takes the creative screen's place.
        let server = Some("127.0.0.1:25565");
        game.server_packs_connect_for(server, None, ("Player".into(), 1), false);
        game.handle_pack_push(horizon_protocol::packets::configuration::ResourcePackPush {
            id: 7_u128,
            url: "https://example.com/pack.zip".into(),
            hash: String::new(),
            required: false,
            prompt: None,
        });
        game.handle_packet(empty()).unwrap();
        assert!(game.screen == Screen::Creative && game.carried.is_none());
        game.server_packs.prompt = None;
        // So does a book.
        game.carried = Some(ItemStack::new("minecraft:stone", 5));
        game.remote_open_lectern((3, 64, 3));
        assert!(game.screen == Screen::Creative && game.book.is_some());
        game.handle_packet(empty()).unwrap();
        assert!(game.carried.is_none());
        game.book = None;
        game.carried = Some(ItemStack::new("minecraft:stone", 5));
        game.screen = Screen::Inventory;
        game.handle_packet(empty()).unwrap();
        assert!(game.carried.is_none());
    });
}

/// `ClientPacketListener.handleSetEquipment` calls `setItemSlot` on any living entity, this
/// client's own player included.
#[test]
#[ignore = "daily"]
fn equipment_sent_for_the_own_player_goes_into_its_slots() {
    with_client_game(|game| {
        let _server = logged_client(game);
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
        game.selected = 3;
        let items = [
            (0, "minecraft:stone"),
            (1, "minecraft:shield"),
            (2, "minecraft:iron_boots"),
            (5, "minecraft:iron_helmet"),
        ];
        let slots = items
            .iter()
            .map(|(slot, item)| (*slot, Some(Stack::new(game.item_id(item), 1))))
            .collect();
        game.handle_packet(C::SetEquipment(play::SetEquipment { id: 7, slots }))
            .unwrap();
        let held = [
            &game.inventory[3],
            &game.offhand,
            &game.armor[3],
            &game.armor[0],
        ];
        for ((_, item), stack) in items.iter().zip(held) {
            assert_eq!(stack.as_ref().map(|s| &*s.item), Some(*item));
        }
    });
}

/// `ClientPacketListener.removedPlayerVehicleId`: once the vehicle under the player is removed,
/// a teleport of it moves the player, until the vehicle is added again.
#[test]
#[ignore = "daily"]
fn a_teleport_of_a_removed_vehicle_moves_its_rider() {
    with_client_game(|game| {
        let _server = logged_client(game);
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
        let at = [0.5, 63.0, 0.5];
        game.spawn_entity(60, 60, "minecraft:pig", at, [0.0; 3]);
        game.spawn_entity(61, 61, "minecraft:pig", at, [0.0; 3]);
        let teleport = |game: &mut Game<'_>, id: i32, x: f64| {
            game.handle_packet(C::TeleportEntity(play::TeleportEntity {
                id,
                position: [x, 70.0, 0.5],
                delta: [0.0; 3],
                yaw: 90.0,
                pitch: 10.0,
                relatives: 0,
                on_ground: false,
            }))
            .unwrap();
            game.player.as_ref().unwrap().position
        };
        game.handle_packet(C::SetPassengers(play::SetPassengers {
            vehicle: 60,
            passengers: vec![7],
        }))
        .unwrap();
        assert_eq!(game.riding, Some(60));
        game.handle_packet(C::RemoveEntities(play::RemoveEntities {
            ids: vec![61, 60],
        }))
        .unwrap();
        assert_eq!(game.riding, None);

        let before = game.player.as_ref().unwrap().position;
        assert_eq!(teleport(game, 61, 200.5), before, "not the vehicle");
        assert_eq!(teleport(game, 60, 300.5), Vec3::new(300.5, 70.0, 0.5));
        assert_eq!((game.yaw, game.pitch), (90.0, 10.0));
        let pig = game
            .remote
            .as_ref()
            .unwrap()
            .builtin
            .get("minecraft:entity_type")
            .unwrap()
            .id("minecraft:pig")
            .unwrap();
        game.handle_packet(C::AddEntity(play::AddEntity {
            id: 60,
            uuid: 60,
            kind: pig,
            position: [300.5, 70.0, 0.5],
            velocity: [0.0; 3],
            pitch: 0,
            yaw: 0,
            head_yaw: 0,
            data: 0,
        }))
        .unwrap();
        let before = game.player.as_ref().unwrap().position;
        assert_eq!(teleport(game, 60, 310.5), before, "the vehicle is back");
    });
}
