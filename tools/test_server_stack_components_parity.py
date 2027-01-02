#!/usr/bin/env python3
"""What servers do with the components a stack itself carries, on a dedicated server, against vanilla's.

- animal armour wears by its own `equippable`, `max_damage`, `unbreakable` and `damage_resistant`
  (`LivingEntity.doHurtEquipment`, `Wolf.actuallyHurt`);
- a spawner's equipment keeps the components and enchantments its loot table rolled (`EquipmentUser.equip`).
"""
try:
    from .console_parity import PLAYER, main as compare
except ImportError:
    from console_parity import PLAYER, main as compare

NAME = 'server-stack-components-parity'
# Only an item that has the `damage` component wears (`ItemStack.isDamageableItem`).
TEN = '"minecraft:max_damage":10,"minecraft:damage":0'
WORN = f'{TEN},"minecraft:equippable":{{slot:"body"}}'
# The animal, what it wears with which components, the blow and its type.
ARMOUR = {
    'horse armour as it is': ('horse', 'leather_horse_armor', TEN, 8, 'mob_attack'),
    'horse armour that wears': ('horse', 'leather_horse_armor', WORN, 8, 'mob_attack'),
    'fireproof horse armour': ('horse', 'leather_horse_armor', f'{WORN},'
                               '"minecraft:damage_resistant":{types:"#minecraft:is_fire"}', 8, 'in_fire'),
    'a stone on a wolf': ('wolf', 'stone', f'"minecraft:max_stack_size":1,{WORN}', 4, 'mob_attack'),
    'wolf armour': ('wolf', 'wolf_armor', '', 3, 'mob_attack'),
    'wolf armour for five hits': ('wolf', 'wolf_armor', '"minecraft:max_damage":5', 3, 'mob_attack'),
    'wolf armour for two hits': ('wolf', 'wolf_armor', '"minecraft:max_damage":2', 3, 'mob_attack'),
    'unbreakable wolf armour': ('wolf', 'wolf_armor', '"minecraft:unbreakable":{}', 3, 'mob_attack'),
}
SETUP = {'horse armour that wears: damage': 2, 'fireproof horse armour: damage': 0, 'a stone on a wolf: damage': 1,
         'wolf armour for five hits: damage': 3, 'wolf armour for two hits: worn': False,
         'unbreakable wolf armour: damage': 0, 'spawner: trimmed armour': True, 'spawner: enchanted armour': True}


def wear(server, found):
    for i, (name, (kind, item, components, amount, source)) in enumerate(ARMOUR.items()):
        tag = f'@e[tag=worn{i},limit=1]'
        server.run(f'summon minecraft:{kind} {2 + 3 * i}.5 -60 4.5 {{NoAI:1b,Tags:["worn{i}"],equipment:{{body:{{'
                   f'id:"minecraft:{item}",count:1,components:{{{components}}}}}}}}}')
        server.ticks(2)
        server.run(f'damage {tag} {amount} minecraft:{source}')
        # At once: it shows for ten ticks.
        found[f'{name}: the animal is hurt'] = server.passes(f'unless entity @e[tag=worn{i},nbt={{HurtTime:0s}}]')
        server.ticks(2)
        found[f'{name}: worn'] = server.passes(f'if items entity {tag} armor.body *')
        found[f'{name}: damage'] = next((n for n in range(10) if server.passes(
            f'if items entity {tag} armor.body *[minecraft:damage={n}]')), None)


def spawn(server, found):
    server.run('setblock 10 -60 18 minecraft:spawner{Delay:0s,MinSpawnDelay:10s,MaxSpawnDelay:10s,SpawnCount:4s,'
               'MaxNearbyEntities:16s,SpawnRange:4s,RequiredPlayerRange:16s,SpawnData:{entity:{id:"minecraft:zombie",'
               'NoAI:1b,PersistenceRequired:1b},custom_spawn_rules:{},equipment:{'
               'loot_table:"minecraft:equipment/trial_chamber",slot_drop_chances:0f}}}')
    zombies = 'entity @e[type=minecraft:zombie]'
    for _ in range(60):
        start = len(server.server.lines)
        server.run('execute if entity @e[type=minecraft:zombie]')
        if int(server.reply(start, r'Test (?:passed\D*(\d+)|failed)', 'the zombies').group(1) or 0) >= 12:
            break
        server.ticks(10)
    else:
        raise AssertionError(f'{server.server.log_path.name}: the spawner made fewer than 12 zombies')
    server.run('setblock 10 -60 18 minecraft:air')
    for slot in ('armor.head', 'armor.chest'):
        found[f'spawner: bare trim on {slot}'] = server.passes(f'if items {zombies} {slot} *[!minecraft:trim]')
    found['spawner: trimmed armour'] = server.passes(f'if items {zombies} armor.* *[minecraft:trim]')
    found['spawner: enchanted armour'] = server.passes(
        f'if items {zombies} armor.* *[minecraft:enchantments~[{{levels:4}}]]')


def script(server):
    found = {}
    server.run('difficulty normal', f'gamemode survival {PLAYER}', f'effect give {PLAYER} minecraft:resistance infinite 4 true',
               f'tp {PLAYER} 10.5 -60 28.5', 'forceload add 0 0 31 31')
    server.ticks(5)
    wear(server, found)
    spawn(server, found)
    return found


def main():
    compare(NAME, script, SETUP, 'How animal armour wears by its own components and what a spawner with an equipment '
                                 'table puts on its mobs, on dedicated servers.')


if __name__ == '__main__':
    main()
