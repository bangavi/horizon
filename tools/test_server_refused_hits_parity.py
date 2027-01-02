#!/usr/bin/env python3
"""What a hit that was refused still does, on a dedicated server, against vanilla's.

A vanilla dedicated server and Horizon's each serve a copy of one flat world with one player on it, and both consoles
run the same commands:

- a mob a player has hit drops experience when it dies, unless the hit was refused: an arrow an enderman dodged
  (`Enderman.hurtServer`), a weaker blow right after a stronger one (`LivingEntity.hurtServer`);
- a zoglin throws the pig its blow hurt, and not one that no blow of it can hurt (`HoglinBase.hurtAndThrowTarget`);
- a bee's sting is the cause of a player's death (`Bee.doHurtTarget`).
"""
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import time

try:
    from . import fast_bins, lab, test_rust_parity as base, test_server_knockback_parity as players
    from .paired_captures import Captures, stop_server
    from .test_dedicated_server_parity import Server, wait_ticks
    from .test_locator_bar_parity import generate_world
except ImportError:
    import fast_bins
    import lab
    import test_rust_parity as base
    import test_server_knockback_parity as players
    from paired_captures import Captures, stop_server
    from test_dedicated_server_parity import Server, wait_ticks
    from test_locator_bar_parity import generate_world

NAME = 'server-refused-hits-parity'
PLAYER = 'Alice'
AT = '8 -60 8'
# What has to come out on vanilla for the script to have tested anything.
SETUP = {'experience: enderman hit by a sword': True, 'experience: enderman that dodged an arrow': False,
         'experience: zombie hit by a sword': True, 'experience: zombie hit right after a stronger blow': False,
         'thrown: pig': True, 'thrown: pig that a stronger blow protects': False}


def passes(server, condition):
    """Whether the console's `execute` finds `condition` true."""
    start = len(server.lines)
    server.console(f'execute {condition}')
    deadline = time.time() + 60
    while time.time() < deadline:
        for line in server.lines[start:]:
            if match := re.search(r'Test (passed|failed)', line):
                return match.group(1) == 'passed'
        if server.eof:
            break
        time.sleep(0.02)
    raise AssertionError(f'{server.log_path.name}: no answer to {condition!r}: {server.lines[start:][-5:]}')


def until(server, what, done, ticks=600):
    for _ in range(ticks // 5):
        if done():
            return
        wait_ticks(server, 5)
    raise AssertionError(f'{server.log_path.name}: {what} did not happen in {ticks} ticks')


def shot(server):
    """The player's arrow flies at the enderman, which teleports away from it."""
    server.console('summon minecraft:arrow 8 -58.5 5 {NoGravity:1b}')
    server.console(f'data modify entity @e[type=minecraft:arrow,limit=1] Owner set from entity {PLAYER} UUID')
    server.console('data merge entity @e[type=minecraft:arrow,limit=1] {Motion:[0d,0d,1.5d]}')
    here = 'if entity @e[type=minecraft:enderman,x=8,y=-60,z=8,distance=..0.5]'
    until(server, 'the dodge', lambda: not passes(server, here), ticks=60)


def experience(server, mob, *hits):
    """Whether `mob` leaves experience when it dies after `hits`: `/damage` arguments, or what else to do."""
    server.console(f'summon minecraft:{mob} {AT} {{NoAI:1b,Tags:["hit"]}}')
    wait_ticks(server, 2)
    for hit in hits:
        hit(server) if callable(hit) else server.console(f'damage @e[tag=hit,limit=1] {hit}')
    wait_ticks(server, 2)
    server.console('kill @e[tag=hit]')
    wait_ticks(server, 30)
    found = passes(server, 'if entity @e[type=minecraft:experience_orb]')
    server.console('kill @e[type=!minecraft:player]')
    wait_ticks(server, 2)
    return found


def thrown(server):
    """Whether a zoglin throws a pig that cannot walk, for a plain pig and, 48 blocks away, for a protected one: a
    command block hurts that one more than the zoglin can, every tick, so that each blow falls into its immunity."""
    pigs = {'pig': (8, 'plain'), 'pig that a stronger blow protects': (-40, 'protected')}
    blocks = ['damage @e[tag=protected,limit=1] 30 minecraft:generic',
              'effect give @e[type=minecraft:pig] minecraft:instant_health 1 20 true',
              'execute as @e[type=minecraft:pig] at @s if block ~ ~-0.3 ~ minecraft:air run tag @s add thrown']
    for x, tag in pigs.values():
        server.console(f'summon minecraft:pig {x} -60 8 {{Tags:["{tag}"],PersistenceRequired:1b,Health:1000f,attributes:['
                       '{id:"minecraft:max_health",base:1000d},{id:"minecraft:movement_speed",base:0d}]}')
    wait_ticks(server, 10)
    for i, command in enumerate(blocks):
        server.console(f'setblock {i} -60 0 minecraft:repeating_command_block{{auto:1b,Command:\'{command}\'}}')
    wait_ticks(server, 10)
    for x, _ in pigs.values():
        server.console(f'summon minecraft:zoglin {x} -60 10 {{PersistenceRequired:1b}}')
    wait_ticks(server, 200)
    found = {f'thrown: {name}': passes(server, f'if entity @e[tag={tag},tag=thrown]') for name, (_, tag) in pigs.items()}
    for i in range(len(blocks)):
        server.console(f'setblock {i} -60 0 minecraft:air')
    server.console('kill @e[type=!minecraft:player]')
    wait_ticks(server, 5)
    return found


def run_side(label, server_command, client_command, build, world, captures=None):
    captures = captures or Captures()
    directory = build / label
    port = players.server_dir(directory, world)
    found = {}
    server = Server(server_command, directory, label)
    try:
        captures.track(server.process, f'{label} server', server.log_path)
        server.wait_for(r'Done \(')
        with players.script_client(label, client_command, port, build / f'{label}.txt', captures, 60) as (client, _):
            client.stdin.write(f'join {PLAYER}\n')
            client.stdin.flush()
            server.wait_for(rf'{PLAYER} joined the game', timeout=120)
            wait_ticks(server, 20)
            for command in ('difficulty normal', 'gamerule minecraft:command_block_output false', 'forceload add -48 0 15 15',
                            'time set midnight', f'gamemode creative {PLAYER}',
                            f'tp {PLAYER} 8.5 -60 14.5'):
                server.console(command)
            sword = f'2 minecraft:player_attack by {PLAYER}'
            found['experience: enderman hit by a sword'] = experience(server, 'enderman', sword)
            found['experience: enderman that dodged an arrow'] = experience(server, 'enderman', shot)
            found['experience: zombie hit by a sword'] = experience(server, 'zombie', sword)
            found['experience: zombie hit right after a stronger blow'] = experience(
                server, 'zombie', '5 minecraft:generic', sword)
            found.update(thrown(server))
            for command in (f'attribute {PLAYER} minecraft:max_health base set 1', f'gamemode survival {PLAYER}',
                            'summon minecraft:bee 8 -59 12'):
                server.console(command)
            wait_ticks(server, 10)
            start = len(server.lines)
            server.console(f'damage @e[type=minecraft:bee,limit=1] 1 minecraft:player_attack by {PLAYER}')

            def message():
                return next((m.group(0) for line in server.lines[start:]
                             if (m := re.search(rf'{PLAYER} (was|died|got).*', line))), None)
            until(server, 'the sting', message)
            found['killed by a bee'] = message().strip()
    finally:
        stop_server(server, captures)
    return found


def main():
    lock, jars, libraries = base.verify_artifacts()
    build = lab.LOCAL / NAME
    build.mkdir(parents=True, exist_ok=True)
    classes = build / 'classes'
    shutil.rmtree(classes, ignore_errors=True)
    classes.mkdir()
    dependencies = os.pathsep.join(map(str, [jars['server'], *libraries]))
    java = lab.ROOT / 'mods/horizon/src/test/java'
    subprocess.run(['javac', '--release', str(lock['minecraft']['java_major']), '-proc:none', '-nowarn', '-sourcepath',
                    java, '-cp', dependencies, '-d', classes, java / 'dev/horizonlab/parity/KnockbackClient.java'],
                   cwd=lab.ROOT, check=True, capture_output=True)
    subprocess.run(fast_bins.command('horizon-client'), cwd=lab.ROOT, check=True, capture_output=True)
    metadata = json.loads(subprocess.check_output(['cargo', 'metadata', '--no-deps', '--format-version', '1'],
                                                  cwd=lab.ROOT, text=True))
    binary = Path(metadata['target_directory']) / 'fast' / ('horizon-client.exe' if os.name == 'nt' else 'horizon-client')
    vanilla_server = ['java', '-Xmx2g', '-Duser.timezone=UTC', '-cp', dependencies, 'net.minecraft.server.Main', 'nogui']
    horizon_server = [binary, '--resources', lab.RESOURCES, '--dedicated', '--nogui']
    client = ['java', '-Xmx1g', '-cp', str(classes) + os.pathsep + dependencies, 'dev.horizonlab.parity.KnockbackClient']
    world = generate_world(vanilla_server, build, share=True)
    vanilla, horizon = players.run_pair(run_side, vanilla_server, horizon_server, client, build, world)
    (build / 'vanilla.json').write_text(json.dumps(vanilla, indent=1))
    (build / 'horizon.json').write_text(json.dumps(horizon, indent=1))
    wrong = {key: vanilla[key] for key, value in SETUP.items() if vanilla[key] != value}
    if wrong:
        raise AssertionError(f'the script does not do on vanilla what it is meant to: {wrong}')
    differ = [f'{key}: vanilla {vanilla[key]!r}, horizon {horizon.get(key)!r}'
              for key in vanilla if vanilla[key] != horizon.get(key)]
    if differ:
        raise AssertionError(f'{len(differ)} of {len(vanilla)} differ:\n' + '\n'.join(differ))
    lab.write_json(build / 'report.json', dict(
        schema=1, minecraft=lock['minecraft']['version'], platform=platform.platform(), cases=len(vanilla),
        scope='Kill credit after hits that a mob took and refused, whom a zoglin throws, and the message of a death '
              'by a bee, on dedicated servers.'))
    print(f'server refused hits: {len(vanilla)} answers identical')


if __name__ == '__main__':
    try:
        main()
    except AssertionError as error:
        sys.exit(f'{NAME}: {error}')
