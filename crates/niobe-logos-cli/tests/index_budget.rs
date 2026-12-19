// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! How long indexing takes on a tree the size of a real workspace: from
//! nothing, and again after one file is saved.
//!
//! Timed only in an optimised build, where the figures measure the index
//! rather than the debug build: `cargo test --release -p niobe-logos-cli
//! --test index_budget`. `cargo xtask ci` runs it unless `LOGOS_UNTIMED` is
//! set, as CI sets it, since a shared runner's times move by tens of
//! percent between runs.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use common::{Scratch, git, index_into, listed};
use niobe_logos_repo::Limits;

/// The tree the budgets are set for: the Rust files of a workspace of
/// about the size of Niobe's, 227 files and 10.9 MB.
const FILES: usize = 227;
const BYTES: usize = 10_900_000;

/// Held while a test times, so the tests of this binary take turns rather
/// than share the cores they are timed on.
static TURN: Mutex<()> = Mutex::new(());

/// The Rust files `source` lists, with their bytes.
fn rust_of(source: &Path) -> Vec<(String, Vec<u8>)> {
    let texts: Vec<(String, Vec<u8>)> = git()
        .list(source, Limits::default())
        .expect("git lists the source tree")
        .paths()
        .iter()
        .map(|path| path.as_str().to_owned())
        .filter(|path| path.ends_with(".rs"))
        .filter_map(|path| fs::read(source.join(&path)).ok().map(|bytes| (path, bytes)))
        .collect();
    assert!(!texts.is_empty(), "the source tree holds Rust files");
    texts
}

/// Commits what `scratch` holds and dates it an hour back, as a working
/// tree's files are that were not saved a moment ago, then has git note
/// the new dates, as any `git status` run in a checkout does; otherwise
/// every question the index asks has git hash every file again, which no
/// checkout in use does.
fn settle(scratch: &Scratch) {
    scratch.git(&["init", "-q"]);
    scratch.commit_all();
    scratch.age();
    scratch.git(&["update-index", "-q", "--refresh"]);
}

/// Lays out `files` Rust files holding `bytes` between them, each made of
/// `source`'s Rust files one after another and opening with a line of its
/// own, so every file is a content of its own.
fn sized_like(scratch: &Scratch, source: &Path, files: usize, bytes: usize) -> Vec<String> {
    let texts = rust_of(source);
    let each = bytes / files;
    let mut next = texts.iter().cycle();
    let written: Vec<String> = (0..files)
        .map(|n| {
            let at = format!("crates/c{}/src/m{n}.rs", n % 12);
            let mut made = format!("// file {n}\n").into_bytes();
            while made.len() < each {
                let (_, text) = next.next().expect("the cycle never ends");
                made.extend_from_slice(text);
            }
            scratch.write(&at, &made);
            at
        })
        .collect();
    settle(scratch);
    written
}

/// Lays out a copy of `source`'s Rust files.
fn copied(scratch: &Scratch, source: &Path) -> Vec<String> {
    let written = rust_of(source)
        .into_iter()
        .map(|(path, text)| {
            scratch.write(&path, &text);
            path
        })
        .collect();
    settle(scratch);
    written
}

fn timed(run: impl FnOnce()) -> Duration {
    let started = Instant::now();
    run();
    started.elapsed()
}

/// The fastest of three indexes from nothing, each into a cache of its own.
fn cold(scratch: &Scratch) -> Duration {
    let root = scratch.repo();
    (0..3)
        .map(|n| {
            let cache = scratch.cache(&format!("cold{n}"));
            timed(|| {
                let asked = listed(&root);
                index_into(&cache, &root, &asked);
            })
        })
        .min()
        .expect("three runs")
}

/// The median of eleven indexes after one file of median size is saved.
fn after_one_save(scratch: &Scratch, written: &[String]) -> Duration {
    let root = scratch.repo();
    let cache = scratch.cache("warm");
    index_into(&cache, &root, &listed(&root));
    let mut sized: Vec<(u64, &String)> = written
        .iter()
        .map(|path| {
            let size = fs::metadata(root.join(path)).expect("written").len();
            (size, path)
        })
        .collect();
    sized.sort();
    let (_, edited) = sized[sized.len() / 2];
    let original = fs::read(root.join(edited)).expect("written");
    let mut times: Vec<Duration> = (0..11)
        .map(|round| {
            let mut changed = original.clone();
            changed.extend_from_slice(format!("\n// saved {round}\n").as_bytes());
            fs::write(root.join(edited), &changed).expect("saved");
            timed(|| {
                let report = index_into(&cache, &root, &listed(&root));
                assert!(report.parsed == 1, "{report:?}");
            })
        })
        .collect();
    times.sort();
    times[times.len() / 2]
}

/// Says what a budget test measured, for whoever runs the binary with
/// `--nocapture` to read a figure off it.
#[allow(
    clippy::print_stderr,
    reason = "the figure a timed test measured is worth reading beside its verdict"
)]
fn report(what: &str, took: Duration) {
    eprintln!("{FILES} Rust files, {BYTES} bytes: {what}: {took:?}");
}

fn this_repository() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_tree_the_size_of_a_real_workspace_is_indexed_from_nothing_within_two_seconds() {
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = Scratch::new();
    sized_like(&scratch, &this_repository(), FILES, BYTES);

    let took = cold(&scratch);

    assert!(took < Duration::from_secs(2), "{took:?}");
    report("from nothing, the fastest of 3", took);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn after_one_file_is_saved_the_index_is_up_to_date_within_fifty_milliseconds() {
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = Scratch::new();
    let written = sized_like(&scratch, &this_repository(), FILES, BYTES);

    let took = after_one_save(&scratch, &written);

    assert!(took < Duration::from_millis(50), "{took:?}");
    report("after one save, the median of 11", took);
}

#[test]
#[ignore = "times a copy of the tree LOGOS_INDEX_DIR names, which only a person running it sets"]
#[allow(
    clippy::print_stderr,
    reason = "the figures of a tree timed by hand are what running this test is for"
)]
fn the_tree_logos_index_dir_names_is_timed() {
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let source = std::env::var_os("LOGOS_INDEX_DIR").expect("LOGOS_INDEX_DIR names a tree");
    let scratch = Scratch::new();
    let written = copied(&scratch, Path::new(&source));
    let bytes: u64 = written
        .iter()
        .map(|path| {
            fs::metadata(scratch.repo().join(path))
                .expect("written")
                .len()
        })
        .sum();

    let cold = cold(&scratch);
    let warm = after_one_save(&scratch, &written);

    eprintln!(
        "{} Rust files, {bytes} bytes: from nothing {cold:?} (fastest of 3), after one save {warm:?} (median of 11)",
        written.len()
    );
}
