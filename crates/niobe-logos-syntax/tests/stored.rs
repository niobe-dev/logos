// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! What a file was read into, stored and read back: whole, the same, and
//! refused rather than misread where the bytes are not a whole store.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::fs;
use std::path::Path;

use niobe_logos_core::sha256::Hasher;
use niobe_logos_syntax::{FileItems, PARSER, read_rust};

const FIXTURE: &str = "tests/fixtures/shapes";

/// The fixture's files, each read as the module its path makes it.
fn fixture() -> Vec<FileItems> {
    [
        ("src/lib.rs", vec![]),
        ("src/read.rs", vec!["read"]),
        ("src/read/uses.rs", vec!["read", "uses"]),
    ]
    .into_iter()
    .map(|(file, module)| {
        let source =
            fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
        read_rust(&source, "shapes", &module).expect("the fixture reads")
    })
    .collect()
}

#[test]
fn each_file_of_the_fixture_reads_back_as_it_was_stored() {
    for items in fixture() {
        assert_eq!(FileItems::decode(&items.encode()), Ok(items));
    }
}

/// The SHA-256 of the fixture's files stored one after another, under the
/// parser version that stores them so.
const STORED: (&str, &str) = (
    "rust/3",
    "sha256:311a445302b6e1dfdb1c5cfc9bfb4c18c586df4dbfe21b0f22dbdb3cd09cfa2d",
);

#[test]
fn the_fixture_is_stored_as_the_parser_version_says() {
    let mut hasher = Hasher::new();
    for items in fixture() {
        hasher.update(&items.encode());
    }
    let hash = hasher.finish().to_string();

    assert_eq!(
        (PARSER, hash.as_str()),
        STORED,
        "what a file is read into, or how it is stored, changed: raise PARSER, so that an \
         index stored by the old reader is read again, and write the new pair here"
    );
}

#[test]
fn every_store_cut_short_is_refused() {
    for items in fixture() {
        let stored = items.encode();
        for end in 0..stored.len() {
            assert!(
                FileItems::decode(stored.get(..end).expect("a prefix")).is_err(),
                "cut at {end} of {}",
                stored.len()
            );
        }
    }
}

#[test]
fn a_store_with_bytes_after_its_end_is_refused() {
    for items in fixture() {
        let mut stored = items.encode();
        stored.push(0);
        assert!(FileItems::decode(&stored).is_err());
    }
}

#[test]
fn a_store_with_any_byte_changed_reads_or_is_refused_and_never_panics() {
    for items in fixture() {
        let stored = items.encode();
        for at in 0..stored.len() {
            for flip in [0x01, 0x80, 0xff] {
                let mut changed = stored.clone();
                if let Some(byte) = changed.get_mut(at) {
                    *byte ^= flip;
                }
                let _ = FileItems::decode(&changed);
            }
        }
    }
}

#[test]
fn a_length_past_the_bytes_left_is_refused_without_reserving_it() {
    let mut stored = vec![0xff; 9];
    stored.push(0x01);

    assert!(FileItems::decode(&stored).is_err());
}
