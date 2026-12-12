mod common;
use common::run;

const VARIANT: &str = env!("CARGO_BIN_EXE_flora-variant");

#[test]
fn years_is_not_a_leaf_field() {
    let r = run(VARIANT, &["foliage", "leaves", "--field", "years"]);
    assert_eq!(r.code, 1);
    assert!(
        r.err.contains(
            "foliage.years only exists for foliage kind needles, and this one is leaves."
        )
    );
}

#[test]
fn needles_lists_its_fields() {
    let r = run(VARIANT, &["foliage", "needles"]);
    assert_eq!(r.code, 0);
    assert!(
        r.out.starts_with("years") && r.out.lines().nth(1).is_some_and(|l| l.starts_with("len"))
    );
}

#[test]
fn one_field_prints_its_row() {
    let r = run(VARIANT, &["foliage", "leaves", "--field", "perTip"]);
    assert_eq!(r.code, 0);
    assert!(r.out.starts_with("perTip") && r.out.contains("0–16"));
}

#[test]
fn none_has_no_fields() {
    assert_eq!(run(VARIANT, &["foliage", "none"]).out.trim(), "(no fields)");
}

#[test]
fn no_such_field() {
    let r = run(VARIANT, &["foliage", "leaves", "--field", "xyz"]);
    assert_eq!(r.code, 1);
    assert!(r.err.contains("foliage.xyz is not a field."));
}

#[test]
fn kind_is_the_selector() {
    let r = run(VARIANT, &["foliage", "leaves", "--field", "kind"]);
    assert_eq!(r.code, 1);
    assert!(r.err.contains("foliage.kind is the selector, not a field."));
}

#[test]
fn unknown_kind_and_module() {
    let r = run(VARIANT, &["foliage", "moss"]);
    assert_eq!(r.code, 1);
    assert!(
        r.err
            .contains(r#"foliage kind "moss" is not one of needles, leaves, none."#)
    );
    let r = run(VARIANT, &["bark", "oak"]);
    assert_eq!(r.code, 1);
    assert!(
        r.err
            .contains(r#""bark" is not a variant module. Variant modules are foliage."#)
    );
}

#[test]
fn bad_arguments_are_usage_errors() {
    assert_eq!(run(VARIANT, &[]).code, 2);
    assert_eq!(run(VARIANT, &["foliage", "leaves", "--field"]).code, 2);
}

#[test]
fn help_lists_it() {
    let r = run(env!("CARGO_BIN_EXE_flora"), &["--help"]);
    assert!(
        r.out
            .lines()
            .any(|l| l.split_whitespace().next() == Some("flora-variant"))
    );
}
