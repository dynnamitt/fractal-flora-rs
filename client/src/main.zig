const std = @import("std");
const rl = @import("raylib");
const ecs = @import("zflecs");
const sim = @import("sim");
const flora = @import("flora");

/// The size the window opens with, and the smallest it can be made: the text fits from here up.
const width = 800;
const height = 450;
// Render-only colours (0xRRGGBBAA): the mesh carries part ids, the client picks the colours.
const background = 0x0E1414FF; // near-black teal
const stem_rgba = 0x5E8C31FF; // green
const head_rgba = 0xE8B21CFF; // sunflower yellow
const unknown_part_rgba = 0xC8A878FF; // sand, for a part a newer library adds
const wire_rgba = 0x0E141466;
const text_rgba = 0xC8A878FF;
const refused_rgba = 0xE4572EFF;

/// The sunflower, set field by field on a herb.
const sunflower = [_]struct { flora.Field, f64 }{
    .{ .form_trunk_len, 40 },
    .{ .form_base_r, 1.2 },
    .{ .form_angle, 50 },
    .{ .foliage_per_tip, 8 },
    .{ .foliage_size, 5 },
};
/// How far one press of up or down changes `form.trunkLen`, in centimetres: steps of 2 from the
/// sunflower's 40 reach every even length down to the hard range's 2.
const trunk_step = 2;
/// How far one press of S moves `seed`: the next plant of the same species.
const seed_step = 1;

/// Up: meshes are Y up, and the plant turns around this axis.
const up_axis: rl.Vector3 = .{ .x = 0, .y = 1, .z = 0 };
// The camera looks at half the first mesh's height, from `camera_back` of its height
// out on x and z and `camera_up` of it up.
const camera_back = 1.25;
const camera_up = 0.6;
const camera_fovy = 45;
const grid_slices = 10;
const grid_spacing = 10; // centimetres
const font_size_min = 20;
/// The window's shorter side is this many times the text's height, so the text stays readable on a big screen.
const lines_per_side = 45;
const margin = 16;
const line_buffer_length = 128;

pub fn main() !void {
    rl.setConfigFlags(.{ .msaa_4x_hint = true, .window_resizable = true });
    rl.initWindow(width, height, "flora-client");
    defer rl.closeWindow();
    rl.setWindowMinSize(width, height);
    rl.setTargetFPS(60);

    const species = flora.Species.init(.herb);
    defer species.deinit();
    for (sunflower) |field| try species.setNumber(field[0], field[1]);

    const first = species.generate();
    const camera = cameraFor(first);
    var model = try modelOf(first);
    defer rl.unloadModel(model);

    const world = ecs.init();
    defer _ = ecs.fini(world);
    sim.register(world);
    const plant = sim.spawnPlant(world);

    while (!rl.windowShouldClose()) {
        // Not toggleBorderlessWindowed: under GNOME it never gives the window its old size back.
        if (rl.isKeyPressed(.f)) rl.toggleFullscreen();
        // One growing key per frame: up, down or S.
        const grew = if (pressed(.up))
            stepped(species, .form_trunk_len, trunk_step)
        else if (pressed(.down))
            stepped(species, .form_trunk_len, -trunk_step)
        else if (pressed(.s))
            stepped(species, .seed, seed_step)
        else
            false;
        if (grew) {
            rl.unloadModel(model);
            model = try modelOf(species.generate());
        }
        _ = ecs.progress(world, rl.getFrameTime());

        rl.beginDrawing();
        defer rl.endDrawing();
        rl.clearBackground(rl.getColor(background));
        drawPlant(camera, model, ecs.get(world, plant, sim.Plant).?.yaw);
        drawText(species);
    }
}

/// Whether `key` went down this frame, or repeats while held.
fn pressed(key: rl.KeyboardKey) bool {
    return rl.isKeyPressed(key) or rl.isKeyPressedRepeat(key);
}

/// Whether `field` moved by `step`, so the plant has to grow again. A refused step leaves the
/// species, and so the plant, as it was; `errorText` says why.
fn stepped(species: *flora.Species, field: flora.Field, step: f64) bool {
    species.setNumber(field, species.getNumber(field) + step) catch return false;
    return true;
}

/// The plant turned `yaw` degrees around +Y, with its wires and a grid on the ground.
fn drawPlant(camera: rl.Camera3D, model: rl.Model, yaw: f32) void {
    rl.beginMode3D(camera);
    defer rl.endMode3D();
    const origin: rl.Vector3 = .{ .x = 0, .y = 0, .z = 0 };
    const one: rl.Vector3 = .{ .x = 1, .y = 1, .z = 1 };
    rl.drawModelEx(model, origin, up_axis, yaw, one, .white);
    rl.drawModelWiresEx(model, origin, up_axis, yaw, one, rl.getColor(wire_rgba));
    rl.drawGrid(grid_slices, grid_spacing);
}

/// The stem length, the seed and the keys that change them, the fullscreen key, and the last
/// refusal's message along the bottom of the window, whatever its size.
fn drawText(species: *const flora.Species) void {
    var line_buffer: [line_buffer_length]u8 = undefined;
    const line = std.fmt.bufPrintSentinel(&line_buffer, "form.trunkLen = {d} cm (up / down)   seed = {d} (S)   fullscreen (F)", .{
        species.getNumber(.form_trunk_len),
        species.getNumber(.seed),
    }, 0) catch "form.trunkLen";
    const font_size = fontSize();
    rl.drawText(line, margin, margin, font_size, rl.getColor(text_rgba));
    if (species.errorText()) |refused| rl.drawText(refused, margin, rl.getScreenHeight() - margin - font_size, font_size, rl.getColor(refused_rgba));
}

/// The text's height in pixels: `font_size_min`, or more in a window big enough.
fn fontSize() i32 {
    const shorter_side = @min(rl.getScreenWidth(), rl.getScreenHeight());
    return @max(font_size_min, @divTrunc(shorter_side, lines_per_side));
}

/// A camera that frames `mesh`: it looks at half its height from out on the diagonal.
fn cameraFor(mesh: flora.Mesh) rl.Camera3D {
    const positions = mesh.positions();
    var top: f32 = 0;
    for (0..positions.len / 3) |vertex| top = @max(top, positions[vertex * 3 + 1]);
    return .{
        .position = .{ .x = top * camera_back, .y = top * camera_up, .z = top * camera_back },
        .target = .{ .x = 0, .y = top / 2, .z = 0 },
        .up = up_axis,
        .fovy = camera_fovy,
        .projection = .perspective,
    };
}

/// Copies `mesh` into raylib's own memory, uploads it, and gives `mesh` back to the library.
fn modelOf(mesh: flora.Mesh) !rl.Model {
    defer mesh.deinit();
    const positions = mesh.positions();
    const parts = mesh.parts();
    const indices = mesh.indices();
    // raylib's indices are u16: a bigger mesh is an error in every build mode, never a truncation.
    if (parts.len > std.math.maxInt(u16) + 1) return error.TooManyVerticesForU16Indices;

    const vertices = raylibArray(f32, positions.len);
    @memcpy(vertices, positions);
    const normals = raylibArray(f32, positions.len);
    @memcpy(normals, mesh.normals());
    const colors = raylibArray(u8, parts.len * 4);
    for (parts, 0..) |part, vertex| std.mem.writeInt(u32, colors[vertex * 4 ..][0..4], partRgba(part), .big);
    const narrow = raylibArray(c_ushort, indices.len);
    for (narrow, indices) |*to, from| to.* = @intCast(from);

    var raylib_mesh = std.mem.zeroInit(rl.Mesh, .{
        .vertexCount = @as(c_int, @intCast(parts.len)),
        .triangleCount = @as(c_int, @intCast(indices.len / 3)),
        .vertices = vertices.ptr,
        .normals = normals.ptr,
        .colors = colors.ptr,
        .indices = narrow.ptr,
    });
    rl.uploadMesh(&raylib_mesh, false);
    return rl.loadModelFromMesh(raylib_mesh);
}

/// The colour of a part; a part this build doesn't know gets `unknown_part_rgba`.
fn partRgba(part: flora.Part) u32 {
    return switch (part) {
        .stem => stem_rgba,
        .head => head_rgba,
        _ => unknown_part_rgba,
    };
}

/// `count` items in memory raylib owns, so `unloadModel` frees them.
fn raylibArray(comptime T: type, count: usize) []T {
    const items: [*]T = @ptrCast(@alignCast(rl.memAlloc(@intCast(count * @sizeOf(T)))));
    return items[0..count];
}
