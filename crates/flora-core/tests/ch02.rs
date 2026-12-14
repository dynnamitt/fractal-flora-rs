mod common;
use common::run;

const SCHEMA: &str = env!("CARGO_BIN_EXE_flora-schema");

#[test]
fn lists_every_kind_as_input() {
    let r = run(SCHEMA, &["kinds"]);
    assert_eq!(r.code, 0);
    assert!(r.out.contains("phyllo: planar golden decussate random"));
    assert!(r.out.contains("foliage-kind: needles leaves none"));
}

#[test]
fn every_listed_kind_is_accepted_back() {
    run(SCHEMA, &["kinds"]).out.lines().for_each(|line| {
        let (kind, names) = line.split_once(": ").expect("kind: names");
        let first = names.split(' ').next().expect("a name");
        assert_eq!(run(SCHEMA, &["kinds", kind, first]).code, 0, "{line}");
    });
}

#[test]
fn refuses_an_unknown_name() {
    let r = run(SCHEMA, &["kinds", "phyllo", "spiral"]);
    assert_eq!(r.code, 1);
    assert!(
        r.err
            .contains(r#"phyllo "spiral" is not one of planar, golden, decussate, random."#)
    );
}

#[test]
fn accepts_a_known_name() {
    let r = run(SCHEMA, &["kinds", "foliage-kind", "needles"]);
    assert_eq!((r.code, r.out.trim()), (0, "needles"));
}

#[test]
fn refuses_an_unknown_kind() {
    let r = run(SCHEMA, &["kinds", "bark", "plates"]);
    assert_eq!(r.code, 1);
    assert!(
        r.err
            .contains(r#"kind "bark" is not one of phyllo, foliage-kind, tier."#)
    );
}

#[test]
fn no_or_unknown_subcommand_is_usage() {
    for args in [&[][..], &["nope"], &["kinds", "phyllo"]] {
        let r = run(SCHEMA, args);
        assert_eq!(r.code, 2, "{args:?}");
        assert!(r.err.contains("flora-schema kinds"), "{args:?}");
    }
}

#[test]
fn help_lists_it() {
    assert!(
        run(env!("CARGO_BIN_EXE_flora"), &["--help"])
            .out
            .contains("flora-schema")
    );
}
