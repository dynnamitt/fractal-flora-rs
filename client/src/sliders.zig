//! The sliders: which fields have one, and where a value sits on its track. Knows nothing about
//! rendering, so it tests headless.
const std = @import("std");
const flora = @import("flora");

/// A slider sets one number field, over the whole of its hard range.
pub const Slider = struct {
    label: [:0]const u8,
    field: flora.Field,
    /// How many stops there are from one whole number to the next.
    stops_per_unit: f64,

    /// Whether `species` has the field: a foliage slider only shows for the kinds that have it.
    pub fn fits(slider: Slider, species: *const flora.Species) bool {
        return !std.math.isNan(species.getNumber(slider.field));
    }

    /// How far along its track the knob sits, from 0 to 1.
    pub fn fraction(slider: Slider, species: *const flora.Species) f32 {
        const range = flora.hardRange(slider.field).?;
        return @floatCast((species.getNumber(slider.field) - range.lowest) / (range.highest - range.lowest));
    }

    /// The value at `at` along the track, on the nearest stop; an `at` off either end gives that end.
    pub fn valueAt(slider: Slider, at: f32) f64 {
        const range = flora.hardRange(slider.field).?;
        const value = std.math.lerp(range.lowest, range.highest, @as(f64, std.math.clamp(at, 0, 1)));
        return std.math.clamp(@round(value * slider.stops_per_unit) / slider.stops_per_unit, range.lowest, range.highest);
    }

    /// Moves the knob to `at` along the track. Returns whether the value changed, so the plant has to
    /// grow again.
    pub fn moveTo(slider: Slider, species: *flora.Species, at: f32) bool {
        const value = slider.valueAt(at);
        if (value == species.getNumber(slider.field)) return false;
        species.setNumber(slider.field, value) catch return false;
        return true;
    }
};

/// Every slider, top to bottom.
pub const all = [_]Slider{
    .{ .label = "Droop", .field = .world_gravity, .stops_per_unit = 20 },
    .{ .label = "Needles", .field = .foliage_density, .stops_per_unit = 2 },
    .{ .label = "Leaves", .field = .foliage_per_tip, .stops_per_unit = 1 },
};
const droop = all[0];
const needles = all[1];
const leaves = all[2];

test "a slider reaches both ends of the hard range, and no further" {
    for (all) |slider| {
        const range = flora.hardRange(slider.field).?;
        for ([_]f32{ -3, 0 }) |at| try std.testing.expectEqual(range.lowest, slider.valueAt(at));
        for ([_]f32{ 1, 3 }) |at| try std.testing.expectEqual(range.highest, slider.valueAt(at));
    }
}

test "every stop is a value the library accepts" {
    const herb = flora.Species.init(.herb);
    defer herb.deinit();
    try herb.setChoice(.foliage_kind, .foliage_kind_mixed);
    for (all) |slider| for (0..101) |percent| {
        try herb.setNumber(slider.field, slider.valueAt(@as(f32, @floatFromInt(percent)) / 100));
    };
}

test "the knob sits where it was let go, and staying there grows nothing" {
    const herb = flora.Species.init(.herb);
    defer herb.deinit();
    try std.testing.expect(leaves.moveTo(herb, 0.5));
    try std.testing.expectEqual(8, herb.getNumber(.foliage_per_tip));
    try std.testing.expectEqual(0.5, leaves.fraction(herb));
    // Less than half a leaf away.
    try std.testing.expect(!leaves.moveTo(herb, 0.51));
}

test "the foliage sliders follow the kind" {
    const kinds = [_]struct { flora.Choice, bool, bool }{
        .{ .foliage_kind_needles, true, false },
        .{ .foliage_kind_leaves, false, true },
        .{ .foliage_kind_mixed, true, true },
        .{ .foliage_kind_none, false, false },
    };
    const herb = flora.Species.init(.herb);
    defer herb.deinit();
    for (kinds) |kind| {
        try herb.setChoice(.foliage_kind, kind[0]);
        try std.testing.expect(droop.fits(herb));
        try std.testing.expectEqual(kind[1], needles.fits(herb));
        try std.testing.expectEqual(kind[2], leaves.fits(herb));
    }
}
