//! `BlockTransformer.transformBlock` through a guest's hand: a stackable
//! held stack is consumed by the use instead of hurt, and the transform's
//! configured loot table drops before the block changes.
use crate::game::{Hit, native_guest_turn_tests};
use horizon_client::{chunk::Chunk, items::ItemStack};
use horizon_core::nbt::Tag;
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
/// no longer there, and a block item's own `useOn` never asks for it.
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
                own("minecraft:oak_planks", key, id("minecraft:axe")),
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
