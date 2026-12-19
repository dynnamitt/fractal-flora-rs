//! A plant's foliage on the graphics card: every card uploaded once, as the library laid it out, and
//! widened toward the camera by `shaders/cards.vs` on every frame. raylib's own drawing has no call for
//! this, so it goes through rlgl.
const std = @import("std");
const rl = @import("raylib");
const gl = rl.gl;
const flora = @import("flora");

/// The six corners every card is drawn with: how far along, and which side. The shader moves the side
/// corners to where the card is widest. Counter-clockwise on the screen from wherever it's seen.
const corners = [_][2]f32{ .{ 0, 0 }, .{ 0, -1 }, .{ 1, 0 }, .{ 0, 0 }, .{ 1, 0 }, .{ 0, 1 } };
/// Where the shader reads `corner`; the fields of a card follow.
const corner_location = 0;

/// One input of the shader that moves on once per card.
const Attribute = struct { location: u32, components: i32, type: i32, offset: usize };
const card_attributes = [_]Attribute{
    .{ .location = 1, .components = 3, .type = gl.rl_float, .offset = @offsetOf(flora.Card, "base") },
    .{ .location = 2, .components = 3, .type = gl.rl_float, .offset = @offsetOf(flora.Card, "tip") },
    .{ .location = 3, .components = 1, .type = gl.rl_float, .offset = @offsetOf(flora.Card, "width") },
    // part, year, shade and fading, read as one.
    .{ .location = 4, .components = 4, .type = gl.rl_unsigned_byte, .offset = @offsetOf(flora.Card, "part") },
};

/// The program that draws cards, and where its uniforms are.
pub const CardShader = struct {
    shader: rl.Shader,
    mvp: i32,
    half_viewport: i32,
    pixels_per_unit: i32,

    /// Compiles the shader; the window must be open.
    pub fn init() !CardShader {
        const shader = try rl.loadShaderFromMemory(@embedFile("shaders/cards.vs"), @embedFile("shaders/cards.fs"));
        errdefer rl.unloadShader(shader);
        const card_shader: CardShader = .{
            .shader = shader,
            .mvp = rl.getShaderLocation(shader, "mvp"),
            .half_viewport = rl.getShaderLocation(shader, "halfViewport"),
            .pixels_per_unit = rl.getShaderLocation(shader, "pixelsPerUnit"),
        };
        // Stages that compile but don't link leave raylib's default shader here, without an error.
        if (card_shader.pixels_per_unit < 0) return error.CardShaderUnusable;
        return card_shader;
    }

    pub fn deinit(card_shader: CardShader) void {
        rl.unloadShader(card_shader.shader);
    }
};

/// The cards of one mesh, in buffers of their own.
pub const CardBatch = struct {
    vertex_array: u32,
    corner_buffer: u32,
    card_buffer: u32,
    count: i32,

    /// Uploads `cards`, which are not read after. Give the batch back with `deinit`.
    pub fn init(cards: []const flora.Card) CardBatch {
        if (cards.len == 0) return .{ .vertex_array = 0, .corner_buffer = 0, .card_buffer = 0, .count = 0 };
        const vertex_array = gl.rlLoadVertexArray();
        _ = gl.rlEnableVertexArray(vertex_array);
        defer gl.rlDisableVertexArray();
        defer gl.rlDisableVertexBuffer();

        const corner_buffer = gl.rlLoadVertexBuffer(&corners, @sizeOf(@TypeOf(corners)), false);
        gl.rlSetVertexAttribute(corner_location, 2, gl.rl_float, false, 0, 0);
        gl.rlEnableVertexAttribute(corner_location);

        const card_buffer = gl.rlLoadVertexBuffer(cards.ptr, @intCast(cards.len * @sizeOf(flora.Card)), false);
        for (card_attributes) |attribute| {
            gl.rlSetVertexAttribute(attribute.location, attribute.components, attribute.type, false, @sizeOf(flora.Card), @intCast(attribute.offset));
            gl.rlEnableVertexAttribute(attribute.location);
            gl.rlSetVertexAttributeDivisor(attribute.location, 1);
        }
        return .{ .vertex_array = vertex_array, .corner_buffer = corner_buffer, .card_buffer = card_buffer, .count = @intCast(cards.len) };
    }

    pub fn deinit(batch: CardBatch) void {
        if (batch.count == 0) return;
        gl.rlUnloadVertexArray(batch.vertex_array);
        gl.rlUnloadVertexBuffer(batch.corner_buffer);
        gl.rlUnloadVertexBuffer(batch.card_buffer);
    }

    /// Draws every card, turned as `turn` turns the wood. Call it between `beginMode3D` and `endMode3D`.
    pub fn draw(batch: CardBatch, card_shader: CardShader, turn: rl.Matrix) void {
        if (batch.count == 0) return;
        // What raylib has queued up is drawn with the shader it was queued for.
        gl.rlDrawRenderBatchActive();
        const projection = gl.rlGetMatrixProjection();
        const camera = rl.math.matrixMultiply(gl.rlGetMatrixModelview(), projection);
        const half_viewport = [2]f32{ halved(rl.getRenderWidth()), halved(rl.getRenderHeight()) };
        const pixels_per_unit = projection.m5 * half_viewport[1];

        gl.rlEnableShader(card_shader.shader.id);
        defer gl.rlDisableShader();
        gl.rlSetUniformMatrix(card_shader.mvp, rl.math.matrixMultiply(turn, camera));
        gl.rlSetUniform(card_shader.half_viewport, &half_viewport, @backingInt(rl.ShaderUniformDataType.vec2), 1);
        gl.rlSetUniform(card_shader.pixels_per_unit, &pixels_per_unit, @backingInt(rl.ShaderUniformDataType.float), 1);
        _ = gl.rlEnableVertexArray(batch.vertex_array);
        defer gl.rlDisableVertexArray();
        gl.rlDrawVertexArrayInstanced(0, corners.len, batch.count);
    }
};

fn halved(pixels: i32) f32 {
    return @as(f32, @floatFromInt(pixels)) / 2;
}
