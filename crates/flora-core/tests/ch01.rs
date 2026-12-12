mod common;
use common::run;

const FLORA: &str = env!("CARGO_BIN_EXE_flora");

#[test]
fn version_names_the_crate() {
    let r = run(FLORA, &["--version"]);
    assert_eq!((r.code, r.out.trim()), (0, "flora 0.1.0"));
}

#[test]
fn help_lists_every_tool() {
    let r = run(FLORA, &["--help"]);
    assert_eq!(r.code, 0);
    flora_core::cli::TOOLS.iter().for_each(|(name, _)| {
        assert!(
            r.out
                .lines()
                .any(|l| l.split_whitespace().next() == Some(name)),
            "{name}"
        )
    });
}

#[test]
fn no_arguments_prints_help() {
    let bare = run(FLORA, &[]);
    assert_eq!((bare.code, bare.out), (0, run(FLORA, &["--help"]).out));
}

#[test]
fn unknown_or_extra_arguments_are_usage_errors() {
    for args in [&["--nope"][..], &["--help", "extra"]] {
        let r = run(FLORA, args);
        assert_eq!(r.code, 2, "{args:?}");
        assert!(r.err.contains("--help"), "{args:?}");
    }
}
