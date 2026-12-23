//! `sampler` end to end: arguments in, stdout, stderr and the exit code out.

use flora_core::mesh::generate;
use flora_core::mesh::obj::to_obj;
use flora_core::species::load;
use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::Command;

const SAMPLER: &str = env!("CARGO_BIN_EXE_sampler");
const SUNFLOWER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/sunflower.json");
const INPUTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/inputs");
const SEEKER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/species/seeker.json");
const PINE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/species/pine.json");

/// Runs `sampler` and returns its exit code, stdout and stderr.
fn run<A: AsRef<OsStr>>(args: &[A]) -> (i32, String, String) {
    let output = Command::new(SAMPLER)
        .args(args)
        .output()
        .expect("sampler starts");
    (
        output.status.code().expect("exited normally"),
        String::from_utf8(output.stdout).expect("utf-8 stdout"),
        String::from_utf8(output.stderr).expect("utf-8 stderr"),
    )
}

fn input(name: &str) -> String {
    format!("{INPUTS}/{name}")
}

/// Copies `source` as `name` into an empty folder under the test temp dir, so the mesh
/// `sampler` writes beside it never lands in the repository and no earlier run's mesh is there.
///
/// - `folder`: the folder's name, one per call, since tests run in parallel.
///
/// Returns the copy's path.
fn copy_to_tmp(folder: &str, source: &str, name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(folder);
    std::fs::remove_dir_all(&folder).ok();
    std::fs::create_dir_all(&folder).expect("temp folder");
    let copy = folder.join(name);
    std::fs::copy(source, &copy).expect("copy input");
    copy
}

#[test]
fn the_mesh_file_has_the_bent_trunk() {
    let species = copy_to_tmp("leaning", &input("leaning.json"), "leaning.json");
    let (code, _, err) = run(&[&species]);
    assert_eq!(code, 0, "{err}");
    let resolved = load(&std::fs::read_to_string(&species).unwrap()).unwrap();
    let written = std::fs::read_to_string(species.with_extension("obj")).unwrap();
    assert!(written == to_obj(&generate(&resolved).with_flat_cards()));
}

#[test]
fn sunflower_resolves_without_advice() {
    let species = copy_to_tmp("resolves", SUNFLOWER, "sunflower.json");
    let (code, out, err) = run(&[&species]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(err.lines().count(), 1, "only the wrote line: {err}");
    assert!(err.starts_with("wrote "), "{err}");
    let resolved: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        (
            resolved["form"]["trunkLen"].as_f64(),
            resolved["foliage"]["perTip"].as_u64(),
            resolved["seed"].as_u64()
        ),
        (Some(40.0), Some(8), Some(7))
    );
}

#[test]
fn two_bad_fields_give_two_lines() {
    let (code, out, err) = run(&[&input("two-errors.json")]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert_eq!(
        err,
        "form.depth = 0 is outside the hard range 1–12.\nform.kids = 9 is outside the hard range 2–8.\n"
    );
}

#[test]
fn not_an_object_is_an_error_not_a_panic() {
    ["not-object.json", "empty.json", "null.json", "string.json"]
        .iter()
        .for_each(|name| {
            let (code, _, err) = run(&[&input(name)]);
            assert_eq!(code, 1, "{name}: {err}");
            assert!(
                !err.trim().is_empty() && !err.contains("panicked"),
                "{name}: {err}"
            );
        });
}

#[test]
fn advice_goes_to_stderr() {
    let species = copy_to_tmp("advice", SEEKER, "seeker.json");
    let (code, out, err) = run(&[&species]);
    assert_eq!(code, 0);
    assert!(out.starts_with('{'));
    assert_eq!(
        err.lines().take(2).collect::<Vec<_>>(),
        [
            "alien: form.curl = 20 (no natural class goes there)",
            "alien: world.light = -0.8 (no natural class goes there)",
        ]
    );
}

#[test]
fn a_tree_cut_off_at_the_cap_is_a_warning() {
    let species = copy_to_tmp("capped", &input("too-many-branches.json"), "capped.json");
    let (code, _, err) = run(&[&species]);
    assert_eq!(code, 0, "{err}");
    assert!(
        err.contains("warning: The tree was cut off at 24000 branches; a lower form.depth or form.kids lets it finish.\n"),
        "{err}"
    );
}

#[test]
fn foliage_cut_off_at_the_cap_is_a_warning() {
    let species = copy_to_tmp("cards", &input("too-many-cards.json"), "cards.json");
    let (code, _, err) = run(&[&species]);
    assert_eq!(code, 0, "{err}");
    assert!(
        err.contains("warning: The foliage was cut off at 160000 cards; a lower foliage.density or form.depth lets it finish.\n"),
        "{err}"
    );
}

#[test]
fn a_leaf_plant_cut_off_at_the_cap_is_told_of_a_field_it_has() {
    let species = copy_to_tmp("leaves", &input("too-many-leaves.json"), "leaves.json");
    let (code, _, err) = run(&[&species]);
    assert_eq!(code, 0, "{err}");
    assert!(
        err.contains("warning: The foliage was cut off at 160000 cards; a lower foliage.perTip or form.depth lets it finish.\n"),
        "{err}"
    );
}

#[test]
fn missing_file_names_it() {
    let (code, _, err) = run(&["nope.json"]);
    assert_eq!(code, 1);
    assert!(err.starts_with("cannot read nope.json: "), "{err}");
}

#[test]
fn wrong_argument_count_is_usage() {
    [&[][..], &["a.json", "b.json"]].iter().for_each(|args| {
        let (code, _, err) = run(args);
        assert_eq!(code, 2, "{args:?}");
        assert!(
            err.contains("usage: sampler <species.json>"),
            "{args:?}: {err}"
        );
    });
}

#[test]
fn sampler_writes_the_obj_beside_the_input() {
    let species = copy_to_tmp("writes", SUNFLOWER, "sunflower.json");
    let (code, _, err) = run(&[&species]);
    assert_eq!(code, 0, "{err}");
    let mesh_path = species.with_extension("obj");
    let obj = std::fs::read_to_string(&mesh_path).expect("the obj was written");
    assert!(obj.starts_with("# fractal-flora sampler\n"));
    let lines = |kind: &str| obj.lines().filter(|line| line.starts_with(kind)).count();
    let (vertices, triangles) = (lines("v "), lines("f "));
    assert!(vertices > 1000, "a whole plant, not a stem: {vertices}");
    assert_eq!(
        err,
        format!(
            "wrote {}: {vertices} vertices, {triangles} triangles\n",
            mesh_path.display()
        )
    );
}

#[test]
fn a_pines_needles_and_buds_are_flat_in_its_obj() {
    let species = copy_to_tmp("needles", PINE, "pine.json");
    let (code, _, err) = run(&[&species]);
    assert_eq!(code, 0, "{err}");
    let obj = std::fs::read_to_string(species.with_extension("obj")).unwrap();
    ["g stem", "g needle", "g bud"]
        .iter()
        .for_each(|group| assert!(obj.lines().any(|line| line == *group), "{group}"));
    // The wood's 2490 vertices and 4035 triangles, then 4 and 2 for each of 7309 cards.
    assert!(
        err.ends_with(": 31726 vertices, 18653 triangles\n"),
        "{err}"
    );
}

#[test]
fn an_obj_input_is_never_overwritten() {
    ["plant.obj", "PLANT.OBJ"].iter().for_each(|name| {
        let species = copy_to_tmp(&format!("never-overwritten-{name}"), SUNFLOWER, name);
        let before = std::fs::read(&species).unwrap();
        let (code, out, err) = run(&[&species]);
        assert_eq!((code, out.as_str()), (1, ""), "{name}");
        assert_eq!(
            err,
            format!(
                "{} would be overwritten by its own mesh; rename it.\n",
                species.display()
            )
        );
        assert_eq!(std::fs::read(&species).unwrap(), before, "{name}");
    });
}

#[test]
fn a_bad_species_writes_no_mesh() {
    let species = copy_to_tmp("bad", &input("two-errors.json"), "two-errors.json");
    let (code, _, _) = run(&[&species]);
    assert_eq!(code, 1);
    assert!(!species.with_extension("obj").exists());
}
#[cfg(unix)]
#[test]
fn a_link_where_the_mesh_goes_never_writes_through_to_the_input() {
    ["symlink", "hard-link"].iter().for_each(|how| {
        let species = copy_to_tmp(&format!("link-{how}"), SUNFLOWER, "plant.json");
        let before = std::fs::read(&species).unwrap();
        let mesh_path = species.with_extension("obj");
        match *how {
            "symlink" => std::os::unix::fs::symlink("plant.json", &mesh_path),
            _ => std::fs::hard_link(&species, &mesh_path),
        }
        .unwrap();
        let (code, _, err) = run(&[&species]);
        assert_eq!(code, 0, "{how}: {err}");
        assert_eq!(
            std::fs::read(&species).unwrap(),
            before,
            "{how}: input changed"
        );
        let mesh = std::fs::read_to_string(species.with_extension("obj")).unwrap();
        assert!(mesh.starts_with("# fractal-flora sampler\n"), "{how}");
    });
}

#[test]
fn a_mesh_that_cannot_be_written_still_prints_the_species() {
    let species = copy_to_tmp("unwritable", SUNFLOWER, "sunflower.json");
    std::fs::create_dir(species.with_extension("obj")).unwrap();
    let (code, out, err) = run(&[&species]);
    assert_eq!(code, 1, "{err}");
    assert!(
        out.starts_with('{'),
        "stdout still has the species: {out:?}"
    );
    assert!(err.starts_with("cannot write "), "{err}");
}

#[test]
fn a_leftover_unfinished_mesh_is_replaced() {
    let species = copy_to_tmp("leftover", SUNFLOWER, "sunflower.json");
    let unfinished = species.with_extension("obj.unfinished");
    std::fs::write(&unfinished, "half a mesh").unwrap();
    let (code, _, err) = run(&[&species]);
    assert_eq!(code, 0, "{err}");
    let mesh = std::fs::read_to_string(species.with_extension("obj")).unwrap();
    assert!(mesh.starts_with("# fractal-flora sampler\n"));
    assert!(!unfinished.exists());
}

#[cfg(unix)]
#[test]
fn a_link_left_where_the_unfinished_mesh_goes_never_writes_through_to_the_input() {
    let species = copy_to_tmp("leftover-link", SUNFLOWER, "plant.json");
    let before = std::fs::read(&species).unwrap();
    std::os::unix::fs::symlink("plant.json", species.with_extension("obj.unfinished")).unwrap();
    let (code, _, err) = run(&[&species]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(std::fs::read(&species).unwrap(), before, "input changed");
}

#[cfg(unix)]
#[test]
fn a_path_that_is_not_utf8_is_still_a_path() {
    use std::os::unix::ffi::OsStrExt;
    let name = OsStr::from_bytes(b"sun\xFFflower.json");
    let species = copy_to_tmp("not-utf8", SUNFLOWER, "placeholder.json");
    let renamed = species.with_file_name(name);
    std::fs::rename(&species, &renamed).expect("rename to a non-utf-8 name");
    let output = Command::new(SAMPLER)
        .arg(&renamed)
        .output()
        .expect("sampler starts");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(renamed.with_extension("obj").exists());
}

#[test]
fn a_reader_that_stops_early_is_not_a_crash() {
    let species = copy_to_tmp("closed-pipe", SUNFLOWER, "sunflower.json");
    let mut child = Command::new(SAMPLER)
        .arg(&species)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("sampler starts");
    drop(child.stdout.take());
    let status = child.wait().expect("sampler exits");
    assert_eq!(status.code(), Some(0));
}
