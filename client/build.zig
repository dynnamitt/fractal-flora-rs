const std = @import("std");
const zflecs = @import("zflecs");

pub fn build(b: *std.Build) !void {
    const target = b.standardTargetOptions(.{});
    const optimize = b.standardOptimizeOption(.{});
    // shortcut: no wasm build of flora-ffi yet; add one when the web client is wanted.
    if (target.result.os.tag == .emscripten) return error.WebNeedsFloraWasm;

    // Debug builds still get an optimised raylib (ReleaseSafe keeps its UB
    // checks): its C code isn't what we debug, and unoptimised it costs frame time. zflecs stays at `optimize`
    // so its sanitize checks keep guarding the tests.
    const raylib_optimize: std.builtin.OptimizeMode = if (optimize == .debug) .safe else optimize;
    const raylib_dependency = b.dependency("raylib_zig", .{
        .target = target,
        .optimize = raylib_optimize,
        // The client has no use for a gamepad, and reading one can crash it: GLFW takes a keyboard with
        // an axis (a Logitech K400) for a joystick, and any key on it then indexes outside its button table.
        .config = @as([]const u8, "-DMAX_GAMEPADS=0"),
    });
    // Flecs checks must match what flecs.h derives from NDEBUG (set only in
    // ReleaseFast/Small), or zflecs' Zig structs disagree with C's. zflecs'
    // default reads the build runner's mode (always Debug) instead of ours.
    const flecs_checks: zflecs.debug_mode = switch (optimize) {
        .debug => .sanitize,
        .safe => .debug,
        .fast, .small => .none,
    };
    // Add-ons: pipeline (pulls in system) plus the always-on os_api_impl. Log
    // only where checks run: without it a failed assert aborts silently.
    const zflecs_dependency = b.dependency("zflecs", .{
        .target = target,
        .optimize = optimize,
        .custom_build = .whitelist,
        .toggle_pipeline_addon = true,
        .toggle_log_addon = flecs_checks != .none,
        .debug_mode = flecs_checks,
    });
    const flecs_lib = zflecs_dependency.artifact("flecs");

    // ECS-only code (components + systems). No raylib here, so it tests headless.
    const sim_module = b.createModule(.{
        .root_source_file = b.path("src/sim.zig"),
        .target = target,
        .optimize = optimize,
    });
    sim_module.addImport("zflecs", zflecs_dependency.module("root"));
    sim_module.linkLibrary(flecs_lib);

    // The flora library: cargo builds flora-ffi, translate-c reads the header it ships.
    // No raylib here either, so it tests headless too.
    const flora_c = b.addTranslateC(.{
        .root_source_file = b.path("../crates/flora-ffi/include/flora.h"),
        .target = target,
        .optimize = optimize,
    });
    const flora_module = b.createModule(.{
        .root_source_file = b.path("src/flora.zig"),
        .target = target,
        .optimize = optimize,
        .link_libc = true,
    });
    flora_module.addImport("flora_c", flora_c.createModule());
    flora_module.addObjectFile(addFloraFfi(b));
    // Rust's std calls the _Unwind_* API even with panic=abort; this is
    // Zig's bundled LLVM libunwind, linked statically.
    flora_module.linkSystemLibrary("unwind", .{});

    // The rest of what tests headless: they reach the library through `flora` only.
    const flora_import: []const std.Build.Module.Import = &.{.{ .name = "flora", .module = flora_module }};
    const species_file_module = b.createModule(.{
        .root_source_file = b.path("src/species_file.zig"),
        .target = target,
        .optimize = optimize,
        .imports = flora_import,
    });
    const sliders_module = b.createModule(.{
        .root_source_file = b.path("src/sliders.zig"),
        .target = target,
        .optimize = optimize,
        .imports = flora_import,
    });
    const thinning_module = b.createModule(.{
        .root_source_file = b.path("src/thinning.zig"),
        .target = target,
        .optimize = optimize,
        .imports = flora_import,
    });
    // The species files its tests read, which `@embedFile` can't reach outside src/.
    for ([_][]const u8{ "sunflower.json", "every-field.json", "mistakes.json" }) |example| {
        species_file_module.addAnonymousImport(example, .{ .root_source_file = b.path(b.fmt("../examples/{s}", .{example})) });
    }

    const app_module = b.createModule(.{
        .root_source_file = b.path("src/main.zig"),
        .target = target,
        .optimize = optimize,
    });
    app_module.addImport("raylib", raylib_dependency.module("raylib"));
    app_module.linkLibrary(raylib_dependency.artifact("raylib"));
    app_module.addImport("zflecs", zflecs_dependency.module("root"));
    app_module.addImport("sim", sim_module);
    app_module.addImport("flora", flora_module);
    app_module.addImport("species_file", species_file_module);
    app_module.addImport("sliders", sliders_module);
    app_module.addImport("thinning", thinning_module);

    const exe = b.addExecutable(.{ .name = "flora-client", .root_module = app_module });
    b.installArtifact(exe);
    const run_app = b.addRunArtifact(exe);
    run_app.step.dependOn(b.getInstallStep());
    run_app.addPassthruArgs();
    b.step("run", "Build and launch the app").dependOn(&run_app.step);

    // Filters are compile-time in Zig: zig build test -Dtest-filter="<substring>"
    const test_filters = b.option([]const []const u8, "test-filter", "Only run tests whose name contains this") orelse &.{};
    const test_step = b.step("test", "Run unit tests (headless)");
    for ([_]*std.Build.Module{ sim_module, flora_module, species_file_module, sliders_module, thinning_module }) |module| {
        const tests = b.addTest(.{ .root_module = module, .filters = test_filters });
        test_step.dependOn(&b.addRunArtifact(tests).step);
    }
}

/// Builds flora-ffi with cargo as a static library and returns a copy of the `.a`.
/// cargo runs on every build in the repo's own `target/` (shared with `cargo test`),
/// so cargo decides what to rebuild; a no-op takes a moment.
fn addFloraFfi(b: *std.Build) std.Build.LazyPath {
    // Both paths are relative to client/, wherever `zig build` was started; the explicit
    // target dir keeps a CARGO_TARGET_DIR in the environment from building somewhere the
    // copy below doesn't read.
    const cargo = b.addSystemCommand(&.{ "cargo", "build", "-q", "--release", "--locked", "-p", "flora-ffi", "--manifest-path=../Cargo.toml", "--target-dir=../target" });
    cargo.setCwd(b.path("."));
    cargo.has_side_effects = true; // cargo decides what is stale
    const copy = b.addWriteFiles();
    copy.step.dependOn(&cargo.step);
    return copy.addCopyFile(b.path("../target/release/libflora_ffi.a"), "libflora_ffi.a");
}
