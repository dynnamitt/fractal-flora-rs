//! ECS state and systems. Knows nothing about rendering, so it runs under
//! `zig build test` without a window or GPU.
const std = @import("std");
const ecs = @import("zflecs");

/// How fast the plant turns, in degrees per second.
pub const spin_rate: f32 = 30;
/// A whole turn, in degrees.
const whole_turn: f32 = 360;

/// The plant on show: how far it has turned around +Y, in degrees, in [0, 360).
pub const Plant = struct { yaw: f32 };

// zflecs declares ecs_set_id as returning entity_t, but flecs 4.1 returns void.
// Native ABIs ignore the bogus return value; on wasm, wasm-ld replaces the call
// with a trap. So declare it correctly and avoid ecs.set.
extern fn ecs_set_id(world: *ecs.world_t, entity: ecs.entity_t, component: ecs.id_t, size: usize, ptr: ?*const anyopaque) void;

fn set(world: *ecs.world_t, entity: ecs.entity_t, comptime T: type, value: T) void {
    ecs_set_id(world, entity, ecs.id(T), @sizeOf(T), &value);
}

/// Registers components and systems on `world`.
pub fn register(world: *ecs.world_t) void {
    ecs.COMPONENT(world, Plant);
    addSystem(world, "spin", ecs.OnUpdate, spin);
}

/// zflecs' `ADD_SYSTEM`, plus `multi_threaded` (which it can't set).
fn addSystem(world: *ecs.world_t, name: [*:0]const u8, phase: ecs.entity_t, comptime f: anytype) void {
    var desc = ecs.SYSTEM_DESC(f);
    desc.phase = phase;
    desc.multi_threaded = true;
    _ = ecs.SYSTEM(world, name, &desc);
}

fn spin(it: *ecs.iter_t, plants: []Plant) void {
    for (plants) |*plant| plant.yaw = @mod(plant.yaw + spin_rate * it.delta_time, whole_turn);
}

/// Adds the plant on show, not yet turned.
pub fn spawnPlant(world: *ecs.world_t) ecs.entity_t {
    const plant = ecs.new_id(world);
    set(world, plant, Plant, .{ .yaw = 0 });
    return plant;
}

/// A world with the plant, for the tests.
fn plantWorld() struct { world: *ecs.world_t, plant: ecs.entity_t } {
    const world = ecs.init();
    register(world);
    return .{ .world = world, .plant = spawnPlant(world) };
}

test "spin turns the plant at spin_rate" {
    const scene = plantWorld();
    defer _ = ecs.fini(scene.world);
    _ = ecs.progress(scene.world, 0.5);
    _ = ecs.progress(scene.world, 0.5);
    try std.testing.expectApproxEqAbs(30, ecs.get(scene.world, scene.plant, Plant).?.yaw, 1e-4);
}

test "yaw wraps at 360" {
    const scene = plantWorld();
    defer _ = ecs.fini(scene.world);
    _ = ecs.progress(scene.world, 13);
    try std.testing.expectApproxEqAbs(30, ecs.get(scene.world, scene.plant, Plant).?.yaw, 1e-3);
}
