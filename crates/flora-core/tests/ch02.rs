mod common;
use common::run;

const KINDS: &str = env!("CARGO_BIN_EXE_flora-kinds");

#[test]
fn lists_every_kind() {
    let r = run(KINDS, &[]);
    assert_eq!(r.code, 0);
    assert!(r.out.contains("phyllo: planar golden decussate random"));
    assert!(r.out.contains("foliage-kind: needles leaves none"));
}

#[test]
fn refuses_an_unknown_name() {
    let r = run(KINDS, &["phyllo", "spiral"]);
    assert_eq!(r.code, 1);
    assert!(
        r.err
            .contains(r#"phyllo "spiral" is not one of planar, golden, decussate, random."#)
    );
}

#[test]
fn accepts_a_known_name() {
    let r = run(KINDS, &["foliage-kind", "needles"]);
    assert_eq!((r.code, r.out.trim()), (0, "needles"));
}

#[test]
fn unknown_kind_lists_the_kinds() {
    let r = run(KINDS, &["colour", "red"]);
    assert_eq!(r.code, 1);
    assert!(r.err.contains("phyllo, foliage-kind, tier"));
}

#[test]
fn help_lists_it() {
    let r = run(env!("CARGO_BIN_EXE_flora"), &["--help"]);
    assert!(
        r.out
            .lines()
            .any(|l| l.split_whitespace().next() == Some("flora-kinds"))
    );
}
