//! What is drawn over the plant: its numbers, the key menu, the sliders and the last refusal. The
//! text grows with the window, and everything is laid out from its height.
const std = @import("std");
const rl = @import("raylib");
const flora = @import("flora");
const sliders = @import("sliders");
const keys = @import("keys.zig");

const text_rgba = 0xC8A878FF; // sand
const track_rgba = 0x4A4234FF; // the same, dimmed
const refused_rgba = 0xE4572EFF;

const font_size_min = 20;
/// The window's shorter side is this many times the text's height, so the text stays readable on a big screen.
const lines_per_side = 45;
const margin = 16;
const line_buffer_length = 160;
// In text heights.
const row_height = 1.2;
const key_column_width = 4;
const track_width = 10;
const track_thickness = 0.2;
const knob_radius = 0.4;

/// Draws the overlay over the finished picture of `species`.
pub fn draw(species: *const flora.Species, menu_open: bool) void {
    drawNumbers(species);
    drawMenu(menu_open);
    for (sliders.all, 0..) |slider, index| if (slider.fits(species)) drawSlider(slider, index, species);
    if (species.errorText()) |refused| drawLine(refused, margin, rl.getScreenHeight() - margin - fontSize(), refused_rgba);
}

/// The slider the mouse is on, by its place in `sliders.all`.
pub fn sliderUnderMouse(species: *const flora.Species) ?usize {
    for (sliders.all, 0..) |slider, index| {
        if (!slider.fits(species)) continue;
        // The knob reaches out over the ends of the track, and is easier to hit with some room.
        const reach = inTextHeights(knob_radius);
        const track = trackOf(index, species);
        const target: rl.Rectangle = .{ .x = track.x - reach, .y = track.y - reach, .width = track.width + 2 * reach, .height = track.height + 2 * reach };
        if (rl.checkCollisionPointRec(rl.getMousePosition(), target)) return index;
    }
    return null;
}

/// How far along the track of slider `index` the mouse is: 0 at its left end, 1 at its right.
pub fn mouseAlong(index: usize, species: *const flora.Species) f32 {
    const track = trackOf(index, species);
    return (rl.getMousePosition().x - track.x) / track.width;
}

/// The numbers the keys change.
fn drawNumbers(species: *const flora.Species) void {
    var buffer: [line_buffer_length]u8 = undefined;
    const numbers = std.fmt.bufPrintSentinel(&buffer, "form.trunkLen = {d} cm  form.depth = {d}  seed = {d}", .{
        species.getNumber(.form_trunk_len),
        species.getNumber(.form_depth),
        species.getNumber(.seed),
    }, 0) catch "form.trunkLen";
    drawLine(numbers, margin, margin, text_rgba);
}

/// Every key and what it does; a closed menu keeps the row of the key that opens it.
fn drawMenu(open: bool) void {
    var row: usize = 1;
    for (keys.bindings) |binding| {
        if (!open and binding.action != .toggle_menu) continue;
        drawLine(binding.key_name, margin, rowTop(row), text_rgba);
        drawLine(binding.does, margin + key_column_width * fontSize(), rowTop(row), text_rgba);
        row += 1;
    }
}

fn drawSlider(slider: sliders.Slider, index: usize, species: *const flora.Species) void {
    const track = trackOf(index, species);
    var buffer: [line_buffer_length]u8 = undefined;
    const label = std.fmt.bufPrintSentinel(&buffer, "{s} {d}", .{ slider.label, species.getNumber(slider.field) }, 0) catch slider.label;
    drawLine(label, @trunc(track.x), rowTop(labelRow(index, species)), text_rgba);
    rl.drawRectangleRec(track, rl.getColor(track_rgba));
    const knob: rl.Vector2 = .{ .x = track.x + track.width * slider.fraction(species), .y = track.y + track.height / 2 };
    rl.drawCircleV(knob, inTextHeights(knob_radius), rl.getColor(text_rgba));
}

/// The track of slider `index`, down the right side of the window.
fn trackOf(index: usize, species: *const flora.Species) rl.Rectangle {
    const track_row: f32 = @floatFromInt(rowTop(labelRow(index, species) + 1));
    const thickness = inTextHeights(track_thickness);
    const length = inTextHeights(track_width);
    return .{
        .x = @as(f32, @floatFromInt(rl.getScreenWidth() - margin)) - length,
        .y = track_row + (inTextHeights(1) - thickness) / 2,
        .width = length,
        .height = thickness,
    };
}

/// The row of a slider's label, with its track in the row under it: the sliders `species` has no
/// use for leave no gap.
fn labelRow(index: usize, species: *const flora.Species) usize {
    var row: usize = 1;
    for (sliders.all[0..index]) |above| row += if (above.fits(species)) 2 else 0;
    return row;
}

/// Where text row `row` starts, counted from the top.
fn rowTop(row: usize) i32 {
    return margin + @as(i32, @trunc(inTextHeights(row_height) * @as(f32, @floatFromInt(row))));
}

fn drawLine(line: [:0]const u8, x: i32, y: i32, rgba: u32) void {
    rl.drawText(line, x, y, fontSize(), rl.getColor(rgba));
}

/// `heights` times the text's height, in pixels.
fn inTextHeights(heights: f32) f32 {
    return heights * @as(f32, @floatFromInt(fontSize()));
}

/// The text's height in pixels: `font_size_min`, or more in a window big enough.
fn fontSize() i32 {
    const shorter_side = @min(rl.getScreenWidth(), rl.getScreenHeight());
    return @max(font_size_min, @divTrunc(shorter_side, lines_per_side));
}
