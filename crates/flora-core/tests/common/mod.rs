#![allow(dead_code)] // not every test file uses every helper

use std::process::Command;

/// What a finished binary run left behind.
pub struct Ran {
    pub code: i32,
    pub out: String,
    pub err: String,
}

/// Runs `exe` with `args` and captures its exit code, stdout and stderr.
pub fn run(exe: &str, args: &[&str]) -> Ran {
    let o = Command::new(exe).args(args).output().expect("binary starts");
    Ran {
        code: o.status.code().expect("exited normally"),
        out: String::from_utf8(o.stdout).expect("utf-8 stdout"),
        err: String::from_utf8(o.stderr).expect("utf-8 stderr"),
    }
}

/// Absolute path of the fixture `tests/specs/<name>.json`.
pub fn spec(name: &str) -> String {
    format!("{}/tests/specs/{name}.json", env!("CARGO_MANIFEST_DIR"))
}
