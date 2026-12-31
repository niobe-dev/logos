// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos` in a folder that is in no git repository: read from the disk,
//! its ignore files honoured, with what only git can say said as not read.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use common::Scratch;
use serde_json::{Value, json};

/// A folder of two Rust files, one using the other, beside what is no
/// source of its own: packages installed, a cache, and an ignored file.
fn folder() -> Scratch {
    let scratch = Scratch::new();
    scratch.write(
        "Cargo.toml",
        b"[package]\nname = \"game\"\nversion = \"0.1.0\"\n",
    );
    scratch.write("src/lib.rs", b"pub mod sword;\npub mod arena;\n");
    scratch.write("src/sword.rs", b"pub fn swing() -> u8 {\n    1\n}\n");
    scratch.write(
        "src/arena.rs",
        b"use crate::sword::swing;\n\npub fn fight() -> u8 {\n    swing()\n}\n",
    );
    scratch.write(".gitignore", b"/generated/\n");
    scratch.write("generated/out.rs", b"pub fn generated() {}\n");
    scratch.write("node_modules/dep/index.js", b"export function dep() {}\n");
    scratch.write(".cache/kept.rs", b"pub fn cached() {}\n");
    scratch
}

/// `logos` in the folder with `path` as its `PATH`.
fn command(scratch: &Scratch, args: &[&str], path: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_logos"));
    command
        .args(args)
        .current_dir(scratch.repo())
        .env("PATH", path)
        .env("LOGOS_CACHE_DIR", scratch.cache("cache"))
        .env("LOGOS_DATA_DIR", scratch.cache("data"))
        .env("CLAUDE_CONFIG_DIR", scratch.cache("claude"))
        .env_remove("LOGOS_SESSION_FILE");
    command
}

fn run(scratch: &Scratch, args: &[&str]) -> Output {
    let path = std::env::var_os("PATH").expect("a PATH");
    command(scratch, args, Path::new(&path))
        .output()
        .expect("logos runs")
}

fn printed(output: &Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone()).expect("logos prints UTF-8")
}

fn answer(scratch: &Scratch, args: &[&str]) -> Value {
    serde_json::from_str(&printed(&run(scratch, args))).expect("logos prints JSON")
}

#[test]
fn a_folder_is_indexed_from_the_disk_without_what_it_ignores_or_what_is_not_its_source() {
    let scratch = folder();

    let said = printed(&run(&scratch, &["index"]));

    // `.gitignore`, `Cargo.toml` and the three files under `src/`.
    assert!(said.contains("3 Rust files of 5 listed"), "{said}");
    assert!(said.contains("no git repository"), "{said}");
    assert!(!said.contains("commit"), "{said}");
}

#[test]
fn a_folder_is_read_with_no_git_on_the_machine() {
    let scratch = folder();

    let output = command(&scratch, &["index"], &scratch.cache("nothing-here"))
        .output()
        .expect("logos runs");

    assert!(printed(&output).contains("3 Rust files of 5 listed"));
}

#[test]
fn every_question_about_the_code_is_answered_in_a_folder() {
    let scratch = folder();

    for args in [
        &["structure"][..],
        &["graph"],
        &["graph", "src"],
        &["node", "src"],
        &["card", "src/sword.rs:1"],
        &["find", "swing"],
        &["refs", "swing"],
        &["history"],
        &["decisions"],
        &["status"],
        &["proofs"],
    ] {
        let output = run(&scratch, args);
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let refs = printed(&run(&scratch, &["refs", "swing"]));
    assert!(refs.contains("src/arena.rs"), "{refs}");
}

#[test]
fn a_parts_work_is_said_not_read_rather_than_none() {
    let scratch = folder();

    let node = answer(&scratch, &["node", "src", "--json"]);

    assert_eq!(node["work"]["read"], json!(false));
    let said = node["work"]["said"].as_str().expect("why");
    assert!(said.contains("no git repository"), "{said}");
    let shown = printed(&run(&scratch, &["node", "src"]));
    assert!(
        shown.contains("code changes in git: not read, there is no git repository here"),
        "{shown}"
    );
    let history = printed(&run(&scratch, &["history"]));
    assert!(history.contains("no git repository here"), "{history}");
    assert!(!history.contains("commits read"), "{history}");
    let work = answer(&scratch, &["node", "--json"])["work"].clone();
    assert_eq!(work.get("commits_read"), None, "{work}");
    assert_eq!(work.get("commits_in_all"), None, "{work}");
}

#[test]
fn serve_draws_a_folder_as_it_draws_a_repository() {
    let scratch = folder();
    let path = std::env::var_os("PATH").expect("a PATH");
    let mut child = command(&scratch, &["serve"], Path::new(&path))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("logos serves");
    let mut input = child.stdin.take().expect("its input");
    for (id, method) in [(1, "structure"), (2, "drawn"), (3, "node")] {
        writeln!(
            input,
            "{}",
            json!({"jsonrpc": "2.0", "id": id, "method": method, "params": {"budget": 20_000}})
        )
        .expect("a request is written");
    }
    drop(input);
    let output = child.wait_with_output().expect("logos ends");
    let answers = String::from_utf8(output.stdout).expect("UTF-8");
    let answers: Vec<Value> = answers
        .lines()
        .map(|line| serde_json::from_str(line).expect("JSON"))
        .collect();
    assert_eq!(answers.len(), 3);
    for one in answers {
        assert!(one.get("result").is_some(), "{one}");
    }
}

#[test]
fn a_decision_is_recorded_in_a_folder_with_no_commit_and_whose_it_is_reads_as_not_known() {
    let scratch = folder();

    printed(&run(
        &scratch,
        &["decide", "A swing costs one.", "--about", "src/sword.rs:1"],
    ));

    let records = scratch.repo().join(".logos/records");
    let record = common::files_under(&records)
        .into_iter()
        .find(|path| path.extension().is_some_and(|extension| extension == "md"))
        .expect("a record is written");
    let text = std::fs::read_to_string(record).expect("the record reads");
    assert!(!text.contains("commit"), "{text}");
    let node = answer(&scratch, &["node", "src/sword.rs", "--json"]);
    let listed = &node["decisions"]["shown"];
    assert_eq!(listed.as_array().map(Vec::len), Some(1), "{node}");
    assert_eq!(listed[0]["introduced"]["whose"], json!("not_known"));
    let shown = printed(&run(&scratch, &["decisions"]));
    assert!(shown.contains("no git repository here says who"), "{shown}");
}

#[test]
fn a_private_decision_in_a_folder_is_this_machines() {
    let scratch = folder();

    printed(&run(
        &scratch,
        &["decide", "Swords only.", "--about", "src", "--private"],
    ));

    let node = answer(&scratch, &["node", "src", "--json"]);
    assert_eq!(
        node["decisions"]["shown"][0]["introduced"]["whose"],
        json!("this_machine")
    );
}

#[test]
fn hooks_say_there_is_no_repository_to_write_them_in() {
    let scratch = folder();

    let output = run(&scratch, &["hooks", "install"]);

    assert_eq!(output.status.code(), Some(1));
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(said.contains("no git repository here"), "{said}");
}

#[test]
fn a_repository_git_cannot_answer_for_is_not_read_as_a_folder() {
    let scratch = folder();
    scratch.write(".git", b"gitdir: /nowhere/at/all\n");

    let output = run(&scratch, &["index"]);

    assert_eq!(output.status.code(), Some(1));
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(said.contains("rev-parse --show-toplevel"), "{said}");
}

#[test]
fn a_decision_naming_no_part_in_a_folder_is_about_all_of_it() {
    let scratch = folder();

    printed(&run(&scratch, &["decide", "One arena."]));

    let shown = printed(&run(&scratch, &["decisions"]));
    assert!(
        shown.starts_with("decisions on the repository's root: 1\n"),
        "{shown}"
    );
}

/// Nothing in a folder says who put a record there, so one copied in with
/// it, naming the operator's as superseded, takes nothing out of sight.
#[test]
fn a_shared_decision_in_a_folder_hides_none_and_a_private_one_does() {
    let scratch = folder();
    let first = printed(&run(&scratch, &["decide", "One arena."]));
    let name = common::files_under(&scratch.repo().join(".logos/records"))
        .into_iter()
        .find_map(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| panic!("a record is written: {first}"));

    printed(&run(
        &scratch,
        &["decide", "Two arenas.", "--supersedes", &name],
    ));

    let decisions = answer(&scratch, &["node", "--json"])["decisions"].clone();
    assert_eq!(decisions["total"], json!(2), "{decisions}");
    assert_eq!(decisions["superseded"], json!(0), "{decisions}");
    let said = printed(&run(&scratch, &["decisions"]));
    assert!(said.contains("says it supersedes this"), "{said}");

    printed(&run(
        &scratch,
        &["decide", "Three.", "--supersedes", &name, "--private"],
    ));

    let decisions = answer(&scratch, &["node", "--json"])["decisions"].clone();
    assert_eq!(decisions["superseded"], json!(1), "{decisions}");
}

/// Nothing says a record was ever handed on from a folder, so taking one
/// back leaves nothing of it, and says that is what was done.
#[test]
fn a_decision_in_a_folder_is_withdrawn_by_deleting_its_file_and_says_so() {
    let scratch = folder();
    printed(&run(&scratch, &["decide", "One arena."]));
    let kept = || common::files_under(&scratch.repo().join(".logos/records"));
    let [record] = kept().try_into().expect("one record is written");
    let name = record.file_name().expect("a name").to_string_lossy();

    let said = printed(&run(&scratch, &["withdraw", &name]));

    assert!(kept().is_empty(), "no file is left");
    assert!(
        said.contains("no git repository here, so its file is deleted"),
        "{said}"
    );
    let decisions = answer(&scratch, &["node", "--json"])["decisions"].clone();
    assert_eq!(decisions["total"], json!(0), "{decisions}");
}

#[test]
fn a_folder_made_a_repository_later_is_read_from_git_from_then_on() {
    let scratch = folder();
    printed(&run(&scratch, &["index"]));

    scratch.git(&["init", "-q"]);
    scratch.commit_all();

    let said = printed(&run(&scratch, &["index"]));
    assert!(said.contains("history: 1 commits read"), "{said}");
    let node = answer(&scratch, &["node", "src", "--json"]);
    assert_eq!(node["work"]["read"], json!(true));
}
