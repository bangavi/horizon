//! What a fireball in flight does to what it meets.
use crate::game::Game;
use crate::game::minecarts::{CartKind, Minecart};
use crate::game::native_entity_refs::tests::with_game;
use horizon_client::chunk::{Chunk, LevelShape};
use horizon_client::mobs::{Mob, Who};
use horizon_client::projectiles::{Hit, Projectile, ProjectileKind};
use horizon_core::geometry::Vec3;
use horizon_core::position::ChunkPos;
use std::sync::Arc;

/// One tick of `projectiles`, alone in an empty chunk that ticks. Returns their ids.
fn tick_in_the_air(game: &mut Game<'_>, projectiles: Vec<Projectile>) -> Vec<u32> {
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    game.block_ticks
        .add_empty_chunk(ChunkPos::new(0, 0))
        .unwrap();
    game.build_registries();
    game.set_allow_commands(true);
    assert!(game.run_command("forceload add 0 0"));
    let ids = projectiles
        .into_iter()
        .map(|p| game.add_projectile(p))
        .collect();
    game.ticked_entities_through = u32::MAX;
    game.tick_projectiles_now().unwrap();
    ids
}

/// `Projectile.onHit`: whatever strikes a ghast's fireball turns it along its own
/// shooter's look and hands it over (`onRedirectProjectile`), a snowball too.
#[test]
#[ignore = "daily"]
fn a_snowball_turns_a_ghast_fireball() {
    with_game(|game| {
        // The thrower looks along +z (yaw 0, pitch 0).
        let kind = game
            .res
            .mob_types()
            .get("minecraft:zombie")
            .unwrap()
            .clone();
        let thrower = Some(Who::Mob(9001));
        game.mobs
            .push(Mob::new(9001, kind, Vec3::new(8.5, 64.0, 12.5), 0.0));
        let mut ball =
            Projectile::new(ProjectileKind::Snowball, Vec3::new(2.5, 64.5, 2.5), thrower);
        ball.velocity = Vec3::new(1.5, 0.0, 0.0);
        let fireball = Projectile::fireball(
            ProjectileKind::LargeFireball { power: 1 },
            Vec3::new(4.0, 64.0, 2.5),
            None,
            [0.0, 1.0, 0.0],
        );
        let ids = tick_in_the_air(game, vec![ball, fireball]);
        let left: Vec<_> = game.creatures.projectiles.iter().collect();
        assert_eq!(left.len(), 1, "the snowball broke");
        assert_eq!((left[0].id, left[0].owner), (ids[1], thrower));
        // Look (0, 0, 1), then its own tick: (1 + 0.1) * 0.95F.
        let v = left[0].velocity;
        assert!(v.x.abs() < 1e-3 && v.y.abs() < 1e-3, "{v:?}");
        assert!((v.z - 1.045).abs() < 1e-3, "{v:?}");
    });
}

/// `AbstractHurtingProjectile.killIfTooHigh`: with its block Y above `getMaxY() + 30`
/// (349 in the Overworld) before the move, a large fireball or a wither skull bursts
/// where it is and the other kinds vanish.
#[test]
#[ignore = "daily"]
fn fireballs_and_skulls_end_above_the_world() {
    with_game(|game| {
        game.world.shape = LevelShape::OVERWORLD;
        game.audio.capture = Some(Vec::new());
        let large = ProjectileKind::LargeFireball { power: 1 };
        let skull = ProjectileKind::WitherSkull { dangerous: false };
        let up = |kind, x, y, z| {
            let mut p = Projectile::new(kind, Vec3::new(x, y, z), None);
            p.velocity = Vec3::new(0.0, 1.0, 0.0);
            p
        };
        let ids = tick_in_the_air(
            game,
            vec![
                up(large.clone(), 2.5, 350.0, 2.5),
                up(skull, 2.5, 350.5, 13.5),
                up(ProjectileKind::SmallFireball, 8.5, 350.5, 8.5),
                up(ProjectileKind::DragonFireball, 13.5, 350.5, 2.5),
                // It crosses the height in this tick, so it ends in the next one.
                up(large, 13.5, 349.5, 13.5),
            ],
        );
        let left: Vec<_> = game.creatures.projectiles.iter().map(|p| p.id).collect();
        assert_eq!(left, [ids[4]]);
        let blasts: Vec<_> = (game.audio.capture.take().unwrap().into_iter())
            .filter(|s| s.event == "minecraft:entity.generic.explode")
            .map(|s| s.position)
            .collect();
        assert_eq!(blasts, [[2.5, 350.0, 2.5], [2.5, 350.5, 13.5]]);
    });
}

/// `MinecartTNT.damageSourceIgnitesTnt`: a projectile that is on fire, as a blaze's
/// small fireball always is, primes the cart (`destroy`) instead of breaking it.
#[test]
#[ignore = "daily"]
fn a_small_fireball_primes_a_tnt_minecart() {
    with_game(|game| {
        let at = Vec3::new(0.5, 64.0, 0.5);
        let mut ball = Projectile::fireball(
            ProjectileKind::SmallFireball,
            Vec3::new(0.5, 64.0, 3.5),
            None,
            [0.0, 0.0, -1.0],
        );
        // `AbstractHurtingProjectile.tick`: `igniteForSeconds(1.0F)`.
        ball.ignite_for_seconds(1.0);
        game.carts.push(Minecart::new(42, CartKind::Tnt, at));
        let who = Who::Mob(42);
        game.projectile_hit(&ball, Hit::Entity { who, at }).unwrap();
        assert_eq!(game.carts.len(), 1, "the cart is still there");
        // `random.nextInt(20) + random.nextInt(20)`.
        assert!((0..=38).contains(&game.carts[0].fuse), "its fuse is lit");
        assert!(game.dropped.is_empty(), "it drops no item");
    });
}
