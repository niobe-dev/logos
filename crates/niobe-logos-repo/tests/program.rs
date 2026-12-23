// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A program run in a directory with variables set over Logos's own, and
//! `PATH` kept to its absolute entries.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod executable;

use std::ffi::OsStr;
use std::fs;
use std::path::PathBuf;

use executable::write_executable;
use niobe_logos_repo::{Limits, Program};

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_program_is_run_where_it_is_asked_with_the_variables_it_is_handed() {
    let scratch =
        Scratch(std::env::temp_dir().join(format!("logos-program-{}", std::process::id())));
    let bin = scratch.0.join("bin");
    let work = scratch.0.join("work");
    fs::create_dir_all(&bin).expect("a directory is made");
    fs::create_dir_all(&work).expect("a directory is made");
    let script = bin.join("indexer");
    write_executable(
        &script,
        "#!/bin/sh\n/bin/pwd\necho \"$CARGO_TARGET_DIR\"\necho \"$PATH\"\necho \"$1\"\n",
    );
    let path = format!("relative:{}::/nowhere", bin.display());

    let program = Program::find("indexer", Some(OsStr::new(&path))).expect("found");
    assert!(Program::find("indexer", Some(OsStr::new("relative:"))).is_none());
    let ran = program
        .run(
            &work,
            &[OsStr::new("scip")],
            &[("CARGO_TARGET_DIR", OsStr::new("/elsewhere/target"))],
            Limits::default(),
        )
        .expect("it runs");

    assert!(ran.status.success());
    let work = fs::canonicalize(&work).expect("the directory is there");
    let expected = format!(
        "{}\n/elsewhere/target\n{}:/nowhere\nscip\n",
        work.display(),
        bin.display()
    );
    assert_eq!(String::from_utf8_lossy(&ran.output), expected);
}

#[test]
fn a_program_named_by_an_absolute_path_is_found_there_and_a_relative_one_nowhere() {
    let scratch =
        Scratch(std::env::temp_dir().join(format!("logos-program-path-{}", std::process::id())));
    let bin = scratch.0.join("bin");
    fs::create_dir_all(&bin).expect("a directory is made");
    let script = bin.join("indexer");
    write_executable(&script, "#!/bin/sh\necho ran\n");
    let elsewhere = OsStr::new("/nowhere");
    let absolute = script.to_str().expect("the scratch path is UTF-8");

    let found = Program::find(absolute, Some(elsewhere)).expect("found where it is named");
    assert_eq!(found.program(), script.as_path());
    let ran = found
        .run(&scratch.0, &[], &[], Limits::default())
        .expect("it runs");
    assert_eq!(ran.output, b"ran\n");

    let on_path = OsStr::new(bin.to_str().expect("the scratch path is UTF-8"));
    assert!(Program::find("bin/indexer", Some(on_path)).is_none());
    assert!(Program::find("./indexer", Some(on_path)).is_none());
    let missing = bin.join("missing");
    assert!(
        Program::find(missing.to_str().expect("UTF-8"), Some(on_path)).is_none(),
        "a path to no file finds nothing"
    );
    assert!(
        Program::find(bin.to_str().expect("UTF-8"), Some(on_path)).is_none(),
        "a directory is no program"
    );
}
