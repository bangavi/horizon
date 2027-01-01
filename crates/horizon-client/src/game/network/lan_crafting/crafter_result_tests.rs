//! `CrafterMenu`'s result slot (45) as the server sends it: in the first content, and in
//! the same `broadcastChanges` as the grid slot that changed it.

use super::*;
use crate::game::{
    lan_actions::MenuOpen, native_guest_turn_tests::with_guests, native_stations_tests::sent,
};
use horizon_client::{containers::Crafter, lan::PlayerSender};

const CRAFTER: (i32, i32, i32) = (1, 64, 1);

/// One oak log makes 4 oak planks. The result can't be taken or quick-moved
/// (`NonInteractiveResultSlot.mayPickup`, `CrafterMenu.quickMoveStack`), and goes away with
/// the log.
#[test]
#[ignore = "daily"]
fn a_guest_is_sent_the_crafters_result_and_cannot_take_it() {
    with_guests(|game| {
        game.world.chunks.insert(
            (0, 0),
            std::sync::Arc::new(horizon_client::chunk::Chunk::empty(0, 0)),
        );
        let block = game
            .pack
            .assets
            .registry
            .default_state("minecraft:crafter")
            .unwrap();
        game.world
            .set(CRAFTER.0, CRAFTER.1, CRAFTER.2, block)
            .unwrap();
        let mut items: [Option<ItemStack>; 9] = Default::default();
        items[4] = Some(ItemStack::new("minecraft:oak_log", 1));
        game.world.block_entities.insert(
            CRAFTER,
            BlockEntity::Crafter(Crafter {
                items,
                ..Crafter::default()
            }),
        );
        let (tx, rx) = std::sync::mpsc::channel();
        let hub = &mut game.lan.as_mut().unwrap().hub;
        hub.update_guest(12, |guest| {
            guest.sender = PlayerSender::new(tx, Default::default());
        });
        let planks = hub.stack(&Some(ItemStack::new("minecraft:oak_planks", 4)));
        assert!(planks.is_some());

        assert_eq!(game.open_block_menu(12, CRAFTER), MenuOpen::Opened);
        let content = sent(&rx)
            .into_iter()
            .find_map(|packet| match packet {
                C::ContainerSetContent(p) if p.container != 0 => Some(p),
                _ => None,
            })
            .expect("the crafter's content");
        assert_eq!(content.items.len(), 46);
        assert_eq!(content.items[45], planks);

        let click = |game: &mut Game<'_>, slot, input| {
            let menu = game.lan.as_ref().unwrap().hub.guests[0].menu.as_ref();
            let state = menu.unwrap().state;
            game.lan_guest_packet(
                12,
                play::Serverbound::ContainerClick(play::ContainerClick {
                    container: content.container,
                    state,
                    slot,
                    button: 0,
                    input,
                    changed: vec![],
                    carried: None,
                }),
            );
            let slots = sent(&rx).into_iter().filter_map(|packet| match packet {
                C::ContainerSetSlot(p) if p.container == content.container => {
                    Some((p.slot, p.state - state, p.item))
                }
                _ => None,
            });
            slots.collect::<Vec<_>>()
        };
        for input in [0, 1] {
            assert!(click(game, 45, input).is_empty(), "input {input}");
            let guest = &game.lan.as_ref().unwrap().hub.guests[0];
            assert!(guest.carried.is_none() && guest.inventory.iter().all(Option::is_none));
        }
        assert_eq!(click(game, 4, 0), [(4, 1, None), (45, 2, None)]);
    });
}
