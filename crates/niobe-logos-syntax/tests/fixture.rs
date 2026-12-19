// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The `shapes` fixture read by the syntax tier and compared with the tables
//! its README holds, which were written by hand from the source.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::fs;
use std::path::Path;

use niobe_logos_core::{NodeKind, Symbol};
use niobe_logos_syntax::{FileItems, read_rust};

const FIXTURE: &str = "tests/fixtures/shapes";

/// The rows of the table under the heading `heading` in the README, each a
/// row's cells with the backticks around them taken off.
fn table(heading: &str) -> Vec<Vec<String>> {
    let readme = fs::read_to_string(Path::new(FIXTURE).join("README.md"))
        .expect("the fixture's README is checked in");
    let section = readme
        .split("\n## ")
        .find(|section| section.starts_with(heading))
        .unwrap_or_else(|| panic!("the README has a section `{heading}`"));
    section
        .lines()
        .filter(|line| line.starts_with("| ") && !line.starts_with("| ---"))
        .skip(1)
        .map(|line| {
            line.trim_matches('|')
                .split(" | ")
                .map(|cell| unquote(cell.trim()))
                .collect()
        })
        .collect()
}

fn unquote(cell: &str) -> String {
    let cell = cell
        .strip_prefix("`` ")
        .and_then(|inner| inner.strip_suffix(" ``"))
        .or_else(|| {
            cell.strip_prefix("``")
                .and_then(|inner| inner.strip_suffix("``"))
        })
        .or_else(|| {
            cell.strip_prefix('`')
                .and_then(|inner| inner.strip_suffix('`'))
        })
        .unwrap_or(cell);
    cell.to_owned()
}

fn lines(cell: &str) -> (usize, usize) {
    let (first, last) = cell.split_once('-').expect("a range written first-last");
    (
        first.parse().expect("a line number"),
        last.parse().expect("a line number"),
    )
}

fn kind(cell: &str) -> NodeKind {
    match cell {
        "namespace" => NodeKind::Namespace,
        "type" => NodeKind::Type,
        "function" => NodeKind::Function,
        other => panic!("no kind is written `{other}`"),
    }
}

fn read(file: &str) -> FileItems {
    let modules = table("Files");
    let row = modules
        .iter()
        .find(|row| row[0] == file)
        .unwrap_or_else(|| panic!("the README lists {file}"));
    let module: Vec<&str> = match row[1].as_str() {
        "the crate root" => Vec::new(),
        path => path.split("::").collect(),
    };
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    read_rust(&source, "shapes", &module).expect("the fixture reads")
}

fn symbol(cell: &str) -> Symbol {
    Symbol::parse(cell).unwrap_or_else(|error| panic!("`{cell}` is a symbol: {error}"))
}

/// A node as the tables write it: its symbol, kind, parent and lines.
type Row = (Symbol, NodeKind, Option<Symbol>, (usize, usize));

fn the_nodes_are_those_written_by_hand(file: &str) {
    let read = read(file);
    let expected: Vec<Row> = table(&format!("Nodes of `{file}`"))
        .iter()
        .map(|row| {
            let parent = (row[2] != "file").then(|| symbol(&row[2]));
            (symbol(&row[0]), kind(&row[1]), parent, lines(&row[3]))
        })
        .collect();
    let found: Vec<Row> = read
        .items()
        .iter()
        .map(|item| {
            let span = item.span();
            (
                item.symbol().clone(),
                item.kind(),
                item.parent().cloned(),
                (span.first_line(), span.last_line()),
            )
        })
        .collect();
    assert_eq!(found, expected);
    assert!(read.duplicates().is_empty());
}

fn each_range_maps_to_the_node_written_by_hand(file: &str) {
    let read = read(file);
    for row in table(&format!("Lines of `{file}`")) {
        let (first, last) = lines(&row[0]);
        let found = read
            .narrowest(first, last)
            .map(|item| item.symbol().to_string());
        let expected = (row[1] != "file").then(|| row[1].clone());
        assert_eq!(found, expected, "lines {first}-{last}: {}", row[2]);
    }
}

#[test]
fn the_crate_roots_nodes_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("src/lib.rs");
}

#[test]
fn a_modules_nodes_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("src/read.rs");
}

#[test]
fn each_line_range_of_the_crate_root_maps_to_the_node_written_by_hand() {
    each_range_maps_to_the_node_written_by_hand("src/lib.rs");
}

#[test]
fn each_line_range_of_a_module_maps_to_the_node_written_by_hand() {
    each_range_maps_to_the_node_written_by_hand("src/read.rs");
}
