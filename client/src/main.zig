const std = @import("std");
const rl = @import("raylib");
const ecs = @import("zflecs");
const sim = @import("sim");
const flora = @import("flora");
const cards = @import("cards.zig");

/// The size the window opens with, and the smallest it can be made: the text fits from here up.
const width = 800;
const height = 450;
// Render-only colours (0xRRGGBBAA): the mesh carries part ids, the client picks the colours.
const background = 0x0E1414FF; // near-black teal
const herb_stem_rgba = 0x5E8C31FF; // green
const pine_stem_rgba = 0x785C40FF; // brown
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

/// One of the plants to show: its species, and what colour its stems are.
const Exhibit = struct { species: *flora.Species, stem_rgba: u32 };

/// How far one press of up or down changes `form.trunkLen`, in centimetres: steps of 2 from the
/// sunflower's 40 reach every even length down to the hard range's 2.
const trunk_step = 2;
/// How far one press of left or right changes `form.depth`: one generation of branches.
const generation_step = 1;
/// How far one press of S moves `seed`: the next plant of the same species.
const seed_step = 1;

/// Up: meshes are Y up, and the plant turns around this axis.
const up_axis: rl.Vector3 = .{ .x = 0, .y = 1, .z = 0 };
// The camera looks at half the height of the plant it was set for, from `camera_back` of its height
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
const line_buffer_length = 160;

pub fn main() !void {
    rl.setConfigFlags(.{ .msaa_4x_hint = true, .window_resizable = true });
    rl.initWindow(width, height, "flora-client");
    defer rl.closeWindow();
    rl.setWindowMinSize(width, height);
    rl.setTargetFPS(60);

    const herb = flora.Species.init(.herb);
    defer herb.deinit();
    for (sunflower) |field| try herb.setNumber(field[0], field[1]);
    // A conifer with nothing of its own is a pine.
    const pine = flora.Species.init(.conifer);
    defer pine.deinit();
    const exhibits = [_]Exhibit{
        .{ .species = herb, .stem_rgba = herb_stem_rgba },
        .{ .species = pine, .stem_rgba = pine_stem_rgba },
    };
    var on_show: usize = 0;

    const card_shader = try cards.CardShader.init();
    defer card_shader.deinit();
    var drawing = try Drawing.of(exhibits[on_show]);
    defer drawing.deinit();
    var camera = cameraFor(drawing.height);

    const world = ecs.init();
    defer _ = ecs.fini(world);
    sim.register(world);
    const plant = sim.spawnPlant(world);

    while (!rl.windowShouldClose()) {
        // Not toggleBorderlessWindowed: under GNOME it never gives the window its old size back.
        if (rl.isKeyPressed(.f)) rl.toggleFullscreen();
        const switched = rl.isKeyPressed(.p);
        if (switched) on_show = (on_show + 1) % exhibits.len;
        const shown = exhibits[on_show];
        // One growing key per frame: up, down, left, right or S.
        const grew = if (pressed(.up))
            stepped(shown.species, .form_trunk_len, trunk_step)
        else if (pressed(.down))
            stepped(shown.species, .form_trunk_len, -trunk_step)
        else if (pressed(.right))
            stepped(shown.species, .form_depth, generation_step)
        else if (pressed(.left))
            stepped(shown.species, .form_depth, -generation_step)
        else if (pressed(.s))
            stepped(shown.species, .seed, seed_step)
        else
            false;
        if (switched or grew) {
            const next = try Drawing.of(shown);
            drawing.deinit();
            drawing = next;
        }
        // Only another plant gets another view: one that grows should look bigger.
        if (switched) camera = cameraFor(drawing.height);
        _ = ecs.progress(world, rl.getFrameTime());

        rl.beginDrawing();
        defer rl.endDrawing();
        rl.clearBackground(rl.getColor(background));
        drawPlant(camera, drawing, card_shader, ecs.get(world, plant, sim.Plant).?.yaw);
        drawText(shown.species);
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

/// A grown plant on the graphics card: its wood, its foliage, and how high it reaches.
const Drawing = struct {
    wood: rl.Model,
    foliage: cards.CardBatch,
    height: f32,

    fn of(exhibit: Exhibit) !Drawing {
        const mesh = exhibit.species.generate();
        defer mesh.deinit();
        return .{
            .wood = try modelOf(mesh, exhibit.stem_rgba),
            .foliage = .init(mesh.cards()),
            .height = heightOf(mesh),
        };
    }

    fn deinit(drawing: Drawing) void {
        rl.unloadModel(drawing.wood);
        drawing.foliage.deinit();
    }
};

/// The plant turned `yaw` degrees around +Y, with its wires, its foliage and a grid on the ground.
fn drawPlant(camera: rl.Camera3D, drawing: Drawing, card_shader: cards.CardShader, yaw: f32) void {
    rl.beginMode3D(camera);
    defer rl.endMode3D();
    const origin: rl.Vector3 = .{ .x = 0, .y = 0, .z = 0 };
    const one: rl.Vector3 = .{ .x = 1, .y = 1, .z = 1 };
    rl.drawModelEx(drawing.wood, origin, up_axis, yaw, one, .white);
    rl.drawModelWiresEx(drawing.wood, origin, up_axis, yaw, one, rl.getColor(wire_rgba));
    rl.drawGrid(grid_slices, grid_spacing);
    drawing.foliage.draw(card_shader, rl.math.matrixRotate(up_axis, std.math.degreesToRadians(yaw)));
}

/// The stem length, the generations, the seed and the keys that change them, the keys for the other
/// plant and fullscreen, and the last refusal's message along the bottom of the window, whatever its size.
fn drawText(species: *const flora.Species) void {
    var line_buffer: [line_buffer_length]u8 = undefined;
    const lines = std.fmt.bufPrintSentinel(&line_buffer, "form.trunkLen = {d} cm (up/down)  form.depth = {d} (left/right)\nseed = {d} (S)  plant (P)  fullscreen (F)", .{
        species.getNumber(.form_trunk_len),
        species.getNumber(.form_depth),
        species.getNumber(.seed),
    }, 0) catch "form.trunkLen";
    const font_size = fontSize();
    rl.drawText(lines, margin, margin, font_size, rl.getColor(text_rgba));
    if (species.errorText()) |refused| rl.drawText(refused, margin, rl.getScreenHeight() - margin - font_size, font_size, rl.getColor(refused_rgba));
}

/// The text's height in pixels: `font_size_min`, or more in a window big enough.
fn fontSize() i32 {
    const shorter_side = @min(rl.getScreenWidth(), rl.getScreenHeight());
    return @max(font_size_min, @divTrunc(shorter_side, lines_per_side));
}

/// How high `mesh` reaches, wood and foliage.
fn heightOf(mesh: flora.Mesh) f32 {
    const positions = mesh.positions();
    var top: f32 = 0;
    for (0..positions.len / 3) |vertex| top = @max(top, positions[vertex * 3 + 1]);
    for (mesh.cards()) |card| top = @max(top, card.tip[1]);
    return top;
}

/// A camera that frames a plant this high: it looks at half its height from out on the diagonal.
fn cameraFor(plant_height: f32) rl.Camera3D {
    return .{
        .position = .{ .x = plant_height * camera_back, .y = plant_height * camera_up, .z = plant_height * camera_back },
        .target = .{ .x = 0, .y = plant_height / 2, .z = 0 },
        .up = up_axis,
        .fovy = camera_fovy,
        .projection = .perspective,
    };
}

/// Copies the triangles of `mesh` into raylib's own memory and uploads them, the stems in `stem_rgba`.
/// Every triangle gets three vertices of its own: raylib's indices are u16, and a big plant has more
/// vertices than they can name.
fn modelOf(mesh: flora.Mesh, stem_rgba: u32) !rl.Model {
    const positions = mesh.positions();
    const parts = mesh.parts();
    const indices = mesh.indices();
    const vertices = raylibArray(f32, indices.len * 3);
    const normals = raylibArray(f32, indices.len * 3);
    const colors = raylibArray(u8, indices.len * 4);
    for (indices, 0..) |from, to| {
        vertices[to * 3 ..][0..3].* = positions[from * 3 ..][0..3].*;
        normals[to * 3 ..][0..3].* = mesh.normals()[from * 3 ..][0..3].*;
        std.mem.writeInt(u32, colors[to * 4 ..][0..4], partRgba(parts[from], stem_rgba), .big);
    }

    var raylib_mesh = std.mem.zeroInit(rl.Mesh, .{
        .vertexCount = @as(c_int, @intCast(indices.len)),
        .triangleCount = @as(c_int, @intCast(indices.len / 3)),
        .vertices = vertices.ptr,
        .normals = normals.ptr,
        .colors = colors.ptr,
    });
    rl.uploadMesh(&raylib_mesh, false);
    return rl.loadModelFromMesh(raylib_mesh);
}

/// The colour of a part that has triangles; a part this build doesn't know gets `unknown_part_rgba`.
fn partRgba(part: flora.Part, stem_rgba: u32) u32 {
    return switch (part) {
        .stem => stem_rgba,
        .head => head_rgba,
        // Cards: no triangle is one.
        .needle, .leaf, .bud => unknown_part_rgba,
        _ => unknown_part_rgba,
    };
}

/// `count` items in memory raylib owns, so `unloadModel` frees them.
fn raylibArray(comptime T: type, count: usize) []T {
    const items: [*]T = @ptrCast(@alignCast(rl.memAlloc(@intCast(count * @sizeOf(T)))));
    return items[0..count];
}
