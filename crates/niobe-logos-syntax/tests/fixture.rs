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

use niobe_logos_core::link::{Known, LinkKind};
use niobe_logos_core::{NodeId, NodeKind, RepoPath, Symbol};
use niobe_logos_syntax::{FileItems, ReadFile, read_rust, resolve};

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

#[test]
fn a_module_twice_down_has_the_nodes_written_by_hand() {
    the_nodes_are_those_written_by_hand("src/read/uses.rs");
}

/// A use as the Uses table writes it: file, line, from, kind, to, rule.
type UseRow = (String, usize, String, String, String, String);

/// A node as the table writes it: a symbol, or a file by its path.
fn node_cell(id: &NodeId) -> String {
    match id {
        NodeId::Path(path) => path.as_str().to_owned(),
        NodeId::Symbol(symbol) => symbol.to_string(),
    }
}

/// The part a use is in as the table writes it: `file` where it is in no
/// part of its file.
fn from_cell(id: &NodeId, file: &str) -> String {
    match id {
        NodeId::Path(path) if path.as_str() == file => "file".to_owned(),
        other => node_cell(other),
    }
}

fn kind_cell(kind: LinkKind) -> &'static str {
    match kind {
        LinkKind::Calls => "calls",
        LinkKind::References => "references",
        LinkKind::Imports => "imports",
        LinkKind::Implements => "implements",
    }
}

#[test]
fn the_uses_resolved_across_the_crate_are_those_written_by_hand() {
    let files: Vec<(RepoPath, FileItems)> = table("Files")
        .iter()
        .map(|row| {
            let path = RepoPath::new(&row[0]).expect("the README names a path");
            (path, read(&row[0]))
        })
        .collect();
    let read: Vec<ReadFile<'_>> = files
        .iter()
        .map(|(path, items)| ReadFile { path, items })
        .collect();
    let resolution = resolve(&read);
    let mut found: Vec<UseRow> = resolution
        .resolved()
        .iter()
        .map(|resolved| {
            let file = resolved.path().as_str();
            let used = resolved.used();
            let rule = match &used.known {
                Known::BestEffort(label) => label.as_str().to_owned(),
                Known::Exact => "exact".to_owned(),
            };
            (
                file.to_owned(),
                resolved.line(),
                from_cell(&used.from, file),
                kind_cell(used.kind).to_owned(),
                node_cell(&used.to),
                rule,
            )
        })
        .collect();
    let mut expected: Vec<UseRow> = table("Uses")
        .into_iter()
        .map(|row| {
            let line = row[1].parse().expect("a line number");
            let [file, _, from, kind, to, rule] =
                <[String; 6]>::try_from(row).expect("a row of six cells");
            (file, line, from, kind, to, rule)
        })
        .collect();
    found.sort();
    expected.sort();
    assert_eq!(found, expected);
}
