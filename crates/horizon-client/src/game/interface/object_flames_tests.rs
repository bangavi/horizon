use super::{boats::Boat, fireworks::Rocket};
use horizon_client::{
    entities::ExperienceOrb,
    projectiles::{Projectile, ProjectileKind},
};
use horizon_core::geometry::Vec3;

const CAMERA: glam::DVec3 = glam::DVec3::new(0.5, 64.0, -4.5);
const AT: Vec3 = Vec3::new(0.5, 64.0, 0.5);

/// `FlameFeatureRenderer` stacks a quad for each 0.45 of the box's height over 1.4 times its
/// width: one on a boat (0.5625 by 1.375), two on a box as tall as wide.
#[test]
#[ignore = "daily"]
fn burning_boats_orbs_rockets_and_shots_show_flames() {
    super::native_entity_refs::tests::with_client_game(|game| {
        let flames = |game: &super::Game<'_>| {
            let mut out = Vec::new();
            game.object_flame_geometry(CAMERA, 1.0, 0.0, None, &mut out);
            out.len() / 4
        };
        game.boats.push(Boat::new(1, "oak".into(), AT, 0.0));
        game.orbs.push(ExperienceOrb::new(2, AT, Vec3::ZERO, 1));
        game.rockets.push(Rocket::remote(3, AT, Vec3::ZERO));
        assert_eq!(flames(game), 0, "nothing burns");
        game.boats.update(0, |b| b.fire_ticks = 20);
        assert_eq!(flames(game), 1, "boat");
        game.orbs[0].fire_ticks = 20;
        assert_eq!(flames(game), 1 + 2, "and orb");
        game.rockets[0].fire_ticks = 20;
        assert_eq!(flames(game), 1 + 2 + 2, "and rocket");
        // FireworkRocketEntity.shouldRender: one boosting a glider is not drawn.
        game.rockets[0].attached = true;
        assert_eq!(flames(game), 1 + 2, "attached rocket");

        for kind in [
            ProjectileKind::Trident { critical: false },
            ProjectileKind::WindCharge,
            ProjectileKind::DragonFireball,
        ] {
            let quads = |fire_ticks| {
                let mut shot = Projectile::new(kind.clone(), AT, None);
                shot.fire_ticks = fire_ticks;
                let mut out = Vec::new();
                game.projectile_drawer(CAMERA, 1.0)(&shot, &mut out);
                out.len() / 4
            };
            assert_eq!(quads(20), quads(0) + 2, "{kind:?}");
        }
    });
}
