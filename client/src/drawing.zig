//! A grown plant on the graphics card: the library's mesh copied over, coloured and drawn.
const std = @import("std");
const rl = @import("raylib");
const flora = @import("flora");
const species_file = @import("species_file");
const Thinning = @import("thinning").Thinning;
const cards = @import("cards.zig");

const Exhibit = species_file.Exhibit;

// Render-only colours (0xRRGGBBAA): the mesh carries part ids, the client picks the colours.
const herb_stem_rgba = 0x5E8C31FF; // green
const wood_stem_rgba = 0x785C40FF; // brown, for every class but a herb
const head_rgba = 0xE8B21CFF; // sunflower yellow
const unknown_part_rgba = 0xC8A878FF; // sand, for a part a newer library adds
const wire_rgba = 0x0E141466;

/// Up: meshes are Y up, and the plant turns around this axis.
pub const up_axis: rl.Vector3 = .{ .x = 0, .y = 1, .z = 0 };
const origin: rl.Vector3 = .{ .x = 0, .y = 0, .z = 0 };
const unscaled: rl.Vector3 = .{ .x = 1, .y = 1, .z = 1 };

/// A grown plant on the graphics card: its wood, its foliage, and how far it reaches.
pub const Drawing = struct {
    wood: rl.Model,
    foliage: cards.CardBatch,
    /// How high it reaches above the ground.
    height: f32,
    /// How far it reaches from where it stands: up, down, or out to a side.
    reach: f32,

    /// Grows the exhibit and uploads it, with its cards thinned. `height` and `reach` are the whole
    /// plant's, so a thinned one is seen at the same scale.
    pub fn of(gpa: std.mem.Allocator, exhibit: Exhibit, thinning: Thinning) !Drawing {
        const mesh = exhibit.species.generate();
        defer mesh.deinit();
        const kept = try thinning.thinned(gpa, mesh.cards());
        defer gpa.free(kept);
        return .{
            .wood = try modelOf(mesh, if (exhibit.class == .herb) herb_stem_rgba else wood_stem_rgba),
            .foliage = .init(kept),
            .height = heightOf(mesh),
            .reach = reachOf(mesh),
        };
    }

    pub fn deinit(drawing: Drawing) void {
        rl.unloadModel(drawing.wood);
        drawing.foliage.deinit();
    }

    /// Draws the plant turned `yaw` degrees around +Y. Call it between `beginMode3D` and `endMode3D`.
    pub fn draw(drawing: Drawing, card_shader: cards.CardShader, yaw: f32) void {
        rl.drawModelEx(drawing.wood, origin, up_axis, yaw, unscaled, .white);
        drawing.foliage.draw(card_shader, rl.math.matrixRotate(up_axis, std.math.degreesToRadians(yaw)));
    }

    /// Draws the edges of the wood's triangles, turned the same way.
    pub fn drawWires(drawing: Drawing, yaw: f32) void {
        rl.drawModelWiresEx(drawing.wood, origin, up_axis, yaw, unscaled, rl.getColor(wire_rgba));
    }
};

/// How high `mesh` reaches, wood and foliage.
fn heightOf(mesh: flora.Mesh) f32 {
    const positions = mesh.positions();
    var top: f32 = 0;
    for (0..positions.len / 3) |vertex| top = @max(top, positions[vertex * 3 + 1]);
    for (mesh.cards()) |card| top = @max(top, card.tip[1]);
    return top;
}

/// How far `mesh` reaches from where it stands: up, down, or out to a side.
fn reachOf(mesh: flora.Mesh) f32 {
    const positions = mesh.positions();
    var reach: f32 = 0;
    for (0..positions.len / 3) |vertex| reach = @max(reach, reachOfPoint(positions[vertex * 3 ..][0..3].*));
    for (mesh.cards()) |card| reach = @max(reach, reachOfPoint(card.tip));
    return reach;
}

fn reachOfPoint(point: [3]f32) f32 {
    return @max(@abs(point[1]), std.math.hypot(point[0], point[2]));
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
