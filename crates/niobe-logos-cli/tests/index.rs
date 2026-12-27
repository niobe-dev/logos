// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Indexing a scratch repository: the same answers however the index was
//! built, a file read only where it changed and parsed only where its
//! content is new, nothing written in the repository, and what `logos
//! index` and `logos status` say.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use common::{
    Scratch, answers, files_under, index_at, index_into, lay_out_fixture, listed, modified,
};
use niobe_logos_core::Sha256;

/// A second, in the nanoseconds the index reads modification times in:
/// half the time after a file's modification time within which the index
/// reads the file again rather than trust its stat.
const SECOND: i64 = 1_000_000_000;

/// A repository of the fixture crate and a second crate using it, one file
/// edited since the commit and one never committed.
fn repository() -> Scratch {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    lay_out_fixture(&scratch);
    scratch.write(
        "crates/user/src/lib.rs",
        b"use shapes::read::Reader;\n\npub fn run(r: &Reader) {\n    helper();\n}\n\nfn helper() {}\n",
    );
    scratch.write("README.md", b"Not Rust, listed and not read.\n");
    scratch.commit_all();
    scratch.write(
        "crates/user/src/lib.rs",
        b"use shapes::read::Reader;\n\npub fn run(r: &Reader) {\n    helper();\n    helper();\n}\n\nfn helper() {}\n",
    );
    scratch.write("crates/user/src/extra.rs", b"pub fn extra() {}\n");
    scratch.age();
    scratch
}

#[test]
fn built_twice_from_nothing_and_in_a_shuffled_order_the_index_answers_alike() {
    let scratch = repository();
    let root = scratch.repo();
    let asked = listed(&root);

    index_into(&scratch.cache("first"), &root, &asked);
    let again = index_into(&scratch.cache("first"), &root, &asked);
    index_into(&scratch.cache("fresh"), &root, &asked);
    let mut shuffled = asked.clone();
    shuffled.paths.reverse();
    let half = shuffled.paths.len() / 2;
    shuffled.paths.rotate_left(half);
    index_into(&scratch.cache("shuffled"), &root, &shuffled);

    let first = answers(&scratch.cache("first"), &root);
    assert!(
        first.iter().any(|line| line.starts_with("part ")),
        "{first:?}"
    );
    assert!(
        first.iter().any(|line| line.starts_with("use ")),
        "{first:?}"
    );
    assert_eq!(answers(&scratch.cache("fresh"), &root), first);
    assert_eq!(answers(&scratch.cache("shuffled"), &root), first);
    assert_eq!(again.unchanged, again.claimed, "{again:?}");
}

#[test]
fn the_files_lying_over_the_commit_are_the_edited_and_the_new() {
    let scratch = repository();
    let root = scratch.repo();

    index_into(&scratch.cache("c"), &root, &listed(&root));

    let overlaid: Vec<String> = answers(&scratch.cache("c"), &root)
        .into_iter()
        .filter(|line| line.starts_with("file ") && line.ends_with("overlaid true"))
        .map(|line| line.split(' ').nth(1).expect("a path").to_owned())
        .collect();
    assert_eq!(
        overlaid,
        ["crates/user/src/extra.rs", "crates/user/src/lib.rs"]
    );
}

#[test]
fn after_one_file_is_saved_only_it_is_read_and_parsed() {
    let scratch = repository();
    let root = scratch.repo();
    let cache = scratch.cache("c");
    let first = index_into(&cache, &root, &listed(&root));

    scratch.write("crates/user/src/extra.rs", b"pub fn extra() { 2 }\n");
    let second = index_into(&cache, &root, &listed(&root));

    assert_eq!(first.parsed, first.claimed, "{first:?}");
    assert_eq!(second.parsed, 1, "{second:?}");
    assert_eq!(second.unchanged, second.claimed - 1, "{second:?}");
}

#[test]
fn a_file_saved_a_moment_before_it_was_indexed_is_read_again_next_time() {
    let scratch = repository();
    let root = scratch.repo();
    let cache = scratch.cache("c");
    scratch.write("crates/user/src/extra.rs", b"pub fn extra() { 2 }\n");
    let saved = modified(&root, "crates/user/src/extra.rs");
    index_at(&cache, &root, &listed(&root), saved + SECOND);

    let next = index_into(&cache, &root, &listed(&root));

    assert_eq!(
        (next.unchanged, next.reused, next.parsed),
        (next.claimed - 1, 1, 0),
        "a write in the same tick of a coarse clock keeps the stat, so the stat is not trusted: {next:?}"
    );
}

#[test]
fn a_file_saved_well_before_it_was_indexed_is_taken_by_its_stat_next_time() {
    let scratch = repository();
    let root = scratch.repo();
    let cache = scratch.cache("c");
    scratch.write("crates/user/src/extra.rs", b"pub fn extra() { 2 }\n");
    let saved = modified(&root, "crates/user/src/extra.rs");
    index_at(&cache, &root, &listed(&root), saved + 3 * SECOND);

    let next = index_into(&cache, &root, &listed(&root));

    assert_eq!(
        (next.unchanged, next.reused, next.parsed),
        (next.claimed, 0, 0),
        "{next:?}"
    );
}

#[test]
fn a_file_put_back_as_it_was_is_found_in_the_index_and_not_parsed_again() {
    let scratch = repository();
    let root = scratch.repo();
    let cache = scratch.cache("c");
    index_into(&cache, &root, &listed(&root));
    scratch.write("crates/user/src/extra.rs", b"pub fn extra() { 2 }\n");
    index_into(&cache, &root, &listed(&root));

    scratch.write("crates/user/src/extra.rs", b"pub fn extra() {}\n");
    let back = index_into(&cache, &root, &listed(&root));

    assert_eq!((back.parsed, back.reused), (0, 1), "{back:?}");
}

#[test]
fn a_rust_file_that_cannot_be_read_is_said_not_read_with_why() {
    let scratch = repository();
    scratch.write("crates/user/src/latin1.rs", b"// caf\xe9\nfn a() {}\n");
    let root = scratch.repo();

    let report = index_into(&scratch.cache("c"), &root, &listed(&root));

    assert_eq!(report.skipped, 1, "{report:?}");
    assert!(
        answers(&scratch.cache("c"), &root)
            .contains(&"skipped crates/user/src/latin1.rs not UTF-8 at byte 6".to_owned()),
    );
}

/// Every file under `dir`, `.git` included, by its bytes.
fn tree(dir: &Path) -> BTreeMap<String, Sha256> {
    let mut all = files_under(dir);
    all.extend(files_under(&dir.join(".git")));
    all.extend(
        fs::read_dir(dir.join(".git"))
            .expect("lists")
            .map(|entry| entry.expect("an entry").path())
            .filter(|path| path.is_file()),
    );
    all.into_iter()
        .map(|path| {
            let bytes =
                fs::read(&path).unwrap_or_else(|error| panic!("{} reads: {error}", path.display()));
            (path.display().to_string(), Sha256::of(&bytes))
        })
        .collect()
}

fn logos(scratch: &Scratch, cache: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logos"))
        .args(args)
        .current_dir(scratch.repo().join("crates"))
        .env("LOGOS_CACHE_DIR", cache)
        .env("CLAUDE_CONFIG_DIR", scratch.cache("claude"))
        .output()
        .expect("logos runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn indexing_writes_nothing_in_the_repository() {
    let scratch = repository();
    let before = tree(&scratch.repo());

    let output = logos(&scratch, &scratch.cache("c"), &["index"]);

    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(tree(&scratch.repo()), before);
}

#[test]
fn index_says_what_it_read_and_status_what_the_index_covers() {
    let scratch = repository();
    let cache = scratch.cache("c");

    let indexed = logos(&scratch, &cache, &["index"]);
    let status = logos(&scratch, &cache, &["status"]);

    let indexed = text(&indexed.stdout);
    assert!(
        indexed.contains(
            "5 Rust files of 7 listed: 5 parsed, 0 found in the index, 0 unchanged, 0 not read"
        ),
        "{indexed}"
    );
    let status = text(&status.stdout);
    assert!(
        ["0 s ago", "1 s ago"]
            .iter()
            .any(|ago| status.contains(&format!("indexed    5 Rust files of 7 listed, {ago}\n"))),
        "the index is dated when its snapshot was taken, a moment before `index` ends:\n{status}"
    );
    for line in [
        "overlaid   2 lying over the commit",
        "  crates/user/src/extra.rs",
        "  crates/user/src/lib.rs",
        "not read   0",
    ] {
        assert!(status.contains(line), "`{line}` in:\n{status}");
    }
    assert!(
        status.contains(&format!("index      {}/index.sqlite", cache.display())),
        "{status}"
    );
}

#[test]
fn status_in_a_repository_never_indexed_reads_it_first_and_says_what_it_covers() {
    let scratch = repository();
    let cache = scratch.cache("c");

    let status = text(&logos(&scratch, &cache, &["status"]).stdout);

    assert!(
        status.contains("indexed    5 Rust files of 7 listed, "),
        "{status}"
    );
    assert!(!status.contains("not indexed yet"), "{status}");
}

#[test]
fn status_after_a_file_is_saved_covers_it_with_no_index_run_between() {
    let scratch = repository();
    let cache = scratch.cache("c");
    let indexed = logos(&scratch, &cache, &["index"]);
    assert!(indexed.status.success(), "{}", text(&indexed.stderr));

    scratch.write("crates/user/src/more.rs", b"pub fn more() {}\n");
    let status = text(&logos(&scratch, &cache, &["status"]).stdout);

    assert!(
        status.contains("indexed    6 Rust files of 8 listed, "),
        "{status}"
    );
    assert!(status.contains("  crates/user/src/more.rs"), "{status}");
}

#[test]
fn links_after_a_file_is_saved_answer_from_it_with_no_index_run_between() {
    let scratch = repository();
    let cache = scratch.cache("c");
    let indexed = logos(&scratch, &cache, &["index"]);
    assert!(indexed.status.success(), "{}", text(&indexed.stderr));
    let before = text(&logos(&scratch, &cache, &["links", "crates/user/src"]).stdout);

    scratch.write(
        "crates/user/src/lib.rs",
        b"use shapes::read::Reader;\n\nmod extra;\n\npub fn run(r: &Reader) {\n    helper();\n    helper();\n}\n\nfn helper() {}\n",
    );
    scratch.write(
        "crates/user/src/extra.rs",
        b"pub fn extra() {\n    crate::helper();\n}\n",
    );
    let after = text(&logos(&scratch, &cache, &["links", "crates/user/src"]).stdout);

    assert!(
        before.starts_with("links under crates/user/src: 0\n"),
        "{before}"
    );
    assert!(
        after.starts_with("links under crates/user/src: 1\n"),
        "{after}"
    );
    assert!(after.contains("extra.rs"), "{after}");
}

#[test]
fn index_and_status_name_the_code_no_language_reads_by_its_kind_the_most_first() {
    let scratch = repository();
    for (path, text) in [
        ("app/build.gradle.kts", "plugins {}\n"),
        ("settings.gradle.kts", "include(\"app\")\n"),
        ("jobs/Run.scala", "object Run\n"),
        ("build/tasks.groovy", "task hello {}\n"),
        ("docs/notes.txt", "No code, and no kind named.\n"),
    ] {
        scratch.write(path, text.as_bytes());
    }
    scratch.commit_all();
    let cache = scratch.cache("c");

    let indexed = text(&logos(&scratch, &cache, &["index"]).stdout);
    let status = text(&logos(&scratch, &cache, &["status"]).stdout);

    assert!(
        indexed.contains("\n  unread: 2 Kotlin script files, 1 Groovy files, 1 Scala files\n"),
        "{indexed}"
    );
    assert!(
        status.contains("\nunread     2 Kotlin script files, 1 Groovy files, 1 Scala files\n"),
        "{status}"
    );
}

#[test]
fn a_dot_m_file_of_matlab_is_counted_as_unread_matlab_and_one_of_objective_c_is_read() {
    let scratch = repository();
    for (path, text) in [
        (
            "ios/Square.m",
            "#import \"Square.h\"\n\n@implementation Square\n- (int)area { return 1; }\n@end\n",
        ),
        (
            "analysis/fit.m",
            "function y = fit(x)\n% Fits x.\n    y = x .^ 2;\nend\n",
        ),
        ("analysis/plot_all.m", "% A script.\nplot(1:10)\n"),
    ] {
        scratch.write(path, text.as_bytes());
    }
    scratch.commit_all();
    let cache = scratch.cache("c");

    let first = text(&logos(&scratch, &cache, &["index"]).stdout);
    let again = text(&logos(&scratch, &cache, &["index"]).stdout);
    let status = text(&logos(&scratch, &cache, &["status"]).stdout);

    for indexed in [&first, &again] {
        assert!(indexed.contains("1 Objective-C files"), "{indexed}");
        assert!(
            indexed.contains("\n  unread: 2 MATLAB files\n"),
            "{indexed}"
        );
        assert!(indexed.contains(", 0 not read\n"), "{indexed}");
    }
    assert!(status.contains("\nunread     2 MATLAB files\n"), "{status}");
}

#[test]
fn a_repository_holding_only_code_a_language_reads_says_nothing_is_unread() {
    let scratch = repository();
    let cache = scratch.cache("c");

    let indexed = text(&logos(&scratch, &cache, &["index"]).stdout);
    let status = text(&logos(&scratch, &cache, &["status"]).stdout);

    assert!(!indexed.contains("unread"), "{indexed}");
    assert!(!indexed.contains("generated"), "{indexed}");
    assert!(status.contains("\nunread     none\n"), "{status}");
    assert!(status.contains("\ngenerated  none\n"), "{status}");
}

#[test]
fn code_generated_from_a_schema_is_counted_as_the_schemas_and_read_as_no_languages() {
    let scratch = repository();
    for (path, text) in [
        (
            "api/shapes.proto",
            "syntax = \"proto3\";\npackage acme;\nmessage Square { int32 side = 1; }\n",
        ),
        (
            "api/shapes.pb.go",
            "package acme\n\ntype Square struct{ Side int32 }\n",
        ),
        ("gen/shapes_pb2.py", "class Square:\n    pass\n"),
        (
            "web/__generated__/SquareQuery.graphql.ts",
            "export type SquareQuery = { side: number };\n",
        ),
        ("web/src/square.ts", "export const side = 1;\n"),
        (
            "app/lib/__generated__/square.data.gql.dart",
            "class GSquareData {}\n",
        ),
    ] {
        scratch.write(path, text.as_bytes());
    }
    scratch.commit_all();
    let cache = scratch.cache("c");

    let indexed = text(&logos(&scratch, &cache, &["index"]).stdout);
    let status = text(&logos(&scratch, &cache, &["status"]).stdout);

    assert!(!indexed.contains(" Go files"), "{indexed}");
    assert!(!indexed.contains(" Python files"), "{indexed}");
    assert!(indexed.contains("1 TypeScript files"), "{indexed}");
    assert!(!indexed.contains("unread"), "{indexed}");
    assert!(indexed.contains("1 Protobuf files"), "{indexed}");
    assert!(
        indexed.contains(
            "\n  generated: 2 files from GraphQL, 2 files from Protobuf, \
             counted as their schema's and not read\n"
        ),
        "{indexed}"
    );
    assert!(
        status.contains("\ngenerated  2 files from GraphQL, 2 files from Protobuf\n"),
        "{status}"
    );
}

#[test]
fn each_generated_file_is_kept_with_its_content_and_the_schema_its_comments_name() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    let named = b"// Code generated by protoc-gen-go. DO NOT EDIT.\n// source: acme/shapes.proto\n\npackage acme\n";
    let unnamed = b"class Square:\n    pass\n";
    scratch.write(
        "api/acme/shapes.proto",
        b"syntax = \"proto3\";\npackage acme;\nmessage Square {}\n",
    );
    scratch.write("gen/acme/shapes.pb.go", named);
    scratch.write("gen/shapes_pb2.py", unnamed);
    scratch.write("src/square.ts", b"export const side = 1;\n");
    scratch.git(&["add", "-A"]);
    let root = scratch.repo();
    let cache = scratch.cache("c");

    index_into(&cache, &root, &listed(&root));

    let index = niobe_logos_index::Index::open(&cache).expect("the index opens");
    let snapshot = index
        .snapshot(&root)
        .expect("the index reads")
        .expect("the repository is indexed");
    let kept: Vec<(&str, Sha256, Option<&str>)> = snapshot
        .generated_files
        .iter()
        .map(|file| {
            (
                file.path.as_str(),
                file.content,
                file.schema.as_ref().map(|schema| schema.as_str()),
            )
        })
        .collect();
    assert_eq!(
        kept,
        [
            (
                "gen/acme/shapes.pb.go",
                Sha256::of(named),
                Some("acme/shapes.proto")
            ),
            ("gen/shapes_pb2.py", Sha256::of(unnamed), None),
        ]
    );
}

#[test]
fn outside_a_repository_index_fails_with_what_git_said() {
    let scratch = Scratch::new();

    let output = Command::new(env!("CARGO_BIN_EXE_logos"))
        .arg("index")
        .current_dir(scratch.repo())
        .env("LOGOS_CACHE_DIR", scratch.cache("c"))
        .env("CLAUDE_CONFIG_DIR", scratch.cache("claude"))
        .output()
        .expect("logos runs");

    assert_eq!(output.status.code(), Some(1));
    let said = text(&output.stderr);
    assert!(
        said.starts_with("logos: `") && said.contains("rev-parse --show-toplevel"),
        "{said}"
    );
}

#[test]
fn a_cache_inside_the_repository_is_refused() {
    let scratch = repository();

    let output = logos(&scratch, &scratch.repo().join(".cache"), &["index"]);

    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).contains("is inside the repository"));
    assert!(!scratch.repo().join(".cache").exists());
}

#[test]
fn two_runs_at_once_both_index_and_leave_a_whole_index() {
    let scratch = repository();
    let cache = scratch.cache("c");
    let start = || {
        Command::new(env!("CARGO_BIN_EXE_logos"))
            .arg("index")
            .current_dir(scratch.repo())
            .env("LOGOS_CACHE_DIR", &cache)
            .env("CLAUDE_CONFIG_DIR", scratch.cache("claude"))
            .output()
    };

    let (first, second) = std::thread::scope(|scope| {
        let first = scope.spawn(start);
        let second = scope.spawn(start);
        (first.join(), second.join())
    });

    for output in [first, second] {
        let output = output.expect("a run ends").expect("logos runs");
        assert!(output.status.success(), "{}", text(&output.stderr));
    }
    let root = scratch.repo();
    let after_both = answers(&cache, &root);
    index_into(&scratch.cache("fresh"), &root, &listed(&root));
    assert!(
        answers(&scratch.cache("fresh"), &root) == after_both,
        "two runs at once leave what one run from nothing leaves"
    );
}

/// A crate of two modules whose files hold the same bytes.
fn twins(scratch: &Scratch) {
    scratch.git(&["init", "-q"]);
    scratch.write("src/lib.rs", b"mod a;\nmod b;\n");
    scratch.write("src/a.rs", b"pub fn same() {}\n");
    scratch.write("src/b.rs", b"pub fn same() {}\n");
    scratch.git(&["add", "-A"]);
}

/// The symbols of each file the index read back, by path.
fn symbols(cache: &Path, root: &Path) -> Vec<(String, Vec<String>)> {
    let index = niobe_logos_index::Index::open(cache).expect("the index opens");
    let loaded = niobe_logos_cli::graph::load(&index, root)
        .expect("the index reads")
        .expect("the repository is indexed");
    loaded
        .files()
        .map(|(path, file)| {
            let names = file
                .items()
                .iter()
                .map(|item| item.symbol().to_string())
                .collect();
            (path.as_str().to_owned(), names)
        })
        .collect()
}

#[test]
fn two_files_of_the_same_bytes_in_two_modules_are_each_named_for_their_own() {
    let scratch = Scratch::new();
    twins(&scratch);
    let root = scratch.repo();
    let cache = scratch.cache("c");

    let report = index_into(&cache, &root, &listed(&root));

    assert_eq!(report.parsed, 3, "{report:?}");
    assert_eq!(
        symbols(&cache, &root),
        [
            (
                "src/a.rs".to_owned(),
                vec!["cargo repo . a/same().".to_owned()]
            ),
            (
                "src/b.rs".to_owned(),
                vec!["cargo repo . b/same().".to_owned()]
            ),
            ("src/lib.rs".to_owned(), vec![]),
        ]
    );
}

#[test]
fn the_same_bytes_at_the_same_place_in_another_repository_are_found_in_the_index() {
    let (first, second) = (Scratch::new(), Scratch::new());
    twins(&first);
    twins(&second);
    let cache = first.cache("c");
    index_into(&cache, &first.repo(), &listed(&first.repo()));

    let report = index_into(&cache, &second.repo(), &listed(&second.repo()));

    assert_eq!(
        (report.reused, report.parsed),
        (3, 0),
        "each place's store is shared, both of the files alike: {report:?}"
    );
}
