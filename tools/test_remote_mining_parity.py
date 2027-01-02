#!/usr/bin/env python3
"""Compare block breaking on a server, packet by packet, with the real MultiPlayerGameMode."""
import json
import random
import subprocess
import sys

try:
    from . import lab, oracle_harness as harness
except ImportError:
    import lab, oracle_harness as harness
sys.path.insert(0, str(lab.ROOT))
from tests import test_remote_mining as fixture

NAME = 'remote-mining-parity'
ORACLE = 'VanillaRemoteMiningOracle'
# Blocks any tool harvests, with their hardness.
BLOCKS = {'torch': 0.0, 'dirt': 0.5, 'white_wool': 0.8, 'oak_planks': 2.0}
OUTSIDE = 20  # past the world border, which ends 8 blocks from the origin

# Reads one case per line, `creative allowed restricted hardness speed` and then its steps, and prints what each did.
RUN = r'''
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut out = String::new();
    for (n, line) in std::fs::read_to_string(&args[1]).unwrap().lines().enumerate() {
        let mut steps = line.split(',');
        let head: Vec<f32> = steps.next().unwrap().split(' ').map(|v| v.parse().unwrap()).collect();
        let mut game = Game::new(head[3], head[4], head[0] == 1.0);
        game.res.tool_allows_creative = head[1] == 1.0;
        game.restricted = head[2] == 1.0;
        game.border = Border { half: 8.0 };
        out += &format!("== {n}\n");
        for step in steps {
            let words: Vec<&str> = step.split(' ').collect();
            let number = |i: usize| words[i].parse::<i32>().unwrap();
            let mut answer = None;
            match words[0] {
                "mode" => game.creative = number(1) == 1,
                "fill" => {
                    game.world.broken.clear();
                    game.world.lit.clear();
                }
                "release" => {
                    game.stop_remote_mining();
                }
                click => {
                    game.hit = Hit { pos: [number(1), 64, 0], face: number(2) as u8 };
                    // Minecraft.startAttack and continueAttack leave air alone.
                    if !game.world.broken.contains(&game.hit.pos) {
                        let done = game.remote_mining(click == "press");
                        // remote_continue_attack asks remote_break_restricted itself and then swings no arm.
                        answer = Some(done && !game.restricted);
                    }
                }
            }
            out += &format!("{step}: {}", answer.map_or("-".to_owned(), |a| a.to_string()));
            for p in game.packets.drain(..) {
                out += &format!(" | {} {:?} {} {}", p.action, p.pos, p.direction, p.sequence);
            }
            for (pos, stage) in game.break_progress.drain(..) {
                out += &format!(" | stage {pos:?} {stage}");
            }
            let mut broken: Vec<i32> = game.world.broken.iter().map(|p| p[0]).collect();
            broken.sort();
            let remote = game.remote.as_ref().unwrap();
            out += &format!(" | broken {broken:?} delay {} {}\n", remote.destroy_delay, remote.is_destroying);
        }
    }
    std::fs::write(&args[2], out).unwrap();
}
'''


def script(rng):
    """One player's clicks: mostly holding the button on the block under the crosshair."""
    at, face, steps = 0, 1, []
    for _ in range(rng.randrange(4, 40)):
        roll = rng.random()
        if roll < 0.12:
            at = rng.choice([0, 1, 2, 3, 4, OUTSIDE])
        elif roll < 0.18:
            face = rng.randrange(6)
        kind = rng.choices(['hold', 'press', 'release', 'fill', 'mode'], [70, 14, 8, 5, 3])[0]
        steps.append({'hold': f'hold {at} {face}', 'press': f'press {at} {face}', 'mode': f'mode {rng.randrange(2)}'}
                     .get(kind, kind))
    return steps


def corpus():
    rng = random.Random(0x4D494E45)
    held = ['press 0 1', *['hold 0 1'] * 13, 'release']
    for block in BLOCKS:
        for creative in (0, 1):
            for allowed in (0, 1):
                for speed in (1.0, 2.0, 15.0, 30.0):
                    yield block, creative, allowed, 0, speed, held
        # Adventure, with a tool that may break nothing.
        yield block, 0, 1, 1, 15.0, held
    for _ in range(4000):
        yield (rng.choice(list(BLOCKS)), rng.randrange(2), rng.randrange(2), 0,
               rng.choice([1.0, 2.0, 4.0, 8.0, 15.0, 30.0]), script(rng))


def main():
    lock, jars, _ = harness.base.verify_artifacts()
    libraries = harness.baking.client_libraries()
    build = lab.LOCAL / NAME
    build.mkdir(parents=True, exist_ok=True)
    cases = list(corpus())
    (build / 'vanilla.jsonl').write_text(''.join(json.dumps(dict(
        block=block, creative=creative, allowed=allowed, restricted=restricted, speed=speed, steps=steps)) + '\n'
        for block, creative, allowed, restricted, speed, steps in cases), encoding='utf-8')
    (build / 'rust-input.txt').write_text(''.join(
        ','.join([f'{creative} {allowed} {restricted} {BLOCKS[block]} {speed}', *steps]) + '\n'
        for block, creative, allowed, restricted, speed, steps in cases), encoding='utf-8')
    classes, dependencies, _ = harness.compile_oracle(build, ORACLE, jars, libraries, lock['minecraft']['java_major'])
    harness.java_run(build, classes, dependencies, ORACLE, [build / 'vanilla.jsonl', build / 'client.txt'], 'client')
    probe = fixture.compile_with(RUN, build)
    subprocess.run([probe, build / 'rust-input.txt', build / 'rust.txt'], check=True)
    lines = sum(1 + len(case[-1]) for case in cases)
    try:
        harness.compare(build / 'client.txt', build / 'rust.txt', lines)
    except AssertionError as error:
        raise AssertionError(str(error) + harness.explain(build, str(error))) from None
    lab.write_json(build / 'report.json', dict(
        schema=1, minecraft=lock['minecraft']['version'], units=len(cases), matched_output_lines=lines,
        scope='MultiPlayerGameMode.startDestroyBlock, continueDestroyBlock and stopDestroyBlock over random click '
              'scripts in survival, creative and adventure, with tools that may and may not break blocks in creative: '
              'the answer, the action packets with their sequence, the crack stages, the predicted breaks and the '
              'delay. The level, player and connection are stand-ins on both sides; our half compiles '
              'crates/horizon-client/src/game/network/remote/mining.rs itself.'))
    print(f'{len(cases):,} remote mining cases match the pinned client ({lines:,} output lines)', flush=True)


if __name__ == '__main__':
    main()
