#!/usr/bin/env python3
"""What projectiles hit besides mobs, on a dedicated server, against vanilla's.

Each case stands on its own spot of a flat world: a target without a wall behind it, and a projectile that flies at it.
The answer is whether the target is still there, and whether the projectile is.
"""
import time

try:
    from .console_parity import PLAYER, main as compare
except ImportError:
    from console_parity import PLAYER, main as compare

NAME = 'server-projectile-targets-parity'
# What stands at the spot, and the block it needs: on the block behind it for what hangs, on the fence for a knot.
TARGETS = {
    'painting': ('painting', '{{facing:2b,variant:"minecraft:kebab",block_pos:[I;{x},-58,{z}]}}', (0, 1, 'stone')),
    'item frame': ('item_frame', '{{Facing:2b,block_pos:[I;{x},-58,{z}]}}', (0, 1, 'stone')),
    'leash knot': ('leash_knot', '{{block_pos:[I;{x},-58,{z}]}}', (0, 0, 'oak_fence')),
    'boat': ('oak_boat', '{{NoGravity:1b}}', None),
    'minecart': ('minecart', '{{NoGravity:1b}}', None),
    'armor stand': ('armor_stand', '{{NoGravity:1b}}', None),
}
SHOTS = {
    'snowball': ('snowball', ',NoGravity:1b'),
    'arrow': ('arrow', ',NoGravity:1b'),
    'small fireball': ('small_fireball', ',acceleration_power:0d'),
    'fireball': ('fireball', ',acceleration_power:0d,ExplosionPower:0b'),
    'wither skull': ('wither_skull', ',acceleration_power:0d'),
    'shulker bullet': ('shulker_bullet', ',NoGravity:1b'),
    'firework rocket': ('firework_rocket', ',LifeTime:40,ShotAtAngle:1b'),
}
SETUP = {'painting, snowball: still there': False, 'item frame, snowball: still there': False,
         'boat, small fireball: still there': False, 'boat, snowball: still there': True,
         **{f'nothing, {shot}: the shot flies on': True for shot in SHOTS}}


def game_time(server):
    start = len(server.server.lines)
    server.run('time query gametime')
    return int(server.reply(start, r'The game time is (\d+) tick', 'the game time').group(1))


def script(server):
    found = {}
    server.run(f'gamemode spectator {PLAYER}', f'tp {PLAYER} 24 -40 24', 'forceload add 0 0 63 63',
               'gamerule minecraft:mob_griefing false', 'gamerule minecraft:entity_drops false')
    server.ticks(20)
    spots = [(target, shot, 4 + 8 * i, 6 + 8 * j) for i, shot in enumerate(SHOTS) for j, target in enumerate(TARGETS)]
    for target, _, x, z in spots:
        kind, nbt, block = TARGETS[target]
        if block:
            server.run(f'setblock {x + block[0]} -58 {z + block[1]} minecraft:{block[2]}')
        server.run(f'summon minecraft:{kind} {x + 0.5} -58 {z + 0.5} {nbt.format(x=x, z=z)}')
    server.ticks(10)
    near = 'if entity @e[type=minecraft:{kind},x={x},y=-60,z={z},dx=1,dy=5,dz={dz}]'
    for target, shot, x, z in spots:
        kind = TARGETS[target][0]
        if not server.passes(near.format(kind=kind, x=x, z=z, dz=1)):
            raise AssertionError(f'{server.server.log_path.name}: no {target} to shoot at')
    spots += [('nothing', shot, 4 + 8 * i, 6 + 8 * len(TARGETS)) for i, shot in enumerate(SHOTS)]
    # All shots fly for the same 11 ticks, however long the commands take.
    server.run('tick freeze')
    for _, shot, x, z in spots:
        kind, nbt = SHOTS[shot]
        server.run(f'summon minecraft:{kind} {x + 0.5} -57.7 {z - 3.5} {{Motion:[0d,0d,0.6d]{nbt}}}')
    end = game_time(server) + 11
    server.run('tick step 11')
    while game_time(server) < end:
        time.sleep(0.05)
    for target, shot, x, z in spots:
        if target in TARGETS:
            found[f'{target}, {shot}: still there'] = server.passes(
                near.format(kind=TARGETS[target][0], x=x, z=z, dz=1))
        found[f'{target}, {shot}: the shot flies on'] = server.passes(near.format(kind=SHOTS[shot][0], x=x, z=z - 4, dz=8))
    return found


def main():
    compare(NAME, script, SETUP, 'Whether seven kinds of projectile break, hit or pass a painting, an item frame, a '
                                 'leash knot, a boat, a minecart and an armor stand, on dedicated servers.')


if __name__ == '__main__':
    main()
