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

    /// The thinning that two arguments give, or null unless both are finite numbers above 0.
    pub fn parse(one_in: []const u8, widen: []const u8) ?Thinning {
        const thinning: Thinning = .{
            .one_in = std.fmt.parseInt(u32, one_in, 10) catch return null,
            .widen = std.fmt.parseFloat(f32, widen) catch return null,
        };
        const usable = thinning.one_in > 0 and thinning.widen > 0 and std.math.isFinite(thinning.widen);
        return if (usable) thinning else null;
    }

    /// The kept cards of `cards`, widened. The caller frees them.
    pub fn thinned(thinning: Thinning, gpa: std.mem.Allocator, cards: []const flora.Card) std.mem.Allocator.Error![]flora.Card {
        const kept = try gpa.alloc(flora.Card, @divCeil(cards.len, thinning.one_in));
        for (kept, 0..) |*card, index| {
            card.* = cards[index * thinning.one_in];
            card.width *= thinning.widen;
        }
        return kept;
    }
};

/// Nine cards, told apart by their year; each is as wide as its year and one more.
const nine_cards = cards: {
    var cards: [9]flora.Card = @splat(std.mem.zeroes(flora.Card));
    for (&cards, 0..) |*card, year| {
        card.year = year;
        card.width = year + 1;
    }
    break :cards cards;
};

test "one card in N is kept, by index from the first, and widened" {
    const cases = [_]struct { thinning: Thinning, cards: []const flora.Card, years: []const u8, widths: []const f32 }{
        .{ .thinning = .{ .one_in = 4, .widen = 2.5 }, .cards = &nine_cards, .years = &.{ 0, 4, 8 }, .widths = &.{ 2.5, 12.5, 22.5 } },
        // The last card's index is no multiple of 4.
        .{ .thinning = .{ .one_in = 4 }, .cards = nine_cards[0..8], .years = &.{ 0, 4 }, .widths = &.{ 1, 5 } },
        .{ .thinning = .{ .one_in = std.math.maxInt(u32) }, .cards = &nine_cards, .years = &.{0}, .widths = &.{1} },
        .{ .thinning = .{ .one_in = 4 }, .cards = &.{}, .years = &.{}, .widths = &.{} },
    };
    for (cases) |case| {
        const kept = try case.thinning.thinned(std.testing.allocator, case.cards);
        defer std.testing.allocator.free(kept);
        try std.testing.expectEqual(case.years.len, kept.len);
        for (kept, case.years, case.widths) |card, year, width| {
            try std.testing.expectEqual(year, card.year);
            try std.testing.expectEqual(width, card.width);
        }
    }
}

test "without numbers of its own a thinning leaves every card as it is" {
    const kept = try (Thinning{}).thinned(std.testing.allocator, &nine_cards);
    defer std.testing.allocator.free(kept);
    try std.testing.expectEqualSlices(flora.Card, &nine_cards, kept);
}

test "a thinning is read from two numbers" {
    try std.testing.expectEqual(Thinning{ .one_in = 4, .widen = 2.5 }, Thinning.parse("4", "2.5"));
}

test "numbers that draw nothing sensible are refused" {
    for ([_][]const u8{ "0", "-1", "1.5", "four", "" }) |one_in| try std.testing.expectEqual(null, Thinning.parse(one_in, "1"));
    for ([_][]const u8{ "0", "-2", "nan", "inf", "1e99", "wide", "" }) |widen| try std.testing.expectEqual(null, Thinning.parse("1", widen));
}
