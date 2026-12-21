//! The flora library as Zig sees it: a species built in code, and its mesh.
//!
//! A thin layer over `flora.h`, which translate-c reads at build time: statuses become errors,
//! init and fini become methods, and the header's ids become Zig enums at compile time, so no
//! list of ids is written here. No raylib, so it tests headless.
const std = @import("std");
const c = @import("flora_c");

/// A class of plant: `.herb` for `FloraClass_HERB`.
pub const Class = Ids(c.FloraClass, "FloraClass_", .exhaustive);
/// A field, named after its path: `.form_trunk_len` for `form.trunkLen`.
pub const Field = Ids(c.FloraField, "FloraField_", .exhaustive);
/// What a choice field holds: `.phyllo_golden` for `form.phyllo`.
pub const Choice = Ids(c.FloraChoice, "FloraChoice_", .exhaustive);
/// The lowest and highest value a number field accepts.
pub const Range = c.FloraRange;
/// What a set did. Non-exhaustive: a newer library may answer with a status this build doesn't know.
pub const Status = Ids(c.FloraStatus, "FloraStatus_", .nonexhaustive);
/// What a vertex belongs to. Non-exhaustive: later parts of the library add parts.
pub const Part = Ids(c.FloraPart, "FloraPart_", .nonexhaustive);

/// One needle, leaf or bud: a line with a width, for a shader to turn toward the camera.
/// Its array is a vertex buffer as it is; `part` holds the byte of a `Part`.
pub const Card = c.FloraCard;

/// Why a set was refused; `Species.errorText` says it in a full sentence.
pub const Error = error{ OutOfRange, NotInKind, WrongType, BadId, UnknownStatus };

/// A species being built. Its pointer is the library's `FloraSpecies`.
pub const Species = opaque {
    /// A species of `class` that sets nothing of its own. Give it back with `deinit`.
    pub fn init(class: Class) *Species {
        // NULL only for an id that names no class, and a `Class` always names one.
        return @ptrCast(c.flora_species_init(@backingInt(class)).?);
    }

    /// Gives the species back to the library.
    pub fn deinit(species: *Species) void {
        c.flora_species_fini(@ptrCast(species));
    }

    /// Sets a number field; a refused value leaves the species as it was.
    pub fn setNumber(species: *Species, field: Field, value: f64) Error!void {
        return check(c.flora_species_set_number(@ptrCast(species), @backingInt(field), value));
    }

    /// A number field, with the class's values under the species' own; NaN for a field that isn't a number.
    pub fn getNumber(species: *const Species, field: Field) f64 {
        return c.flora_species_get_number(@ptrCast(species), @backingInt(field));
    }

    /// Sets a bool field; a refused value leaves the species as it was.
    pub fn setBool(species: *Species, field: Field, value: bool) Error!void {
        return check(c.flora_species_set_bool(@ptrCast(species), @backingInt(field), value));
    }

    /// A bool field, with the class's values under the species' own; false for a field that isn't a bool.
    pub fn getBool(species: *const Species, field: Field) bool {
        return c.flora_species_get_bool(@ptrCast(species), @backingInt(field));
    }

    /// Sets a choice field; a refused choice, such as another field's, leaves the species as it was.
    pub fn setChoice(species: *Species, field: Field, choice: Choice) Error!void {
        return check(c.flora_species_set_choice(@ptrCast(species), @backingInt(field), @backingInt(choice)));
    }

    /// A choice field, with the class's values under the species' own; null for a field that isn't a choice.
    pub fn getChoice(species: *const Species, field: Field) ?Choice {
        const choice: Choice = @fromBackingInt(c.flora_species_get_choice(@ptrCast(species), @backingInt(field)));
        return if (choice == .not_a_choice) null else choice;
    }

    /// Takes a field of any type out of the species, so its class's value shows.
    pub fn unset(species: *Species, field: Field) Error!void {
        return check(c.flora_species_unset(@ptrCast(species), @backingInt(field)));
    }

    /// The last refused set or unset's message, valid until the next call on this species; null after one that was accepted.
    pub fn errorText(species: *const Species) ?[:0]const u8 {
        const message: ?[*:0]const u8 = c.flora_species_error(@ptrCast(species));
        return if (message) |text| std.mem.span(text) else null;
    }

    /// The species' mesh. Give it back with `Mesh.deinit`.
    pub fn generate(species: *const Species) Mesh {
        return .{ .raw = c.flora_gen(@ptrCast(species)) };
    }
};

/// The hard range of a number field, the same for every species; null for a field that isn't a number.
pub fn hardRange(field: Field) ?Range {
    const range = c.flora_field_hard_range(@backingInt(field));
    return if (std.math.isNan(range.lowest)) null else range;
}

/// A mesh from the library: `f32`, Y up, centimetres, counter-clockwise front faces.
/// Its arrays belong to the library until `deinit`.
pub const Mesh = struct {
    raw: c.FloraMesh,

    /// Three floats per vertex: x, y, z.
    pub fn positions(mesh: Mesh) []const f32 {
        return items(f32, mesh.raw.positions, mesh.raw.vertex_count * 3);
    }

    /// Three floats per vertex: the unit normal.
    pub fn normals(mesh: Mesh) []const f32 {
        return items(f32, mesh.raw.normals, mesh.raw.vertex_count * 3);
    }

    /// One part per vertex.
    pub fn parts(mesh: Mesh) []const Part {
        // `Part` is an enum over the header's `uint8_t`: the same bytes.
        return items(Part, @ptrCast(mesh.raw.parts), mesh.raw.vertex_count);
    }

    /// Three vertex indices per triangle.
    pub fn indices(mesh: Mesh) []const u32 {
        return items(u32, mesh.raw.indices, mesh.raw.index_count);
    }

    /// The needles, leaves and buds, which no triangle belongs to.
    pub fn cards(mesh: Mesh) []const Card {
        return items(Card, mesh.raw.cards, mesh.raw.card_count);
    }

    /// Gives the mesh back to the library; its slices are not read after.
    pub fn deinit(mesh: Mesh) void {
        c.flora_mesh_unload(mesh.raw);
    }
};

/// `count` items from a C pointer; with none, the pointer may be NULL and is never read.
fn items(comptime T: type, pointer: [*c]const T, count: u32) []const T {
    return if (count == 0) &.{} else pointer[0..count];
}

/// The error for a status, or nothing for `ok`.
fn check(status: c.FloraStatus) Error!void {
    return switch (@as(Status, @fromBackingInt(status))) {
        .ok => {},
        .out_of_range => error.OutOfRange,
        .not_in_kind => error.NotInKind,
        .wrong_type => error.WrongType,
        .bad_id => error.BadId,
        _ => error.UnknownStatus,
    };
}

/// An enum over the header's `<prefix>NAME` constants, named in lower case: `.form_depth` for
/// `FloraField_FORM_DEPTH`. The header is the one list; this reads it at compile time.
fn Ids(comptime Int: type, comptime prefix: []const u8, comptime mode: std.lang.Type.Enum.Mode) type {
    comptime {
        @setEvalBranchQuota(100_000);
        var names: []const [:0]const u8 = &.{};
        var values: []const Int = &.{};
        for (@typeInfo(c).@"struct".decl_names) |decl| {
            if (!std.mem.startsWith(u8, decl, prefix)) continue;
            const upper = decl[prefix.len..];
            var lower: [upper.len:0]u8 = undefined;
            _ = std.ascii.lowerString(&lower, upper);
            const name = lower;
            names = names ++ .{&name};
            values = values ++ .{@as(Int, @field(c, decl))};
        }
        return @Enum(Int, mode, names, values);
    }
}

test "a herb reads back the stem length it was given" {
    const herb = Species.init(.herb);
    defer herb.deinit();
    try herb.setNumber(.form_trunk_len, 30);
    try std.testing.expectEqual(30, herb.getNumber(.form_trunk_len));
}

test "each seed grows another plant" {
    const herb = Species.init(.herb);
    defer herb.deinit();
    const first = herb.generate();
    defer first.deinit();
    try herb.setNumber(.seed, herb.getNumber(.seed) + 1);
    const second = herb.generate();
    defer second.deinit();
    try std.testing.expect(!std.mem.eql(f32, first.positions(), second.positions()));
}

test "a refused set is an error with its message, and the old value stays" {
    const herb = Species.init(.herb);
    defer herb.deinit();
    const depth = herb.getNumber(.form_depth);
    try std.testing.expectError(error.OutOfRange, herb.setNumber(.form_depth, 14));
    try std.testing.expectEqualStrings("form.depth = 14 is outside the hard range 1–12.", herb.errorText().?);
    try std.testing.expectEqual(depth, herb.getNumber(.form_depth));
    try std.testing.expectError(error.WrongType, herb.setNumber(.wood_domes, 1));
    try std.testing.expectError(error.NotInKind, herb.setNumber(.foliage_years, 2));
}

test "bools and choices read back; one of another field is refused" {
    const herb = Species.init(.herb);
    defer herb.deinit();
    try herb.setBool(.wood_domes, true);
    try std.testing.expect(herb.getBool(.wood_domes));
    try herb.setChoice(.form_phyllo, .phyllo_decussate);
    try std.testing.expectEqual(Choice.phyllo_decussate, herb.getChoice(.form_phyllo).?);
    try std.testing.expectError(error.WrongType, herb.setChoice(.form_phyllo, .taper_stepped));
    try std.testing.expectEqual(null, herb.getChoice(.form_depth));
}

test "a herb without leaf fields of its own can grow needles" {
    const herb = Species.init(.herb);
    defer herb.deinit();
    try herb.setNumber(.foliage_per_tip, 3);
    try std.testing.expectError(error.NotInKind, herb.setChoice(.foliage_kind, .foliage_kind_needles));
    try herb.unset(.foliage_per_tip);
    try herb.setChoice(.foliage_kind, .foliage_kind_needles);
    try std.testing.expect(herb.getNumber(.foliage_density) > 0);
}

test "a number field has a hard range, another field has none" {
    const gravity = hardRange(.world_gravity).?;
    try std.testing.expectEqual(-0.5, gravity.lowest);
    try std.testing.expectEqual(1.5, gravity.highest);
    try std.testing.expectEqual(null, hardRange(.wood_domes));
}

test "the mesh crosses whole" {
    const herb = Species.init(.herb);
    defer herb.deinit();
    const mesh = herb.generate();
    defer mesh.deinit();
    const vertex_count = mesh.positions().len / 3;
    try std.testing.expect(vertex_count > 0 and mesh.indices().len % 3 == 0);
    try std.testing.expectEqual(vertex_count, mesh.parts().len);
    for (mesh.indices()) |index| try std.testing.expect(index < vertex_count);
    for (mesh.parts()) |part| try std.testing.expect(part == .stem or part == .head);
}

test "a card is 32 bytes, laid out as the card shader reads it" {
    try std.testing.expectEqual(32, @sizeOf(Card));
    // `cards.zig` reads the four bytes from `part` on as one attribute, so their order counts.
    const bytes = [_]usize{ @offsetOf(Card, "part"), @offsetOf(Card, "year"), @offsetOf(Card, "shade"), @offsetOf(Card, "fading") };
    try std.testing.expectEqualSlices(usize, &.{ 28, 29, 30, 31 }, &bytes);
}

test "a conifer's cards are needles and buds, a herb's are leaves" {
    const conifer = Species.init(.conifer);
    defer conifer.deinit();
    const needled = conifer.generate();
    defer needled.deinit();
    try std.testing.expectEqual(7309, needled.cards().len);
    for (needled.cards()) |card| {
        const part: Part = @fromBackingInt(card.part);
        try std.testing.expect(part == .needle or part == .bud);
    }
    const herb = Species.init(.herb);
    defer herb.deinit();
    const leafy = herb.generate();
    defer leafy.deinit();
    try std.testing.expect(leafy.cards().len > 0);
    for (leafy.cards()) |card| try std.testing.expectEqual(Part.leaf, @as(Part, @fromBackingInt(card.part)));
}

test "a status this build doesn't know is an error, not a crash" {
    try std.testing.expectError(error.UnknownStatus, check(99));
}
