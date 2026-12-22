// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The index `rust-analyzer scip` wrote of the `calls` fixture, the one
//! scip-python wrote of `pycalls`, the one scip-typescript wrote of
//! `tscalls`, the one scip-go wrote of `gocalls`, and those scip-java,
//! scip-clang and scip-dotnet wrote of `javacalls`, `cppcalls` and
//! `cscalls`, read and compared with the tables each README holds, which
//! were written by hand from the source; then the first
//! cut short, its bytes changed one at a time and random bytes, none of
//! which may panic.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::fs;
use std::path::Path;

use niobe_logos_core::symbol::Descriptor;
use niobe_logos_scip::{Document, Role, read};

/// A fixture: its directory, the packages its symbols are in, and the
/// indexer that wrote its index, by name and the start of its version.
struct Fixture {
    dir: &'static str,
    packages: &'static [&'static str],
    tool: &'static str,
    version: &'static str,
}

const CALLS: Fixture = Fixture {
    dir: "tests/fixtures/calls",
    packages: &["calls"],
    tool: "rust-analyzer",
    version: "1.91.0",
};

const PYCALLS: Fixture = Fixture {
    dir: "tests/fixtures/pycalls",
    packages: &["pycalls"],
    tool: "scip-python",
    version: "0.6.8",
};

const TSCALLS: Fixture = Fixture {
    dir: "tests/fixtures/tscalls",
    packages: &["@calls/shapes", "report", "."],
    tool: "scip-typescript",
    version: "0.6.2",
};

const GOCALLS: Fixture = Fixture {
    dir: "tests/fixtures/gocalls",
    packages: &["example.com/gocalls"],
    tool: "scip-go",
    version: "0.2.10",
};

const JAVACALLS: Fixture = Fixture {
    dir: "tests/fixtures/javacalls",
    packages: &["."],
    tool: "scip-java",
    version: "0.14.2",
};

const CPPCALLS: Fixture = Fixture {
    dir: "tests/fixtures/cppcalls",
    packages: &["."],
    tool: "scip-clang",
    version: "0.4.3",
};

/// scip-dotnet 0.2.16 names itself by a version it was never released as.
const CSCALLS: Fixture = Fixture {
    dir: "tests/fixtures/cscalls",
    packages: &["."],
    tool: "scip-dotnet",
    version: "0.1.0-SNAPSHOT",
};

fn index() -> Vec<u8> {
    index_of(&CALLS)
}

fn index_of(fixture: &Fixture) -> Vec<u8> {
    fs::read(Path::new(fixture.dir).join("index.scip")).expect("the fixture's index is checked in")
}

/// The rows of the table under `heading` in the README, backticks around
/// each cell taken off: a cell quoted with two, its content opening or
/// ending with one, keeps that one.
fn table(fixture: &Fixture, heading: &str) -> Vec<Vec<String>> {
    let readme = fs::read_to_string(Path::new(fixture.dir).join("README.md"))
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
                .map(|cell| unquote(cell.trim()).to_owned())
                .collect()
        })
        .collect()
}

fn unquote(cell: &str) -> &str {
    cell.strip_prefix("``")
        .and_then(|inner| inner.strip_suffix("``"))
        .or_else(|| {
            cell.strip_prefix('`')
                .and_then(|inner| inner.strip_suffix('`'))
        })
        .unwrap_or(cell)
}

/// Each occurrence of the package's own symbols with `role`, as a row: its
/// file, line and symbol. A module named on the way to something in it is
/// no reference.
fn rows(documents: &[Document], packages: &[&str], role: Role) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = documents
        .iter()
        .flat_map(|document| {
            document
                .occurrences()
                .iter()
                .filter(move |occurrence| occurrence.role() == role)
                .filter_map(move |occurrence| {
                    let symbol = document.symbol(occurrence);
                    let module = matches!(symbol.descriptors().last(), Descriptor::Namespace(_));
                    (packages.contains(&symbol.package()) && (role == Role::Definition || !module))
                        .then(|| {
                            vec![
                                document.path().as_str().to_owned(),
                                occurrence.line().to_string(),
                                symbol.to_string(),
                            ]
                        })
                })
        })
        .collect();
    rows.sort();
    rows
}

fn sorted(mut rows: Vec<Vec<String>>) -> Vec<Vec<String>> {
    rows.sort();
    rows
}

fn holds_each_file_once_and_says_who_wrote_it(fixture: &Fixture) {
    let scip = read(&index_of(fixture)).expect("the fixture's index reads");
    let tool = scip.tool().expect("the indexer names itself");
    assert_eq!(tool.name, fixture.tool);
    assert!(
        tool.version.starts_with(fixture.version),
        "{}",
        tool.version
    );
    let mut paths: Vec<&str> = scip.documents().iter().map(|d| d.path().as_str()).collect();
    paths.sort_unstable();
    let mut files: Vec<String> = table(fixture, "Files")
        .into_iter()
        .map(|row| row[0].clone())
        .collect();
    files.sort();
    assert_eq!(paths, files);
    assert_eq!(*scip.skipped(), niobe_logos_scip::Skipped::default());
}

#[test]
fn the_fixtures_index_holds_each_file_once_and_said_who_wrote_it() {
    holds_each_file_once_and_says_who_wrote_it(&CALLS);
}

#[test]
fn the_python_fixtures_index_holds_each_file_once_and_said_who_wrote_it() {
    holds_each_file_once_and_says_who_wrote_it(&PYCALLS);
}

fn each_definition_and_reference_is_where_the_readme_puts_it(fixture: &Fixture) {
    let scip = read(&index_of(fixture)).expect("the fixture's index reads");
    assert_eq!(
        rows(scip.documents(), fixture.packages, Role::Definition),
        sorted(table(fixture, "Definitions"))
    );
    assert_eq!(
        rows(scip.documents(), fixture.packages, Role::Reference),
        sorted(table(fixture, "References"))
    );
    assert!(rows(scip.documents(), fixture.packages, Role::Import).is_empty());
}

#[test]
fn every_definition_and_reference_is_where_the_readme_puts_it() {
    each_definition_and_reference_is_where_the_readme_puts_it(&CALLS);
}

#[test]
fn every_python_definition_and_reference_is_where_the_readme_puts_it() {
    each_definition_and_reference_is_where_the_readme_puts_it(&PYCALLS);
}

#[test]
fn the_typescript_fixtures_index_holds_each_file_once_and_said_who_wrote_it() {
    holds_each_file_once_and_says_who_wrote_it(&TSCALLS);
}

#[test]
fn every_typescript_definition_and_reference_is_where_the_readme_puts_it() {
    each_definition_and_reference_is_where_the_readme_puts_it(&TSCALLS);
}

#[test]
fn the_go_fixtures_index_holds_each_file_once_and_said_who_wrote_it() {
    holds_each_file_once_and_says_who_wrote_it(&GOCALLS);
}

#[test]
fn every_go_definition_and_reference_is_where_the_readme_puts_it() {
    each_definition_and_reference_is_where_the_readme_puts_it(&GOCALLS);
}

#[test]
fn the_java_fixtures_index_holds_each_file_once_and_said_who_wrote_it() {
    holds_each_file_once_and_says_who_wrote_it(&JAVACALLS);
}

#[test]
fn every_java_definition_and_reference_is_where_the_readme_puts_it() {
    each_definition_and_reference_is_where_the_readme_puts_it(&JAVACALLS);
}

#[test]
fn the_c_and_cpp_fixtures_index_holds_each_file_once_and_said_who_wrote_it() {
    holds_each_file_once_and_says_who_wrote_it(&CPPCALLS);
}

#[test]
fn every_c_and_cpp_definition_and_reference_is_where_the_readme_puts_it() {
    each_definition_and_reference_is_where_the_readme_puts_it(&CPPCALLS);
}

#[test]
fn the_csharp_fixtures_index_holds_each_file_once_and_said_who_wrote_it() {
    holds_each_file_once_and_says_who_wrote_it(&CSCALLS);
}

#[test]
fn every_csharp_definition_and_reference_is_where_the_readme_puts_it() {
    each_definition_and_reference_is_where_the_readme_puts_it(&CSCALLS);
}

#[test]
fn a_document_reads_back_as_it_was_stored() {
    let scip = read(&index()).expect("the fixture's index reads");
    let (mut all, mut kept_in_all) = (0, 0);
    for document in scip.documents() {
        let own = document.only(|symbol| CALLS.packages.contains(&symbol.package()));
        for kept in [document, &own] {
            let stored = kept.encode();
            assert_eq!(&Document::decode(&stored).expect("reads back"), kept);
        }
        all += document.occurrences().len();
        kept_in_all += own.occurrences().len();
    }
    assert!(kept_in_all < all, "the standard library's are left out");
}

#[test]
fn an_index_cut_short_anywhere_is_refused_or_reads_as_fewer_documents() {
    let bytes = index();
    let whole = read(&bytes).expect("the fixture's index reads");
    for end in 0..bytes.len() {
        if let Ok(cut) = read(&bytes[..end]) {
            assert!(
                whole.documents().starts_with(cut.documents()),
                "cut at {end}"
            );
        }
    }
}

#[test]
fn a_byte_changed_anywhere_and_random_bytes_never_panic() {
    let bytes = index();
    for at in 0..bytes.len() {
        let mut changed = bytes.clone();
        changed[at] ^= 0xff;
        let _ = read(&changed);
        let _ = Document::decode(&changed);
    }
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    for length in 0..2_000 {
        let random: Vec<u8> = (0..length % 300)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                state.to_le_bytes()[0]
            })
            .collect();
        let _ = read(&random);
        let _ = Document::decode(&random);
    }
}

#[test]
#[ignore = "reads the index LOGOS_SCIP_FILE names, which is on no machine but the one it was made on"]
#[allow(
    clippy::print_stderr,
    reason = "what it read is the point of running it"
)]
fn the_index_logos_scip_file_names_is_read() {
    let path = std::env::var_os("LOGOS_SCIP_FILE").expect("LOGOS_SCIP_FILE names an index");
    let bytes = fs::read(path).expect("the index reads");
    let started = std::time::Instant::now();
    let scip = read(&bytes).expect("a whole index");
    let took = started.elapsed();
    let occurrences: usize = scip.documents().iter().map(|d| d.occurrences().len()).sum();
    eprintln!(
        "{} bytes, {} documents, {occurrences} occurrences, skipped {:?}, read in {took:?}",
        bytes.len(),
        scip.documents().len(),
        scip.skipped()
    );
}
