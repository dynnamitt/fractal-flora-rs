//! Every key the client answers to. The main loop acts on this table and the menu lists it, so
//! neither can know a key the other doesn't.
const rl = @import("raylib");
const flora = @import("flora");

/// What a key does.
pub const Action = union(enum) {
    /// Moves a number field of the plant on show; held down, the key repeats.
    step: struct { field: flora.Field, by: f64 },
    next_exhibit,
    toggle_fullscreen,
    toggle_menu,
    quit,
};

/// One key: what the menu calls it, what it does in the menu's words, and what it does.
pub const Binding = struct { key: rl.KeyboardKey, key_name: [:0]const u8, does: [:0]const u8, action: Action };

/// How far one press moves `form.trunkLen`, in centimetres: steps of 2 from the sunflower's 40 reach
/// every even length down to the hard range's 2.
const trunk_step = 2;

/// Every key, in the menu's order.
pub const bindings = [_]Binding{
    .{ .key = .up, .key_name = "Up", .does = "longer trunk", .action = .{ .step = .{ .field = .form_trunk_len, .by = trunk_step } } },
    .{ .key = .down, .key_name = "Down", .does = "shorter trunk", .action = .{ .step = .{ .field = .form_trunk_len, .by = -trunk_step } } },
    .{ .key = .right, .key_name = "Right", .does = "one more generation", .action = .{ .step = .{ .field = .form_depth, .by = 1 } } },
    .{ .key = .left, .key_name = "Left", .does = "one generation fewer", .action = .{ .step = .{ .field = .form_depth, .by = -1 } } },
    .{ .key = .s, .key_name = "S", .does = "next seed", .action = .{ .step = .{ .field = .seed, .by = 1 } } },
    .{ .key = .p, .key_name = "P", .does = "next plant", .action = .next_exhibit },
    .{ .key = .f, .key_name = "F", .does = "fullscreen", .action = .toggle_fullscreen },
    .{ .key = .h, .key_name = "H", .does = "hide or show the keys", .action = .toggle_menu },
    .{ .key = .escape, .key_name = "Esc", .does = "quit", .action = .quit },
};

/// Whether the key went down this frame, or, for a step, repeats while held.
pub fn pressed(binding: Binding) bool {
    return rl.isKeyPressed(binding.key) or (binding.action == .step and rl.isKeyPressedRepeat(binding.key));
}
