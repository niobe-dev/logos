// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Text a repository can hold on which a grammar's work grows faster than
//! the file — a token opened again and again and never closed — is
//! stopped past the work a file of its size is allowed and left unread,
//! saying why, rather than parsed for as long as it takes.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::time::{Duration, Instant};

use niobe_logos_core::RepoPath;
use niobe_logos_syntax::{Languages, Reading, Surroundings, SyntaxError};

/// The longest a refused file may take to be refused, on a loaded machine
/// in a debug build: far under what parsing it whole took.
const REFUSED_WITHIN: Duration = Duration::from_secs(20);

/// Reads `source` as the file at `path`, and how long it took.
fn read(path: &str, source: &str) -> (Result<(), SyntaxError>, Duration) {
    let path = RepoPath::new(path).expect("a path the test writes is one");
    let languages = Languages::built_in();
    let language = languages.of(&path).expect("the language is built in");
    let around = Surroundings::new("probe");
    let started = Instant::now();
    let read = language
        .read(source, &language.place(&path, &around), Reading::Whole)
        .map(|_| ());
    (read, started.elapsed())
}

fn refused(path: &str, opened: &str, times: usize) {
    let source = opened.repeat(times);
    let (read, took) = read(path, &source);
    assert!(
        matches!(read, Err(SyntaxError::Costly)),
        "{path} of {} bytes: {read:?} in {took:?}",
        source.len()
    );
    assert!(took < REFUSED_WITHIN, "{path} took {took:?} to refuse");
}

#[test]
fn a_rust_file_of_raw_strings_opened_and_never_closed_is_refused() {
    refused("src/lib.rs", "r#\"", 60_000);
}

#[test]
fn a_swift_file_of_comments_opened_and_never_closed_is_refused() {
    refused("Sources/A.swift", "/*", 60_000);
}

#[test]
fn a_long_typescript_file_whose_work_grows_only_with_it_is_still_read() {
    let source = "\"".repeat(120_000);
    let (read, took) = read("src/a.ts", &source);
    assert!(read.is_ok(), "{read:?} in {took:?}");
}
