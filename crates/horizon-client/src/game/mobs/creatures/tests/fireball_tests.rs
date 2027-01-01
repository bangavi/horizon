//! What a fireball in flight does to what it meets.
use crate::game::minecarts::{CartKind, Minecart};
use crate::game::native_entity_refs::tests::with_game;
use horizon_client::mobs::Who;
use horizon_client::projectiles::{Hit, Projectile, ProjectileKind};
use horizon_core::geometry::Vec3;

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
