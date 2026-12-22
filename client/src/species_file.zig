//! Reads a species file, the JSON `sampler` reads, and sets each of its fields through the library,
//! which checks every value. No raylib, so it tests headless.
const std = @import("std");
const flora = @import("flora");

const Value = std.json.Value;
const Writer = std.Io.Writer;

/// The key that names the class: the one key a file must have.
const class_key = "class";
/// The module whose other fields depend on its kind.
const foliage_module = "foliage";
const kind_key = "kind";
/// The key of the species' own name: text, which the client has no use for.
const id_key = "id";
/// Keys the mesh doesn't need: read, then dropped, as `sampler` does.
const dropped_keys: std.StaticStringMap(void) = .initComptime(.{ .{"name"}, .{"bark"}, .{"lineage"}, .{"view"}, .{"bred"} });

/// A plant to show: its species, and its class, which decides the colour of the stems.
pub const Exhibit = struct { species: *flora.Species, class: flora.Class };

/// Why a file gives no species; for `Refused` the reasons are written.
pub const Error = error{Refused} || std.mem.Allocator.Error || Writer.Error;

/// The species that `json` describes; give it back with `Species.deinit`. A file with mistakes gets
/// all of them written to `refusals`, one sentence a line; broken JSON gets only the first.
pub fn load(gpa: std.mem.Allocator, json: []const u8, refusals: *Writer) Error!Exhibit {
    var arena_state: std.heap.ArenaAllocator = .init(gpa);
    defer arena_state.deinit();
    const arena = arena_state.allocator();

    var scanner: std.json.Scanner = .initCompleteInput(arena, json);
    var diagnostics: std.json.Diagnostics = .{};
    scanner.enableDiagnostics(&diagnostics);
    const value = std.json.parseFromTokenSourceLeaky(Value, arena, &scanner, .{}) catch |problem| {
        if (problem == error.OutOfMemory) return error.OutOfMemory;
        return refuse(refusals, "The JSON is broken at line {d} column {d}: {t}.", .{ diagnostics.getLine(), diagnostics.getColumn(), problem });
    };
    if (value != .object) return refuse(refusals, "A species is a JSON object.", .{});

    const class_value = value.object.get(class_key) orelse return refuse(refusals, "The species has no class.", .{});
    const class = named(flora.Class, class_value) orelse return refuse(refusals, "class can't be {f}.", .{std.json.fmt(class_value, .{})});
    const species = flora.Species.init(class);
    errdefer species.deinit();
    var setter: Setter = .{ .species = species, .arena = arena, .refusals = refusals };
    try setter.setSpecies(value.object);
    return if (setter.refused) error.Refused else .{ .species = species, .class = class };
}

fn refuse(refusals: *Writer, comptime sentence: []const u8, arguments: anytype) Error {
    try refusals.print(sentence ++ "\n", arguments);
    return error.Refused;
}

/// The item of the enum `T` that a JSON string names.
fn named(comptime T: type, value: Value) ?T {
    return if (value == .string) std.meta.stringToEnum(T, value.string) else null;
}

/// Sets a file's fields one by one, and goes on after a refusal, so every mistake is reported.
const Setter = struct {
    species: *flora.Species,
    arena: std.mem.Allocator,
    refusals: *Writer,
    refused: bool = false,

    fn setSpecies(setter: *Setter, keys: std.json.ObjectMap) Error!void {
        for (keys.keys(), keys.values()) |key, value| {
            if (std.mem.eql(u8, key, class_key) or dropped_keys.has(key)) continue;
            if (std.mem.eql(u8, key, id_key)) {
                if (value != .string and value != .null) try setter.reportValue(key, value);
            } else if (isModule(key)) {
                try setter.setModule(key, value);
            } else if (std.mem.findScalar(u8, key, '.') != null) {
                // `"form.depth": 6` spells a path, but no key of the format has a dot.
                try setter.report("{s} is not a field.", .{key});
            } else {
                _ = try setter.setField(key, value);
            }
        }
    }

    fn setModule(setter: *Setter, module: []const u8, fields: Value) Error!void {
        if (fields == .null) return;
        if (fields != .object) return setter.reportValue(module, fields);
        // The kind goes first: one set after another kind's fields is refused. If it is refused
        // itself, the other fields can't be judged.
        const kind = if (std.mem.eql(u8, module, foliage_module)) fields.object.get(kind_key) else null;
        if (kind) |value| {
            if (!try setter.setField(foliage_module ++ "." ++ kind_key, value)) return;
        }
        for (fields.object.keys(), fields.object.values()) |key, value| {
            if (kind != null and std.mem.eql(u8, key, kind_key)) continue;
            _ = try setter.setField(try std.fmt.allocPrint(setter.arena, "{s}.{s}", .{ module, key }), value);
        }
    }

    /// Sets the field at `path`; `null` leaves it to the class. Returns whether it was accepted.
    fn setField(setter: *Setter, path: []const u8, value: Value) Error!bool {
        const species = setter.species;
        const field = fieldAt(path) orelse {
            try setter.report("{s} is not a field.", .{path});
            return false;
        };
        const set = switch (value) {
            .null => return true,
            .bool => |flag| species.setBool(field, flag),
            .integer => |number| species.setNumber(field, @floatFromInt(number)),
            .float => |number| species.setNumber(field, number),
            // An integer too long for i64; the scanner let only digits through.
            .number_string => |digits| species.setNumber(field, std.fmt.parseFloat(f64, digits) catch unreachable),
            .string => |name| species.setChoice(field, choiceNamed(name) orelse {
                try setter.reportValue(path, value);
                return false;
            }),
            .array, .object => {
                try setter.reportValue(path, value);
                return false;
            },
        };
        set catch |problem| {
            try setter.report("{s}", .{species.errorText() orelse @errorName(problem)});
            return false;
        };
        return true;
    }

    /// Reports a value the library can't be asked about, as C has no setter for it.
    fn reportValue(setter: *Setter, path: []const u8, value: Value) Error!void {
        try setter.report("{s} can't be {f}.", .{ path, std.json.fmt(value, .{}) });
    }

    fn report(setter: *Setter, comptime sentence: []const u8, arguments: anytype) Error!void {
        setter.refused = true;
        try setter.refusals.print(sentence ++ "\n", arguments);
    }
};

/// Whether `key` holds fields: whether some field's path starts with it and a dot.
fn isModule(key: []const u8) bool {
    for (field_paths) |path| {
        const module, _ = std.mem.cutScalar(u8, path, '.') orelse continue;
        if (std.mem.eql(u8, key, module)) return true;
    }
    return false;
}

/// The field at a path of the species format, e.g. `form.trunkLen`.
fn fieldAt(path: []const u8) ?flora.Field {
    for (field_paths, std.enums.values(flora.Field)) |known, field| if (std.mem.eql(u8, path, known)) return field;
    return null;
}

/// Every field's path in the species format, in the order of `Field`: `form.trunkLen` for
/// `.form_trunk_len`. The header is the one list of fields; this reads it at compile time.
const field_paths = paths: {
    @setEvalBranchQuota(10_000);
    const fields = std.enums.values(flora.Field);
    var paths: [fields.len][]const u8 = undefined;
    for (&paths, fields) |*path, field| path.* = pathOf(@tagName(field));
    break :paths paths;
};

/// `form.trunkLen` for `form_trunk_len`: the first word is the module, the rest is one camel-case name.
fn pathOf(comptime name: []const u8) []const u8 {
    comptime {
        const module, const rest = std.mem.cutScalar(u8, name, '_') orelse return name;
        var words = std.mem.splitScalar(u8, rest, '_');
        var path: []const u8 = module ++ "." ++ words.first();
        while (words.next()) |word| path = path ++ .{std.ascii.toUpper(word[0])} ++ word[1..];
        return path;
    }
}

/// The choice with this name in the species format: the last word of the `Choice`, `golden` for
/// `.phyllo_golden`. No two fields share a name, and the library refuses another field's choice.
fn choiceNamed(name: []const u8) ?flora.Choice {
    for (std.enums.values(flora.Choice)) |choice| {
        if (choice == .not_a_choice) continue;
        _, const last_word = std.mem.cutScalarLast(u8, @tagName(choice), '_').?;
        if (std.mem.eql(u8, name, last_word)) return choice;
    }
    return null;
}

/// Expects `json` to be refused with exactly `reasons`.
fn expectRefused(reasons: []const u8, json: []const u8) !void {
    var written: Writer.Allocating = .init(std.testing.allocator);
    defer written.deinit();
    try std.testing.expectError(error.Refused, load(std.testing.allocator, json, &written.writer));
    try std.testing.expectEqualStrings(reasons, written.written());
}

/// Loads a species that must have no mistakes.
fn expectLoaded(json: []const u8) !Exhibit {
    var written: Writer.Allocating = .init(std.testing.allocator);
    defer written.deinit();
    const loaded = load(std.testing.allocator, json, &written.writer);
    try std.testing.expectEqualStrings("", written.written());
    return loaded;
}

test "the sunflower file sets its fields over its class" {
    const sunflower = try expectLoaded(@embedFile("sunflower.json"));
    defer sunflower.species.deinit();
    try std.testing.expectEqual(flora.Class.herb, sunflower.class);
    try std.testing.expectEqual(40, sunflower.species.getNumber(.form_trunk_len));
    try std.testing.expectEqual(1.2, sunflower.species.getNumber(.form_base_r));
    try std.testing.expectEqual(8, sunflower.species.getNumber(.foliage_per_tip));
    try std.testing.expect(sunflower.species.getBool(.wood_domes));
}

test "every field of the library has a path, and the file with every field has them all" {
    const every_field = @embedFile("every-field.json");
    const loaded = try expectLoaded(every_field);
    defer loaded.species.deinit();
    const parsed = try std.json.parseFromSlice(Value, std.testing.allocator, every_field, .{});
    defer parsed.deinit();
    for (field_paths) |path| {
        const module, const key = std.mem.cutScalar(u8, path, '.') orelse .{ "", path };
        const fields = if (module.len == 0) parsed.value.object else parsed.value.object.get(module).?.object;
        std.testing.expect(fields.contains(key)) catch |missing| {
            std.debug.print("{s} is not in every-field.json\n", .{path});
            return missing;
        };
    }
}

test "values of every type land in their fields" {
    const loaded = try expectLoaded(
        \\{"class":"conifer","seed":4294967295,"form":{"phyllo":"random","minR":null,"depth":5.0},"world":null,
        \\ "wood":{"domes":true,"taper":"stepped"},"foliage":{"buds":false,"perTip":2,"kind":"mixed"}}
    );
    const species = loaded.species;
    defer species.deinit();
    try std.testing.expectEqual(4294967295, species.getNumber(.seed));
    try std.testing.expectEqual(5, species.getNumber(.form_depth));
    try std.testing.expectEqual(flora.Choice.phyllo_random, species.getChoice(.form_phyllo).?);
    try std.testing.expectEqual(flora.Choice.taper_stepped, species.getChoice(.wood_taper).?);
    try std.testing.expect(species.getBool(.wood_domes));
    try std.testing.expect(!species.getBool(.foliage_buds));
    try std.testing.expectEqual(2, species.getNumber(.foliage_per_tip));
    try std.testing.expectEqual(flora.Choice.foliage_kind_mixed, species.getChoice(.foliage_kind).?);
}

test "keys the mesh doesn't need are dropped" {
    const loaded = try expectLoaded(
        \\{"class":"herb","id":"a","name":"A","bark":{"kind":"plates"},"lineage":[],"view":{"camera":"front"},"bred":true}
    );
    loaded.species.deinit();
}

test "every mistake is reported at once" {
    try expectRefused(
        \\form.depth = -1 is outside the hard range 1–12.
        \\form.kids = 2.5 is not a whole number.
        \\world.light = 9 is outside the hard range -1 – 1.5.
        \\foliage.perTip can't be "many".
        \\foliage.size = 99 is outside the hard range 0.3–5.
        \\foliage.years only exists for foliage kind needles or mixed, and this one is leaves.
        \\
    , @embedFile("mistakes.json"));
}

test "a key that is no field is refused, however close it comes" {
    try expectRefused(
        \\colour is not a field.
        \\form.depth is not a field.
        \\form.trunk_len is not a field.
        \\noise can't be 3.
        \\
    ,
        \\{"class":"herb","colour":1,"form.depth":6,"form":{"trunk_len":3},"noise":3}
    );
}

test "a value of another type is refused" {
    try expectRefused(
        \\wood.domes = 1 is not a bool.
        \\form.phyllo = "stepped" is not a phyllo name.
        \\
    ,
        \\{"class":"herb","wood":{"domes":1},"form":{"phyllo":"stepped"}}
    );
}

test "an id is text, though the client doesn't show it" {
    try expectRefused("id can't be 5.\n", "{\"class\":\"herb\",\"id\":5}");
}

test "a refused kind stands alone: the fields that need it aren't judged" {
    try expectRefused(
        \\foliage.kind can't be "needle".
        \\
    ,
        \\{"class":"herb","foliage":{"years":2,"kind":"needle"}}
    );
}

test "a file without a class, or without an object, is refused" {
    try expectRefused("The species has no class.\n", "{}");
    try expectRefused("class can't be \"tree\".\n", "{\"class\":\"tree\"}");
    try expectRefused("A species is a JSON object.\n", "[]");
}

test "broken JSON says where" {
    try expectRefused("The JSON is broken at line 2 column 1: UnexpectedEndOfInput.\n", "{\"class\":\n");
}
