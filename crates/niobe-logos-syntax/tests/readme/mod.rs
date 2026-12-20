// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The tables a fixture's README holds, written by hand from its source,
//! read for the tests that compare the syntax tier against them.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::fs;
use std::path::Path;

use niobe_logos_core::NodeKind;

/// The rows of the table under the heading `heading` in `fixture`'s README, each a
/// row's cells with the backticks around them taken off.
pub fn table(fixture: &str, heading: &str) -> Vec<Vec<String>> {
    let readme = fs::read_to_string(Path::new(fixture).join("README.md"))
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

pub fn lines(cell: &str) -> (usize, usize) {
    let (first, last) = cell.split_once('-').expect("a range written first-last");
    (
        first.parse().expect("a line number"),
        last.parse().expect("a line number"),
    )
}

pub fn kind(cell: &str) -> NodeKind {
    match cell {
        "namespace" => NodeKind::Namespace,
        "type" => NodeKind::Type,
        "function" => NodeKind::Function,
        other => panic!("no kind is written `{other}`"),
    }
}
