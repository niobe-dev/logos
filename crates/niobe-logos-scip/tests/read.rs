// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The index `rust-analyzer scip` wrote of the `calls` fixture, read and
//! compared with the tables its README holds, which were written by hand
//! from the source; then that index cut short, its bytes changed one at a
//! time and random bytes, none of which may panic.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::fs;
use std::path::Path;

use niobe_logos_core::symbol::Descriptor;
use niobe_logos_scip::{Document, Role, read};

const FIXTURE: &str = "tests/fixtures/calls";

fn index() -> Vec<u8> {
    fs::read(Path::new(FIXTURE).join("index.scip")).expect("the fixture's index is checked in")
}

/// The rows of the table under `heading` in the README, backticks taken off.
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
                .map(|cell| cell.trim().trim_matches('`').to_owned())
                .collect()
        })
        .collect()
}

/// Each occurrence of the crate's own symbols with `role`, as a row: its
/// file, line and symbol. A module named on the way to something in it is
/// no reference.
fn rows(documents: &[Document], role: Role) -> Vec<Vec<String>> {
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
                    (symbol.package() == "calls" && (role == Role::Definition || !module)).then(
                        || {
                            vec![
                                document.path().as_str().to_owned(),
                                occurrence.line().to_string(),
                                symbol.to_string(),
                            ]
                        },
                    )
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

#[test]
fn the_fixtures_index_holds_each_file_once_and_said_who_wrote_it() {
    let scip = read(&index()).expect("the fixture's index reads");
    let tool = scip.tool().expect("rust-analyzer names itself");
    assert_eq!(tool.name, "rust-analyzer");
    assert!(tool.version.starts_with("1.91.0"), "{}", tool.version);
    let paths: Vec<&str> = scip.documents().iter().map(|d| d.path().as_str()).collect();
    let files: Vec<String> = table("Files")
        .into_iter()
        .map(|row| row[0].clone())
        .collect();
    assert_eq!(paths, files);
    assert_eq!(*scip.skipped(), niobe_logos_scip::Skipped::default());
}

#[test]
fn every_definition_and_reference_is_where_the_readme_puts_it() {
    let scip = read(&index()).expect("the fixture's index reads");
    assert_eq!(
        rows(scip.documents(), Role::Definition),
        sorted(table("Definitions"))
    );
    assert_eq!(
        rows(scip.documents(), Role::Reference),
        sorted(table("References"))
    );
    assert!(rows(scip.documents(), Role::Import).is_empty());
}

#[test]
fn a_document_reads_back_as_it_was_stored() {
    let scip = read(&index()).expect("the fixture's index reads");
    let (mut all, mut kept_in_all) = (0, 0);
    for document in scip.documents() {
        let own = document.only(|symbol| symbol.package() == "calls");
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
