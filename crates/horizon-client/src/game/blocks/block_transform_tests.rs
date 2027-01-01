//! `BlockTransformer.transformBlock` through a guest's hand: a stackable
//! held stack is consumed by the use instead of hurt, and the transform's
//! configured loot table drops before the block changes.
use crate::game::{
    Game, Hit, native_entity_refs::tests::with_client_game, native_guest_turn_tests,
    native_machines::tests::server_game,
};
use horizon_client::{chunk::Chunk, first_person::Hand, items::ItemStack, motion::PlayerMotion};
use horizon_core::{geometry::Vec3, nbt::Tag};
use horizon_world::registry::BlockStateId;
use std::sync::Arc;

fn hit_on(pos: [i32; 3]) -> Hit {
    Hit {
        pos,
        face: [0, 1, 0],
        point: [f64::from(pos[0]) + 0.5, f64::from(pos[1]) + 1.0, 0.5],
        inside: false,
    }
}

/// `ItemStack.isStackable` chooses `consume` over `hurtAndBreak` in
/// `BlockTransformer.transformBlock`: a stackable stack (here an iron axe
/// carrying its own `max_stack_size`, as a datapack item would) shrinks by
/// one under `consume_on_use` and takes no damage.
#[test]
#[ignore = "daily"]
fn a_stackable_transformer_stack_is_consumed_instead_of_hurt() {
    native_guest_turn_tests::with_guests(|game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
        let registry = &game.pack.assets.registry;
        let log = registry.default_state("minecraft:oak_log").unwrap();
        let stripped = registry
            .default_state("minecraft:stripped_oak_log")
            .unwrap();
        game.world.set(0, 64, 0, log).unwrap();
        let mut axe = ItemStack::new("minecraft:iron_axe", 3);
        axe.data_mut()
            .set_other("minecraft:max_stack_size", Some(Tag::Int(16)));
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .guests
            .update(0, |g| g.inventory[0] = Some(axe.clone()));
        game.as_guest(12, |game| {
            assert!(
                game.use_block_transformer(&axe, &hit_on([0, 64, 0]))
                    .unwrap()
            );
        })
        .unwrap();
        assert_eq!(game.world.block(0, 64, 0), stripped);
        let held = game.lan.as_ref().unwrap().hub.guests[0].inventory[0]
            .as_ref()
            .unwrap();
        assert_eq!(held.count, 2, "the stackable axe was consumed by one");
        assert_eq!(held.damage, 0, "and took no damage");
    });
}

/// The rooted-dirt transform names `minecraft:till/rooted_dirt` with a
/// `clicked_face` drop: tilling pops its hanging roots from the clicked
/// face, and the count-1 hoe takes the transform's damage as before.
#[test]
#[ignore = "daily"]
fn tilling_rooted_dirt_drops_the_loot_tables_hanging_roots() {
    native_guest_turn_tests::with_guests(|game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
        let registry = &game.pack.assets.registry;
        let rooted = registry.default_state("minecraft:rooted_dirt").unwrap();
        let dirt = registry.default_state("minecraft:dirt").unwrap();
        game.world.set(0, 64, 0, rooted).unwrap();
        game.dropped.clear();
        let hoe = ItemStack::new("minecraft:iron_hoe", 1);
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .guests
            .update(0, |g| g.inventory[0] = Some(hoe.clone()));
        game.as_guest(12, |game| {
            assert!(
                game.use_block_transformer(&hoe, &hit_on([0, 64, 0]))
                    .unwrap()
            );
        })
        .unwrap();
        assert_eq!(game.world.block(0, 64, 0), dirt);
        assert!(
            game.dropped
                .iter()
                .any(|d| &*d.stack.item == "minecraft:hanging_roots" && d.stack.count == 1),
            "the till/rooted_dirt loot dropped its hanging roots"
        );
        let held = game.lan.as_ref().unwrap().hub.guests[0].inventory[0]
            .as_ref()
            .unwrap();
        assert_eq!(held.count, 1);
        assert_eq!(held.damage, 1, "the non-stackable hoe was hurt by one");
    });
}

/// `Item.useOn` reads the stack's `block_transformer`: any item can carry one, a removed one is
/// no longer there, and an armour stand's own `useOn` never asks for it.
#[test]
#[ignore = "daily"]
fn a_stack_uses_its_own_block_transformer() {
    native_guest_turn_tests::with_guests(|game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
        let id = |name: &str| Tag::String(name.into());
        let own = |item: &str, component: &str, value: Tag| {
            let mut stack = ItemStack::new(item, 1);
            stack.data_mut().set_other(component, Some(value));
            stack
        };
        let key = "minecraft:block_transformer";
        let removed = own(
            "minecraft:iron_axe",
            "!minecraft:block_transformer",
            Tag::compound([] as [(&str, Tag); 0]),
        );
        let log = "minecraft:oak_log";
        for (stack, block, made) in [
            (
                own("minecraft:stick", key, id("minecraft:axe")),
                log,
                Some("minecraft:stripped_oak_log"),
            ),
            (removed, log, None),
            (
                own("minecraft:iron_axe", key, id("minecraft:hoe")),
                log,
                None,
            ),
            (
                own("minecraft:iron_axe", key, id("minecraft:hoe")),
                "minecraft:dirt",
                Some("minecraft:farmland"),
            ),
            (
                own("minecraft:armor_stand", key, id("minecraft:axe")),
                log,
                None,
            ),
        ] {
            let registry = &game.pack.assets.registry;
            let state = registry.default_state(block).unwrap();
            let made = made.map(|name| registry.default_state(name).unwrap());
            game.world.set(0, 64, 0, state).unwrap();
            let transform = game.block_transform(&stack, &hit_on([0, 64, 0]));
            assert_eq!(transform.map(|t| t.0), made, "{stack:?} on {block}");
        }
    });
}

/// Puts an oak log at 2, 4, 3, stone on it when `covered`, and two planks that carry the axe's
/// transformer in the main hand, aimed at the log's top.
fn aim_planks(game: &mut Game<'_>, covered: bool) -> [BlockStateId; 3] {
    let registry = &game.pack.assets.registry;
    let [log, stripped, planks, stone, air] =
        ["oak_log", "stripped_oak_log", "oak_planks", "stone", "air"].map(|name| {
            registry
                .default_state(&format!("minecraft:{name}"))
                .unwrap()
        });
    let above = if covered { stone } else { air };
    game.world.set(2, 4, 3, log).unwrap();
    game.world.set(2, 5, 3, above).unwrap();
    let at = Vec3::new(2.5, 4.0, 5.5);
    game.player = Some(PlayerMotion::new(game.motion, at).unwrap());
    game.creative = false;
    let mut stack = ItemStack::new("minecraft:oak_planks", 2);
    stack.data_mut().set_other(
        "minecraft:block_transformer",
        Some(Tag::String("minecraft:axe".into())),
    );
    *game.held_mut() = Some(stack);
    game.forced_hit = Some(Hit {
        point: [2.5, 5.0, 3.5],
        ..hit_on([2, 4, 3])
    });
    [log, stripped, if covered { stone } else { planks }]
}

/// `BlockItem.useOn`: the block is placed, and only where it can't be does `Item.useOn` apply the
/// stack's `block_transformer`.
#[test]
#[ignore = "daily"]
fn a_block_item_transforms_only_where_it_cannot_be_placed() {
    let mut resources = None;
    let mut game = server_game(&mut resources);
    for covered in [true, false] {
        let [log, stripped, above] = aim_planks(&mut game, covered);
        let hit = game.forced_hit.unwrap();
        assert!(game.with_player_actor(|g| g.use_hand(Some(&hit))).unwrap());
        let made = if covered { stripped } else { log };
        assert_eq!(game.world.block(2, 4, 3), made, "covered: {covered}");
        assert_eq!(game.world.block(2, 5, 3), above, "covered: {covered}");
        assert_eq!(game.held().map(|s| s.count), Some(1), "one is used");
    }
}

/// The clicker's own client follows the same order: it plays the strip only where the planks
/// can't go.
#[test]
#[ignore = "daily"]
fn a_client_predicts_a_block_items_transform_after_its_placement() {
    with_client_game(|game| {
        let (client, _server) = horizon_protocol::connection::Pipe::pair();
        game.connect_local(client, "BlockTransformTest").unwrap();
        game.remote.as_mut().unwrap().entity_id = 7;
        game.world
            .chunks
            .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
        for covered in [true, false] {
            aim_planks(game, covered);
            game.audio.capture = Some(Vec::new());
            assert!(game.remote_use_block(Hand::Main), "the click ends");
            let played = game.audio.capture.take().unwrap();
            let strips = played.iter().any(|s| s.event.contains("axe.strip"));
            assert_eq!(strips, covered, "{played:?}");
        }
    });
}
