// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A graph kept in the index and read back: built and kept the first time,
//! read back after, answering as the graph built from every file read back
//! whole does, and built again once anything it was built from moved.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::path::Path;

use common::{Scratch, index_into, listed, settle};
use niobe_logos_cli::graph::{self, Came, Graph, Loaded, Warm};
use niobe_logos_cli::reading;
use niobe_logos_core::NodeId;
use niobe_logos_index::{Index, Precise};
use niobe_logos_syntax::Languages;

const LIB: &str = "pub mod area;\n";

const AREA: &str = "pub fn scaled(side: u32, by: u32) -> u32 {\n    side * by\n}\n\npub fn twice(side: u32) -> u32 {\n    scaled(side, 2)\n}\n";

const AREA_LATER: &str = "pub fn scaled(side: u32, by: u32, plus: u32) -> u32 {\n    side * by + plus\n}\n\npub fn twice(side: u32) -> u32 {\n    scaled(side, 2, 0)\n}\n";

/// A crate of two files, committed and indexed.
fn laid_out(scratch: &Scratch) {
    scratch.write("Cargo.toml", b"[package]\nname = \"demo\"\n");
    scratch.write("src/lib.rs", LIB.as_bytes());
    scratch.write("src/area.rs", AREA.as_bytes());
    settle(scratch);
    index_again(scratch);
}

fn index_again(scratch: &Scratch) {
    let root = scratch.repo();
    index_into(&scratch.cache("cache"), &root, &listed(&root));
}

fn opened(scratch: &Scratch) -> Index {
    Index::open(&scratch.cache("cache")).expect("the index opens")
}

fn warm<'i>(index: &'i Index, root: &Path) -> (Warm<'i>, Graph) {
    graph::warm(index, root, &Languages::built_in())
        .expect("the graph is read or built")
        .expect("the repository is indexed")
}

fn whole(index: &Index, root: &Path) -> (Loaded, Graph) {
    let loaded = graph::load(index, root)
        .expect("the index reads")
        .expect("the repository is indexed");
    let graph = loaded
        .graph(&Languages::built_in())
        .expect("the graph is built");
    (loaded, graph)
}

/// The function `scaled`, which takes the parameters.
fn scaled(graph: &Graph) -> NodeId {
    graph
        .tree()
        .iter()
        .find(|node| node.name() == "scaled")
        .map(|node| node.id().clone())
        .expect("the tree holds scaled")
}

/// What the graph `warm` read answers of `scaled`, beside what the graph
/// built from every file read back whole answers.
fn answered_alike(index: &Index, root: &Path, files: &Warm<'_>, graph: &Graph) {
    let (loaded, built) = whole(index, root);
    assert_eq!(
        graph.tree().iter().collect::<Vec<_>>(),
        built.tree().iter().collect::<Vec<_>>()
    );
    assert_eq!(graph.uses(), built.uses());
    assert_eq!(graph.counts(), built.counts());
    let id = scaled(graph);
    assert_eq!(
        reading::card(files, graph, &id),
        reading::card(&loaded, &built, &id)
    );
    assert_eq!(
        reading::refs(files, graph, &id),
        reading::refs(&loaded, &built, &id)
    );
    assert_eq!(
        reading::named(files, graph, "side"),
        reading::named(&loaded, &built, "side")
    );
}

#[test]
fn a_graph_built_once_is_read_back_after_and_answers_as_one_built_from_every_file() {
    let scratch = Scratch::new();
    laid_out(&scratch);
    let root = scratch.repo();
    let index = opened(&scratch);

    let (first, _) = warm(&index, &root);
    let (files, graph) = warm(&index, &root);

    assert_eq!(first.came(), Came::Built);
    assert_eq!(files.came(), Came::Kept);
    let card = reading::card(&files, &graph, &scaled(&graph)).expect("a card");
    let parameters: Vec<&str> = card
        .parameters
        .iter()
        .map(|parameter| parameter.name.as_str())
        .collect();
    assert_eq!(parameters, ["side", "by"]);
    answered_alike(&index, &root, &files, &graph);
}

#[test]
fn a_file_changed_since_has_the_graph_built_again_from_it_and_kept_after() {
    let scratch = Scratch::new();
    laid_out(&scratch);
    let root = scratch.repo();
    warm(&opened(&scratch), &root);

    scratch.write("src/area.rs", AREA_LATER.as_bytes());
    index_again(&scratch);
    let index = opened(&scratch);
    let (files, graph) = warm(&index, &root);
    let (again, _) = warm(&index, &root);

    assert_eq!(files.came(), Came::Built);
    assert_eq!(again.came(), Came::Kept);
    let card = reading::card(&files, &graph, &scaled(&graph)).expect("a card");
    let parameters: Vec<&str> = card
        .parameters
        .iter()
        .map(|parameter| parameter.name.as_str())
        .collect();
    assert_eq!(parameters, ["side", "by", "plus"]);
    answered_alike(&index, &root, &files, &graph);
}

/// A run of the same rust-analyzer started at `taken`, which found nothing.
fn run(taken: i64) -> Precise {
    Precise {
        indexer: "rust-analyzer".to_owned(),
        tool: "rust-analyzer 1.0.0".to_owned(),
        head: None,
        taken,
        files: Vec::new(),
    }
}

#[test]
fn a_compiler_run_since_has_the_graph_built_again_even_one_of_the_same_tool() {
    let scratch = Scratch::new();
    laid_out(&scratch);
    let root = scratch.repo();
    let mut index = opened(&scratch);
    warm(&index, &root);

    index
        .save_precise(&root, &run(1))
        .expect("the run is saved");
    let first = warm(&index, &root).0.came();
    let kept = warm(&index, &root).0.came();
    index
        .save_precise(&root, &run(2))
        .expect("the run is saved");
    let (files, graph) = warm(&index, &root);

    assert_eq!(first, Came::Built);
    assert_eq!(kept, Came::Kept);
    assert_eq!(
        files.came(),
        Came::Built,
        "a later run replaces what it found"
    );
    answered_alike(&index, &root, &files, &graph);
}

#[test]
fn a_kept_graph_that_does_not_read_back_is_built_again_and_answers_all_the_same() {
    let scratch = Scratch::new();
    laid_out(&scratch);
    let root = scratch.repo();
    warm(&opened(&scratch), &root);
    rusqlite::Connection::open(scratch.cache("cache").join("index.sqlite"))
        .expect("the index opens")
        .execute("UPDATE graphs SET graph = substr(graph, 1, 40)", [])
        .expect("the kept graph is cut short");

    let index = opened(&scratch);
    let (files, graph) = warm(&index, &root);

    assert_eq!(files.came(), Came::Built);
    answered_alike(&index, &root, &files, &graph);
    assert_eq!(warm(&index, &root).0.came(), Came::Kept);
}
