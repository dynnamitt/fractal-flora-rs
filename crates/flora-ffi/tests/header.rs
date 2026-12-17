//! `include/flora.h` is what cbindgen writes from this crate now, so C and Zig never drift from it.

use std::path::Path;

/// Set this to rewrite the committed header instead of checking it.
const BLESS: &str = "FLORA_BLESS";

#[test]
fn the_committed_header_is_what_cbindgen_writes() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let config =
        cbindgen::Config::from_file(crate_dir.join("cbindgen.toml")).expect("cbindgen.toml reads");
    let header = cbindgen::Builder::new()
        .with_crate(crate_dir)
        .with_config(config)
        .generate()
        .expect("cbindgen reads the crate");
    let path = crate_dir.join("include/flora.h");
    match std::env::var_os(BLESS) {
        Some(_) => {
            header.write_to_file(&path);
        }
        None => {
            // cbindgen writes into any `io::Write`; a `Vec<u8>` is the simplest.
            let mut written = Vec::new();
            header.write(&mut written);
            let committed = std::fs::read(&path).unwrap_or_default();
            assert!(
                committed == written,
                "{} is not what cbindgen writes now: run `{BLESS}=1 cargo test -p flora-ffi --test header` and review the diff",
                path.display()
            );
        }
    }
}
