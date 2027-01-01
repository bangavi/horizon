//! What a mob's `doHurtTarget` does inside its `if (wasHurt)`: a blow the
//! target refused throws nobody and is not heard.
use super::bee_sting_tests::{spawn, sting as strike};
use super::*;
use horizon_client::items::ItemStack;
use horizon_client::mobs::Who;
use horizon_client::motion::PlayerMotion;
use horizon_core::geometry::Vec3;
use horizon_world::food::Difficulty;

/// An adult hoglin two blocks south of the origin column, with the attack
/// knockback of `Hoglin.createAttributes`.
fn hoglin(game: &mut Game<'_>, id: u32) -> u32 {
    spawn(game, id, "minecraft:hoglin", Vec3::new(0.5, 64.0, 2.5));
    let m = game.mobs.iter_mut().find(|m| m.id == id).unwrap();
    m.extra.age = 0;
    m.attrs.attack_knockback = 1.0;
    id
}

/// `HoglinBase.hurtAndThrowTarget` throws inside `if (wasHurt)`. In the air the
/// default knockback leaves the height alone, so only the throw lifts.
#[test]
#[ignore = "daily"]
fn a_hoglin_throws_only_a_target_it_hurt() {
    let mut resources = None;
    let mut game = crate::game::game_tests::tests::server_game(&mut resources);
    game.world.health_rules.difficulty = Difficulty::Normal;
    for refused in [false, true] {
        game.mobs.clear();
        let hoglin = hoglin(&mut game, 41);
        let pig = spawn(&mut game, 42, "minecraft:pig", Vec3::new(0.5, 64.0, 0.5));
        let target = game.mobs.iter_mut().find(|m| m.id == pig).unwrap();
        target.on_ground = false;
        target.invulnerable_flag = refused;
        strike(&mut game, hoglin, Who::Mob(pig));
        let target = game.mobs.iter().find(|m| m.id == pig).unwrap();
        assert_eq!(target.health < 10.0, !refused);
        assert_eq!(target.velocity.y > 0.0, !refused, "{:?}", target.velocity);
        assert_eq!(target.velocity == Vec3::ZERO, refused);
    }

    // A player inside the hurt cooldown.
    game.mobs.clear();
    game.creative = false;
    game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
    let player = game.player.as_mut().unwrap();
    player.health.hurt.cooldown = 20;
    player.health.hurt.last_hurt = 100.0;
    let hoglin = hoglin(&mut game, 43);
    strike(&mut game, hoglin, Who::Player);
    assert_eq!(game.player.as_ref().unwrap().velocity, Vec3::ZERO);
}

/// `Mob.doHurtTarget` ends with `playAttackSound` inside `if (wasHurt)`: a bite
/// the hurt cooldown or an invulnerable mob refuses is silent.
#[test]
#[ignore = "daily"]
fn an_attack_is_heard_only_when_it_hurt() {
    let mut resources = None;
    let mut game = crate::game::game_tests::tests::server_game(&mut resources);
    game.world.health_rules.difficulty = Difficulty::Normal;
    game.creative = false;
    for (kind, sound) in [
        ("minecraft:creaking", "minecraft:entity.creaking.attack"),
        ("minecraft:rabbit", "minecraft:entity.rabbit.attack"),
        ("minecraft:panda", "minecraft:entity.panda.bite"),
        ("minecraft:axolotl", "minecraft:entity.axolotl.attack"),
        ("minecraft:dolphin", "minecraft:entity.dolphin.attack"),
    ] {
        for (at_player, refused) in [(false, false), (false, true), (true, false), (true, true)] {
            game.mobs.clear();
            game.audio.capture = Some(Vec::new());
            game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
            let player = game.player.as_mut().unwrap();
            player.health.hurt.cooldown = if refused { 20 } else { 0 };
            player.health.hurt.last_hurt = 100.0;
            let attacker = spawn(&mut game, 41, kind, Vec3::new(1.5, 64.0, 0.5));
            if kind == "minecraft:rabbit" {
                // `Rabbit.Variant.EVIL`.
                game.mobs.iter_mut().next().unwrap().extra.variant = 99;
            }
            let pig = spawn(&mut game, 42, "minecraft:pig", Vec3::new(0.5, 64.0, 0.5));
            let target = game.mobs.iter_mut().find(|m| m.id == pig).unwrap();
            target.invulnerable_flag = refused;
            let who = if at_player {
                Who::Player
            } else {
                Who::Mob(pig)
            };
            strike(&mut game, attacker, who);
            let heard = game.audio.capture.take().unwrap_or_default();
            assert_eq!(
                heard.iter().filter(|s| s.event == sound).count(),
                usize::from(!refused),
                "{kind} at {who:?}, refused {refused}"
            );
        }
    }
}

/// `Hoglin.blockedByItem`: a blow a shield takes whole hurts nobody, but an
/// adult still throws the defender: 1 attack knockback times 0.2 to 0.7
/// sideways and up to half of it up. A baby does not.
#[test]
#[ignore = "daily"]
fn a_hoglin_throws_the_player_who_blocks_it() {
    let mut resources = None;
    let mut game = crate::game::game_tests::tests::server_game(&mut resources);
    game.world.health_rules.difficulty = Difficulty::Normal;
    for baby in [false, true] {
        game.mobs.clear();
        game.creative = false;
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
        game.yaw = 0.0;
        game.offhand = Some(ItemStack::new("minecraft:shield", 1));
        // `BlocksAttacks.blockDelayTicks` of the shield: 0.25s.
        game.using = Some((super::super::shield::OFFHAND_SLOT, 5));
        let id = hoglin(&mut game, 41);
        if baby {
            let m = game.mobs.iter_mut().find(|m| m.id == id).unwrap();
            m.extra.age = -24000;
        }
        strike(&mut game, id, Who::Player);
        let player = game.player.as_ref().unwrap();
        assert_eq!(player.health.health(), 20.0, "the shield took it all");
        let v = player.velocity;
        if baby {
            assert_eq!(v, Vec3::ZERO);
        } else {
            let sideways = (v.x * v.x + v.z * v.z).sqrt();
            assert!((0.19..=0.71).contains(&sideways), "{v:?}");
            assert!((0.0..=0.5).contains(&v.y), "{v:?}");
        }
    }
}
