//! Repo-only parity: every species of the JS reference loads here without errors.

use flora_core::species::classes::advise;
use flora_core::species::load;
use std::fs;
use std::path::Path;

const SPECIES_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/species");
const SPECIES_COUNT: usize = 11;

#[test]
fn every_js_species_loads_cleanly() {
    let loaded: Vec<String> = fs::read_dir(SPECIES_DIR)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .inspect(|path| {
            let json = fs::read_to_string(path).unwrap();
            assert!(
                load(&json).is_ok(),
                "{}: {}",
                path.display(),
                load(&json).unwrap_err()
            );
        })
        .map(|path| path.display().to_string())
        .collect();
    assert_eq!(loaded.len(), SPECIES_COUNT, "{loaded:?}");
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
