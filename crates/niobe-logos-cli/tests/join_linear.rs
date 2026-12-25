// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! How joining uses grows: a file of one function on each line, the
//! compiler naming a definition and a use on every line, and a file of
//! imports beside as many import aliases, none of which fits them, each
//! joined at one size and at four times it. A join that went over every
//! part of the file for each occurrence, or every alias for each import,
//! would take sixteen times as long; the ratio is held well under that.
//!
//! Timed only in an optimised build: `cargo test --release -p
//! niobe-logos-cli --test join_linear`. `cargo xtask ci` runs it
//! everywhere, as it runs the syntax tier's `linear`, since a ratio holds
//! on a loaded machine where a budget in milliseconds does not.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::collections::HashMap;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use niobe_logos_cli::graph::{self, Beside, Compiled, File};
use niobe_logos_core::{RepoPath, Sha256};
use niobe_logos_index::ImportAlias;
use niobe_logos_syntax::{Languages, Reading, Surroundings, place, read_rust};

/// The most the longer file's join may take against the shorter's.
const RATIO: f64 = 8.0;

/// The shorter file's functions.
const SHORT: usize = 4_000;

/// Writes `value` as a protobuf varint.
fn varint(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let low = u8::try_from(value & 0x7f).expect("seven bits fit a byte");
        value >>= 7;
        match value {
            0 => {
                out.push(low);
                return;
            }
            _ => out.push(low | 0x80),
        }
    }
}

/// Writes `bytes` as field `field`, length-delimited.
fn field(out: &mut Vec<u8>, field: u64, bytes: &[u8]) {
    varint(out, (field << 3) | 2);
    varint(out, u64::try_from(bytes.len()).expect("a length fits"));
    out.extend_from_slice(bytes);
}

/// One occurrence of `symbol` at the start of `line`, counted from 0.
fn occurrence(line: usize, symbol: &str, roles: u64) -> Vec<u8> {
    let mut range = Vec::new();
    for number in [u64::try_from(line).expect("a line fits"), 0, 1] {
        varint(&mut range, number);
    }
    let mut out = Vec::new();
    field(&mut out, 1, &range);
    field(&mut out, 2, symbol.as_bytes());
    varint(&mut out, 3 << 3);
    varint(&mut out, roles);
    out
}

/// A file of `functions` one-line functions, and an index naming each one
/// defined on its line and the first used there too.
fn written(functions: usize) -> (String, Vec<u8>) {
    let mut text = String::new();
    let mut document = Vec::new();
    field(&mut document, 1, b"src/lib.rs");
    for at in 0..functions {
        let _ = writeln!(text, "pub fn f{at}() {{}}");
        let symbol = format!("rust-analyzer cargo calls 0.1.0 f{at}().");
        field(&mut document, 2, &occurrence(at, &symbol, 1));
        field(
            &mut document,
            2,
            &occurrence(at, "rust-analyzer cargo calls 0.1.0 f0().", 0),
        );
    }
    let mut index = Vec::new();
    field(&mut index, 2, &document);
    (text, index)
}

/// The fastest of five joins of a file of `functions` functions.
fn joined(functions: usize) -> Duration {
    let (text, bytes) = written(functions);
    let path = RepoPath::new("src/lib.rs").expect("a path the test writes is one");
    let placed = place(&path, "calls");
    let module: Vec<&str> = placed.module().iter().map(String::as_str).collect();
    let items = read_rust(&text, placed.package(), &module).expect("the file parses");
    let scip = niobe_logos_scip::read(&bytes).expect("the index reads");
    let content = Sha256::of(text.as_bytes());
    let files = [File {
        path: &path,
        content,
        items: &items,
    }];
    let document = scip.documents().first().expect("one document");
    let compiled = HashMap::from([(path.clone(), Compiled { content, document })]);
    let languages = Languages::built_in();
    (0..5)
        .map(|_| {
            let started = Instant::now();
            let graph = graph::build(&files, &compiled, &languages).expect("a graph");
            let took = started.elapsed();
            assert!(!graph.uses().is_empty(), "the uses were joined");
            took
        })
        .min()
        .expect("five joins")
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed in an optimised build only")]
fn joining_a_file_four_times_as_long_takes_well_under_sixteen_times_as_long() {
    let short = joined(SHORT);
    let long = joined(4 * SHORT);
    let ratio = long.as_secs_f64() / short.as_secs_f64().max(1e-9);
    assert!(
        ratio < RATIO,
        "{SHORT} functions took {short:?}, {} took {long:?}: {ratio:.1} times",
        4 * SHORT
    );
}

/// The fastest of five best-effort joins of a TypeScript file of `imports`
/// imports, beside as many aliases, none of which fits any of them.
fn aliased(imports: usize) -> Duration {
    let mut text = String::new();
    let mut aliases = Vec::new();
    for at in 0..imports {
        let _ = writeln!(text, "import {{ x{at} }} from \"@q{at}/m\";");
        aliases.push(ImportAlias {
            scope: String::new(),
            pattern: format!("@p{at}/*"),
            target: format!("src/t{at}/*"),
            config: RepoPath::new("tsconfig.json").expect("a path the test writes is one"),
        });
    }
    let path = RepoPath::new("src/main.ts").expect("a path the test writes is one");
    let languages = Languages::built_in();
    let language = languages.of(&path).expect("TypeScript is read");
    let around = Surroundings::new("calls");
    let items = language
        .read(&text, &language.place(&path, &around), Reading::Whole)
        .expect("the file parses");
    let files = [File {
        path: &path,
        content: Sha256::of(text.as_bytes()),
        items: &items,
    }];
    let beside = Beside {
        aliases: &aliases,
        ..Beside::default()
    };
    (0..5)
        .map(|_| {
            let started = Instant::now();
            graph::build_with(&files, &HashMap::new(), &languages, &beside).expect("a graph");
            started.elapsed()
        })
        .min()
        .expect("five joins")
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed in an optimised build only")]
fn joining_four_times_the_imports_beside_four_times_the_aliases_takes_well_under_sixteen_times_as_long()
 {
    let short = aliased(SHORT);
    let long = aliased(4 * SHORT);
    let ratio = long.as_secs_f64() / short.as_secs_f64().max(1e-9);
    assert!(
        ratio < RATIO,
        "{SHORT} imports took {short:?}, {} took {long:?}: {ratio:.1} times",
        4 * SHORT
    );
}
