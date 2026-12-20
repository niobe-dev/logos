// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos index --precise` against a stand-in `rust-analyzer` that leaves a
//! mark each time it is started and writes what each test hands it: the
//! `calls` fixture's index, an index cut short, one too large to read, or
//! the index while a file is edited under it.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::Scratch;

const SOURCES: [&str; 7] = [
    "Cargo.toml",
    "src/lib.rs",
    "src/facade.rs",
    "src/geometry.rs",
    "src/geometry/square.rs",
    "src/report.rs",
    "src/stats.rs",
];

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../niobe-logos-scip/tests/fixtures/calls")
}

/// A scratch repository holding the `calls` fixture, committed.
fn calls() -> Scratch {
    let scratch = Scratch::new();
    for path in SOURCES {
        scratch.write(
            path,
            &fs::read(fixture().join(path)).expect("the fixture is there"),
        );
    }
    scratch.git(&["init", "-q"]);
    scratch.commit_all();
    scratch
}

/// A stand-in `rust-analyzer` in a directory of its own, which appends
/// where it ran and the target directory it was handed to `mark`, then
/// runs `then` with `$4` the file it was asked to write.
fn stand_in(scratch: &Scratch, then: &str) -> PathBuf {
    let bin = scratch.cache("bin");
    fs::create_dir_all(&bin).expect("a directory is made");
    let script = bin.join("rust-analyzer");
    let mark = scratch.cache("mark");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\necho \"$PWD|$CARGO_TARGET_DIR|$*\" >> '{}'\n{then}\n",
            mark.display()
        ),
    )
    .expect("the stand-in is written");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("made executable");
    bin
}

fn copy_index() -> String {
    format!("cp '{}' \"$4\"", fixture().join("index.scip").display())
}

fn logos(scratch: &Scratch, bin: &Path, args: &[&str]) -> Output {
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").expect("PATH is set")
    );
    Command::new(env!("CARGO_BIN_EXE_logos"))
        .args(args)
        .current_dir(scratch.repo())
        .env("LOGOS_CACHE_DIR", scratch.cache("cache"))
        .env("PATH", path)
        .output()
        .expect("logos runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn marks(scratch: &Scratch) -> Vec<String> {
    fs::read_to_string(scratch.cache("mark"))
        .map(|marks| marks.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

#[test]
fn the_indexer_starts_only_when_asked_for_by_name_whatever_the_repository_says() {
    let scratch = calls();
    scratch.write(".logos/config.toml", b"[index]\nprecise = true\n");
    scratch.write("logos.toml", b"precise = true\n");
    scratch.commit_all();
    let bin = stand_in(&scratch, &copy_index());

    for args in [&["index"][..], &["status"], &["links"], &["links", "src"]] {
        let output = logos(&scratch, &bin, args);
        assert!(
            output.status.success(),
            "{args:?}: {}",
            text(&output.stderr)
        );
    }
    assert_eq!(marks(&scratch), Vec::<String>::new());
    let links = text(&logos(&scratch, &bin, &["links", "src"]).stdout);
    assert!(links.contains("compiler  never run"), "{links}");

    let output = logos(&scratch, &bin, &["index", "--precise"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let said = text(&output.stdout);
    assert!(said.contains("6 of 6 Rust files kept"), "{said}");
    let marks = marks(&scratch);
    assert_eq!(marks.len(), 1, "{marks:?}");
    let links = text(&logos(&scratch, &bin, &["links", "src"]).stdout);
    assert!(
        links.contains("report.rs -> geometry  7 uses, through src/facade.rs\n"),
        "{links}"
    );
    assert!(!links.contains("best effort ("), "{links}");
}

#[test]
fn the_indexer_runs_in_the_repository_and_builds_under_the_cache() {
    let scratch = calls();
    let bin = stand_in(&scratch, &copy_index());

    let output = logos(&scratch, &bin, &["index", "--precise"]);
    assert!(output.status.success(), "{}", text(&output.stderr));

    let marks = marks(&scratch);
    let [mark] = marks.as_slice() else {
        panic!("one run: {marks:?}");
    };
    let fields: Vec<&str> = mark.split('|').collect();
    let cache = fs::canonicalize(scratch.cache("cache")).expect("the cache is there");
    assert_eq!(fields.first().copied(), scratch.repo().to_str());
    let target = PathBuf::from(fields.get(1).expect("a target directory"));
    assert!(target.starts_with(&cache), "{mark}");
    assert!(
        fields
            .get(2)
            .is_some_and(|args| args.starts_with("scip . --output ")),
        "{mark}"
    );
    for written in common::files_under(&scratch.repo()) {
        let path = written
            .strip_prefix(scratch.repo())
            .expect("under the repository");
        assert!(
            SOURCES.iter().any(|source| Path::new(source) == path),
            "{written:?}"
        );
    }
}

#[test]
fn an_index_cut_short_is_a_notice_and_the_syntax_tier_still_answers() {
    let scratch = calls();
    let cut = format!(
        "head -c 2000 '{}' > \"$4\"",
        fixture().join("index.scip").display()
    );
    let bin = stand_in(&scratch, &cut);

    let output = logos(&scratch, &bin, &["index", "--precise"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stdout).contains("6 Rust files of 7 listed"));
    let said = text(&output.stderr);
    assert!(
        said.contains("what rust-analyzer wrote cannot be read: not a whole index"),
        "{said}"
    );
    assert!(
        said.contains("the syntax tier's index is kept and answers"),
        "{said}"
    );

    let links = logos(&scratch, &bin, &["links", "src"]);
    assert!(links.status.success());
    let links = text(&links.stdout);
    assert!(links.contains("compiler  never run"), "{links}");
    assert!(
        links.contains("stats.rs -> geometry.rs  4 uses, best effort (0 exact)"),
        "{links}"
    );
}

#[test]
fn an_index_too_large_to_read_is_a_notice_and_is_not_read() {
    let scratch = calls();
    let bin = stand_in(
        &scratch,
        "dd if=/dev/zero of=\"$4\" bs=1048576 count=0 seek=600 2>/dev/null",
    );

    let output = logos(&scratch, &bin, &["index", "--precise"]);
    assert_eq!(output.status.code(), Some(1));
    let said = text(&output.stderr);
    assert!(said.contains("629145600 bytes, past the"), "{said}");
    assert!(
        said.contains("the syntax tier's index is kept and answers"),
        "{said}"
    );
    assert!(logos(&scratch, &bin, &["links", "src"]).status.success());
}

#[test]
fn a_file_edited_while_the_indexer_runs_is_left_to_the_syntax_tier() {
    let scratch = calls();
    let edit = format!("printf '// edited\\n' >> src/stats.rs\n{}", copy_index());
    let bin = stand_in(&scratch, &edit);

    let output = logos(&scratch, &bin, &["index", "--precise"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(text(&output.stdout).contains("5 of 6 Rust files kept"));

    let links = text(&logos(&scratch, &bin, &["links", "src"]).stdout);
    assert!(links.contains("5 still as it read them"), "{links}");
    assert!(links.contains("syntax    1 files"), "{links}");
    assert!(
        links.contains("stats.rs -> geometry.rs  4 uses, best effort (0 exact)"),
        "{links}"
    );
    assert!(
        links.contains("report.rs -> geometry  7 uses, through src/facade.rs"),
        "{links}"
    );
}

#[test]
fn links_under_a_path_the_index_does_not_hold_are_refused() {
    let scratch = calls();
    let bin = stand_in(&scratch, &copy_index());
    assert!(logos(&scratch, &bin, &["index"]).status.success());

    for path in ["nowhere", "../outside", "/src"] {
        let output = logos(&scratch, &bin, &["links", path]);
        assert_eq!(output.status.code(), Some(1), "{path}");
        assert!(text(&output.stderr).starts_with("logos: `"), "{path}");
    }
    assert!(logos(&scratch, &bin, &["links", "src/"]).status.success());
}

#[test]
fn a_repository_of_no_language_with_an_indexer_is_not_sent_to_run_one() {
    let scratch = Scratch::new();
    scratch.write(
        "app/shapes.py",
        b"def area(side):\n    return side * side\n",
    );
    scratch.git(&["init", "-q"]);
    scratch.commit_all();
    let bin = stand_in(&scratch, &copy_index());

    let output = logos(&scratch, &bin, &["index"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let links = text(&logos(&scratch, &bin, &["links"]).stdout);
    assert!(links.contains("compiler  none: no language"), "{links}");

    let output = logos(&scratch, &bin, &["index", "--precise"]);
    assert!(!output.status.success());
    assert!(
        text(&output.stderr)
            .contains("no language of the files indexed has a compiler-grade indexer"),
        "{}",
        text(&output.stderr)
    );
    assert_eq!(marks(&scratch), Vec::<String>::new());
}
