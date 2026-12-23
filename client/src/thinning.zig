//! Fewer, wider cards: what a cheap far version of a plant is drawn with. Knows nothing about
//! rendering, so it tests headless.
const std = @import("std");
const flora = @import("flora");

/// Which cards of a plant are drawn, and how wide. By default all of them, as the library made them.
pub const Thinning = struct {
    /// Keeps every `one_in`-th card, by its place in the mesh: 0, `one_in`, twice `one_in` and so on.
    one_in: u32 = 1,
    /// How many times as wide each kept card is.
    widen: f32 = 1,

    /// The thinning that two arguments give, or null when one of them is no number above 0.
    pub fn parse(one_in: []const u8, widen: []const u8) ?Thinning {
        const thinning: Thinning = .{
            .one_in = std.fmt.parseInt(u32, one_in, 10) catch return null,
            .widen = std.fmt.parseFloat(f32, widen) catch return null,
        };
        const usable = thinning.one_in > 0 and thinning.widen > 0 and std.math.isFinite(thinning.widen);
        return if (usable) thinning else null;
    }

    /// The kept cards of `cards`, widened. The caller frees them.
    pub fn of(thinning: Thinning, gpa: std.mem.Allocator, cards: []const flora.Card) std.mem.Allocator.Error![]flora.Card {
        const kept = try gpa.alloc(flora.Card, @divCeil(cards.len, thinning.one_in));
        for (kept, 0..) |*card, index| {
            card.* = cards[index * thinning.one_in];
            card.width *= thinning.widen;
        }
        return kept;
    }
};

test "one card in N is kept, by index from the first, and nothing but its width changes" {
    const conifer = flora.Species.init(.conifer);
    defer conifer.deinit();
    const mesh = conifer.generate();
    defer mesh.deinit();
    const all = mesh.cards();
    const thinning: Thinning = .{ .one_in = 4, .widen = 2.5 };
    const kept = try thinning.of(std.testing.allocator, all);
    defer std.testing.allocator.free(kept);
    // 7309 cards: the last one's index is a multiple of 4 too.
    try std.testing.expectEqual(1828, kept.len);
    for (kept, 0..) |card, index| {
        var expected = all[index * 4];
        expected.width *= 2.5;
        try std.testing.expectEqual(expected, card);
    }
}

test "without numbers of its own a thinning leaves every card as it is" {
    const herb = flora.Species.init(.herb);
    defer herb.deinit();
    const mesh = herb.generate();
    defer mesh.deinit();
    const kept = try (Thinning{}).of(std.testing.allocator, mesh.cards());
    defer std.testing.allocator.free(kept);
    try std.testing.expectEqualSlices(flora.Card, mesh.cards(), kept);
}

test "thinning by more than there are keeps the first card, and no cards stay none" {
    const herb = flora.Species.init(.herb);
    defer herb.deinit();
    const mesh = herb.generate();
    defer mesh.deinit();
    const thinning: Thinning = .{ .one_in = std.math.maxInt(u32) };
    for ([_][]const flora.Card{ mesh.cards(), &.{} }, [_]usize{ 1, 0 }) |cards, count| {
        const kept = try thinning.of(std.testing.allocator, cards);
        defer std.testing.allocator.free(kept);
        try std.testing.expectEqual(count, kept.len);
    }
}

test "a thinning is read from two numbers" {
    try std.testing.expectEqual(Thinning{ .one_in = 4, .widen = 2.5 }, Thinning.parse("4", "2.5"));
}

test "numbers that draw nothing sensible are refused" {
    for ([_][]const u8{ "0", "-1", "1.5", "four", "" }) |one_in| try std.testing.expectEqual(null, Thinning.parse(one_in, "1"));
    for ([_][]const u8{ "0", "-2", "nan", "inf", "1e99", "wide", "" }) |widen| try std.testing.expectEqual(null, Thinning.parse("1", widen));
}
