// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A program a test writes and then runs.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// Writes `text` to `path` as a program, through a `sh` of its own.
///
/// Linux refuses to run a file any process holds open for writing
/// (`ETXTBSY`), and a process another test thread forks while this one
/// holds the file open keeps the descriptor until it runs its own program,
/// so a program written here and run at once fails now and then. Written
/// by `sh`, the descriptor is never this process's to hand on.
pub fn write_executable(path: &Path, text: &str) {
    let mut sh = Command::new("/bin/sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .expect("sh starts");
    sh.stdin
        .take()
        .expect("its input is piped")
        .write_all(text.as_bytes())
        .expect("the program is handed to sh");
    assert!(
        sh.wait().expect("sh ends").success(),
        "the program is written"
    );
}
