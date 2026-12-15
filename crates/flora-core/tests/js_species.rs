//! Repo-only parity: every species of the JS reference loads here without errors.

use flora_core::species::classes::advise;
use flora_core::species::load;
use std::fs;
use std::path::Path;

const SPECIES_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/species");
const SPECIES_COUNT: usize = 11;

#[test]
fn every_js_species_loads_cleanly() {
    let paths: Vec<_> = fs::read_dir(SPECIES_DIR)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    let failures: Vec<String> = paths
        .iter()
        .filter_map(|path| {
            load(&fs::read_to_string(path).unwrap())
                .err()
                .map(|e| format!("{}: {e}", path.display()))
        })
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
    assert_eq!(paths.len(), SPECIES_COUNT);
}

#[test]
fn seeker_is_alien_on_curl_and_light() {
    let json = fs::read_to_string(Path::new(SPECIES_DIR).join("seeker.json")).unwrap();
    assert_eq!(
        advise(&load(&json).unwrap()).alien,
        [
            "form.curl = 20 (no natural class goes there)",
            "world.light = -0.8 (no natural class goes there)",
        ]
    );
}
