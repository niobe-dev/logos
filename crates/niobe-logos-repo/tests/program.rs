// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A program run in a directory with variables set over Logos's own, and
//! `PATH` kept to its absolute entries.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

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
    fs::write(
        &script,
        "#!/bin/sh\n/bin/pwd\necho \"$CARGO_TARGET_DIR\"\necho \"$PATH\"\necho \"$1\"\n",
    )
    .expect("the stand-in is written");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("made executable");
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
