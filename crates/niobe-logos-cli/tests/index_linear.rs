// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Indexing takes time in proportion to the repository: a tree of a
//! million lines of Rust is indexed from nothing in no more than eight
//! times what a quarter of it takes, where an index that went back over
//! what it had read, file against file, would take sixteen.
//!
//! Each tree is made of this repository's Rust files one after another,
//! in files of about a thousand lines, each opening with a line of its own
//! so every file is a content of its own.
//!
//! A ratio of two runs on one machine rather than a time, so it holds on a
//! shared runner as on the developer's machine; timed only in an optimised
//! build: `cargo test --release -p niobe-logos-cli --test index_linear`.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::path::Path;
use std::time::{Duration, Instant};

use common::{Scratch, index_into, listed, rust_of, settle};

/// The lines of the larger tree.
const LINES: usize = 1_000_000;

/// The lines each file holds, about.
const PER_FILE: usize = 1_000;

/// The most the larger tree may take against the smaller, a quarter of it.
const RATIO: f64 = 8.0;

/// Lays out `lines` lines of Rust in files of about [`PER_FILE`] lines,
/// made of `texts` one after another.
fn tree_of(scratch: &Scratch, texts: &[(String, Vec<u8>)], lines: usize) {
    let mut next = texts.iter().cycle();
    for n in 0..lines.div_ceil(PER_FILE) {
        let mut made = format!("// file {n}\n").into_bytes();
        let mut held = 1;
        while held < PER_FILE {
            let (_, text) = next.next().expect("the cycle never ends");
            held += text.iter().filter(|&&byte| byte == b'\n').count();
            made.extend_from_slice(text);
        }
        scratch.write(&format!("crates/c{}/src/m{n}.rs", n % 16), &made);
    }
    settle(scratch);
}

/// The fastest of three indexes from nothing of a tree of `lines` lines.
fn fastest(texts: &[(String, Vec<u8>)], lines: usize) -> Duration {
    let scratch = Scratch::new();
    tree_of(&scratch, texts, lines);
    let root = scratch.repo();
    (0..3)
        .map(|n| {
            let cache = scratch.cache(&format!("cache{n}"));
            let started = Instant::now();
            let report = index_into(&cache, &root, &listed(&root));
            let took = started.elapsed();
            assert_eq!(report.skipped, 0, "{report:?}");
            took
        })
        .min()
        .expect("three runs")
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
#[allow(
    clippy::print_stderr,
    reason = "the figures a timed test measured are worth reading beside its verdict"
)]
fn a_million_lines_are_indexed_in_time_that_grows_with_them() {
    let texts = rust_of(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    let quarter = fastest(&texts, LINES / 4);
    let whole = fastest(&texts, LINES);

    let ratio = whole.as_secs_f64() / quarter.as_secs_f64();
    eprintln!(
        "a tree of {LINES} lines of Rust indexed from nothing in {whole:?}, a quarter of it in {quarter:?}, the fastest of 3 each: a ratio of {ratio:.1}"
    );
    assert!(ratio < RATIO, "{whole:?} against {quarter:?}: {ratio:.1}");
}
