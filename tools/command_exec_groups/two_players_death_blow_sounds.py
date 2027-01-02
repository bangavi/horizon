"""`two players death blow sounds`: what a mob sounds like as a totem saves it from a blow, and a silent one hurt by thorns."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _two_players import arena, leave_arena, mob_uuid, saved, summon, tick  # noqa: E402

GROUP = 'two players death blow sounds'

SILENT = ',Silent:1b'
TOTEM = ',equipment:{mainhand:{id:"minecraft:totem_of_undying"}}'
OFF_HAND = TOTEM.replace('mainhand', 'offhand')
# (kind, summon NBT, damage, damage type and attacker)
BLOWS = [
    *(('witch', nbt, 1000, 'generic') for nbt in ('', TOTEM, OFF_HAND, SILENT, TOTEM + SILENT)),
    # `bypasses_invulnerability`: no totem helps.
    ('witch', TOTEM, 1000, 'generic_kill'),
    ('witch', TOTEM, 1, 'generic'),
    *(('witch', nbt, damage, 'thorns') for damage in (1, 1000) for nbt in ('', TOTEM, SILENT)),
    *(('ender_dragon', nbt, 5, 'thorns by Player') for nbt in ('', SILENT)),
]


def cases(cmd, setup):
    """`LivingEntity.hurtServer`: a blow `checkTotemDeathProtection` takes plays neither the death nor the hurt sound,
    and `playSecondaryHurtSound`'s thorns sound comes from no silent mob. Second listens."""
    ops = [{'op': 'second_join'}]
    for seed, (kind, nbt, damage, source) in enumerate(BLOWS, 33000):
        ops += arena(setup, seed)
        ops += [summon(cmd, kind, seed, '7.5 210 8.5', ',NoAI:1b' + nbt), tick(1),
                {'op': 'second_sounds', 'label': f'{seed} start', 'filter': '(none, only empties the queue)'},
                cmd(f'/damage {mob_uuid(seed)} {damage} minecraft:{source}'), tick(1),
                {'op': 'second_sounds', 'label': f'{seed} {kind}{nbt} {damage} {source}'}, saved(cmd, seed, 'Health')]
    return ops + leave_arena(setup)
