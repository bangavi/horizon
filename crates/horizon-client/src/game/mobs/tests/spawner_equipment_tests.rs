//! `EquipmentUser.equip` from a spawner's `equipment` table.
use crate::game::{commands::Target, native_entity_refs::tests::with_game};
use horizon_client::mobs::{Mob, drops::drop_chance};
use horizon_core::{geometry::Vec3, nbt::parse_snbt};
use std::sync::Arc;

/// Each rolled stack keeps its components and count (one outside the hands), its own
/// `equippable` names the slot (none means the main hand, which the first such stack takes),
/// and a slot the table gives no chance keeps the default one, the body's included.
#[test]
#[ignore = "daily"]
fn a_spawners_equipment_keeps_the_whole_rolled_stacks() {
    with_game(|game| {
        let files = [(
            "loot_table/minecraft:equipment/test".to_owned(),
            vec![
                br#"{"pools":[
                {"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:diamond_horse_armor",
                 "modifier":[{"type":"minecraft:set_components","components":{"minecraft:custom_data":{"a":"x"}}}]}]},
                {"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:stick",
                 "modifier":[{"type":"minecraft:set_components","components":{
                    "minecraft:equippable":{"slot":"head"},"minecraft:custom_data":{"b":"y"}}},
                  {"type":"minecraft:set_count","count":3}]}]},
                {"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:carved_pumpkin",
                 "modifier":[{"type":"minecraft:set_components","components":{"!minecraft:equippable":{}}},
                  {"type":"minecraft:set_count","count":3}]}]},
                {"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:diamond"}]}]}"#
                    .to_vec(),
            ],
        )];
        let loot = horizon_world::loot::LootData::load(
            &game.options.resources,
            &horizon_world::loot::PackOverlay::new(&files),
            game.res.item_defaults(),
        )
        .unwrap();
        game.server_loot.set(Some(Arc::new(loot)));
        let kind = game.res.mob_types().get("minecraft:horse").unwrap().clone();
        game.mobs
            .push(Mob::new(21, kind, Vec3::new(0.5, 64.0, 0.5), 0.0));
        let snbt = |text: &str| parse_snbt(text).unwrap().0;
        game.equip_from_table(
            21,
            &snbt(r#"{loot_table:"minecraft:equipment/test",slot_drop_chances:{head:0.5f}}"#),
        );
        let saved = game.command_target_nbt(Target::Mob(21)).unwrap();
        assert_eq!(
            saved.get("equipment"),
            Some(&snbt(
                r#"{mainhand:{id:"minecraft:carved_pumpkin",count:3,components:{"!minecraft:equippable":{}}},
                head:{id:"minecraft:stick",count:1,components:{"minecraft:custom_data":{b:"y"},"minecraft:equippable":{slot:"head"}}},
                body:{id:"minecraft:diamond_horse_armor",count:1,components:{"minecraft:custom_data":{a:"x"}}}}"#
            ))
        );
        let mob = &game.mobs[0];
        let chances = ["mainhand", "head", "body"].map(|slot| drop_chance(mob, slot));
        assert_eq!(chances, [0.085, 0.5, 0.085]);
    });
}
