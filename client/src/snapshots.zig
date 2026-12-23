//! Pictures of plants for a program to measure: straight from the side, with no perspective, menu, wires
//! or grid, on a transparent background.
const std = @import("std");
const rl = @import("raylib");
const Thinning = @import("thinning").Thinning;
const cards = @import("cards.zig");
const drawings = @import("drawing.zig");
const species_file = @import("species_file");

/// One plant, and where its picture goes.
pub const Shot = struct { exhibit: species_file.Exhibit, picture_path: [:0]const u8 };

/// How far the camera stands back, in reaches of the plant: far enough for all of it to be in front.
const camera_back = 2;

/// Writes one picture for every shot: a row of `turns` square views, `size` pixels a side, each turned
/// one step further around. In every view the plant stands in the middle, and the view reaches as far
/// as the plant does, so a view doesn't tell how big the plant is. A thinned plant is framed like
/// the whole one, by the tips of its cards: very wide cards can be cut off at the edge of the view.
pub fn take(gpa: std.mem.Allocator, shots: []const Shot, turns: u8, size: u16, thinning: Thinning) !void {
    rl.setTraceLogLevel(.warning);
    rl.setConfigFlags(.{ .window_hidden = true });
    rl.initWindow(size, size, "flora-client");
    defer rl.closeWindow();
    const card_shader = try cards.CardShader.init();
    defer card_shader.deinit();
    const canvas = try rl.loadRenderTexture(size, size);
    defer rl.unloadRenderTexture(canvas);

    for (shots) |shot| {
        const drawing = try drawings.Drawing.of(gpa, shot.exhibit, thinning);
        defer drawing.deinit();
        const picture = rl.genImageColor(@as(i32, turns) * size, size, .blank);
        defer rl.unloadImage(picture);
        for (0..turns) |turn| {
            const yaw = 360 * @as(f32, @floatFromInt(turn)) / @as(f32, @floatFromInt(turns));
            drawView(canvas, drawing, card_shader, yaw);
            const view = try rl.loadImageFromTexture(canvas.texture);
            defer rl.unloadImage(view);
            place(view, picture, turn);
        }
        if (!rl.exportImage(picture, shot.picture_path)) return error.PictureNotWritten;
    }
}

/// Draws the plant into `canvas`, seen level from +Z.
fn drawView(canvas: rl.RenderTexture2D, drawing: drawings.Drawing, card_shader: cards.CardShader, yaw: f32) void {
    canvas.begin();
    defer canvas.end();
    rl.clearBackground(.blank);
    rl.beginMode3D(.{
        .position = .{ .x = 0, .y = 0, .z = drawing.reach * camera_back },
        .target = .{ .x = 0, .y = 0, .z = 0 },
        .up = drawings.up_axis,
        // With no perspective this is how many centimetres the view is high.
        .fovy = drawing.reach * 2,
        .projection = .orthographic,
    });
    defer rl.endMode3D();
    drawing.draw(card_shader, yaw);
}

/// Copies `view` into its place in the row of `picture`, the right way up: a texture's first row of
/// pixels is its bottom one. Both hold four bytes per pixel.
fn place(view: rl.Image, picture: rl.Image, turn: usize) void {
    const size: usize = @intCast(view.width);
    const width: usize = @intCast(picture.width);
    const from: [*]const [4]u8 = @ptrCast(view.data);
    const to: [*][4]u8 = @ptrCast(picture.data);
    for (0..size) |y| @memcpy(to[y * width + turn * size ..][0..size], from[(size - 1 - y) * size ..][0..size]);
}
