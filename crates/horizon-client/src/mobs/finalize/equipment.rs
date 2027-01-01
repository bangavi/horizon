//! Mob equipment slot helpers, drop chances, enchantments, and Halloween headwear.
use super::*;

/// `EquipmentSlot` names (the `drops::SLOTS` order).
pub const SLOT_NAMES: [&str; 8] = super::super::drops::SLOTS;
pub use horizon_items::equipment::{CHEST, FEET, HEAD, LEGS, MAINHAND, OFFHAND};
pub(super) const SADDLE: usize = horizon_items::equipment::SADDLE;
/// The `gear` slot of an `EquipmentSlot`.
pub fn gear_slot(slot: usize) -> usize {
    match slot {
        MAINHAND => gear::MAIN,
        OFFHAND => gear::OFF,
        FEET => gear::FEET,
        LEGS => gear::LEGS,
        CHEST => gear::CHEST,
        _ => gear::HEAD,
    }
}
pub fn item(m: &Mob, slot: usize) -> Option<Arc<str>> {
    match slot {
        MAINHAND..=HEAD | SADDLE => m.extra.slot_stack(slot).map(|s| s.item.clone()),
        _ => None,
    }
}
/// The whole stack a mob keeps in `slot` (damage, name, components, count,
/// enchantments and trim), when it kept more than the item id.
pub fn stored_stack(m: &Mob, slot: usize) -> Option<crate::items::ItemStack> {
    if slot > HEAD {
        return None;
    }
    let mut stack = m.extra.slot_stack(slot)?.clone();
    if stack.damage == 0 && stack.count <= 1 && stack.extra.is_none() {
        return None;
    }
    let index = gear_slot(slot);
    if let Some(g) = gear::gear(m) {
        if !g.slots[index].is_empty() {
            stack.data_mut().enchantments = g.slots[index].clone();
        }
        if g.trims[index].is_some() {
            stack.data_mut().trim = g.trims[index].clone();
        }
    }
    Some(stack)
}
/// What a mob has in `slot` as a stack: the one it kept, else one item with
/// its enchantments.
pub fn item_stack(m: &Mob, slot: usize) -> Option<crate::items::ItemStack> {
    stored_stack(m, slot).or_else(|| {
        let mut stack = crate::items::ItemStack::new(&item(m, slot)?, 1);
        stack.stack_id = m.extra.slot_stack(slot)?.stack_id;
        stack.set_crafting_enchantments(slot_enchantments(m, slot));
        if let Some(trim) = gear::gear(m).and_then(|g| g.trims[gear_slot(slot)].clone()) {
            stack.data_mut().trim = Some(trim);
        }
        Some(stack)
    })
}
/// The worn stacks `collectEquipmentChanges` compares, when the gear store
/// adds to them: a hand or armour slot whose enchantments or trim live only
/// there (`Mob.enchantSpawnedEquipment` on a plain item) reads as
/// [`item_stack`] gives it. None when no slot needs it: `equipment` is what
/// the mob wears.
pub fn worn_equipment(m: &Mob) -> Option<horizon_items::equipment::Equipment> {
    let g = gear::gear(m)?;
    let overlaid =
        |slot: usize| !g.slots[gear_slot(slot)].is_empty() || g.trims[gear_slot(slot)].is_some();
    if !(MAINHAND..=HEAD).any(overlaid) {
        return None;
    }
    let mut equipment = m.extra.equipment.clone();
    for slot in (MAINHAND..=HEAD).filter(|&slot| overlaid(slot)) {
        equipment.set(slot, item_stack(m, slot));
    }
    Some(equipment)
}
/// `LivingEntity.getItemBySlot` from the stacks a mob keeps: the hands and
/// armour from `item_stack` (`EquipmentSlot` ordinals match these slots), the
/// body and saddle from their own fields.
pub fn equipment_stack(
    m: &Mob,
    slot: horizon_core::equipment_slot::EquipmentSlot,
) -> Option<crate::items::ItemStack> {
    use horizon_core::equipment_slot::EquipmentSlot as S;
    match slot {
        S::Body | S::Saddle => m.item_by_slot(slot),
        _ => item_stack(m, slot as usize),
    }
}
/// `setItemSlot` with the whole `stack`: its enchantments, trim, damage, name
/// and count stay with the mob.
pub fn set_item_stack(m: &mut Mob, slot: usize, stack: crate::items::ItemStack) {
    set_item(m, slot, &stack.item);
    set_slot_enchantments(m, slot, stack.enchantments().to_vec());
    if slot <= HEAD {
        gear::set_trim(
            m,
            gear_slot(slot),
            stack.data().and_then(|d| d.trim.clone()),
        );
    }
    if slot <= HEAD {
        m.extra.set_slot_stack(slot, Some(stack));
    }
}
/// `ItemStack.setDamageValue` on what `m` has in `slot` (one of the hands or
/// the armour): its enchantments and trim stay.
pub fn set_slot_damage(m: &mut Mob, slot: usize, damage: u32) {
    let Some(id) = item(m, slot).filter(|_| slot <= HEAD) else {
        return;
    };
    let kept = m.extra.slot_stack(slot).cloned();
    let mut stack = kept
        .filter(|s| s.item == id)
        .unwrap_or_else(|| crate::items::ItemStack::new(&id, 1));
    stack.damage = damage;
    m.extra.set_slot_stack(slot, Some(stack));
}
/// `setItemSlot` with a fresh stack (enchantments cleared).
pub fn set_item(m: &mut Mob, slot: usize, id: &str) {
    match slot {
        MAINHAND..=HEAD => m.extra.set_slot_id(slot, Some(Arc::from(id))),
        SADDLE => {
            m.extra.set_saddled(true);
            return;
        }
        _ => return,
    }
    gear::set(m, gear_slot(slot), Vec::new());
}
/// The enchantments on what `m` has in `slot`.
pub fn slot_enchantments(m: &Mob, slot: usize) -> gear::Levels {
    gear::gear(m).map_or_else(Vec::new, |g| g.slots[gear_slot(slot)].clone())
}
/// Replace the enchantments of what `m` has in `slot` (after `set_item`).
pub fn set_slot_enchantments(m: &mut Mob, slot: usize, levels: gear::Levels) {
    gear::set(m, gear_slot(slot), levels);
}
/// `EquipmentUser.equip` for one rolled stack: `EquipmentSlot.limit` keeps one
/// of it outside the hands, `setItemSlot` puts the whole stack in `slot`, then
/// the slot's drop chance is stored when the table names one. Otherwise the
/// slot keeps the chance it had: only a player's or a dispenser's equipping
/// guarantees the drop.
pub fn equip_stack(
    m: &mut Mob,
    slot: usize,
    mut stack: crate::items::ItemStack,
    drop_chance: Option<f32>,
) {
    use super::super::drops;
    let name = SLOT_NAMES[slot];
    let kept = if m.extra.drop_chances.is_some() || m.extra.slot_stack(slot).is_some() {
        drops::drop_chance(m, name)
    } else {
        drops::DEFAULT_DROP_CHANCE
    };
    if slot >= FEET {
        stack.count = stack.count.min(1);
    }
    m.set_equipment_stack(slot, Some(stack));
    if drop_chance.is_some() || drops::drop_chance(m, name) != kept {
        set_drop_chance(m, slot, drop_chance.unwrap_or(kept));
    }
}
/// `Mob.setDropChance`. The first chance a mob stores keeps what `drops::drop_chance` answered
/// for the items it already wears (a saddle or body armour put on by `Equippable`, a captain's
/// banner), so storing one slot's chance never turns another slot's guaranteed drop into the
/// default.
pub fn set_drop_chance(m: &mut Mob, slot: usize, chance: f32) {
    if m.extra.drop_chances.is_none() {
        let mut seeded = [super::super::drops::DEFAULT_DROP_CHANCE; 8];
        for (i, name) in super::super::drops::SLOTS.iter().enumerate() {
            if m.extra.slot_stack(i).is_some() {
                seeded[i] = super::super::drops::drop_chance(m, name);
            }
        }
        m.extra.drop_chances = Some(Box::new(seeded));
    }
    if let Some(c) = m.extra.drop_chances.as_mut() {
        c[slot] = chance;
    }
}
/// `Mob.setGuaranteedDrop` after a player's `Equippable.equipOnTarget` (a saddle, harness or
/// body armour), `AbstractHorse.equipBodyArmor` (`setItemSlotAndDropWhenKilled`) or
/// `Mob.createEquipmentSlotContainer` (a mount's menu). The chance is stored, so the save has
/// it in `drop_chances` for vanilla to read.
pub fn guarantee_equipped_drop(m: &mut Mob, slot: usize) {
    set_drop_chance(m, slot, 2.0);
}
/// The drop chance stored for a slot (`DropChances.byEquipment`).
pub fn stored_drop_chance(m: &Mob, slot: usize) -> f32 {
    m.extra
        .drop_chances
        .as_ref()
        .map_or(super::super::drops::DEFAULT_DROP_CHANCE, |c| c[slot])
}

/// `SpecialDates.isHalloween`: October 31.
pub fn halloween_date(month: u32, day: u32) -> bool {
    (month, day) == (10, 31)
}

/// `SpecialDates.isHalloween` from the local calendar.
pub fn is_halloween() -> bool {
    use chrono::Datelike;
    let today = chrono::Local::now();
    halloween_date(today.month(), today.day())
}

/// `Zombie` / `AbstractSkeleton` halloween pumpkin: 25% of empty heads, 10%
/// of those a jack o'lantern, drop chance 0.
pub fn halloween_head(m: &mut Mob, random: &mut impl RandomSource, halloween: bool) {
    if !(zombie(m.species()) || skeleton(m.species())) {
        return;
    }
    if m.extra.head_id().is_none() && halloween && random.next_float() < 0.25 {
        let head = if random.next_float() < 0.1 {
            "minecraft:jack_o_lantern"
        } else {
            "minecraft:carved_pumpkin"
        };
        set_item(m, HEAD, head);
        set_drop_chance(m, HEAD, 0.0);
    }
}
