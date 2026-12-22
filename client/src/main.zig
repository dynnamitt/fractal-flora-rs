const std = @import("std");
const rl = @import("raylib");
const ecs = @import("zflecs");
const sim = @import("sim");
const flora = @import("flora");
const sliders = @import("sliders");
const species_file = @import("species_file");
const cards = @import("cards.zig");
const keys = @import("keys.zig");
const overlay = @import("overlay.zig");

/// The size the window opens with, and the smallest it can be made: the text fits from here up.
const width = 800;
const height = 450;
// Render-only colours (0xRRGGBBAA): the mesh carries part ids, the client picks the colours.
const background = 0x0E1414FF; // near-black teal
const herb_stem_rgba = 0x5E8C31FF; // green
const wood_stem_rgba = 0x785C40FF; // brown, for every class but a herb
const head_rgba = 0xE8B21CFF; // sunflower yellow
const unknown_part_rgba = 0xC8A878FF; // sand, for a part a newer library adds
const wire_rgba = 0x0E141466;

/// The sunflower, set field by field on a herb.
const sunflower = [_]struct { flora.Field, f64 }{
    .{ .form_trunk_len, 40 },
    .{ .form_base_r, 1.2 },
    .{ .form_angle, 50 },
    .{ .foliage_per_tip, 8 },
    .{ .foliage_size, 5 },
};

const Exhibit = species_file.Exhibit;

/// The one way to call the client; a species file is optional.
const usage = "usage: flora-client [species.json]";
// The exit codes `sampler` has for the same mistakes.
const exit_invalid = 1;
const exit_usage = 2;
/// The longest species file that is read: far more than every field takes.
const file_size_max: std.Io.Limit = .limited(1024 * 1024);

/// Up: meshes are Y up, and the plant turns around this axis.
const up_axis: rl.Vector3 = .{ .x = 0, .y = 1, .z = 0 };
// The camera looks at half the height of the plant it was set for, from `camera_back` of its height
// out on x and z and `camera_up` of it up.
const camera_back = 1.25;
const camera_up = 0.6;
const camera_fovy = 45;
const grid_slices = 10;
const grid_spacing = 10; // centimetres

pub fn main(init: std.process.Init) !void {
    // Before the window: a file with mistakes opens none.
    const from_file = try exhibitFromArguments(init);
    defer if (from_file) |exhibit| exhibit.species.deinit();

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
    // The file's plant comes first; without a file its place holds nothing, and is left out.
    const places = [_]?Exhibit{ from_file, .{ .species = herb, .class = .herb }, .{ .species = pine, .class = .conifer } };
    const exhibits = if (from_file == null) places[1..] else places[0..];
    var on_show: usize = 0;
    var menu_open = true;
    // The slider the mouse holds, by its place in `sliders.all`.
    var held: ?usize = null;

    const card_shader = try cards.CardShader.init();
    defer card_shader.deinit();
    var drawing = try Drawing.of(exhibits[on_show].?);
    defer drawing.deinit();
    var camera = cameraFor(drawing.height);

    const world = ecs.init();
    defer _ = ecs.fini(world);
    sim.register(world);
    const plant = sim.spawnPlant(world);

    // Esc is in the key table like every other key.
    rl.setExitKey(.null);
    while (!rl.windowShouldClose()) {
        var switched = false;
        var grew = false;
        for (keys.bindings) |binding| if (keys.pressed(binding)) switch (binding.action) {
            .step => |step| grew = stepped(exhibits[on_show].?.species, step.field, step.by) or grew,
            .next_exhibit => {
                on_show = (on_show + 1) % exhibits.len;
                switched = true;
            },
            // Not toggleBorderlessWindowed: under GNOME it never gives the window its old size back.
            .toggle_fullscreen => rl.toggleFullscreen(),
            .toggle_menu => menu_open = !menu_open,
            .quit => return,
        };
        const shown = exhibits[on_show].?;
        // Another plant may not have the slider that was held.
        if (switched or rl.isMouseButtonReleased(.left)) held = null;
        if (rl.isMouseButtonPressed(.left)) held = overlay.sliderUnderMouse(shown.species);
        if (held) |index| grew = sliders.all[index].moveTo(shown.species, overlay.mouseAlong(index, shown.species)) or grew;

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
        overlay.draw(shown.species, menu_open);
    }
}

/// The species of the file the command line names, or null when it names none. Bad arguments and a
/// file that can't be used end the client here, with the reasons on stderr.
fn exhibitFromArguments(init: std.process.Init) !?Exhibit {
    const arena = init.arena.allocator();
    const arguments = try init.minimal.args.toSlice(arena);
    if (arguments.len <= 1) return null;
    var stderr_buffer: [1024]u8 = undefined;
    var stderr = std.Io.File.stderr().writer(init.io, &stderr_buffer);
    const complaints = &stderr.interface;
    if (arguments.len > 2) {
        try complaints.print("{s}\n", .{usage});
        try exitAfter(complaints, exit_usage);
    }
    const path = arguments[1];
    const json = std.Io.Dir.cwd().readFileAlloc(init.io, path, arena, file_size_max) catch |problem| {
        try complaints.print("cannot read {s}: {t}.\n", .{ path, problem });
        try exitAfter(complaints, exit_invalid);
    };
    return species_file.load(init.gpa, json, complaints) catch |problem| switch (problem) {
        error.Refused => try exitAfter(complaints, exit_invalid),
        else => problem,
    };
}

/// Ends the client once the complaints are out on stderr.
fn exitAfter(complaints: *std.Io.Writer, code: u8) std.Io.Writer.Error!noreturn {
    try complaints.flush();
    std.process.exit(code);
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
            .wood = try modelOf(mesh, if (exhibit.class == .herb) herb_stem_rgba else wood_stem_rgba),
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
