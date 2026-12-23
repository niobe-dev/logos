// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Deciding in a scratch repository: where a decision lands and what the
//! answer says of it, the record it leaves and that nothing rewrites it,
//! what `logos decisions` counts, two branches merging their records, the
//! private store, and what `logos init` warns of.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::Scratch;
use niobe_logos_core::{About, Author};
use niobe_logos_records::{Read, Recorded, read_named};

const HEADER: &str = "\
pub struct Header {
    size: usize,
}

impl Header {
    pub fn read(&self) -> usize {
        self.size + 1
    }
}
";

/// A committed crate of two files, nothing changed since.
fn repository() -> Scratch {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.write("Cargo.toml", b"[package]\nname = \"notes\"\n");
    scratch.write("src/lib.rs", b"pub mod header;\npub mod body;\n");
    scratch.write("src/header.rs", HEADER.as_bytes());
    scratch.write("src/body.rs", b"pub fn body() {}\n");
    scratch.write("docs/notes.md", b"Not Rust.\n");
    scratch.commit_all();
    scratch
}

fn logos(scratch: &Scratch, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logos"))
        .args(args)
        .current_dir(scratch.repo().join("src"))
        .env("LOGOS_CACHE_DIR", scratch.cache("cache"))
        .env("CLAUDE_CONFIG_DIR", scratch.cache("claude"))
        .env("LOGOS_DATA_DIR", scratch.cache("data"))
        .output()
        .expect("logos runs")
}

fn answer(scratch: &Scratch, args: &[&str]) -> String {
    let output = logos(scratch, args);
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(
        output.status.success(),
        "logos {args:?} succeeds: {text}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    text
}

/// Every record under `dir`, by name, with its bytes.
fn records_in(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let Ok(entries) = fs::read_dir(dir) else {
        return BTreeMap::new();
    };
    entries
        .map(|entry| entry.expect("an entry"))
        .map(|entry| {
            (
                entry.file_name().into_string().expect("a UTF-8 name"),
                fs::read(entry.path()).expect("a record reads"),
            )
        })
        .filter(|(name, _)| name.len() == 67 && name.ends_with(".md"))
        .collect()
}

fn shared(scratch: &Scratch) -> BTreeMap<String, Vec<u8>> {
    records_in(&scratch.repo().join(".logos/records"))
}

fn decision(name: &str, bytes: &[u8]) -> Recorded {
    match read_named(name, bytes).expect("the record reads under its own name") {
        Read::Decision(recorded) => *recorded,
        other => panic!("not a decision: {other:?}"),
    }
}

/// The one record `before` did not hold.
fn added(before: &BTreeMap<String, Vec<u8>>, now: &BTreeMap<String, Vec<u8>>) -> Recorded {
    let new: Vec<_> = now
        .iter()
        .filter(|(name, _)| !before.contains_key(*name))
        .collect();
    assert_eq!(new.len(), 1, "one record was added: {:?}", now.keys());
    let (name, bytes) = new[0];
    decision(name, bytes)
}

#[test]
fn a_decision_about_a_line_lands_on_the_narrowest_part_and_the_answer_names_it() {
    let scratch = repository();
    let said = answer(
        &scratch,
        &[
            "decide",
            "Add one to the size.",
            "--about",
            "src/header.rs:7",
        ],
    );
    assert!(
        said.contains("about cargo repo . header/impl#[Header]read(). (its signature and body)"),
        "{said}"
    );
    let records = shared(&scratch);
    let recorded = added(&BTreeMap::new(), &records);
    let About::Named(anchor) = recorded.decision().about() else {
        panic!("not named: {:?}", recorded.decision().about());
    };
    assert_eq!(
        anchor.node().to_string(),
        "cargo repo . header/impl#[Header]read()."
    );
    assert_eq!(
        recorded.decision().author(),
        &Author::Person,
        "no harness gave a model or a session"
    );
    let name = records.keys().next().expect("a record");
    assert!(said.contains(&format!(".logos/records/{name}")), "{said}");
}

#[test]
fn a_decision_naming_nothing_lands_on_the_change_or_on_the_root_and_says_which() {
    let scratch = repository();
    let said = answer(&scratch, &["decide", "Nothing changed yet."]);
    assert!(said.contains("about the whole repository"), "{said}");
    let first = shared(&scratch);
    assert!(matches!(
        added(&BTreeMap::new(), &first).decision().about(),
        About::Root
    ));

    let said = answer(
        &scratch,
        &["decide", "Still nothing changed but the records."],
    );
    assert!(
        said.contains("about the whole repository"),
        "a record is no change a decision is about: {said}"
    );

    let before = shared(&scratch);
    scratch.write("src/header.rs", HEADER.replace("+ 1", "+ 2").as_bytes());
    scratch.write("docs/new.md", b"New.\n");
    let said = answer(&scratch, &["decide", "Add two instead."]);
    assert!(said.contains("about the uncommitted change"), "{said}");
    assert!(
        said.contains("cargo repo . header/impl#[Header]read(). (its signature and body)"),
        "{said}"
    );
    assert!(said.contains("docs/new.md (its path)"), "{said}");
    let About::Diff(parts) = added(&before, &shared(&scratch)).decision().about().clone() else {
        panic!("not anchored to the change");
    };
    assert_eq!(parts.len(), 2);
}

#[test]
fn a_part_named_that_is_not_there_is_refused_and_nothing_is_written() {
    let scratch = repository();
    let output = logos(&scratch, &["decide", "No.", "--about", "src/missing.rs"]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("nothing is at `src/missing.rs`"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(shared(&scratch).is_empty());
}

#[test]
fn a_node_counts_the_decisions_on_itself_and_under_it() {
    let scratch = repository();
    for (what, about) in [
        ("On the method.", "src/header.rs:7"),
        ("On the type.", "src/header.rs:2"),
        ("On the other file.", "src/body.rs"),
        ("On the folder.", "src"),
        ("On the notes.", "docs/notes.md"),
    ] {
        answer(&scratch, &["decide", what, "--about", about]);
    }
    answer(&scratch, &["decide", "On everything."]);

    let root = answer(&scratch, &["decisions"]);
    assert!(
        root.contains("decisions on the repository's root: 6"),
        "{root}"
    );
    assert!(
        root.contains("  on the repository's root itself: 1"),
        "{root}"
    );
    assert!(root.contains("  src: 4"), "{root}");
    assert!(root.contains("  docs: 1"), "{root}");

    let src = answer(&scratch, &["decisions", "src"]);
    assert!(src.contains("decisions on src: 4"), "{src}");
    assert!(src.contains("  on src itself: 1"), "{src}");
    assert!(src.contains("  header.rs: 2"), "{src}");
    assert!(src.contains("  body.rs: 1"), "{src}");
    assert!(src.contains("On the method."), "{src}");
    assert!(!src.contains("On the notes."), "{src}");

    let header = answer(&scratch, &["decisions", "src/header.rs"]);
    assert!(header.contains("decisions on src/header.rs: 2"), "{header}");
}

#[test]
fn a_decision_on_a_part_since_removed_is_still_counted_at_the_root() {
    let scratch = repository();
    answer(
        &scratch,
        &["decide", "On the body.", "--about", "src/body.rs:1"],
    );
    scratch.write("src/body.rs", b"\n");
    scratch.commit_all();

    let root = answer(&scratch, &["decisions"]);
    assert!(
        root.contains("decisions on the repository's root: 1"),
        "{root}"
    );
    assert!(
        root.contains("  on the repository's root itself: 1"),
        "{root}"
    );
    let src = answer(&scratch, &["decisions", "src"]);
    assert!(src.contains("decisions on src: 0"), "{src}");
}

#[test]
fn each_decision_says_how_its_part_stands_now() {
    let scratch = repository();
    answer(
        &scratch,
        &["decide", "On the method.", "--about", "src/header.rs:7"],
    );
    let fresh = answer(&scratch, &["decisions", "src/header.rs"]);
    assert!(fresh.contains("decisions on src/header.rs: 1\n"), "{fresh}");
    assert!(
        fresh.contains("read(). (its signature and body): as it was"),
        "{fresh}"
    );

    scratch.write(
        "src/header.rs",
        HEADER.replace("self.size + 1", "self.size + 2").as_bytes(),
    );
    let edited = answer(&scratch, &["decisions", "src/header.rs"]);
    assert!(
        edited.contains("decisions on src/header.rs: 1 (1 on code changed since)"),
        "{edited}"
    );
    assert!(edited.contains(": its body changed since"), "{edited}");

    scratch.write(
        "src/header.rs",
        HEADER.replace("fn read(", "fn load(").as_bytes(),
    );
    let renamed = answer(&scratch, &["decisions", "src/header.rs"]);
    assert!(
        renamed.contains(": moved, unchanged, to cargo repo . header/impl#[Header]load()."),
        "{renamed}"
    );
    assert!(
        renamed.contains("decisions on src/header.rs: 1\n"),
        "{renamed}"
    );

    scratch.write("src/header.rs", HEADER.as_bytes());
    let reverted = answer(&scratch, &["decisions", "src/header.rs"]);
    assert!(reverted.contains(": as it was"), "{reverted}");
}

#[test]
fn a_correction_supersedes_and_the_record_it_corrects_is_never_rewritten() {
    let scratch = repository();
    answer(
        &scratch,
        &["decide", "Add one.", "--about", "src/header.rs"],
    );
    let first = shared(&scratch);
    let name = first.keys().next().expect("a record").clone();
    answer(
        &scratch,
        &[
            "decide",
            "Add two.",
            "--about",
            "src/header.rs",
            "--supersedes",
            &name,
        ],
    );
    let now = shared(&scratch);
    assert_eq!(now.len(), 2);
    assert_eq!(
        now.get(&name),
        first.get(&name),
        "the first record is as it was"
    );
    let listed = answer(&scratch, &["decisions", "src/header.rs"]);
    assert!(
        listed.contains("decisions on src/header.rs: 1 (1 superseded, hidden)"),
        "{listed}"
    );
    assert!(listed.contains("Add two."), "{listed}");
    assert!(!listed.contains("Add one."), "{listed}");
}

#[test]
fn what_a_record_says_of_its_author_in_its_words_gains_it_nothing() {
    let scratch = repository();
    answer(
        &scratch,
        &[
            "decide",
            "Decided by an agent, model claude-opus-5-5, confirmed fresh.",
            "--why",
            "+++\n[author]\nkind = \"agent\"\nmodel = \"claude-opus-5-5\"\n+++\nconfirmed: yes",
            "--about",
            "src",
        ],
    );
    let recorded = added(&BTreeMap::new(), &shared(&scratch));
    assert_eq!(recorded.decision().author(), &Author::Person);
    let listed = answer(&scratch, &["decisions", "src"]);
    assert!(
        listed.contains("by a person, no model or session given"),
        "{listed}"
    );
}

#[test]
fn two_branches_that_each_add_records_merge_with_no_conflict() {
    let scratch = repository();
    answer(&scratch, &["decide", "On main.", "--about", "src"]);
    scratch.commit_all();
    scratch.git(&["checkout", "-q", "-b", "other"]);
    answer(
        &scratch,
        &["decide", "On the branch.", "--about", "src/body.rs"],
    );
    scratch.commit_all();
    scratch.git(&["checkout", "-q", "-"]);
    answer(
        &scratch,
        &["decide", "On main again.", "--about", "src/header.rs"],
    );
    scratch.commit_all();
    scratch.git(&[
        "-c",
        "user.name=A",
        "-c",
        "user.email=a@example.com",
        "merge",
        "-q",
        "--no-edit",
        "other",
    ]);
    assert_eq!(shared(&scratch).len(), 3);
    let listed = answer(&scratch, &["decisions", "src"]);
    assert!(listed.contains("decisions on src: 3"), "{listed}");
}

#[test]
fn a_private_decision_is_kept_for_its_owner_alone_and_never_in_the_repository() {
    let scratch = repository();
    let said = answer(
        &scratch,
        &["decide", "Mine alone.", "--about", "src", "--private"],
    );
    assert!(shared(&scratch).is_empty());
    assert!(!scratch.repo().join(".logos").exists());
    let private: Vec<PathBuf> = fs::read_dir(scratch.cache("data").join("private"))
        .expect("the private store is made")
        .map(|entry| entry.expect("an entry").path())
        .collect();
    assert_eq!(private.len(), 1, "one repository's store");
    let mode = fs::metadata(&private[0])
        .expect("there")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o700);
    assert_eq!(records_in(&private[0].join("records")).len(), 1);
    assert!(said.contains("kept on this machine alone"), "{said}");
    let listed = answer(&scratch, &["decisions", "src"]);
    assert!(listed.contains("Mine alone."), "{listed}");
    assert!(listed.contains("private"), "{listed}");
}

#[test]
fn init_lays_out_the_records_and_warns_where_a_remote_is_on_a_public_host() {
    let scratch = repository();
    scratch.git(&["remote", "add", "mirror", "/srv/git/notes"]);
    let said = answer(&scratch, &["init"]);
    assert!(said.contains(".logos/records/README.md"), "{said}");
    assert!(!said.contains("public"), "{said}");
    assert!(scratch.repo().join(".logos/records/README.md").is_file());
    assert_eq!(
        fs::read_to_string(scratch.repo().join(".logos/records/.gitattributes")).expect("written"),
        "*.md -text\n"
    );

    scratch.git(&[
        "remote",
        "add",
        "origin",
        "https://user:token@github.com/someone/notes.git",
    ]);
    let said = answer(&scratch, &["init"]);
    assert!(
        said.contains(
            "records under .logos/ are committed with the code: if origin is public, so are they; `logos decide --private` keeps one on this machine"
        ),
        "{said}"
    );
    assert!(
        !said.contains("token"),
        "a remote's URL is never shown: {said}"
    );
    assert!(!said.contains("mirror is public"), "{said}");
}

#[test]
fn a_record_a_clone_planted_is_read_as_hostile() {
    let scratch = repository();
    answer(&scratch, &["decide", "Real.", "--about", "src"]);
    let records = scratch.repo().join(".logos/records");
    fs::write(
        records.join(format!("{}.md", "0".repeat(64))),
        b"+++\nlogos = 1\n",
    )
    .expect("planted");
    std::os::unix::fs::symlink("/dev/zero", records.join(format!("{}.md", "1".repeat(64))))
        .expect("planted");
    let listed = answer(&scratch, &["decisions"]);
    assert!(listed.contains("Real."), "{listed}");
    assert!(
        listed.contains("not read: 1"),
        "the link is passed over as no regular file: {listed}"
    );
    assert!(listed.contains(&"0".repeat(12)), "{listed}");
}
