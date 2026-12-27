// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! How long the graph of a copy of this repository's Rust files takes to
//! build from the stores the index read back, which a question after any
//! file changed pays, and to read back once kept.
//!
//! Timed only in an optimised build, where the figures measure the graph
//! rather than the debug build: `cargo test --release -p niobe-logos-cli
//! --test graph_budget`. `cargo xtask ci` runs it unless `LOGOS_UNTIMED` is
//! set, as CI sets it, since a shared runner's times move by tens of
//! percent between runs.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use common::{Scratch, copied, index_into, listed};
use niobe_logos_cli::graph::{self, Came, Loaded};
use niobe_logos_index::Index;
use niobe_logos_syntax::Languages;

/// Held while a test times, so the tests of this binary take turns rather
/// than share the cores they are timed on.
static TURN: Mutex<()> = Mutex::new(());

/// A copy of this repository's Rust files, indexed, and what the index
/// holds of it read back.
fn indexed(scratch: &Scratch) -> (Index, Loaded) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    copied(scratch, &source);
    let root = scratch.repo();
    let cache = scratch.cache("cache");
    index_into(&cache, &root, &listed(&root));
    let index = Index::open(&cache).expect("the index opens");
    let loaded = graph::load(&index, &root)
        .expect("the index reads")
        .expect("the repository is indexed");
    (index, loaded)
}

/// The median of 31 runs of `run`.
fn median(mut run: impl FnMut() -> Duration) -> Duration {
    let mut times: Vec<Duration> = (0..31).map(|_| run()).collect();
    times.sort();
    times[times.len() / 2]
}

#[allow(
    clippy::print_stderr,
    reason = "the figure a timed test measured is worth reading beside its verdict"
)]
fn report(what: &str, took: Duration) {
    eprintln!("this repository's Rust files: {what}: {took:?}");
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn the_graph_of_this_repositorys_rust_files_builds_from_its_stores_in_under_a_budget() {
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = Scratch::new();
    let (_, loaded) = indexed(&scratch);
    let languages = Languages::built_in();
    let mut uses = 0;
    let built = median(|| {
        let started = Instant::now();
        let graph = loaded.graph(&languages).expect("the graph is built");
        let took = started.elapsed();
        uses = graph.uses().len();
        took
    });
    report(
        &format!("the graph built, {uses} uses, the median of 31"),
        built,
    );
    assert!(
        uses > 10_000,
        "the repository's parts use each other: {uses}"
    );
    assert!(built < Duration::from_millis(BUILT_MOST), "{built:?}");
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn the_kept_graph_of_this_repositorys_rust_files_reads_back_in_under_a_budget() {
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = Scratch::new();
    let (index, _) = indexed(&scratch);
    let root = scratch.repo();
    let languages = Languages::built_in();
    let (first, _) = graph::warm(&index, &root, &languages)
        .expect("the graph is built")
        .expect("the repository is indexed");
    assert_eq!(first.came(), Came::Built);
    let read = median(|| {
        let started = Instant::now();
        let (files, graph) = graph::warm(&index, &root, &languages)
            .expect("the graph is read")
            .expect("the repository is indexed");
        let took = started.elapsed();
        assert_eq!(files.came(), Came::Kept);
        drop(graph);
        took
    });
    report(
        "the kept graph read back with its stores, the median of 31",
        read,
    );
    assert!(read < Duration::from_millis(READ_MOST), "{read:?}");
}

/// The most the graph may take to build, in milliseconds: it took 45 ms on
/// an M2 Pro at a load average of 10 to 16, and 55 ms at 29 to 37.
const BUILT_MOST: u64 = 100;

/// The most the kept graph and its stores may take to read back, in
/// milliseconds: 19 ms on the same machine at a load average of 19 to 25,
/// and 36 ms at 29 to 37.
const READ_MOST: u64 = 60;
