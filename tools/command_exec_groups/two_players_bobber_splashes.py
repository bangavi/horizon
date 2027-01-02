"""`two players bobber splashes`: a fishing bobber splashes as it enters water, and fish come through every kind of water."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _two_players import leave_arena, tick  # noqa: E402

GROUP = 'two players bobber splashes'

# (name, block of the pool's surface, height of the cast above it, ticks to fish). They end at the first bite: the plunge
# after it follows the game time (`syncronizedRandom`), which differs from run to run.
POOLS = [
    ('water', 'water', 1, 176),
    ('bubble column', 'bubble_column', 1, 189),
    ('water from high up', 'water', 9, 20),
    ('seagrass', 'seagrass', 1, 221),
    ('waterlogged slabs', 'oak_slab[type=bottom,waterlogged=true]', 1, 215),
    ('flowing water', 'water[level=2]', 1, 300),
]


def cases(cmd, setup):
    """`Entity.doWaterSplashEffect` draws the pitch and the particles from the bobber's own random, so that the splash of
    the fish that bites later shows every draw before it. `FishingHook.catchingFish` draws for a fish's splashes
    over any water (`FluidState.is(Fluids.WATER)`). Player casts and Second listens."""
    x0, x1, z0, z1, y = -6, 22, 0, 26, 209
    clear = [f'/fill {x0} {y - 1} {z0 - 6} {x1} {y + 12} {z1} air strict']

    def heard(label, sound='splash'):
        return {'op': 'second_sounds', 'label': label, 'filter': sound, 'detail': True}

    ops = [{'op': 'second_join'}, *setup('/gamerule random_tick_speed 0', '/gamemode survival @a', '/weather clear')]
    for number, (name, surface, height, ticks) in enumerate(POOLS):
        seed = 33200 + number
        ops += [*setup(*clear, f'/fill {x0} {y - 1} {z0 - 6} {x1} {y - 1} {z1} dirt strict',
                       f'/fill {x0} {y} {z0 - 6} {x1} {y} {z1} stone strict',
                       f'/fill {x0 + 1} {y} {z0} {x1 - 1} {y} {z1 - 1} {surface} strict',
                       f'/setblock 8 {y + height - 1} -2 stone strict', f'/tp Player 8.5 {y + height} -1.5 0 10',
                       f'/tp Second 11.5 {y + 1} -1.5 0 0',
                       '/item replace entity Player weapon.mainhand with fishing_rod[enchantments={lure:3}]'),
                tick(25), heard('(only empties the queue)', '(none)'),
                {'op': 'sync_randoms', 'uniquifier': seed, 'entity_id': 10_000 * seed, 'level_seed': seed, 'player_seed': seed},
                {'op': 'use_item', 'sequence': 2 * number + 1, 'yaw': 0.0, 'pitch': 10.0}]
        for start in range(0, ticks, 20):
            ops += [tick(min(20, ticks - start)), heard(f'{name} {start}')]
        ops += [{'op': 'use_item', 'sequence': 2 * number + 2, 'yaw': 0.0, 'pitch': 10.0}, tick(1)]
    return ops + setup(*clear, '/gamerule random_tick_speed 3') + leave_arena(setup)
