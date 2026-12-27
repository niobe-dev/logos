// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Runs the `logos` binary as a person or an agent would.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::process::{Command, Output};

fn logos(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logos"))
        .args(args)
        .output()
        .expect("cargo built the binary this test names")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).expect("logos prints UTF-8")
}

#[test]
fn the_version_asked_for_is_the_workspace_version() {
    for flag in ["--version", "-V"] {
        let output = logos(&[flag]);
        assert!(output.status.success(), "{flag}");
        assert_eq!(
            text(&output.stdout),
            format!("logos {}\n", env!("CARGO_PKG_VERSION")),
            "{flag}"
        );
        assert!(output.stderr.is_empty(), "{flag}");
    }
}

#[test]
fn help_asked_for_says_how_logos_is_run_and_when_the_compiler_runs() {
    for flag in ["--help", "-h"] {
        let output = logos(&[flag]);
        assert!(output.status.success(), "{flag}");
        let help = text(&output.stdout);
        assert!(help.contains("usage: logos"), "{help}");
        for said in [
            "\n  index ",
            "\n  status ",
            "\n  links [<path>]",
            "\n  index --precise",
            "runs only when asked for here",
            "never in\nthe repository",
        ] {
            assert!(help.contains(said), "`{said}` in:\n{help}");
        }
    }
}

#[test]
fn index_help_says_precise_runs_code_the_repository_holds() {
    for flag in ["--help", "-h"] {
        let output = logos(&["index", flag]);
        assert!(output.status.success(), "{flag}");
        let help = text(&output.stdout);
        let joined = help.split_whitespace().collect::<Vec<_>>().join(" ");
        for said in [
            "runs code the repository holds",
            "its build scripts (build.rs)",
            "its procedural macros",
            ".cargo/config.toml",
            "a rustc-wrapper",
            "only in a repository you would build",
        ] {
            assert!(joined.contains(said), "`{said}` in:\n{help}");
        }
    }
}

#[test]
fn run_with_nothing_to_do_it_says_how_it_is_run_and_fails() {
    let output = logos(&[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(text(&output.stderr).contains("usage: logos"));
}

#[test]
fn an_argument_it_does_not_know_is_refused_without_its_escapes() {
    let output = logos(&["--frobnicate\x1b[2J"]);
    assert_eq!(output.status.code(), Some(2));
    let said = text(&output.stderr);
    assert!(said.contains("unknown argument"), "{said}");
    assert!(said.contains("--frobnicate"), "{said}");
    assert!(!said.contains('\x1b'), "{said:?}");
}

#[test]
fn an_argument_that_is_not_utf8_is_refused_showing_each_byte_by_its_value() {
    use std::os::unix::ffi::OsStrExt;
    let output = Command::new(env!("CARGO_BIN_EXE_logos"))
        .arg(std::ffi::OsStr::from_bytes(b"--bad\xff\xfe"))
        .output()
        .expect("the binary runs");
    assert_eq!(output.status.code(), Some(2));
    let said = text(&output.stderr);
    assert!(said.contains("--bad\\x{ff}\\x{fe}"), "{said}");
}
