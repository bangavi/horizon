//! `DebugLevelSource`: the `minecraft:debug` generator of the Debug world preset,
//! a grid of every block state floating over a layer of barriers, and one of every entity type.
use crate::{
    chunk::{Chunk, LevelShape},
    mobs::{
        Species, finalize::ageable, spawn_rules::species_of_vanilla_id, species::can_be_a_baby,
    },
    streaming::ChunkGenerator,
};
use horizon_client_core::nbt_value::string;
use {horizon_core::nbt::Tag, horizon_world::registry::BlockRegistry};

/// `DebugLevelSource.HEIGHT`: the layer the block states stand in.
pub const HEIGHT: i32 = 70;
/// `DebugLevelSource.BARRIER_HEIGHT`.
pub const BARRIER_HEIGHT: i32 = 60;
/// `DebugLevelSource.MOB_HEIGHT` and `MOB_BABY_HEIGHT`.
const MOB_HEIGHT: i32 = 70;
const MOB_BABY_HEIGHT: i32 = 76;
/// `DebugLevelSource.ENTITY_SPACING`.
const ENTITY_SPACING: i32 = 8;

/// `MinecraftServer.setupDebugLevel`, which a Debug world gets when it is made: Spectator mode,
/// Normal difficulty, locked, at noon, with four rules turned off.
pub fn set_up_level(level: &mut crate::save::Level) {
    level.set_difficulty(2);
    level.difficulty_locked = true;
    for rule in [
        "advance_weather",
        "advance_time",
        "spawn_wandering_traders",
        "tnt_explodes",
    ] {
        level.game_rules.insert(rule.into(), 0);
    }
    // `ClockTimeMarkers.NOON`.
    level.day_time = 6000;
    level.creative = false;
    level.game_mode = 3;
}

/// The debug world's generator: every block state in registry order
/// (`ALL_BLOCKS`) on a square grid, one every other block, at `HEIGHT`.
pub struct DebugTerrain {
    shape: LevelShape,
    biome: u16,
    barrier: u32,
    /// `ALL_BLOCKS.size()`: block states are numbered in that order, so the
    /// state at an index is the state with that id.
    states: u32,
    /// The ids of `BuiltInRegistries.ENTITY_TYPE`, in order.
    entities: Vec<String>,
}
impl DebugTerrain {
    /// The generator of a world whose overworld is `minecraft:debug`.
    pub fn from_settings(
        settings: &Tag,
        registry: &BlockRegistry,
        biomes: &crate::biome::Biomes,
        shape: LevelShape,
    ) -> Option<Self> {
        let generator = settings
            .get("dimensions")?
            .get("minecraft:overworld")?
            .get("generator")?;
        if crate::save::text(generator.get("type"))?.trim_start_matches("minecraft:") != "debug" {
            return None;
        }
        Some(Self {
            shape,
            // `FixedBiomeSource(plains)`.
            biome: biomes.id("minecraft:plains"),
            barrier: registry.default_state("minecraft:barrier")?.0,
            states: u32::try_from(registry.len()).ok()?,
            entities: Vec::new(),
        })
    }
    /// The entity types to place, `BuiltInRegistries.ENTITY_TYPE` in order.
    pub fn with_entities(self, entities: Vec<String>) -> Self {
        Self { entities, ..self }
    }
    /// `DebugLevelSource.getBlockStateFor`: the state id at a block column
    /// (air, id 0, where the grid has none).
    pub fn state_for(&self, x: i32, z: i32) -> u32 {
        grid_state(self.states, x, z)
    }
}
/// `DebugLevelSource.GRID_WIDTH` and `GRID_HEIGHT` for `count` block states:
/// `Mth.ceil(Mth.sqrt(size))` and `ceil(size / width)`.
fn grid(count: u32) -> (i32, i32) {
    let width = (count as f32).sqrt().ceil() as i32;
    let height = (count as f32 / width as f32).ceil() as i32;
    (width, height)
}
/// `getBlockStateFor(worldX, worldZ)` as a state id.
fn grid_state(count: u32, mut x: i32, mut z: i32) -> u32 {
    let (width, height) = grid(count);
    if x > 0 && z > 0 && x % 2 != 0 && z % 2 != 0 {
        x /= 2;
        z /= 2;
        if x < width && z < height {
            let index = (x * width + z).unsigned_abs();
            if index < count {
                return index;
            }
        }
    }
    0
}
/// `getEntityTypeFor(worldX, worldZ)` as an index in the `count` entity types.
fn grid_entity(count: usize, x: i32, z: i32) -> Option<usize> {
    let (x, z) = (-x, -z);
    if x <= 0 || z <= 0 || x % ENTITY_SPACING != 0 || z % ENTITY_SPACING != 0 {
        return None;
    }
    let (x, z) = ((x - 1) / ENTITY_SPACING, (z - 1) / ENTITY_SPACING);
    let (width, height) = grid(count as u32);
    let index = (x * width + z) as usize;
    (x < width && z < height && index < count).then_some(index)
}
/// `DebugLevelSource.spawnEntity` at a column, as `ProtoChunk.addEntity` saves what it adds: the
/// entity, and its baby above it.
fn spawn_entity(id: &str, x: i32, z: i32) -> Vec<Tag> {
    // `Entity.save` writes nothing for the `noSave()` types, and an item entity without an item
    // is discarded as it loads.
    if matches!(
        id,
        "minecraft:player"
            | "minecraft:fishing_bobber"
            | "minecraft:leash_knot"
            | "minecraft:lightning_bolt"
            | "minecraft:item"
    ) {
        return Vec::new();
    }
    let species = species_of_vanilla_id(id);
    let is_mob = id == "minecraft:ender_dragon" || species.is_some_and(|s| s != Species::Mannequin);
    let entity = |y: i32| {
        let mut fields = vec![
            ("id", string(id)),
            (
                "Pos",
                Tag::List(
                    [x, y, z]
                        .map(|v| Tag::Double(f64::from(v).to_bits()))
                        .into(),
                ),
            ),
            ("Rotation", Tag::List(vec![Tag::Float(0); 2])),
            ("Invulnerable", Tag::Byte(1)),
            (
                "CustomName",
                Tag::compound([(
                    "translate",
                    string(&format!("entity.{}", id.replace(':', "."))),
                )]),
            ),
        ];
        if is_mob {
            fields.push(("NoAI", Tag::Byte(1)));
        }
        match id {
            "minecraft:item_frame" | "minecraft:glow_item_frame" | "minecraft:painting" => {
                fields.push(("block_pos", Tag::IntArray(vec![x, y, z])));
            }
            // A new turtle's home is `BlockPos.ZERO`.
            "minecraft:turtle" => fields.push(("home_pos", Tag::IntArray(vec![0; 3]))),
            _ => {}
        }
        fields
    };
    let mut placed = vec![Tag::compound(entity(MOB_HEIGHT))];
    // `AgeableMob.canBeABaby`.
    if species.is_some_and(|s| ageable(s) && can_be_a_baby(s)) {
        let mut baby = entity(MOB_BABY_HEIGHT);
        // `getBabyStartAge`, which the sniffer overrides.
        let age = if id == "minecraft:sniffer" {
            -48_000
        } else {
            -24_000
        };
        baby.extend([("Age", Tag::Int(age)), ("AgeLocked", Tag::Byte(1))]);
        placed.push(Tag::compound(baby));
    }
    placed
}
impl ChunkGenerator for DebugTerrain {
    type Worker = ();
    fn worker(&self) {}
    /// DebugLevelSource's proto is already its decorated column. Keep a copy
    /// for lighting a finished neighbour outside the kept area, matching the
    /// vanilla FEATURES neighbour path.
    fn light_view(&self, proto: &crate::streaming::Proto) -> Option<Chunk> {
        proto.downcast_ref::<Chunk>().cloned()
    }
    /// `DebugLevelSource.buildTerrain` builds nothing; `applyBiomeDecoration`
    /// writes the barriers and the grid.
    fn proto(&self, _: &mut (), cx: i32, cz: i32) -> crate::streaming::Proto {
        let mut chunk = Chunk::with_layout(cx, cz, self.shape.column());
        for s in &mut chunk.sections {
            std::sync::Arc::make_mut(s).biomes = horizon_core::paletted::PalettedContainer::new(
                crate::chunk::BIOME_STRATEGY,
                u32::from(self.biome),
            );
        }
        for z in 0..16 {
            for x in 0..16 {
                chunk.set(x, BARRIER_HEIGHT, z, self.barrier);
                let state = self.state_for(cx * 16 + x, cz * 16 + z);
                if state != 0 {
                    chunk.set(x, HEIGHT, z, state);
                }
            }
        }
        for s in &mut chunk.sections {
            std::sync::Arc::make_mut(s).compact();
        }
        Box::new(chunk)
    }
    /// `spawnOriginalMobs`.
    fn finish(&self, proto: crate::streaming::Proto) -> Chunk {
        let mut chunk = *proto.downcast::<Chunk>().expect("debug terrain proto");
        for x in chunk.x * 16..chunk.x * 16 + 16 {
            for z in chunk.z * 16..chunk.z * 16 + 16 {
                if let Some(index) = grid_entity(self.entities.len(), x, z) {
                    (chunk.entities).extend(spawn_entity(&self.entities[index], x, z));
                }
            }
        }
        // Saved like every generated chunk, so the next visit does not place its mobs again.
        chunk.fresh = true;
        chunk
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `getBlockStateFor`: only odd, positive columns hold a state, in the order
    /// `x / 2 * width + z / 2`, and nothing past the last state.
    #[test]
    fn the_grid_holds_a_state_every_other_block() {
        // 1000 states: a 32 wide grid, 32 high (ceil(1000 / 32) = 32).
        assert_eq!(grid(1000), (32, 32));
        assert_eq!(grid(1), (1, 1));
        assert_eq!(grid(26_000), (162, 161));
        // Even, zero and negative columns are air.
        for (x, z) in [(2, 1), (1, 2), (0, 1), (1, 0), (-1, 1), (1, -1)] {
            assert_eq!(grid_state(1000, x, z), 0, "{x} {z}");
        }
        // (1, 1) is index 0 (air), (3, 5) is 1 * 32 + 2 = 34.
        assert_eq!(grid_state(1000, 1, 1), 0);
        assert_eq!(grid_state(1000, 3, 5), 34);
        // x = 2 * 32 + 1 maps to x / 2 = 32: index 32 * 32 + z / 2, past the 1000 states.
        assert_eq!(grid_state(1000, 65, 1), 0);
        assert_eq!(grid_state(1000, 61, 3), 30 * 32 + 1);
        // 26 000 states, 162 wide and 161 high: the last row is z / 2 = 160, and the state that a
        // full square would hold past it (162 + 161) has no column.
        assert_eq!(grid_state(26_000, 3, 321), 162 + 160);
        assert_eq!(grid_state(26_000, 3, 323), 0);
    }

    /// `spawnOriginalMobs`: one type every 8 blocks at negative coordinates, in the order
    /// `x * width + z`, each ageable mob with a locked baby 6 blocks above it.
    #[test]
    fn the_mob_grid_holds_an_entity_type_every_eight_blocks() {
        // Five types: a grid 3 wide and 2 high, which passes over index 2.
        let types = ["pig", "armor_stand", "cow", "sniffer", "player"];
        let terrain = DebugTerrain {
            shape: LevelShape::OVERWORLD,
            biome: 0,
            barrier: 0,
            states: 0,
            entities: types.map(|name| format!("minecraft:{name}")).into(),
        };
        let chunk = terrain.finish(Box::new(Chunk::empty(-1, -1)));
        assert!(chunk.fresh);
        let placed: Vec<_> = (chunk.entities.iter())
            .map(|tag| {
                let at = crate::entity_nbt::position(tag).unwrap();
                let number = |key: &str| crate::save::number(tag.get(key));
                assert_eq!(number("Invulnerable"), Some(1));
                (
                    crate::save::text(tag.get("CustomName").and_then(|n| n.get("translate"))),
                    [at.x, at.y, at.z],
                    number("NoAI"),
                    (number("Age"), number("AgeLocked")),
                )
            })
            .collect();
        let name = |name: &str| Some(format!("entity.minecraft.{name}"));
        let baby = |age| (Some(age), Some(1));
        assert_eq!(
            placed,
            [
                (name("sniffer"), [-16.0, 70.0, -8.0], Some(1), (None, None)),
                (name("sniffer"), [-16.0, 76.0, -8.0], Some(1), baby(-48_000)),
                (name("armor_stand"), [-8.0, 70.0, -16.0], None, (None, None)),
                (name("pig"), [-8.0, 70.0, -8.0], Some(1), (None, None)),
                (name("pig"), [-8.0, 76.0, -8.0], Some(1), baby(-24_000)),
            ]
        );
        let other = terrain.finish(Box::new(Chunk::empty(0, -1)));
        assert!(other.entities.is_empty());
    }

    #[test]
    fn light_view_keeps_a_debug_proto_column() {
        let terrain = DebugTerrain {
            shape: LevelShape::OVERWORLD,
            biome: 0,
            barrier: 0,
            states: 0,
            entities: Vec::new(),
        };
        let mut chunk = Chunk::empty(-2, 5);
        chunk.set(0, 0, 0, 42);
        let proto: crate::streaming::Proto = Box::new(chunk);
        let view = terrain.light_view(&proto).expect("debug proto light view");
        assert_eq!((view.x, view.z), (-2, 5));
        assert_eq!(view.block(0, 0, 0).0, 42);
    }
}
