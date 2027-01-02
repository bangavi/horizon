package dev.horizonlab.parity;

import com.google.gson.JsonParser;
import java.io.PrintWriter;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeSet;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.multiplayer.ClientPacketListener;
import net.minecraft.client.multiplayer.MultiPlayerGameMode;
import net.minecraft.client.multiplayer.prediction.BlockStatePredictionHandler;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.tutorial.Tutorial;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.Holder;
import net.minecraft.core.component.DataComponents;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.protocol.Packet;
import net.minecraft.network.protocol.game.ServerboundPlayerActionPacket;
import net.minecraft.resources.Identifier;
import net.minecraft.tags.TagKey;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.ai.attributes.AttributeMap;
import net.minecraft.world.entity.player.Abilities;
import net.minecraft.world.entity.player.Input;
import net.minecraft.world.entity.player.Inventory;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.entity.player.PlayerEquipment;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.item.component.Tool;
import net.minecraft.world.level.GameType;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.border.WorldBorder;
import net.minecraft.world.level.gameevent.GameEvent;
import net.minecraft.world.level.material.Fluid;
import net.minecraft.world.level.material.FluidState;
import net.minecraft.world.level.material.Fluids;
import net.minecraft.world.phys.Vec3;

/** Plays click scripts into the shipped MultiPlayerGameMode; the level, player and connection are shells. */
public final class VanillaRemoteMiningOracle {
    static Object unsafe;
    static Method allocate;
    static List<String> events = new ArrayList<>();
    static List<String> stages = new ArrayList<>();
    static Map<BlockPos, BlockState> blocks = new HashMap<>();
    static BlockState filled;

    static <T> T make(Class<T> type) throws Exception {
        return type.cast(allocate.invoke(unsafe, type));
    }

    static Field field(Class<?> type, String name) throws Exception {
        Field f = type.getDeclaredField(name);
        f.setAccessible(true);
        return f;
    }

    static String at(BlockPos pos) {
        return "[" + pos.getX() + ", " + pos.getY() + ", " + pos.getZ() + "]";
    }

    static final class Level0 extends ClientLevel {
        Level0() {
            super(null, null, null, null, 0, 0, null, 0);
        }

        @Override public BlockState getBlockState(BlockPos pos) { return blocks.getOrDefault(pos, filled); }
        @Override public FluidState getFluidState(BlockPos pos) { return Fluids.EMPTY.defaultFluidState(); }
        @Override public boolean setBlock(BlockPos pos, BlockState state, int flags, int limit) {
            blocks.put(pos.immutable(), state);
            return true;
        }
        @Override public void levelEvent(Entity source, int type, BlockPos pos, int data) { }
        @Override public void gameEvent(Holder<GameEvent> event, Vec3 pos, GameEvent.Context context) { }
        @Override public void destroyBlockProgress(int id, BlockPos pos, int progress) {
            stages.add("stage " + at(pos) + " " + progress);
        }
        @Override public void addBreakingBlockEffects(BlockPos pos, Direction direction, boolean sound) { }
    }

    static final class Wire extends ClientPacketListener {
        Wire() {
            super(null, null, null);
        }

        @Override public void send(Packet<?> packet) {
            var action = (ServerboundPlayerActionPacket) packet;
            int id = switch (action.getAction()) {
                case START_DESTROY_BLOCK -> 0;
                case CHANGE_DESTROY_DIRECTION -> 1;
                case ABORT_DESTROY_BLOCK -> 2;
                case STOP_DESTROY_BLOCK -> 3;
                default -> throw new IllegalStateException(action.getAction().toString());
            };
            events.add(id + " " + at(action.getPos()) + " " + action.getDirection().get3DDataValue() + " "
                + action.getSequence());
        }
    }

    static final class Miner extends LocalPlayer {
        AttributeMap attributes;

        Miner() {
            super(null, null, null, null, null, Input.EMPTY, false, null, null);
        }

        @Override public AttributeMap getAttributes() { return attributes; }
        @Override public boolean isEyeInFluid(TagKey<Fluid> type) { return false; }
        @Override public boolean onGround() { return true; }
    }

    public static void main(String[] args) throws Exception {
        ParityData.init();
        var u = Class.forName("sun.misc.Unsafe");
        unsafe = field(u, "theUnsafe").get(null);
        allocate = u.getMethod("allocateInstance", Class.class);
        Field destroyDelay = field(MultiPlayerGameMode.class, "destroyDelay");
        Field destroying = field(MultiPlayerGameMode.class, "isDestroying");
        Field mode = field(MultiPlayerGameMode.class, "localPlayerMode");
        try (var out = new PrintWriter(Files.newBufferedWriter(Path.of(args[1]), StandardCharsets.UTF_8));
             var lines = Files.lines(Path.of(args[0]))) {
            int n = 0;
            for (var line : (Iterable<String>) lines::iterator) {
                var c = JsonParser.parseString(line).getAsJsonObject();
                out.print("== " + n++ + "\n");
                blocks.clear();
                filled = BuiltInRegistries.BLOCK.getValue(Identifier.parse(c.get("block").getAsString()))
                    .defaultBlockState();
                Minecraft mc = make(Minecraft.class);
                Level0 level = make(Level0.class);
                var border = new WorldBorder();
                border.setSize(16);
                field(ClientLevel.class, "worldBorder").set(level, border);
                field(ClientLevel.class, "blockStatePredictionHandler").set(level, new BlockStatePredictionHandler());
                Wire wire = make(Wire.class);
                Miner player = make(Miner.class);
                field(Entity.class, "level").set(player, level);
                field(Entity.class, "id").setInt(player, 1);
                var equipment = new PlayerEquipment(player);
                field(LivingEntity.class, "equipment").set(player, equipment);
                field(LivingEntity.class, "activeEffects").set(player, new HashMap<>());
                field(Player.class, "inventory").set(player, new Inventory(player, equipment));
                var abilities = new Abilities();
                field(Player.class, "abilities").set(player, abilities);
                player.attributes = new AttributeMap(Player.createAttributes().build());
                var tool = new ItemStack(Items.STICK);
                tool.set(DataComponents.TOOL,
                    new Tool(List.of(), c.get("speed").getAsFloat(), 1, c.get("allowed").getAsInt() == 1));
                player.getInventory().setItem(0, tool);
                field(Minecraft.class, "player").set(mc, player);
                field(Minecraft.class, "level").set(mc, level);
                field(Minecraft.class, "tutorial").set(mc, make(Tutorial.class));
                var gameMode = new MultiPlayerGameMode(mc, wire);
                boolean restricted = c.get("restricted").getAsInt() == 1;
                abilities.instabuild = c.get("creative").getAsInt() == 1;
                abilities.mayBuild = !restricted;
                for (var e : c.getAsJsonArray("steps")) {
                    String step = e.getAsString();
                    String[] words = step.split(" ");
                    events.clear();
                    stages.clear();
                    String answer = "-";
                    switch (words[0]) {
                        case "mode" -> abilities.instabuild = words[1].equals("1");
                        case "fill" -> blocks.clear();
                        case "release" -> gameMode.stopDestroyBlock();
                        default -> {
                            mode.set(gameMode, restricted ? GameType.ADVENTURE
                                : abilities.instabuild ? GameType.CREATIVE : GameType.SURVIVAL);
                            var pos = new BlockPos(Integer.parseInt(words[1]), 64, 0);
                            var face = Direction.from3DDataValue(Integer.parseInt(words[2]));
                            // Minecraft.startAttack and continueAttack leave air alone.
                            if (!level.getBlockState(pos).isAir()) {
                                answer = String.valueOf(words[0].equals("press")
                                    ? gameMode.startDestroyBlock(pos, face) : gameMode.continueDestroyBlock(pos, face));
                            }
                        }
                    }
                    var broken = new TreeSet<Integer>();
                    blocks.forEach((pos, state) -> { if (state.is(Blocks.AIR)) broken.add(pos.getX()); });
                    events.addAll(stages);
                    out.print(step + ": " + answer + (events.isEmpty() ? "" : " | " + String.join(" | ", events))
                        + " | broken " + broken + " delay " + destroyDelay.getInt(gameMode) + " "
                        + destroying.getBoolean(gameMode) + "\n");
                }
            }
        }
    }
}
