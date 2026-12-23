// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The code graph of the SCIP crate's `luacalls` fixture, read in Lua added
//! from a description — tree-sitter-lua's WebAssembly, from the syntax
//! crate's fixture — and joined to the index its README says an indexer of
//! Lua writes: one naming each part as the description does, joined by
//! name, and one naming them its own way, joined by where it defines them.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::PathBuf;

use niobe_logos_cli::graph::{self, Compiled, File};
use niobe_logos_core::{Known, LinkKind, NodeId, RepoPath, Sha256, Symbol};
use niobe_logos_syntax::{Described, Description, FileItems, Languages, Reading, Surroundings};

const DESCRIPTION: &str = include_str!("../../niobe-logos-syntax/tests/fixtures/lua/lua.toml");
const GRAMMAR: &[u8] =
    include_bytes!("../../niobe-logos-syntax/tests/fixtures/lua/tree-sitter-lua.wasm");
const SOURCES: [&str; 2] = ["geo/shapes.lua", "report.lua"];

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../niobe-logos-scip/tests/fixtures/luacalls")
}

fn languages(joins: &str) -> Languages {
    let text = format!("{DESCRIPTION}\n[indexer]\nprogram = \"scip-lua\"\njoins = \"{joins}\"\n");
    let lua = Described::new(
        Description::parse(&text).expect("the description reads"),
        GRAMMAR.to_vec(),
    );
    let (languages, refused) = Languages::built_in_and(vec![lua]);
    assert!(
        refused.is_empty(),
        "Lua claims no built-in language's files"
    );
    languages
}

struct Read {
    path: RepoPath,
    content: Sha256,
    items: FileItems,
}

/// What `joins` joins each use of the index `index` to, by the `from`,
/// `to` and kind of each exact use.
fn uses(joins: &str, index: &str) -> BTreeSet<(NodeId, NodeId, LinkKind)> {
    let languages = languages(joins);
    let around = Surroundings::new("repo");
    let read: Vec<Read> = SOURCES
        .iter()
        .map(|written| {
            let path = RepoPath::new(written).expect("a fixture path");
            let source = fs::read_to_string(fixture().join(written)).expect("the fixture is there");
            let language = languages.of(&path).expect("Lua claims it");
            let items = language
                .read(&source, &language.place(&path, &around), Reading::Whole)
                .expect("the fixture reads");
            Read {
                path,
                content: Sha256::of(source.as_bytes()),
                items,
            }
        })
        .collect();
    let scip =
        niobe_logos_scip::read(&fs::read(fixture().join(index)).expect("the index is there"))
            .expect("the index reads");
    let compiled: HashMap<RepoPath, Compiled<'_>> = scip
        .documents()
        .iter()
        .map(|document| {
            let content = read
                .iter()
                .find(|file| &file.path == document.path())
                .map(|file| file.content)
                .expect("the index names the fixture's files");
            (document.path().clone(), Compiled { content, document })
        })
        .collect();
    let files: Vec<File<'_>> = read
        .iter()
        .map(|file| File {
            path: &file.path,
            content: file.content,
            items: &file.items,
        })
        .collect();
    graph::build(&files, &compiled, &languages)
        .expect("a graph")
        .uses()
        .iter()
        .filter(|one| one.known == Known::Exact)
        .map(|one| (one.from.clone(), one.to.clone(), one.kind))
        .collect()
}

fn part(written: &str) -> NodeId {
    NodeId::Symbol(Box::new(
        Symbol::parse(&format!(". repo . {written}")).expect("the test writes a symbol"),
    ))
}

fn expected() -> BTreeSet<(NodeId, NodeId, LinkKind)> {
    let summary = part("report/summary().");
    [
        (
            summary.clone(),
            part("`geo/shapes`/`M.area`()."),
            LinkKind::Calls,
        ),
        (
            summary.clone(),
            part("`geo/shapes`/`M.perimeter`()."),
            LinkKind::Calls,
        ),
        (part("report/twice()."), summary, LinkKind::Calls),
    ]
    .into_iter()
    .collect()
}

#[test]
fn an_indexer_naming_parts_as_the_description_does_joins_each_use_to_its_part_by_name() {
    assert_eq!(uses("name", "index.scip"), expected());
}

#[test]
fn an_indexer_naming_parts_its_own_way_joins_each_use_to_the_part_holding_its_definition() {
    assert_eq!(uses("place", "index-by-place.scip"), expected());
    assert!(
        uses("name", "index-by-place.scip").is_empty(),
        "by name, no part of the repository's is named as it names them"
    );
}
