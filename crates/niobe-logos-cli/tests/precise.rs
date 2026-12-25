// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos index --precise` against a stand-in `rust-analyzer` that leaves a
//! mark each time it is started and writes what each test hands it: the
//! `calls` fixture's index, an index cut short, one too large to read, or
//! the index while a file is edited under it; and against a stand-in
//! `scip-python` writing the `pycalls` fixture's, alone and beside Rust;
//! against a stand-in `scip-typescript` writing the `tscalls` fixture's;
//! and against a stand-in `scip-go` writing the `gocalls` fixture's.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::{Scratch, write_executable};

const SOURCES: [&str; 7] = [
    "Cargo.toml",
    "src/lib.rs",
    "src/facade.rs",
    "src/geometry.rs",
    "src/geometry/square.rs",
    "src/report.rs",
    "src/stats.rs",
];

const PYTHON_SOURCES: [&str; 5] = [
    "geometry/__init__.py",
    "geometry/shape.py",
    "geometry/square.py",
    "report.py",
    "stats.py",
];

const SCRIPT_SOURCES: [&str; 13] = [
    "package.json",
    "tsconfig.json",
    "scripts/run.ts",
    "packages/report/package.json",
    "packages/report/tsconfig.json",
    "packages/report/src/legacy.js",
    "packages/report/src/report.ts",
    "packages/shapes/package.json",
    "packages/shapes/tsconfig.json",
    "packages/shapes/src/index.ts",
    "packages/shapes/src/shape.ts",
    "packages/shapes/src/square.ts",
    "README.md",
];

const GO_SOURCES: [&str; 6] = [
    "go.mod",
    "cmd/run/main.go",
    "report/report.go",
    "shapes/shape.go",
    "shapes/total.go",
    "README.md",
];

const JAVA_SOURCES: [&str; 8] = [
    "src/main/java/com/example/App.java",
    "src/main/java/com/example/report/Report.java",
    "src/main/java/com/example/shapes/Shape.java",
    "src/main/java/com/example/shapes/Shapes.java",
    "src/main/java/com/example/shapes/Square.java",
    "src/main/java/com/example/shapes/Unit.java",
    "src/test/java/com/example/shapes/SquareTest.java",
    "README.md",
];

const CPP_SOURCES: [&str; 7] = [
    "c/util.c",
    "c/util.h",
    "include/geo/shape.hpp",
    "include/geo/square.hpp",
    "src/main.cpp",
    "src/square.cpp",
    "src/total.cpp",
];

const CSHARP_SOURCES: [&str; 6] = [
    "src/App/Program.cs",
    "src/Geo/IShape.cs",
    "src/Geo/Square.Scale.cs",
    "src/Geo/Square.cs",
    "src/Geo/Total.cs",
    "src/Report.cs",
];

fn fixture() -> PathBuf {
    fixture_of("calls")
}

fn fixture_of(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../niobe-logos-scip/tests/fixtures")
        .join(name)
}

/// Lays the `pycalls` fixture's Python files into the scratch repository.
fn lay_out_pycalls(scratch: &Scratch) {
    for path in PYTHON_SOURCES {
        scratch.write(
            path,
            &fs::read(fixture_of("pycalls").join(path)).expect("the fixture is there"),
        );
    }
}

/// A repository named as the `pycalls` fixture's package, holding its
/// Python files, committed.
fn pycalls() -> Scratch {
    let scratch = Scratch::named("pycalls");
    lay_out_pycalls(&scratch);
    scratch.git(&["init", "-q"]);
    scratch.commit_all();
    scratch
}

/// A stand-in `scip-python` in the stand-ins' directory, which appends
/// where it ran and its arguments to `mark` and, where the environment
/// file it was handed names no package and it was told to keep Python off
/// the directory it runs in, runs `then` with `$10` the file it was asked
/// to write.
fn python_stand_in(scratch: &Scratch, then: &str) -> PathBuf {
    let bin = scratch.cache("bin");
    fs::create_dir_all(&bin).expect("a directory is made");
    let mark = scratch.cache("mark");
    write_executable(
        &bin.join("scip-python"),
        &format!(
            "#!/bin/sh\necho \"$PWD|scip-python|$*\" >> '{}'\n[ \"$(cat \"$8\")\" = '[]' ] || exit 3\n[ \"$PYTHONSAFEPATH\" = 1 ] || exit 4\n{then}\n",
            mark.display()
        ),
    );
    bin
}

fn copy_python_index() -> String {
    format!(
        "cp '{}' \"${{10}}\"",
        fixture_of("pycalls").join("index.scip").display()
    )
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
    write_executable(
        &script,
        &format!(
            "#!/bin/sh\necho \"$PWD|$CARGO_TARGET_DIR|$*\" >> '{}'\n{then}\n",
            mark.display()
        ),
    );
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
        .env("CLAUDE_CONFIG_DIR", scratch.cache("claude"))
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
    assert!(
        links.contains("compiler  rust-analyzer never run"),
        "{links}"
    );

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
    assert!(
        links.contains("compiler  rust-analyzer never run"),
        "{links}"
    );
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
    scratch.write("notes/shapes.txt", b"a square has four sides\n");
    scratch.git(&["init", "-q"]);
    scratch.commit_all();
    let bin = stand_in(&scratch, &copy_index());
    python_stand_in(&scratch, &copy_python_index());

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

#[test]
fn a_python_repository_is_compiled_by_scip_python_handed_no_packages() {
    let scratch = pycalls();
    let bin = python_stand_in(&scratch, &copy_python_index());

    let output = logos(&scratch, &bin, &["index"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let links = text(&logos(&scratch, &bin, &["links"]).stdout);
    assert!(links.contains("compiler  scip-python never run"), "{links}");
    assert!(
        links.contains("report.py -> geometry  7 uses, best effort (0 exact)"),
        "{links}"
    );
    assert!(
        links.contains("stats.py -> geometry  6 uses, best effort (0 exact)"),
        "{links}"
    );

    let output = logos(&scratch, &bin, &["index", "--precise"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let said = text(&output.stdout);
    assert!(said.contains("compiled by scip-python 0.6.8"), "{said}");
    assert!(said.contains("5 of 5 Python files kept"), "{said}");

    let marks = marks(&scratch);
    let [mark] = marks.as_slice() else {
        panic!("one run: {marks:?}");
    };
    let fields: Vec<&str> = mark.split('|').collect();
    assert_eq!(fields.first().copied(), scratch.repo().to_str());
    let arguments: Vec<&str> = fields.get(2).expect("its arguments").split(' ').collect();
    let cache = fs::canonicalize(scratch.cache("cache")).expect("the cache is there");
    assert_eq!(
        arguments.get(..6),
        Some(
            &[
                "index",
                ".",
                "--project-name",
                "pycalls",
                "--project-version",
                "."
            ][..]
        ),
        "{mark}"
    );
    assert_eq!(arguments.get(6).copied(), Some("--environment"), "{mark}");
    assert!(
        arguments
            .get(7)
            .is_some_and(|file| Path::new(file).starts_with(&cache)),
        "{mark}"
    );
    assert_eq!(arguments.get(8).copied(), Some("--output"), "{mark}");
    assert_eq!(arguments.get(10).copied(), Some("--quiet"), "{mark}");
    for written in common::files_under(&scratch.repo()) {
        let path = written
            .strip_prefix(scratch.repo())
            .expect("under the repository");
        assert!(
            PYTHON_SOURCES
                .iter()
                .any(|source| Path::new(source) == path),
            "{written:?}"
        );
    }

    let links = text(&logos(&scratch, &bin, &["links"]).stdout);
    assert!(
        links.contains("compiler  scip-python 0.6.8, 5 files at"),
        "{links}"
    );
    assert!(links.contains("report.py -> geometry  8 uses"), "{links}");
    assert!(links.contains("stats.py -> geometry  6 uses"), "{links}");
}

#[test]
fn a_repository_of_rust_and_python_keeps_both_compilers_answers() {
    let scratch = Scratch::named("pycalls");
    for path in SOURCES {
        scratch.write(
            path,
            &fs::read(fixture().join(path)).expect("the fixture is there"),
        );
    }
    lay_out_pycalls(&scratch);
    scratch.git(&["init", "-q"]);
    scratch.commit_all();
    let bin = stand_in(&scratch, &copy_index());
    python_stand_in(&scratch, &copy_python_index());

    let output = logos(&scratch, &bin, &["index", "--precise"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let said = text(&output.stdout);
    assert!(said.contains("6 of 6 Rust files kept"), "{said}");
    assert!(said.contains("5 of 5 Python files kept"), "{said}");
    assert_eq!(marks(&scratch).len(), 2);

    let links = text(&logos(&scratch, &bin, &["links"]).stdout);
    assert!(links.contains("compiler  rust-analyzer"), "{links}");
    assert!(links.contains("compiler  scip-python 0.6.8"), "{links}");
    assert!(!links.contains("never run"), "{links}");
    let links = text(&logos(&scratch, &bin, &["links", "src"]).stdout);
    assert!(
        links.contains("report.rs -> geometry  7 uses, through src/facade.rs\n"),
        "{links}"
    );
}

#[test]
fn one_compiler_failing_keeps_the_others_answer_and_says_why() {
    let scratch = Scratch::named("pycalls");
    for path in SOURCES {
        scratch.write(
            path,
            &fs::read(fixture().join(path)).expect("the fixture is there"),
        );
    }
    lay_out_pycalls(&scratch);
    scratch.git(&["init", "-q"]);
    scratch.commit_all();
    let bin = stand_in(&scratch, &copy_index());
    python_stand_in(&scratch, "echo 'no interpreter' >&2; exit 2");

    let output = logos(&scratch, &bin, &["index", "--precise"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        text(&output.stdout).contains("6 of 6 Rust files kept"),
        "{}",
        text(&output.stdout)
    );
    let said = text(&output.stderr);
    assert!(said.contains("scip-python"), "{said}");

    let links = text(&logos(&scratch, &bin, &["links"]).stdout);
    assert!(links.contains("compiler  rust-analyzer"), "{links}");
    assert!(links.contains("compiler  scip-python never run"), "{links}");
}

/// A repository holding the `tscalls` fixture's files, committed.
fn tscalls() -> Scratch {
    let scratch = Scratch::new();
    for path in SCRIPT_SOURCES {
        scratch.write(
            path,
            &fs::read(fixture_of("tscalls").join(path)).expect("the fixture is there"),
        );
    }
    scratch.git(&["init", "-q"]);
    scratch.commit_all();
    scratch
}

/// A stand-in `scip-typescript` in the stand-ins' directory, which appends
/// where it ran and its arguments to `mark` and copies the `tscalls`
/// fixture's index to the file it was asked to write, `$3`.
fn script_stand_in(scratch: &Scratch) -> PathBuf {
    let bin = scratch.cache("bin");
    fs::create_dir_all(&bin).expect("a directory is made");
    write_executable(
        &bin.join("scip-typescript"),
        &format!(
            "#!/bin/sh\necho \"$PWD|scip-typescript|$*\" >> '{}'\ncp '{}' \"$3\"\n",
            scratch.cache("mark").display(),
            fixture_of("tscalls").join("index.scip").display()
        ),
    );
    bin
}

#[test]
fn typescript_and_javascript_are_compiled_by_one_scip_typescript_run_over_every_project() {
    let scratch = tscalls();
    let bin = script_stand_in(&scratch);

    let output = logos(&scratch, &bin, &["index", "--precise"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let said = text(&output.stdout);
    assert!(said.contains("compiled by scip-typescript 0.6.2"), "{said}");
    assert!(
        said.contains("6 of 6 TypeScript and JavaScript files kept"),
        "{said}"
    );

    let marks = marks(&scratch);
    let [mark] = marks.as_slice() else {
        panic!("one run: {marks:?}");
    };
    let fields: Vec<&str> = mark.split('|').collect();
    assert_eq!(fields.first().copied(), scratch.repo().to_str());
    let arguments: Vec<&str> = fields.get(2).expect("its arguments").split(' ').collect();
    let cache = fs::canonicalize(scratch.cache("cache")).expect("the cache is there");
    assert_eq!(
        arguments.get(..2),
        Some(&["index", "--output"][..]),
        "{mark}"
    );
    assert!(
        arguments
            .get(2)
            .is_some_and(|file| Path::new(file).starts_with(&cache)),
        "{mark}"
    );
    assert_eq!(
        arguments.get(3..),
        Some(
            &[
                "--no-progress-bar",
                "./packages/report",
                "./packages/shapes",
                "."
            ][..]
        ),
        "{mark}"
    );
    let mut written: Vec<PathBuf> = common::files_under(&scratch.repo());
    written.sort();
    let mut expected: Vec<PathBuf> = SCRIPT_SOURCES
        .iter()
        .map(|source| scratch.repo().join(source))
        .collect();
    expected.sort();
    assert_eq!(written, expected);

    let links = text(&logos(&scratch, &bin, &["links"]).stdout);
    assert!(
        links.contains("compiler  scip-typescript 0.6.2, 6 files at"),
        "{links}"
    );
    assert!(links.contains("scripts -> packages  4 uses\n"), "{links}");
    let links = text(&logos(&scratch, &bin, &["links", "packages"]).stdout);
    assert!(links.contains("report -> shapes  8 uses\n"), "{links}");
}

/// A repository holding the `gocalls` fixture's files, committed.
fn gocalls() -> Scratch {
    let scratch = Scratch::new();
    for path in GO_SOURCES {
        scratch.write(
            path,
            &fs::read(fixture_of("gocalls").join(path)).expect("the fixture is there"),
        );
    }
    scratch.git(&["init", "-q"]);
    scratch.commit_all();
    scratch
}

/// A stand-in `scip-go` in the stand-ins' directory, which appends where
/// it ran, the toolchain it may use and its arguments to `mark` and copies
/// the `gocalls` fixture's index to the file it was asked to write, `$5`.
fn go_stand_in(scratch: &Scratch) -> PathBuf {
    let bin = scratch.cache("bin");
    fs::create_dir_all(&bin).expect("a directory is made");
    write_executable(
        &bin.join("scip-go"),
        &format!(
            "#!/bin/sh\necho \"$PWD|$GOTOOLCHAIN|$*\" >> '{}'\ncp '{}' \"$5\"\n",
            scratch.cache("mark").display(),
            fixture_of("gocalls").join("index.scip").display()
        ),
    );
    bin
}

#[test]
fn go_is_compiled_by_scip_go_at_the_root_with_the_installed_toolchain_alone() {
    let scratch = gocalls();
    let bin = go_stand_in(&scratch);

    let output = logos(&scratch, &bin, &["index", "--precise"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let said = text(&output.stdout);
    assert!(said.contains("compiled by scip-go 0.2.10"), "{said}");
    assert!(said.contains("4 of 4 Go files kept"), "{said}");

    let marks = marks(&scratch);
    let [mark] = marks.as_slice() else {
        panic!("one run: {marks:?}");
    };
    let fields: Vec<&str> = mark.split('|').collect();
    assert_eq!(fields.first().copied(), scratch.repo().to_str());
    assert_eq!(fields.get(1).copied(), Some("local"), "{mark}");
    let arguments: Vec<&str> = fields.get(2).expect("its arguments").split(' ').collect();
    let cache = fs::canonicalize(scratch.cache("cache")).expect("the cache is there");
    assert_eq!(
        arguments.get(..4),
        Some(
            &[
                "index",
                "--module-version=.",
                "--repository-remote=.",
                "--output"
            ][..]
        ),
        "{mark}"
    );
    assert!(
        arguments
            .get(4)
            .is_some_and(|file| Path::new(file).starts_with(&cache)),
        "{mark}"
    );
    assert_eq!(arguments.get(5..), Some(&["--quiet"][..]), "{mark}");
    let mut written: Vec<PathBuf> = common::files_under(&scratch.repo());
    written.sort();
    let mut expected: Vec<PathBuf> = GO_SOURCES
        .iter()
        .map(|source| scratch.repo().join(source))
        .collect();
    expected.sort();
    assert_eq!(written, expected);

    let links = text(&logos(&scratch, &bin, &["links"]).stdout);
    assert!(
        links.contains("compiler  scip-go 0.2.10, 4 files at"),
        "{links}"
    );
    assert!(links.contains("cmd -> report  1 uses\n"), "{links}");
    assert!(links.contains("report -> shapes  7 uses\n"), "{links}");
}

/// A repository holding the `javacalls` fixture's files, committed.
fn javacalls() -> Scratch {
    let scratch = Scratch::new();
    for path in JAVA_SOURCES {
        scratch.write(
            path,
            &fs::read(fixture_of("javacalls").join(path)).expect("the fixture is there"),
        );
    }
    scratch.git(&["init", "-q"]);
    scratch.commit_all();
    scratch
}

/// A stand-in `scip-java` in the stand-ins' directory, which appends where
/// it ran and its arguments to `mark`, and what the configuration it was
/// handed, `$4`, holds to `configuration`, and copies the `javacalls`
/// fixture's index to the file it was asked to write, `$6`; and a `javac`
/// that builds nothing and succeeds, run before the Kotlin is indexed, so
/// no `javac` the machine has is run.
fn java_stand_in(scratch: &Scratch) -> PathBuf {
    let bin = scratch.cache("bin");
    fs::create_dir_all(&bin).expect("a directory is made");
    write_executable(&bin.join("javac"), "#!/bin/sh\nexit 0\n");
    write_executable(
        &bin.join("scip-java"),
        &format!(
            "#!/bin/sh\necho \"$PWD|$*\" >> '{}'\ncat \"$4\" >> '{}'\ncp '{}' \"$6\"\n",
            scratch.cache("mark").display(),
            scratch.cache("configuration").display(),
            fixture_of("javacalls").join("index.scip").display()
        ),
    );
    bin
}

#[test]
fn java_is_compiled_by_scip_java_at_the_root_given_the_java_files_indexed_and_no_other() {
    let scratch = javacalls();
    // scip-java left to find its own sources takes every `.kt` file too and
    // fails, writing no index, where its Kotlin analysis is not installed;
    // and it takes every `.java` file git ignores.
    scratch.write(
        "src/main/kotlin/com/example/shapes/Circle.kt",
        b"package com.example.shapes\n\nclass Circle\n",
    );
    scratch.write(".gitignore", b"build/\n");
    scratch.commit_all();
    scratch.write("build/generated/Made.java", b"class Made {}\n");
    let bin = java_stand_in(&scratch);

    let output = logos(&scratch, &bin, &["index", "--precise"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let said = text(&output.stdout);
    assert!(said.contains("compiled by scip-java 0.14.2"), "{said}");
    assert!(said.contains("7 of 7 Java files kept"), "{said}");

    // The Kotlin file is indexed in a run of its own, with a configuration
    // of its own.
    let marks = marks(&scratch);
    let java: Vec<&String> = marks
        .iter()
        .filter(|mark| mark.contains("/scip-java.json "))
        .collect();
    let [mark] = java.as_slice() else {
        panic!("one run for Java: {marks:?}");
    };
    assert_eq!(marks.len(), 2, "and one for Kotlin: {marks:?}");
    let fields: Vec<&str> = mark.split('|').collect();
    assert_eq!(fields.first().copied(), scratch.repo().to_str());
    let arguments: Vec<&str> = fields.get(1).expect("its arguments").split(' ').collect();
    let cache = fs::canonicalize(scratch.cache("cache")).expect("the cache is there");
    let under_cache = |at: usize| {
        arguments
            .get(at)
            .is_some_and(|file| Path::new(file).starts_with(&cache))
    };
    assert_eq!(
        arguments.get(..3),
        Some(&["index", "--build-tool=scip", "--scip-config"][..]),
        "{mark}"
    );
    assert!(
        under_cache(3)
            && arguments
                .get(3)
                .is_some_and(|file| file.ends_with("/scip-java.json")),
        "{mark}"
    );
    assert_eq!(arguments.get(4).copied(), Some("--output"), "{mark}");
    assert!(under_cache(5), "{mark}");
    assert_eq!(arguments.get(6).copied(), Some("--targetroot"), "{mark}");
    assert!(under_cache(7) && arguments.len() == 8, "{mark}");
    let configuration =
        fs::read_to_string(scratch.cache("configuration")).expect("the stand-in read it");
    let mut sources: Vec<&str> = JAVA_SOURCES
        .iter()
        .copied()
        .filter(|source| source.ends_with(".java"))
        .collect();
    sources.sort_unstable();
    let listed: Vec<String> = sources
        .iter()
        .map(|source| format!("\"{source}\""))
        .collect();
    let java_configuration = format!("{{\"sourceFiles\":[{}]}}", listed.join(","));
    assert!(
        configuration.lines().any(|line| line == java_configuration),
        "{configuration}"
    );
    let mut written: Vec<PathBuf> = common::files_under(&scratch.repo());
    written.sort();
    let mut expected: Vec<PathBuf> = JAVA_SOURCES
        .iter()
        .chain(&[
            ".gitignore",
            "build/generated/Made.java",
            "src/main/kotlin/com/example/shapes/Circle.kt",
        ])
        .map(|source| scratch.repo().join(source))
        .collect();
    expected.sort();
    assert_eq!(written, expected);

    let links = text(&logos(&scratch, &bin, &["links", "src/main/java/com/example"]).stdout);
    assert!(
        links.contains("compiler  scip-java 0.14.2, 7 files at"),
        "{links}"
    );
    assert!(links.contains("App.java -> report  3 uses\n"), "{links}");
    assert!(links.contains("report -> shapes  11 uses\n"), "{links}");
}

/// The `javakotlin` fixture's sources: Java calling Kotlin and Kotlin
/// calling Java.
const MIXED_SOURCES: [&str; 3] = [
    "src/main/java/com/example/app/App.java",
    "src/main/java/com/example/app/Units.java",
    "src/main/kotlin/com/example/shapes/Shape.kt",
];

/// A stand-in `javac` and `scip-java` in the stand-ins' directory. `javac`
/// appends the files it was handed, `$18` after its `@`, to `javac`, and
/// refuses `App.java` by an error line in the file `$17` names, as `javac`
/// does, compiling the rest into `$4`. `scip-java` appends the
/// configuration it was handed, `$4`, to `configuration`, and copies the
/// fixture's Kotlin index or Java index to `$6` by the configuration's name.
fn mixed_stand_ins(scratch: &Scratch) -> PathBuf {
    let bin = scratch.cache("bin");
    fs::create_dir_all(&bin).expect("a directory is made");
    write_executable(
        &bin.join("javac"),
        &format!(
            "#!/bin/sh
list=\"${{18#@}}\"\ncat \"$list\" >> '{}'\n\
             if grep -q App.java \"$list\"; then\n\
             echo 'src/main/java/com/example/app/App.java:6: error: package com.example.shapes does not exist' > \"${{17}}\"\n\
             exit 1\nfi\nmkdir -p \"$4/com/example/app\" && : > \"$4/com/example/app/Units.class\"\n",
            scratch.cache("javac").display(),
        ),
    );
    let fixture = fixture_of("javakotlin");
    write_executable(
        &bin.join("scip-java"),
        &format!(
            "#!/bin/sh
cat \"$4\" >> '{}'\ncase \"$4\" in\n\
             *scip-java-kotlin.json) cp '{}' \"$6\" ;;\n*) cp '{}' \"$6\" ;;\nesac\n",
            scratch.cache("configuration").display(),
            fixture.join("kotlin.scip").display(),
            fixture.join("index.scip").display(),
        ),
    );
    bin
}

#[test]
fn kotlin_is_compiled_after_javac_builds_the_java_it_can_and_both_languages_join() {
    let scratch = Scratch::new();
    for path in MIXED_SOURCES {
        scratch.write(
            path,
            &fs::read(fixture_of("javakotlin").join(path)).expect("the fixture is there"),
        );
    }
    scratch.git(&["init", "-q"]);
    scratch.commit_all();
    let bin = mixed_stand_ins(&scratch);

    let output = logos(&scratch, &bin, &["index", "--precise"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let said = text(&output.stdout);
    assert!(said.contains("2 of 2 Java files kept"), "{said}");
    assert!(said.contains("1 of 1 Kotlin files kept"), "{said}");
    assert!(
        said.contains("javac built 1 of the 2 files it was handed for it, in 2 rounds"),
        "{said}"
    );
    assert_eq!(
        fs::read_to_string(scratch.cache("javac")).expect("the stand-in was run"),
        "\"src/main/java/com/example/app/App.java\"\n\
         \"src/main/java/com/example/app/Units.java\"\n\
         \"src/main/java/com/example/app/Units.java\"\n",
        "every Java file first, then all but the one refused"
    );
    let configuration =
        fs::read_to_string(scratch.cache("configuration")).expect("the stand-in read it");
    assert!(
        configuration.contains(
            "{\"sourceFiles\":[\"src/main/kotlin/com/example/shapes/Shape.kt\"],\"classpath\":[\""
        ),
        "{configuration}"
    );
    assert!(
        configuration.contains(
            "{\"sourceFiles\":[\"src/main/java/com/example/app/App.java\",\"src/main/java/com/example/app/Units.java\"]}"
        ),
        "{configuration}"
    );

    let links = text(&logos(&scratch, &bin, &["links", "src/main"]).stdout);
    assert!(
        links.contains("java -> kotlin  8 uses, best effort (4 exact)\n"),
        "{links}"
    );
    assert!(links.contains("kotlin -> java  3 uses\n"), "{links}");
}

#[test]
fn javac_refusing_every_java_file_still_leaves_kotlin_compiled_and_says_so() {
    let scratch = Scratch::new();
    for path in ["src/main/java/com/example/app/App.java", MIXED_SOURCES[2]] {
        scratch.write(
            path,
            &fs::read(fixture_of("javakotlin").join(path)).expect("the fixture is there"),
        );
    }
    scratch.git(&["init", "-q"]);
    scratch.commit_all();
    let bin = mixed_stand_ins(&scratch);

    let output = logos(&scratch, &bin, &["index", "--precise"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let said = text(&output.stdout);
    assert!(
        said.contains("javac built nothing for it: javac refused every file it was handed"),
        "{said}"
    );
    assert!(said.contains("1 of 1 Kotlin files kept"), "{said}");
}

/// A repository holding the `cppcalls` fixture's files, committed.
fn cppcalls() -> Scratch {
    let scratch = Scratch::new();
    for path in CPP_SOURCES {
        scratch.write(
            path,
            &fs::read(fixture_of("cppcalls").join(path)).expect("the fixture is there"),
        );
    }
    scratch.git(&["init", "-q"]);
    scratch.commit_all();
    scratch
}

/// A stand-in `scip-clang` in the stand-ins' directory, which appends where
/// it ran, its arguments and `SDKROOT` to `mark`, and the compile database
/// it was handed, `$2`, to `database`, and copies the `cppcalls` fixture's
/// index to the file it was asked to write, `$4`.
fn cpp_stand_in(scratch: &Scratch) -> PathBuf {
    let bin = scratch.cache("bin");
    fs::create_dir_all(&bin).expect("a directory is made");
    write_executable(
        &bin.join("scip-clang"),
        &format!(
            "#!/bin/sh\necho \"$PWD|$*|$SDKROOT\" >> '{}'\ncat \"$2\" >> '{}'\ncp '{}' \"$4\"\n",
            scratch.cache("mark").display(),
            scratch.cache("database").display(),
            fixture_of("cppcalls").join("index.scip").display()
        ),
    );
    bin
}

#[test]
fn c_and_cpp_are_compiled_by_scip_clang_from_a_database_logos_writes_of_the_files_indexed() {
    let scratch = cppcalls();
    // A database the repository holds names whatever compiler it likes,
    // which scip-clang would run.
    scratch.write(
        "compile_commands.json",
        br#"[{"directory":"/","file":"x.c","arguments":["/bin/false","x.c"]}]"#,
    );
    scratch.commit_all();
    let bin = cpp_stand_in(&scratch);

    let output = logos(&scratch, &bin, &["index", "--precise"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let said = text(&output.stdout);
    assert!(said.contains("compiled by scip-clang 0.4.3"), "{said}");
    assert!(said.contains("7 of 7 C and C++ files kept"), "{said}");

    let marks = marks(&scratch);
    let [mark] = marks.as_slice() else {
        panic!("one run: {marks:?}");
    };
    let fields: Vec<&str> = mark.split('|').collect();
    assert_eq!(fields.first().copied(), scratch.repo().to_str());
    let arguments: Vec<&str> = fields.get(1).expect("its arguments").split(' ').collect();
    let cache = fs::canonicalize(scratch.cache("cache")).expect("the cache is there");
    let under_cache = |at: usize| {
        arguments
            .get(at)
            .is_some_and(|file| Path::new(file).starts_with(&cache))
    };
    assert_eq!(arguments.first().copied(), Some("--compdb-path"), "{mark}");
    assert!(
        under_cache(1)
            && arguments
                .get(1)
                .is_some_and(|file| file.ends_with("/compile_commands.json")),
        "{mark}"
    );
    assert_eq!(
        arguments.get(2).copied(),
        Some("--index-output-path"),
        "{mark}"
    );
    assert!(under_cache(3), "{mark}");
    assert_eq!(
        arguments.get(4..),
        Some(&["--no-progress-report"][..]),
        "{mark}"
    );
    let sdk = fields.get(2).copied().unwrap_or_default();
    match std::env::var("SDKROOT") {
        Ok(set) => assert_eq!(sdk, set, "an SDKROOT set is kept"),
        Err(_)
            if cfg!(target_os = "macos")
                && Path::new("/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk").is_dir() =>
        {
            assert_eq!(sdk, "/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk");
        }
        Err(_) => {}
    }

    let database: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(scratch.cache("database")).expect("the stand-in read it"),
    )
    .expect("the database is JSON");
    let entries = database.as_array().expect("a list of entries");
    let compiled: Vec<(&str, &str, &str)> = entries
        .iter()
        .map(|entry| {
            (
                entry["directory"].as_str().unwrap_or_default(),
                entry["file"].as_str().unwrap_or_default(),
                entry["arguments"][0].as_str().unwrap_or_default(),
            )
        })
        .collect();
    let root = scratch.repo();
    let root = root.to_str().expect("the scratch root is UTF-8");
    assert_eq!(
        compiled,
        [
            (root, "c/util.c", "clang"),
            (root, "src/main.cpp", "clang++"),
            (root, "src/square.cpp", "clang++"),
            (root, "src/total.cpp", "clang++"),
        ]
    );
    let mut written: Vec<PathBuf> = common::files_under(&scratch.repo());
    written.sort();
    let mut expected: Vec<PathBuf> = CPP_SOURCES
        .iter()
        .chain(&["compile_commands.json"])
        .map(|source| scratch.repo().join(source))
        .collect();
    expected.sort();
    assert_eq!(
        written, expected,
        "scip-clang wrote nothing in the repository"
    );

    let links = text(&logos(&scratch, &bin, &["links"]).stdout);
    assert!(
        links.contains("compiler  scip-clang 0.4.3, 7 files at"),
        "{links}"
    );
    assert!(links.contains("src -> include  12 uses\n"), "{links}");
    assert!(links.contains("src -> c  2 uses\n"), "{links}");
}

/// A repository holding the `cscalls` fixture's files, committed.
fn cscalls() -> Scratch {
    let scratch = Scratch::new();
    for path in CSHARP_SOURCES {
        scratch.write(
            path,
            &fs::read(fixture_of("cscalls").join(path)).expect("the fixture is there"),
        );
    }
    scratch.git(&["init", "-q"]);
    scratch.commit_all();
    scratch
}

/// A stand-in `scip-dotnet` in the stand-ins' directory, which appends where
/// it ran, its arguments and the variables that turn MSBuild's
/// `Directory.*` files off to `mark`, and the project it was handed, `$2`,
/// to `project`, and copies the `cscalls` fixture's index to the file it
/// was asked to write, `$4`.
fn csharp_stand_in(scratch: &Scratch) -> PathBuf {
    let bin = scratch.cache("bin");
    fs::create_dir_all(&bin).expect("a directory is made");
    write_executable(
        &bin.join("scip-dotnet"),
        &format!(
            "#!/bin/sh\necho \"$PWD|$*|$ImportDirectoryBuildProps $ImportDirectoryBuildTargets \
             $ImportDirectoryPackagesProps $DOTNET_CLI_TELEMETRY_OPTOUT\" >> '{}'\n\
             cat \"$2\" >> '{}'\ncp '{}' \"$4\"\n",
            scratch.cache("mark").display(),
            scratch.cache("project").display(),
            fixture_of("cscalls").join("index.scip").display()
        ),
    );
    bin
}

#[test]
fn csharp_is_compiled_by_scip_dotnet_in_its_work_directory_from_a_project_logos_writes() {
    let scratch = cscalls();
    // The repository's own build, which scip-dotnet would restore and
    // evaluate run where it is: an SDK pinned that may not be installed, a
    // solution and the properties MSBuild imports into every project.
    scratch.write("global.json", br#"{"sdk":{"version":"1.0.0"}}"#);
    scratch.write("Repo.sln", b"Microsoft Visual Studio Solution File\n");
    scratch.write("Directory.Build.props", b"<Project />\n");
    scratch.write(".gitignore", b"obj/\n");
    scratch.commit_all();
    scratch.write("obj/Generated.cs", b"class Generated {}\n");
    let bin = csharp_stand_in(&scratch);

    let output = logos(&scratch, &bin, &["index", "--precise"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let said = text(&output.stdout);
    assert!(
        said.contains("compiled by scip-dotnet 0.1.0-SNAPSHOT"),
        "{said}"
    );
    assert!(said.contains("6 of 6 C# files kept"), "{said}");

    let marks = marks(&scratch);
    let [mark] = marks.as_slice() else {
        panic!("one run: {marks:?}");
    };
    let fields: Vec<&str> = mark.split('|').collect();
    let arguments: Vec<&str> = fields.get(1).expect("its arguments").split(' ').collect();
    let cache = fs::canonicalize(scratch.cache("cache")).expect("the cache is there");
    let under_cache = |at: usize| {
        arguments
            .get(at)
            .is_some_and(|file| Path::new(file).starts_with(&cache))
    };
    assert_eq!(arguments.first().copied(), Some("index"), "{mark}");
    assert!(
        under_cache(1)
            && arguments
                .get(1)
                .is_some_and(|file| file.ends_with("/logos.csproj")),
        "{mark}"
    );
    let work = arguments
        .get(1)
        .and_then(|project| Path::new(project).parent())
        .expect("the project is in a directory");
    assert_eq!(
        fields.first().map(Path::new),
        Some(work),
        "run in its work directory, never the repository's root"
    );
    assert_eq!(arguments.get(2).copied(), Some("--output"), "{mark}");
    assert!(under_cache(3), "{mark}");
    assert_eq!(
        arguments.get(4..6),
        Some(
            &[
                "--working-directory",
                scratch.repo().to_str().expect("UTF-8")
            ][..]
        ),
        "{mark}"
    );
    assert_eq!(
        arguments.get(6..),
        Some(&["--skip-dotnet-restore"][..]),
        "{mark}"
    );
    assert_eq!(
        fields.get(2).copied(),
        Some("false false false 1"),
        "{mark}"
    );

    let project = fs::read_to_string(scratch.cache("project")).expect("the stand-in read it");
    let compiled: Vec<&str> = project
        .lines()
        .filter_map(|line| line.trim().strip_prefix("<Compile Include=\""))
        .filter_map(|line| line.strip_suffix("\" />"))
        .collect();
    let root = scratch.repo();
    let expected: Vec<String> = CSHARP_SOURCES
        .iter()
        .map(|source| root.join(source).display().to_string())
        .collect();
    assert_eq!(compiled, expected, "{project}");
    assert!(project.contains("<EnableDefaultItems>false</EnableDefaultItems>"));
    assert!(!project.contains("PackageReference"), "{project}");

    let mut written: Vec<PathBuf> = common::files_under(&scratch.repo());
    written.sort();
    let mut expected: Vec<PathBuf> = CSHARP_SOURCES
        .iter()
        .chain(&[
            "global.json",
            "Repo.sln",
            "Directory.Build.props",
            ".gitignore",
            "obj/Generated.cs",
        ])
        .map(|source| scratch.repo().join(source))
        .collect();
    expected.sort();
    assert_eq!(
        written, expected,
        "scip-dotnet wrote nothing in the repository"
    );

    let links = text(&logos(&scratch, &bin, &["links", "src"]).stdout);
    assert!(
        links.contains("compiler  scip-dotnet 0.1.0-SNAPSHOT, 6 files at"),
        "{links}"
    );
    assert!(links.contains("App -> Geo  5 uses\n"), "{links}");
    assert!(links.contains("App -> Report.cs  3 uses\n"), "{links}");
    assert!(links.contains("Report.cs -> Geo  3 uses\n"), "{links}");
}
