mod common;
use common::run;

const FIELDS: &str = env!("CARGO_BIN_EXE_flora-fields");

#[test]
fn form_table() {
    let r = run(FIELDS, &["form"]);
    assert_eq!(r.code, 0);
    insta::assert_snapshot!(r.out);
}

#[test]
fn unknown_module() {
    let r = run(FIELDS, &["forms"]);
    assert_eq!(r.code, 1);
    assert!(
        r.err
            .contains(r#""forms" is not a module. Modules are form, world, wood."#)
    );
}

#[test]
fn no_argument_is_a_usage_error() {
    assert_eq!(run(FIELDS, &[]).code, 2);
}

#[test]
fn help_lists_it() {
    let r = run(env!("CARGO_BIN_EXE_flora"), &["--help"]);
    assert!(
        r.out
            .lines()
            .any(|l| l.split_whitespace().next() == Some("flora-fields"))
    );
}
