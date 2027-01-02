"""`two players stack components`: uses that read the components of the stack itself, not its item's defaults."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _two_players import arena, click, leave_arena, player_uuid, saved, summon, tick, uuid_tag  # noqa: E402

GROUP = 'two players stack components'
RECIPES = {
    'stack_components:sixteen': {
        'type': 'minecraft:smelting', 'category': 'misc', 'cookingtime': 200, 'experience': 0.0,
        'ingredient': 'minecraft:nether_star',
        'result': {'id': 'minecraft:stick', 'components': {'minecraft:max_stack_size': 16}}},
}

TAME = f',NoAI:1b,Tame:1b,Owner:{uuid_tag(player_uuid("Player"))}'
FOOD = 'food={nutrition:3,saturation:0.0f}'
PETS = (('wolf', 'chicken'), ('cat', 'cod'), ('nautilus', 'cod'))
IRON = '"minecraft:repairable":{items:"minecraft:iron_ingot"}'
# (the worn item, its components, what is held)
REPAIRS = (
    ('wolf_armor', '"minecraft:damage":40', 'armadillo_scute'), ('wolf_armor', '"minecraft:damage":40', 'iron_ingot'),
    ('wolf_armor', f'"minecraft:damage":40,{IRON}', 'iron_ingot'),
    ('wolf_armor', f'"minecraft:damage":40,{IRON}', 'armadillo_scute'),
    ('wolf_armor', '"minecraft:damage":40,"!minecraft:repairable":{}', 'armadillo_scute'),
    ('wolf_armor', '"minecraft:damage":90,"minecraft:max_damage":160', 'armadillo_scute'),
    ('wolf_armor', '"minecraft:damage":40,"minecraft:unbreakable":{}', 'armadillo_scute'),
    ('diamond_chestplate', '"minecraft:damage":200', 'diamond'),
    *(('diamond_chestplate', f'"minecraft:damage":200,"minecraft:equippable":{{slot:"body"{allowed}}}', 'diamond')
      for allowed in ('', ',allowed_entities:"minecraft:wolf"', ',allowed_entities:"minecraft:horse"')),
    ('wolf_armor', '"minecraft:damage":40,"!minecraft:equippable":{}', 'armadillo_scute'),
)
DYES = ('red_dye', 'red_dye[dye="blue"]', 'red_dye[!dye]')
AXE = 'block_transformer="minecraft:axe"'
BUCKETS = ('bucket', 'water_bucket', 'cod_bucket', 'powder_snow_bucket')
HELMETS = ('', '[equippable={slot:"head"}]', '[equippable={slot:"head",equip_sound:"item.armor.equip_gold"}]',
           '[!equippable]')


def cases(cmd, setup):
    """Player uses the stacks and Second listens."""
    held, x, y, z = '/data get entity Player SelectedItem', 7, 210, 8

    def hold(stack):
        return setup(f'/item replace entity Player weapon.mainhand with {stack}')

    def use():
        return [{'op': 'use_block', 'pos': [x, y, z], 'face': 1}, tick(1)]

    ops = [{'op': 'second_join'}]
    pets = [(kind, food, own) for kind, food in PETS for own in ('', f'[{FOOD}]', '[!food]')]
    for seed, (kind, food, own) in enumerate(pets, 33100):
        ops += arena(setup, seed, player='5.5 210 8.5')
        ops += [summon(cmd, kind, seed, '7.5 210 8.5', TAME + ',Health:1.0f'), tick(1), *hold(food + own + ' 3'),
                click('Player', seed, 'interact'), saved(cmd, seed, 'Health'), cmd(held)]
    for seed, (worn, components, item) in enumerate(REPAIRS, 33120):
        ops += arena(setup, seed, player='5.5 210 8.5')
        body = f',Sitting:1b,equipment:{{body:{{id:"minecraft:{worn}",components:{{{components}}}}}}}'
        ops += [summon(cmd, 'wolf', seed, '7.5 210 8.5', TAME + body), tick(1), *hold(item + ' 3'),
                click('Player', seed, 'interact'), saved(cmd, seed, 'equipment.body'), cmd(held)]
    ops += arena(setup, 33140, player='5.5 210 8.5')
    for stack in DYES:
        ops += setup(f'/setblock {x} {y} {z} air', f'/setblock {x} {y} {z} oak_sign{{front_text:{{messages:["a","","",""]}}}}')
        ops += [*hold(stack + ' 3'), *use(), cmd(f'/data get block {x} {y} {z} front_text.color'), cmd(held)]
    for mode in ('survival', 'creative'):
        ops += setup(f'/gamemode {mode} Player')
        for bucket in BUCKETS:
            # Stone above: the powder snow has no place, so its block item hands the click on.
            ops += setup(f'/fill {x - 1} {y} {z - 1} {x + 1} {y + 1} {z + 1} air', f'/setblock {x} {y} {z} oak_log',
                         f'/setblock {x} {y + 1} {z} stone')
            ops += [*hold(f'{bucket}[{AXE}]'), *use(), cmd(f'/execute if block {x} {y} {z} stripped_oak_log'), cmd(held)]
    ops += setup('/gamemode survival Player', f'/fill {x} {y} {z} {x} {y + 1} {z} air')
    for count in (14, 15, 16):
        ops += setup(f'/setblock {x} {y} {z} air', f'/setblock {x} {y} {z} furnace[lit=true]{{lit_time_remaining:500s,'
                     'lit_total_time:1600s,cooking_time_spent:198s,cooking_total_time:200s,Items:['
                     '{Slot:0b,id:"minecraft:nether_star",count:9},{Slot:2b,id:"minecraft:stick",'
                     f'count:{count},components:{{"minecraft:max_stack_size":16}}}}]}}')
        ops += [tick(5), cmd(f'/data get block {x} {y} {z} Items'), cmd(f'/data get block {x} {y} {z} cooking_time_spent')]
    for nth, own in enumerate(HELMETS):
        ops += setup('/clear Player') + [tick(1), {'op': 'second_sounds', 'label': f'helmet {nth} start', 'filter': '(none)'}]
        ops += setup(f'/item replace entity Player armor.head with leather_helmet{own}')
        ops += [tick(1), {'op': 'second_sounds', 'label': f'leather_helmet{own}', 'filter': 'equip'}]
    return ops + leave_arena(setup)
