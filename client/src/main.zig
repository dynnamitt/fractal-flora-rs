const std = @import("std");
const rl = @import("raylib");
const ecs = @import("zflecs");
const sim = @import("sim");
const flora = @import("flora");
const sliders = @import("sliders");
const species_file = @import("species_file");
const Thinning = @import("thinning").Thinning;
const cards = @import("cards.zig");
const drawings = @import("drawing.zig");
const keys = @import("keys.zig");
const overlay = @import("overlay.zig");
const snapshots = @import("snapshots.zig");

const Drawing = drawings.Drawing;

/// The size the window opens with, and the smallest it can be made: the text fits from here up.
const width = 800;
const height = 450;
const background = 0x0E1414FF; // near-black teal

/// The sunflower, set field by field on a herb.
const sunflower = [_]struct { flora.Field, f64 }{
    .{ .form_trunk_len, 40 },
    .{ .form_base_r, 1.2 },
    .{ .form_angle, 50 },
    .{ .foliage_per_tip, 8 },
    .{ .foliage_size, 5 },
};

const Exhibit = species_file.Exhibit;

const usage =
    \\usage: flora-client [species.json]
    \\       flora-client --snapshots <folder> <turns> <size> [--cards <one-in> <widen>] <species.json>...
;
const snapshots_flag = "--snapshots";
const cards_flag = "--cards";
// The exit codes `sampler` has for the same mistakes.
const exit_invalid = 1;
const exit_usage = 2;
/// The longest species file that is read: far more than every field takes.
const file_size_max: std.Io.Limit = .limited(1024 * 1024);

// The camera looks at half the height of the plant it was set for, from `camera_back` of its height
// out on x and z and `camera_up` of it up.
const camera_back = 1.25;
const camera_up = 0.6;
const camera_fovy = 45;
const grid_slices = 10;
const grid_spacing = 10; // centimetres

pub fn main(init: std.process.Init) !void {
    var stderr_buffer: [1024]u8 = undefined;
    var stderr = std.Io.File.stderr().writer(init.io, &stderr_buffer);
    const complaints = &stderr.interface;
    const arguments = (try init.minimal.args.toSlice(init.arena.allocator()))[1..];
    if (arguments.len > 0 and std.mem.eql(u8, arguments[0], snapshots_flag)) return takeSnapshots(init, arguments[1..], complaints);
    if (arguments.len > 1) try exitWithUsage(complaints);

    // Before the window: a file with mistakes opens none.
    const from_file = if (arguments.len == 1) try exhibitFrom(init, arguments[0], complaints) else null;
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
    var drawing = try Drawing.of(init.gpa, exhibits[on_show].?, .{});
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
            const next = try Drawing.of(init.gpa, shown, .{});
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

/// Draws every species file in `arguments` from all sides, into one picture each.
fn takeSnapshots(init: std.process.Init, arguments: []const [:0]const u8, complaints: *std.Io.Writer) !void {
    const arena = init.arena.allocator();
    if (arguments.len < 4) try exitWithUsage(complaints);
    const turns = std.fmt.parseInt(u8, arguments[1], 10) catch 0;
    const size = std.fmt.parseInt(u16, arguments[2], 10) catch 0;
    if (turns == 0 or size == 0) try exitWithUsage(complaints);
    const rest = arguments[3..];
    const thins = std.mem.eql(u8, rest[0], cards_flag);
    const paths = if (thins) rest[@min(3, rest.len)..] else rest;
    if (paths.len == 0) try exitWithUsage(complaints);
    const thinning: Thinning = if (thins) Thinning.parse(rest[1], rest[2]) orelse try exitWithUsage(complaints) else .{};

    // Every file is read before the first picture, so one with mistakes stops the run at once.
    const shots = try arena.alloc(snapshots.Shot, paths.len);
    for (shots, paths) |*shot, path| shot.* = .{
        .exhibit = try exhibitFrom(init, path, complaints),
        .picture_path = try std.fmt.allocPrintSentinel(arena, "{s}/{s}.png", .{ arguments[0], std.fs.path.stem(path) }, 0),
    };
    defer for (shots) |shot| shot.exhibit.species.deinit();
    try snapshots.take(init.gpa, shots, turns, size, thinning);
}

/// The species of the file at `path`. A file that can't be used ends the client here, with the
/// reasons on stderr.
fn exhibitFrom(init: std.process.Init, path: []const u8, complaints: *std.Io.Writer) !Exhibit {
    const json = std.Io.Dir.cwd().readFileAlloc(init.io, path, init.arena.allocator(), file_size_max) catch |problem| {
        try complaints.print("cannot read {s}: {t}.\n", .{ path, problem });
        try exitAfter(complaints, exit_invalid);
    };
    return species_file.load(init.gpa, json, complaints) catch |problem| switch (problem) {
        error.Refused => try exitAfter(complaints, exit_invalid),
        else => problem,
    };
}

fn exitWithUsage(complaints: *std.Io.Writer) std.Io.Writer.Error!noreturn {
    try complaints.print("{s}\n", .{usage});
    try exitAfter(complaints, exit_usage);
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

/// The plant turned `yaw` degrees around +Y, with its wires, its foliage and a grid on the ground.
fn drawPlant(camera: rl.Camera3D, drawing: Drawing, card_shader: cards.CardShader, yaw: f32) void {
    rl.beginMode3D(camera);
    defer rl.endMode3D();
    drawing.draw(card_shader, yaw);
    drawing.drawWires(yaw);
    rl.drawGrid(grid_slices, grid_spacing);
}

/// A camera that frames a plant this high: it looks at half its height from out on the diagonal.
fn cameraFor(plant_height: f32) rl.Camera3D {
    return .{
        .position = .{ .x = plant_height * camera_back, .y = plant_height * camera_up, .z = plant_height * camera_back },
        .target = .{ .x = 0, .y = plant_height / 2, .z = 0 },
        .up = drawings.up_axis,
        .fovy = camera_fovy,
        .projection = .perspective,
    };
}
