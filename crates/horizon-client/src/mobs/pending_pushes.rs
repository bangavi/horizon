//! Deferred inter-mob collision pushes (`PendingPushes`, `take_mob_pushes`, `apply_mob_pushes`).
use super::{Damage, Mob, MobEvent, Species, Who, hit_attempt::MobBlow};
use horizon_core::geometry::Vec3;

/// `Entity.push` on other mobs acts at once in vanilla: a mob ticking later
/// moves with it this tick. Takes the `Push` events aimed at mobs out of
/// `events[from..]` into `pending`, which the caller adds to each mob's
/// velocity before its tick (and to every mob once all have ticked). The
/// other events keep their order.
///
/// A throw that needs its blow to land (`MobEvent::IfHit`) goes along with the `AttackMob`
/// before it: the blow itself lands once all have ticked, too late for the throw.
pub fn take_mob_pushes(events: &mut Vec<MobEvent>, from: usize, pending: &mut PendingPushes) {
    // One pass: a crowd's tick holds a push per neighbour, and removing each
    // in place would shift the rest every time.
    let mut kept = from;
    let mut blow = None;
    for i in from..events.len() {
        let push = match &events[i] {
            MobEvent::Push {
                target: Who::Mob(id),
                velocity,
            } => Some((*id, *velocity, None)),
            MobEvent::AttackMob {
                target,
                amount,
                source,
                ..
            } => {
                blow = Some((*target, (*source, *amount)));
                None
            }
            MobEvent::IfHit { event, .. } => match (&**event, blow) {
                (
                    MobEvent::Push {
                        target: Who::Mob(id),
                        velocity,
                    },
                    Some((target, blow)),
                ) if target == *id => Some((*id, *velocity, Some(blow))),
                _ => None,
            },
            _ => None,
        };
        if let Some((id, [x, y, z], blow)) = push {
            pending.push_after_blow(id, Vec3::new(x, y, z), blow);
        } else {
            events.swap(kept, i);
            kept += 1;
        }
    }
    events.truncate(kept);
}

/// Pushes waiting for their mob's tick: each mob's in push order, chained through one list, so
/// a crowd pushing each other neither scans the whole list for each mob nor allocates per mob.
#[derive(Clone, Default)]
pub struct PendingPushes {
    /// The first and last place in `pushes` of each mob that has any.
    pub(super) ends: crate::fast_hash::FxHashMap<u32, (u32, u32)>,
    /// Every push, with the place of the blow it follows and of the same mob's next push
    /// (`NONE` without one).
    pushes: Vec<(Vec3, u32, u32)>,
    /// The blows that pushes follow, with their damage.
    blows: Vec<(Damage, f32)>,
}
impl PendingPushes {
    const NONE: u32 = u32::MAX;
    /// `other`'s pushes after these, each mob's in their order.
    pub fn append(&mut self, other: PendingPushes) {
        for (&id, &(first, _)) in &other.ends {
            for (v, blow) in other.chain(first) {
                self.push_after_blow(id, v, blow);
            }
        }
    }
    /// Drop every queued push, keeping the allocations for the next tick's
    /// pushes (a `Default` here would free them per tick).
    pub fn clear(&mut self) {
        self.ends.clear();
        self.pushes.clear();
        self.blows.clear();
    }
    /// Whether every queued push has been consumed or retired with its target.
    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }
    /// The pushes from place `at` on, of the mob they are for.
    pub(super) fn chain(
        &self,
        mut at: u32,
    ) -> impl Iterator<Item = (Vec3, Option<(Damage, f32)>)> + '_ {
        std::iter::from_fn(move || {
            let &(v, blow, next) = self.pushes.get(at as usize)?;
            at = next;
            Some((v, self.blows.get(blow as usize).copied()))
        })
    }
    /// Push `m` along the chain from `first`, leaving out the throws whose blow
    /// `hurtServer` refuses: the mob takes no such blow (`Mob::foresee_blow`), or its hurt
    /// cooldown, from before or from a blow earlier in the chain, covers the damage.
    fn act_on(&self, m: &mut Mob, first: u32) {
        let mut covered = (m.invulnerable > 10).then_some(m.last_hurt);
        let mut shrugged_off = false;
        for (v, blow) in self.chain(first) {
            if let Some((source, amount)) = blow {
                match m.foresee_blow(&source, amount) {
                    MobBlow::Refused => continue,
                    // The first one makes a creaking sway, and that refuses the next.
                    MobBlow::ShruggedOff => {
                        if shrugged_off && m.species() == Species::Creaking {
                            continue;
                        }
                        shrugged_off = true;
                    }
                    MobBlow::Compared(amount) => {
                        if covered.is_some_and(|covered| amount <= covered) {
                            continue;
                        }
                        covered = Some(amount);
                    }
                }
            }
            apply_push(m, v);
        }
    }
    /// At a full-host boundary, expose queued velocities without walking
    /// every mob in the level. Retain pushes whose target isn't in this pass.
    pub fn apply_indexed(
        &mut self,
        mobs: &mut crate::join_seq::JoinList<Mob>,
        mut locate: impl FnMut(u32) -> Option<usize>,
        mut updated: impl FnMut(&Mob),
    ) {
        let mut ends = std::mem::take(&mut self.ends);
        ends.retain(|&id, &mut (first, _)| {
            let Some(i) = locate(id) else { return true };
            let mob = &mut mobs[i];
            self.act_on(mob, first);
            updated(mob);
            false
        });
        self.ends = ends;
    }
    /// Whether any queued push targets mob `id`.
    pub fn has_for(&self, id: u32) -> bool {
        self.ends.contains_key(&id)
    }
    pub fn push(&mut self, id: u32, v: Vec3) {
        self.push_after_blow(id, v, None);
    }
    fn push_after_blow(&mut self, id: u32, v: Vec3, blow: Option<(Damage, f32)>) {
        if self.ends.is_empty() {
            // Only applied pushes are left.
            self.pushes.clear();
            self.blows.clear();
        }
        let blow = blow.map_or(Self::NONE, |blow| {
            self.blows.push(blow);
            self.blows.len() as u32 - 1
        });
        let at = self.pushes.len() as u32;
        self.pushes.push((v, blow, Self::NONE));
        match self.ends.entry(id) {
            std::collections::hash_map::Entry::Occupied(mut ends) => {
                let (_, last) = ends.get_mut();
                self.pushes[*last as usize].2 = at;
                *last = at;
            }
            std::collections::hash_map::Entry::Vacant(ends) => {
                ends.insert((at, at));
            }
        }
    }
}

pub fn apply_mob_pushes(m: &mut Mob, pending: &mut PendingPushes) {
    if let Some((first, _)) = pending.ends.remove(&m.id) {
        pending.act_on(m, first);
    }
}

fn apply_push(m: &mut Mob, v: Vec3) {
    // Entity.push(x, y, z) sets needsSync.
    m.velocity = Vec3::new(m.velocity.x + v.x, m.velocity.y + v.y, m.velocity.z + v.z);
    m.needs_sync = true;
}
