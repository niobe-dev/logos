// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! How long git history takes to read again after one new commit, in a
//! repository of a thousand commits whose history the index already keeps:
//! what each question pays, since each reads the history first.
//!
//! The repository is made with `git fast-import`, each commit changing one
//! of fifty of this repository's Rust files, so the commits are real code
//! read into parts.
//!
//! Timed only in an optimised build: `cargo test --release -p
//! niobe-logos-cli --test history_budget`. `cargo xtask ci` runs it unless
//! `LOGOS_UNTIMED` is set, as CI sets it.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use common::{Scratch, git, index_into, listed, rust_of};
use niobe_logos_cli::history;
use niobe_logos_index::Index;
use niobe_logos_syntax::Languages;

/// The commits the repository is made of.
const COMMITS: usize = 1_000;

/// The files they change.
const FILES: usize = 50;

/// The second the first commit is made at: 1 January 2026, 10:00 UTC.
const FIRST: u64 = 1_767_261_600;

/// The most the history may take after one new commit: two and a half
/// times the 132 ms measured on an Apple M2 Pro under a load of 38 to 49.
const WITHIN: Duration = Duration::from_millis(300);

/// `git` in the scratch repository, away from the operator's own
/// configuration.
fn git_in(scratch: &Scratch, args: &[&str]) -> Command {
    let mut command = Command::new("git");
    command
        .args(args)
        .current_dir(scratch.repo())
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .stdout(Stdio::null());
    command
}

/// One commit of the fast-import stream: the `n`th, changing `path` to
/// `text` with a line of its own added, under a subject of a type of work.
fn commit(data: &mut Vec<u8>, n: usize, path: &str, text: &[u8]) {
    let kinds = ["feat", "fix", "refactor", "test", "docs"];
    let subject = format!("{}: change {n}", kinds[n % kinds.len()]);
    let mut blob = text.to_vec();
    blob.extend_from_slice(format!("\n// change {n}\n").as_bytes());
    let at = FIRST + 60 * n as u64;
    let head = format!(
        "commit refs/heads/main\ncommitter A <a@example.com> {at} +0000\ndata {}\n{subject}\n",
        subject.len() + 1
    );
    data.extend_from_slice(head.as_bytes());
    data.extend_from_slice(format!("M 100644 inline {path}\ndata {}\n", blob.len()).as_bytes());
    data.extend_from_slice(&blob);
    data.extend_from_slice(b"\n\n");
}

/// A repository of [`COMMITS`] commits over [`FILES`] of this repository's
/// Rust files, checked out, indexed and its history read whole.
fn kept() -> (Scratch, Index) {
    let scratch = Scratch::new();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let texts: Vec<(String, Vec<u8>)> = rust_of(&source).into_iter().take(FILES).collect();
    assert_eq!(
        texts.len(),
        FILES,
        "this repository holds enough Rust files"
    );
    scratch.git(&["init", "-q", "-b", "main"]);
    let mut grown = texts.clone();
    let mut data = Vec::new();
    for n in 0..COMMITS {
        let (path, text) = &mut grown[n % FILES];
        commit(&mut data, n, path, text);
        text.extend_from_slice(format!("\n// change {n}\n").as_bytes());
    }
    let mut importing = git_in(&scratch, &["fast-import", "--quiet"])
        .stdin(Stdio::piped())
        .spawn()
        .expect("git fast-import starts");
    importing
        .stdin
        .take()
        .expect("its input is piped")
        .write_all(&data)
        .expect("the stream is written");
    assert!(importing.wait().expect("it ends").success());
    assert!(
        git_in(&scratch, &["checkout", "-q", "-f", "main"])
            .status()
            .expect("git runs")
            .success()
    );
    scratch.age();
    let root = scratch.repo();
    let cache = scratch.cache("cache");
    index_into(&cache, &root, &listed(&root));
    let mut index = Index::open(&cache).expect("the index opens");
    let read = history::read(
        &git(),
        &mut index,
        &root,
        history::MOST,
        &Languages::built_in(),
    )
    .expect("the history reads");
    assert_eq!(read.commits.len(), COMMITS);
    (scratch, index)
}

/// The median of eleven reads of the history, each after one new commit.
fn after_one_commit(scratch: &Scratch, index: &mut Index) -> Duration {
    let root = scratch.repo();
    let languages = Languages::built_in();
    let mut times: Vec<Duration> = (0..11)
        .map(|round| {
            scratch.write(
                "crates/new/src/lib.rs",
                format!("pub fn round_{round}() {{}}\n").as_bytes(),
            );
            scratch.git(&["add", "-A"]);
            scratch.git(&["commit", "-qm", &format!("feat: round {round}")]);
            let started = Instant::now();
            let read = history::read(&git(), index, &root, history::ASKED, &languages)
                .expect("the history reads");
            let took = started.elapsed();
            assert_eq!(read.read_now, 1, "only the new commit is read");
            took
        })
        .collect();
    times.sort();
    times[times.len() / 2]
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
#[allow(
    clippy::print_stderr,
    reason = "the figure a timed test measured is worth reading beside its verdict"
)]
fn history_is_read_again_after_one_new_commit_within_three_hundred_milliseconds() {
    let (scratch, mut index) = kept();

    let took = after_one_commit(&scratch, &mut index);

    eprintln!(
        "{COMMITS} commits over {FILES} files: history after one new commit, the median of 11: {took:?}"
    );
    assert!(took < WITHIN, "{took:?}");
}
