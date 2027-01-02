"""`two players crafter result`: what the server shows in an open crafter's result slot, and the text of a book put on a
lectern."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from _two_players import arena, leave_arena, tick  # noqa: E402

GROUP = 'two players crafter result'

AT, X, Y, Z = '7 210 8', 7, 210, 8
# (what is put into the grid, by slot)
GRIDS = (
    ('a log', {4: 'oak_log'}),
    ('two kinds', {4: 'oak_log', 5: 'stone'}),
    ('sticks', {1: 'oak_planks', 4: 'oak_planks'}),
    ('nothing', {}),
)
PAGES = ('{selector:"@s"}', '{selector:"@p"}', '{selector:"@a"}', '{score:{name:"*",objective:"pages"}}',
         '{score:{name:"Player",objective:"pages"}}', '{selector:"@e[type=player,distance=..4]"}')


def cases(cmd, setup):
    """`CrafterMenu.refreshRecipeResult` and `LecternBlockEntity.resolveBook`. Player clicks the blocks."""
    def use():
        return [{'op': 'use_block', 'pos': [X, Y, Z], 'face': 1}, tick(2)]

    def shown(label):
        return {'op': 'menu_state', 'label': label, 'slot': 45}

    def fill(grid):
        return setup(*(f'/item replace block {AT} container.{slot} with {grid.get(slot, "air")}' for slot in range(9)))

    ops = [{'op': 'second_join'}, *arena(setup, 33230, player='5.5 210 8.5')]
    ops += setup(f'/setblock {AT} crafter', f'/item replace block {AT} container.4 with oak_log')
    # The result is there as the menu opens, and follows the grid while it is open.
    ops += [*use(), shown('opened over a log')]
    for label, grid in GRIDS:
        ops += [*fill(grid), tick(2), shown(label)]
    ops += [{'op': 'close_menu'}, tick(1), *setup('/item replace entity Player weapon.mainhand with map')]
    # `MapExtendingRecipe` reads the scale of the map itself.
    ops += [{'op': 'use_item'}, tick(2), *fill(dict.fromkeys(range(9), 'paper'))]
    ops += setup(f'/item replace block {AT} container.4 from entity Player weapon.mainhand')
    ops += [cmd(f'/data get block {AT} Items[4].id'), *setup('/clear Player'), *use(), shown('a map in paper'),
            *setup(f'/item replace block {AT} container.0 with air'), tick(2), shown('a paper short'),
            {'op': 'close_menu'}, tick(1)]

    ops += setup(f'/setblock {AT} air', '/scoreboard objectives add pages dummy', '/scoreboard players set Player pages 7')
    for page in PAGES:
        ops += setup(f'/setblock {AT} air', f'/setblock {AT} lectern',
                     f'/item replace entity Player weapon.mainhand with written_book[written_book_content='
                     f'{{title:"t",author:"a",pages:[{page}]}}]')
        ops += [*use(), cmd(f'/data get block {AT} Book')]
    ops += setup(f'/setblock {AT} air', '/scoreboard objectives remove pages', '/kill @e[type=item]')
    return ops + leave_arena(setup)
