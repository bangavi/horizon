use crate::game::{
    boats::Boat,
    minecarts::{CartKind, Minecart},
};
use horizon_client::{
    entities::{ArmorStand, ExperienceOrb, ItemEntity},
    items::ItemStack,
    lan::entity::States,
};
use horizon_core::{
    geometry::Vec3,
    nbt::{Compound, Tag},
};
use horizon_protocol::entity_data::{Value, serializer};

/// `Entity.setSharedFlagOnFire` reaches the clients for a burning armor stand and dropped item,
/// and theirs burn, so their flames are drawn, until the bit goes.
#[test]
#[ignore = "daily"]
fn burning_stands_and_items_burn_on_the_clients_too() {
    const STAND: u32 = 500;
    const ITEM: u32 = 501;
    crate::game::native_guest_turn_tests::with_guests(|game| {
        let mut stand = ArmorStand::new(STAND, Vec3::new(0.5, 70.0, 0.5), 0.0);
        stand.fire_ticks = 100;
        game.armor_stands.push(stand);
        let stone = ItemStack::new("minecraft:stone", 1);
        let mut item = ItemEntity::new(ITEM, stone, Vec3::new(1.5, 70.0, 0.5), Vec3::ZERO, 0.0);
        item.fire_ticks = 100;
        game.dropped.push(item);

        let on_fire = |flags| (0, serializer::BYTE, Value::Byte(flags));
        let mut states = States::default();
        game.lan_entities(&mut states, false, 0, None);
        for id in [STAND, ITEM] {
            let state = states.as_slice().iter().find(|e| e.id == id as i32);
            assert!(state.unwrap().meta.contains(&on_fire(1)), "{id} is sent");
        }

        // 0x40 is a glowing entity's bit.
        for (flags, burns) in [(0, false), (1, true), (0x40, false), (0x41, true)] {
            for id in [STAND, ITEM] {
                game.remote_object_data(id as i32, &[on_fire(flags)]);
            }
            let stand = game.armor_stands.iter().find(|a| a.id == STAND).unwrap();
            let item = game.dropped.iter().find(|d| d.id == ITEM).unwrap();
            assert_eq!(stand.fire_ticks > 0, burns, "stand, flags {flags:#x}");
            assert_eq!(item.fire_ticks > 0, burns, "item, flags {flags:#x}");
        }
    });
}

/// `AbstractBoat.tick` and `ExperienceOrb.tick` run `Entity.baseTick`, which sets the shared
/// on-fire flag; `AbstractMinecart.tick` does not, so a lit cart never shows its fire.
#[test]
#[ignore = "daily"]
fn burning_boats_and_orbs_burn_on_the_clients_too_but_carts_do_not() {
    const BOAT: u32 = 502;
    const ORB: u32 = 503;
    const CART: u32 = 504;
    crate::game::native_guest_turn_tests::with_guests(|game| {
        let mut boat = Boat::new(BOAT, "oak".into(), Vec3::new(0.5, 70.0, 0.5), 0.0);
        boat.fire_ticks = 100;
        game.boats.push(boat);
        let mut orb = ExperienceOrb::new(ORB, Vec3::new(1.5, 70.0, 0.5), Vec3::ZERO, 1);
        orb.fire_ticks = 100;
        game.orbs.push(orb);
        let at = Vec3::new(2.5, 70.0, 0.5);
        game.carts.push(Minecart::new(CART, CartKind::Rideable, at));
        let mut saved = Compound::new();
        saved.insert("Fire".into(), Tag::Short(100));
        game.persist.raw.insert(CART, Tag::Compound(saved));
        assert!(game.cart_loaded_on_fire(CART));

        let on_fire = |flags| (0, serializer::BYTE, Value::Byte(flags));
        let mut states = States::default();
        game.lan_entities(&mut states, false, 0, None);
        for (id, sent) in [(BOAT, true), (ORB, true), (CART, false)] {
            let state = states.as_slice().iter().find(|e| e.id == id as i32);
            assert_eq!(state.unwrap().meta.contains(&on_fire(1)), sent, "{id}");
        }

        for (flags, burns) in [(0, false), (1, true), (0x40, false), (0x41, true)] {
            for id in [BOAT, ORB] {
                game.remote_object_data(id as i32, &[on_fire(flags)]);
            }
            let boat = game.boats.iter().find(|b| b.id == BOAT).unwrap();
            let orb = game.orbs.iter().find(|o| o.id == ORB).unwrap();
            assert_eq!(boat.fire_ticks > 0, burns, "boat, flags {flags:#x}");
            assert_eq!(orb.fire_ticks > 0, burns, "orb, flags {flags:#x}");
        }
    });
}
