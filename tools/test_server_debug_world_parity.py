#!/usr/bin/env python3
"""A new Debug Mode world on a dedicated server, against vanilla's: its settings (`MinecraftServer.setupDebugLevel`), the
block and entity grids (`DebugLevelSource`), that it starts frozen, and that its blocks can be changed and then tick.
"""
import time

try:
    from .console_parity import PLAYER, main as compare
except ImportError:
    from console_parity import PLAYER, main as compare

NAME = 'server-debug-world-parity'
RULES = ('advance_weather', 'advance_time', 'spawn_wandering_traders', 'tnt_explodes')
BLOCKS = {1: 'air', 3: 'stone', 5: 'granite', 7: 'polished_granite', 9: 'diorite'}
# The entity grid's side, and the cells of the block grid around its last column and its last row.
ENTITIES = 13
EDGE = range(176, 204)
SETUP = {'row 176': True, 'row 203': False, 'column 176': True, 'column 203': False, 'ticking': 'frozen',
         'block 3': True, 'block 4': False, 'barrier': True, 'a stone placed': True, 'sand in the air, frozen': True,
         'ticking after unfreeze': 'running', 'sand in the air, later': False}


def until_loaded(server, *places):
    """The game clock stands still, so this waits by the wall clock."""
    deadline = time.time() + 120
    while not all(server.passes(f'if loaded {x} 70 {z}') for x, z in places):
        if time.time() > deadline:
            raise AssertionError(f'{server.server.log_path.name}: {places} did not load')
        time.sleep(0.2)


def ask(server, command, pattern):
    start = len(server.server.lines)
    server.run(command)
    return server.reply(start, pattern, command).group(1)


def script(server):
    found = {'ticking': ask(server, 'tick query', r'The game is (\w+)'),
             'difficulty': ask(server, 'difficulty', r'The difficulty is (\w+)'),
             'time': ask(server, 'time query time', r'is at (\d+) tick'),
             'game mode': server.data(PLAYER, 'playerGameType'),
             'the player at the spawn': server.passes(f'positioned 0 80 0 if entity @a[name={PLAYER},distance=..16]')}
    for rule in RULES:
        found[f'rule {rule}'] = ask(server, f'gamerule minecraft:{rule}', r'is currently set to:? (\w+)')
    server.run('forceload add -112 -112 -1 -1', 'forceload add 0 0 15 15', 'forceload add 0 352 7 407',
               'forceload add 352 0 407 7')
    until_loaded(server, (-112, -112), (-1, -1), (-56, -56), (3, 3), (1, 352), (1, 407), (352, 1), (407, 1))
    for z, block in BLOCKS.items():
        found[f'block {z}'] = server.passes(f'if block 1 70 {z} minecraft:{block}')
    found['block 4'] = server.passes('unless block 1 70 4 minecraft:air')
    found['barrier'] = server.passes('if block 1 60 1 minecraft:barrier')
    for cell in EDGE:
        found[f'row {cell}'] = server.passes(f'unless block 1 70 {2 * cell + 1} minecraft:air')
        found[f'column {cell}'] = server.passes(f'unless block {2 * cell + 1} 70 1 minecraft:air')
    for x in range(1, ENTITIES + 1):
        for z in range(1, ENTITIES + 1):
            for y, age in ((70, 'entity'), (76, 'baby')):
                one = f'@e[x={-8 * x},y={y},z={-8 * z},distance=..0.5,limit=1]'
                there = server.passes(f'if entity {one}')
                found[f'{age} {x} {z}'] = there and server.data(one, 'CustomName')
    server.run('setblock 4 75 4 minecraft:stone', 'setblock 6 75 6 minecraft:sand')
    time.sleep(1)
    found['a stone placed'] = server.passes('if block 4 75 4 minecraft:stone')
    found['sand in the air, frozen'] = server.passes('if block 6 75 6 minecraft:sand')
    server.run('tick unfreeze')
    found['ticking after unfreeze'] = ask(server, 'tick query', r'The game is (\w+)')
    server.ticks(20)
    found['sand in the air, later'] = server.passes('if block 6 75 6 minecraft:sand')
    return found


def main():
    compare(NAME, script, SETUP, 'The settings, the block and entity grids and the ticking of a new Debug Mode world on '
                                 'dedicated servers that each make their own.',
            {'level-type': 'minecraft\\:debug_all_block_states'})


if __name__ == '__main__':
    main()
