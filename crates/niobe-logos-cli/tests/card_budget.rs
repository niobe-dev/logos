// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! How long a card takes from a warm index: the graph the index loads
//! already built, as a program holding it answers, for the part most used
//! in a copy of this repository's Rust files and for a file.
//!
//! What it takes to load the index and build the graph is measured beside
//! it and reported, not held to the budget: `logos card` run as a command
//! pays it each time.
//!
//! Timed only in an optimised build: `cargo test --release -p
//! niobe-logos-cli --test card_budget`. `cargo xtask ci` runs it unless
//! `LOGOS_UNTIMED` is set, as CI sets it.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use common::{Scratch, copied, index_into, listed};
use niobe_logos_cli::graph::{self, Graph, Loaded};
use niobe_logos_cli::reading;
use niobe_logos_core::{NodeId, RepoPath};
use niobe_logos_index::Index;
use niobe_logos_syntax::Languages;

/// A copy of this repository's Rust files, indexed, its graph built; what
/// loading the index and building the graph took.
fn warm(scratch: &Scratch) -> (Loaded, Graph, Duration) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    copied(scratch, &source);
    let root = scratch.repo();
    let cache = scratch.cache("cache");
    index_into(&cache, &root, &listed(&root));
    let index = Index::open(&cache).expect("the index opens");
    let started = Instant::now();
    let loaded = graph::load(&index, &root)
        .expect("the index reads")
        .expect("the repository is indexed");
    let graph = loaded
        .graph(&Languages::built_in())
        .expect("the graph is built");
    (loaded, graph, started.elapsed())
}

/// The part the most uses reach.
fn most_used(graph: &Graph) -> NodeId {
    let mut counted: HashMap<&NodeId, usize> = HashMap::new();
    for one in graph.uses() {
        *counted.entry(&one.to).or_default() += 1;
    }
    counted
        .into_iter()
        .max_by(|(one, a), (other, b)| a.cmp(b).then_with(|| other.cmp(one)))
        .map(|(id, _)| id.clone())
        .expect("the repository's parts use each other")
}

/// The median of 31 cards of `id`.
fn median_card(loaded: &Loaded, graph: &Graph, id: &NodeId) -> Duration {
    let mut times: Vec<Duration> = (0..31)
        .map(|_| {
            let started = Instant::now();
            let card = reading::card(loaded, graph, id).expect("the part is in the graph");
            let took = started.elapsed();
            assert_eq!(card.part, id.to_string());
            took
        })
        .collect();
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
fn a_card_from_a_warm_index_takes_under_ten_milliseconds() {
    let scratch = Scratch::new();
    let (loaded, graph, built) = warm(&scratch);
    let busiest = most_used(&graph);
    let file = NodeId::Path(RepoPath::new("crates/niobe-logos-cli/src/graph.rs").expect("a path"));

    let part = median_card(&loaded, &graph, &busiest);
    let whole_file = median_card(&loaded, &graph, &file);

    report("the index loaded and the graph built", built);
    report(&format!("a card of {busiest}, the median of 31"), part);
    report("a card of a file, the median of 31", whole_file);
    assert!(part < Duration::from_millis(10), "{part:?}");
    assert!(whole_file < Duration::from_millis(10), "{whole_file:?}");
}
