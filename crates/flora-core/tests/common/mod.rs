//! What several test files share.

use flora_core::species::{Resolved, load};
use std::path::Path;

/// A species of the test folder, by its file's name.
pub fn species(name: &str) -> Resolved {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/species");
    let file = folder.join(name).with_extension("json");
    load(&std::fs::read_to_string(file).unwrap()).unwrap()
}
