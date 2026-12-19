// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The reader on input nobody wrote for it: seeded random Rust-like text,
//! this repository's own source, and a tree named by `LOGOS_READ_DIR`.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::fs;
use std::path::{Path, PathBuf};

use niobe_logos_syntax::{FileItems, read_rust};

/// What the random sources are written from: the tokens the reader acts
/// on, the brackets and quotes that open what it must close, and
/// characters of every width.
const PIECES: &[&str] = &[
    "mod ", "fn ", "impl ", "trait ", "struct ", "enum ", "union ", "type ", "pub ", "for ",
    "super::", "self::", "crate::", "r#", "a", "B", "_c", "<", ">", "{", "}", "(", ")", "[", "]",
    ",", ";", "::", "->", "=", "+", "#[", "#![", "///", "//!", "//", "/*", "*/", "/*!", "\"", "'",
    "\\", "\n", "\n\n", " ", "\t", "é", "字", "🦀", "\u{301}", "\u{0}", "\r", "'a ", "dyn ", "&",
    "*", "!", "?", "0", "b\"", "r#\"", "\"#",
];

/// Whole openings and items, so the random sources hold parts to check
/// and not only text no item parses out of.
const FRAGMENTS: &[&str] = &[
    "fn a() {}\n",
    "pub fn b(x: u8) -> u8 { x }\n",
    "mod m {\n",
    "pub mod n {\n",
    "}\n",
    "impl X {\n",
    "impl<T> super::Y<T> for Z {\n",
    "impl From<u8> for r#W {\n",
    "trait T {\n",
    "fn sig(&self);\n",
    "pub struct S;\n",
    "enum E { A, B }\n",
    "#[test]\n",
    "/// Doc.\n",
    "//! Inner.\n",
    "type P = (u8,);\n",
];

/// A small deterministic generator, so a failing case can be replayed
/// from its seed.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(bound).expect("a bound fits"))
            .expect("a value below a usize bound fits")
    }
}

fn random_source(seed: u64) -> String {
    let mut random = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let length = random.below(400);
    (0..length)
        .map(|_| {
            if random.below(3) == 0 {
                FRAGMENTS[random.below(FRAGMENTS.len())]
            } else {
                PIECES[random.below(PIECES.len())]
            }
        })
        .collect()
}

/// What holds of every file read, whatever it held.
fn assert_well_formed(source: &str, items: &FileItems, origin: &str) {
    let mut last_start = 0;
    for item in items.items() {
        let span = item.span();
        let bytes = span.bytes();
        assert!(bytes.start >= last_start, "{origin}: items in file order");
        last_start = bytes.start;
        assert!(
            source.get(bytes.clone()).is_some(),
            "{origin}: {} spans whole characters",
            item.symbol()
        );
        assert!(span.first_line() >= 1, "{origin}: lines count from 1");
        assert!(
            span.first_line() <= span.last_line(),
            "{origin}: {} ends after it starts",
            item.symbol()
        );
        if let Some(parent) = item.parent() {
            let held = items.items().iter().find(|other| other.symbol() == parent);
            let held = held.unwrap_or_else(|| panic!("{origin}: {parent} is read"));
            assert!(
                held.span().holds(span.first_line(), span.last_line()),
                "{origin}: {parent} holds {}",
                item.symbol()
            );
        }
        let narrowest = items
            .narrowest(span.first_line(), span.last_line())
            .unwrap_or_else(|| panic!("{origin}: something holds {}", item.symbol()));
        assert!(narrowest.span().holds(span.first_line(), span.last_line()));
    }
}

#[test]
fn thousands_of_random_sources_read_without_a_panic_into_well_formed_parts() {
    let mut parts = 0;
    let mut nested = 0;
    for seed in 0..3_000 {
        let source = random_source(seed);
        let origin = format!("seed {seed}");
        let items = read_rust(&source, "random", &["m"])
            .unwrap_or_else(|error| panic!("{origin}: a small source reads: {error}"));
        assert_well_formed(&source, &items, &origin);
        parts += items.items().len();
        nested += items
            .items()
            .iter()
            .filter(|item| item.parent().is_some())
            .count();
    }
    assert!(parts > 1_000, "the sources hold parts to check: {parts}");
    assert!(nested > 100, "and parts held by parts: {nested}");
}

/// The module a file under a crate's `src` is, by the paths Cargo and
/// rustc give a module: `lib.rs` and `main.rs` the crate root, `mod.rs` its
/// directory's module, any other file the module of its name.
fn module_of(relative: &Path) -> Vec<String> {
    let mut parts: Vec<String> = relative
        .iter()
        .map(|part| part.to_string_lossy().into_owned())
        .collect();
    if let Some(last) = parts.pop() {
        let stem = last.strip_suffix(".rs").unwrap_or(&last).to_owned();
        let root = parts.is_empty() && (stem == "lib" || stem == "main");
        if !root && stem != "mod" {
            parts.push(stem);
        }
    }
    parts
}

fn rust_files(root: &Path, found: &mut Vec<PathBuf>) {
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name();
            let hidden = name.to_string_lossy().starts_with('.');
            if kind.is_dir() && !hidden && name != "target" {
                pending.push(path);
            } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "rs") {
                found.push(path);
            }
        }
    }
    found.sort();
}

/// What reading every Rust file under a tree came to.
#[derive(Debug, Default)]
struct Tally {
    files: usize,
    items: usize,
    duplicates: Vec<String>,
    unnamed: usize,
    refused: Vec<String>,
}

fn read_tree(root: &Path) -> Tally {
    let mut files = Vec::new();
    rust_files(root, &mut files);
    let mut tally = Tally::default();
    for file in files {
        let Ok(source) = fs::read_to_string(&file) else {
            continue;
        };
        let relative = file.strip_prefix(root).unwrap_or(&file);
        let in_src = relative
            .iter()
            .position(|part| part == "src")
            .map(|at| relative.iter().skip(at + 1).collect::<PathBuf>());
        let module = in_src.as_deref().map(module_of).unwrap_or_default();
        let module: Vec<&str> = module.iter().map(String::as_str).collect();
        let origin = relative.display().to_string();
        match read_rust(&source, "tree", &module) {
            Ok(items) => {
                assert_well_formed(&source, &items, &origin);
                tally.files += 1;
                tally.items += items.items().len();
                tally.unnamed += items.unnamed();
                tally.duplicates.extend(
                    items
                        .duplicates()
                        .iter()
                        .map(|symbol| format!("{origin}: {symbol}")),
                );
            }
            Err(error) => tally.refused.push(format!("{origin}: {error}")),
        }
    }
    tally
}

#[test]
fn every_rust_file_of_this_repository_reads_into_well_formed_parts() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let tally = read_tree(&root);
    assert!(
        tally.files > 20,
        "the repository's files are found: {tally:?}"
    );
    assert!(tally.refused.is_empty(), "{:?}", tally.refused);
    assert_eq!(tally.unnamed, 0, "{tally:?}");
}

#[test]
#[ignore = "reads the tree LOGOS_READ_DIR names, which only a person running it sets"]
#[allow(
    clippy::print_stderr,
    reason = "the tally of a tree read by hand is what running this test is for"
)]
fn every_rust_file_of_the_tree_logos_read_dir_names_reads() {
    let root = std::env::var_os("LOGOS_READ_DIR").expect("LOGOS_READ_DIR names a directory");
    let tally = read_tree(Path::new(&root));
    eprintln!(
        "{} files, {} parts, {} unnamed, {} duplicates, {} refused",
        tally.files,
        tally.items,
        tally.unnamed,
        tally.duplicates.len(),
        tally.refused.len()
    );
    for line in tally.duplicates.iter().chain(&tally.refused) {
        eprintln!("  {line}");
    }
    assert!(tally.refused.is_empty());
}
