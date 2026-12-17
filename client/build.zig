const std = @import("std");
const zflecs = @import("zflecs");

// Newcomer balls when -Dnewcomers isn't given.
const default_newcomers = 42;

pub fn build(b: *std.Build) !void {
    const target = b.standardTargetOptions(.{});
    const optimize = b.standardOptimizeOption(.{});
    // shortcut: no wasm build of flora-ffi yet; add one when the web client is wanted.
    if (target.result.os.tag == .emscripten) return error.WebNeedsFloraWasm;

    // Debug builds still get an optimised raylib (ReleaseSafe keeps its UB
    // checks): its C code isn't what we debug, and unoptimised it costs frame time. zflecs stays at `optimize`
    // so its sanitize checks keep guarding the tests.
    const raylib_optimize: std.builtin.OptimizeMode = if (optimize == .debug) .safe else optimize;
    const raylib_dep = b.dependency("raylib_zig", .{ .target = target, .optimize = raylib_optimize });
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
    const zflecs_dep = b.dependency("zflecs", .{
        .target = target,
        .optimize = optimize,
        .custom_build = .whitelist,
        .toggle_pipeline_addon = true,
        .toggle_log_addon = flecs_checks != .none,
        .debug_mode = flecs_checks,
    });
    const flecs_lib = zflecs_dep.artifact("flecs");

    // ECS-only code (components + systems). No raylib here, so it tests headless.
    const sim_mod = b.createModule(.{
        .root_source_file = b.path("src/sim.zig"),
        .target = target,
        .optimize = optimize,
    });
    sim_mod.addImport("zflecs", zflecs_dep.module("root"));
    sim_mod.linkLibrary(flecs_lib);

    // The flora library: cargo builds flora-ffi, translate-c reads the header it ships.
    // No raylib here either, so it tests headless too.
    const flora_c = b.addTranslateC(.{
        .root_source_file = b.path("../crates/flora-ffi/include/flora.h"),
        .target = target,
        .optimize = optimize,
    });
    const flora_mod = b.createModule(.{
        .root_source_file = b.path("src/flora.zig"),
        .target = target,
        .optimize = optimize,
        .link_libc = true,
    });
    flora_mod.addImport("flora_c", flora_c.createModule());
    flora_mod.addObjectFile(addFloraFfi(b));
    // Rust's std calls the _Unwind_* API even with panic=abort; this is
    // Zig's bundled LLVM libunwind, linked statically.
    flora_mod.linkSystemLibrary("unwind", .{});

    const exe_mod = b.createModule(.{
        .root_source_file = b.path("src/main.zig"),
        .target = target,
        .optimize = optimize,
    });
    exe_mod.addImport("raylib", raylib_dep.module("raylib"));
    exe_mod.linkLibrary(raylib_dep.artifact("raylib"));
    exe_mod.addImport("zflecs", zflecs_dep.module("root"));
    exe_mod.addImport("sim", sim_mod);
    exe_mod.addImport("flora", flora_mod);
    // Load test: zig build run -Dnewcomers=100000 -Dthreads=8
    const config = b.addOptions();
    config.addOption(u32, "newcomers", b.option(u32, "newcomers", "Newcomer balls to spawn") orelse default_newcomers);
    config.addOption(u8, "threads", b.option(u8, "threads", "Flecs worker threads") orelse 0);
    exe_mod.addOptions("config", config);

    const exe = b.addExecutable(.{ .name = "flora-client", .root_module = exe_mod });
    b.installArtifact(exe);
    const run_cmd = b.addRunArtifact(exe);
    run_cmd.step.dependOn(b.getInstallStep());
    run_cmd.addPassthruArgs();
    b.step("run", "Build and launch the app").dependOn(&run_cmd.step);

    // Filters are compile-time in Zig: zig build test -Dtest-filter="<substring>"
    const test_filters = b.option([]const []const u8, "test-filter", "Only run tests whose name contains this") orelse &.{};
    const test_step = b.step("test", "Run unit tests (headless)");
    for ([_]*std.Build.Module{ sim_mod, flora_mod }) |mod| {
        const tests = b.addTest(.{ .root_module = mod, .filters = test_filters });
        test_step.dependOn(&b.addRunArtifact(tests).step);
    }
}

/// Builds flora-ffi with cargo as a static library and returns a copy of the `.a`.
/// cargo runs on every build in the repo's own `target/` (shared with `cargo test`),
/// so cargo decides what to rebuild; a no-op takes a moment.
fn addFloraFfi(b: *std.Build) std.Build.LazyPath {
    const cargo = b.addSystemCommand(&.{ "cargo", "build", "-q", "--release", "--locked", "-p", "flora-ffi", "--manifest-path=../Cargo.toml" });
    cargo.has_side_effects = true; // cargo decides what is stale
    const copy = b.addWriteFiles();
    copy.step.dependOn(&cargo.step);
    return copy.addCopyFile(b.path("../target/release/libflora_ffi.a"), "libflora_ffi.a");
}
