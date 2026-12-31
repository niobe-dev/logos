// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A decision taken back in a scratch repository: its file deleted where no
//! commit holds it and a withdrawal recorded beside it where one does, what
//! each question then says of it, whose withdrawal hides what, and what is
//! refused with nothing written.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::symlink;

use common::Scratch;
use common::deciding::{
    answer, commit_as, logos, plant, records_in, reply_of, repository, served, served_node,
    served_reply, shared,
};
use niobe_logos_records::{Read, read_named};
use serde_json::{Value, json};

type Files = BTreeMap<String, Vec<u8>>;

/// Records `what` on `about` with `more` options; the record's file name.
fn decide(scratch: &Scratch, what: &str, about: &str, more: &[&str]) -> String {
    let before = everywhere(scratch);
    let mut args = vec!["decide", what, "--about", about];
    args.extend(more);
    answer(scratch, &args);
    the_new(&before, &everywhere(scratch))
}

/// The one record `now` holds that `before` did not.
fn the_new(before: &Files, now: &Files) -> String {
    let new: Vec<&String> = now
        .keys()
        .filter(|name| !before.contains_key(*name))
        .collect();
    assert_eq!(new.len(), 1, "one record was added: {new:?}");
    new[0].clone()
}

/// Every record of the repository, shared and private.
fn everywhere(scratch: &Scratch) -> Files {
    let mut all = shared(scratch);
    all.extend(private(scratch));
    all
}

fn private(scratch: &Scratch) -> Files {
    let Ok(kept) = fs::read_dir(scratch.cache("data").join("private")) else {
        return Files::new();
    };
    kept.map(|entry| entry.expect("an entry").path().join("records"))
        .flat_map(|dir| records_in(&dir))
        .collect()
}

/// What `logos` said on refusing `args`, with nothing written or removed.
fn refused(scratch: &Scratch, args: &[&str]) -> String {
    let before = everywhere(scratch);
    let output = logos(scratch, args);
    assert!(!output.status.success(), "{args:?} is refused");
    assert_eq!(everywhere(scratch), before, "nothing is written");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// How many decisions the node answer counts on `part`: standing,
/// superseded and withdrawn.
fn counts(scratch: &Scratch, part: &str) -> (u64, u64, u64) {
    let decisions = &served_node(scratch, part)["decisions"];
    let count = |key: &str| {
        decisions[key]
            .as_u64()
            .unwrap_or_else(|| panic!("{decisions}"))
    };
    (count("total"), count("superseded"), count("withdrawn"))
}

#[test]
fn a_decision_in_no_commit_is_withdrawn_by_deleting_its_file() {
    let scratch = repository();
    let name = decide(&scratch, "Add one.", "src/header.rs", &[]);

    let said = answer(&scratch, &["withdraw", &name]);

    assert!(shared(&scratch).is_empty(), "no file is left");
    assert!(said.contains("Add one."), "{said}");
    assert!(
        said.contains("in no commit") && said.contains("deleted"),
        "{said}"
    );
    assert!(said.contains(&format!(".logos/records/{name}")), "{said}");
    assert_eq!(counts(&scratch, "src/header.rs"), (0, 0, 0));
}

#[test]
fn a_private_decision_is_withdrawn_by_deleting_its_file() {
    let scratch = repository();
    let name = decide(&scratch, "Mine alone.", "src/header.rs", &["--private"]);

    let said = answer(&scratch, &["withdraw", &name]);

    assert!(private(&scratch).is_empty(), "no file is left");
    assert!(said.contains("on this machine alone"), "{said}");
    assert!(said.contains("deleted"), "{said}");
}

#[test]
fn a_committed_decision_keeps_its_file_and_a_withdrawal_is_recorded_beside_it() {
    let scratch = repository();
    let name = decide(&scratch, "Add one.", "src/header.rs", &[]);
    scratch.commit_all();
    let before = shared(&scratch);

    let said = answer(
        &scratch,
        &["withdraw", &name, "--why", "The size is right now."],
    );

    let now = shared(&scratch);
    assert_eq!(now.get(&name), before.get(&name), "byte for byte");
    let withdrawal = the_new(&before, &now);
    let read = read_named(&withdrawal, &now[&withdrawal]).expect("it reads under its own name");
    let Read::Withdrawal(read) = read else {
        panic!("not a withdrawal: {read:?}");
    };
    assert_eq!(
        read.withdraws().to_string(),
        format!("sha256:{}", name.trim_end_matches(".md"))
    );
    assert_eq!(
        read.why().map(|why| why.as_str()),
        Some("The size is right now.")
    );
    assert!(
        said.contains(&format!(
            "a withdrawal is recorded: .logos/records/{withdrawal}"
        )),
        "{said}"
    );
}

#[test]
fn a_withdrawn_decision_is_in_no_answer_and_counted_apart_from_one_superseded() {
    let scratch = repository();
    let name = decide(&scratch, "Add one.", "src/header.rs:7", &["--rule", "One."]);
    let old = decide(&scratch, "Old.", "src/header.rs", &[]);
    decide(&scratch, "New.", "src/header.rs", &["--supersedes", &old]);
    scratch.commit_all();
    answer(&scratch, &["withdraw", &name]);

    assert_eq!(counts(&scratch, "src/header.rs"), (1, 1, 1));
    let node = served_node(&scratch, "src/header.rs");
    assert!(!node.to_string().contains("Add one."), "{node}");
    assert_eq!(node["decisions"]["unreadable"], json!(0), "{node}");
    let under = |name: &str| {
        node["code"]["children"]
            .as_array()
            .expect("children")
            .iter()
            .find(|part| part["name"] == json!(name))
            .map(|part| part["totals"]["decisions"].clone())
    };
    assert_eq!(under("read"), Some(json!(0)), "{node}");

    let listed = answer(&scratch, &["decisions", "src/header.rs"]);
    assert!(
        listed
            .contains("decisions on src/header.rs: 1 (1 superseded, hidden; 1 withdrawn, hidden)"),
        "{listed}"
    );
    assert!(!listed.contains("does not know"), "{listed}");
    let read = answer(&scratch, &["node", "src/header.rs"]);
    assert!(read.contains("1 withdrawn, not counted"), "{read}");

    let marks = served(&scratch, "marks", &json!({ "path": "src/header.rs" }));
    assert_eq!(marks["marks"], json!([]), "{marks}");
    assert_eq!(marks["file"]["decisions"], json!(1), "{marks}");
    let graph = served(&scratch, "graph", &json!({ "at": "src" }));
    let header = graph["parts"]
        .as_array()
        .expect("parts")
        .iter()
        .find(|part| part["name"] == json!("header.rs"))
        .expect("the file is there");
    assert_eq!(header["totals"]["decisions"], json!(1), "{graph}");
}

#[test]
fn history_shows_a_withdrawal_with_its_reason_and_no_longer_the_decision() {
    let scratch = repository();
    let name = decide(&scratch, "Add one.", "src/header.rs", &[]);
    let other = decide(&scratch, "Body stays.", "src/body.rs", &[]);
    scratch.commit_all();
    answer(&scratch, &["withdraw", &name, "--why", "No longer so."]);
    answer(&scratch, &["withdraw", &other]);

    let history = answer(&scratch, &["history", "src/header.rs"]);

    let lines: Vec<&str> = history
        .lines()
        .filter(|line| line.contains("Add one."))
        .collect();
    assert_eq!(lines.len(), 1, "{history}");
    assert!(lines[0].contains("withdrawal"), "{history}");
    assert!(lines[0].contains("No longer so."), "{history}");
    assert!(!history.contains("Body stays."), "{history}");
    let body = answer(&scratch, &["history", "src/body.rs"]);
    assert!(body.contains("no reason given"), "{body}");
}

#[test]
fn withdrawing_a_correction_says_the_decision_it_replaced_stands_again() {
    let scratch = repository();
    let old = decide(&scratch, "Old.", "src/header.rs", &[]);
    let kept = decide(&scratch, "New.", "src/header.rs", &["--supersedes", &old]);
    scratch.commit_all();

    let recorded = answer(&scratch, &["withdraw", &kept]);

    assert!(
        recorded.contains(&format!("stands again: {}: Old.", &old[..12])),
        "{recorded}"
    );
    assert_eq!(counts(&scratch, "src/header.rs"), (1, 0, 1));

    let fresh = decide(&scratch, "Newer.", "src/header.rs", &["--supersedes", &old]);
    assert_eq!(counts(&scratch, "src/header.rs"), (1, 1, 1));
    let deleted = served(&scratch, "withdraw", &json!({ "record": fresh }));
    assert_eq!(deleted["stands_again"], json!(old), "{deleted}");
    assert_eq!(counts(&scratch, "src/header.rs"), (1, 0, 1));
}

#[test]
fn withdrawing_a_correction_that_replaced_nothing_says_no_decision_stands_again() {
    let scratch = repository();
    let mine = decide(&scratch, "Mine.", "src/header.rs", &[]);
    scratch.commit_all();
    let theirs = decide(
        &scratch,
        "Theirs.",
        "src/header.rs",
        &["--supersedes", &mine],
    );
    commit_as(&scratch, "other@example.com");
    assert_eq!(
        counts(&scratch, "src/header.rs"),
        (2, 0, 0),
        "another author's correction hides nothing of the operator's"
    );

    let said = answer(&scratch, &["withdraw", &theirs]);
    assert!(!said.contains("stands again"), "{said}");
    assert_eq!(counts(&scratch, "src/header.rs"), (1, 0, 1));
}

#[test]
fn a_withdrawal_another_author_committed_hides_none_of_the_operators() {
    let scratch = repository();
    let mine = decide(&scratch, "Mine.", "src/header.rs", &[]);
    scratch.commit_all();
    answer(&scratch, &["withdraw", &mine]);
    commit_as(&scratch, "other@example.com");
    let theirs = the_new(
        &BTreeMap::from([(mine.clone(), Vec::new())]),
        &shared(&scratch),
    );

    assert_eq!(counts(&scratch, "src/header.rs"), (1, 0, 0));
    let shown = served_node(&scratch, "src/header.rs")["decisions"]["shown"][0].clone();
    assert_eq!(
        shown["withdrawn_by_someone_else"],
        json!([theirs]),
        "{shown}"
    );
    let listed = answer(&scratch, &["decisions", "src/header.rs"]);
    assert!(
        listed.contains(&format!(
            "{} says it withdraws this, but may be someone else's",
            &theirs[..12]
        )),
        "{listed}"
    );
    assert!(
        !answer(&scratch, &["history", "src/header.rs"]).contains("withdrawal"),
        "it withdrew nothing"
    );

    answer(&scratch, &["withdraw", &mine]);
    assert_eq!(
        counts(&scratch, "src/header.rs"),
        (0, 0, 1),
        "the operator still may"
    );
}

#[test]
fn another_authors_withdrawal_hides_no_private_decision_where_no_shared_one_is_kept() {
    let scratch = repository();
    let mine = decide(&scratch, "Mine alone.", "src/header.rs", &["--private"]);
    plant_withdrawal(&scratch, &mine);
    commit_as(&scratch, "other@example.com");

    assert_eq!(counts(&scratch, "src/header.rs"), (1, 0, 0));
}

/// A withdrawal of `name` put among the shared records, as a clone or a
/// merge brings one.
fn plant_withdrawal(scratch: &Scratch, name: &str) -> String {
    plant_withdrawal_at(scratch, name, 0)
}

/// The same made so many milliseconds into its second, so that several of
/// one decision are records of their own.
fn plant_withdrawal_at(scratch: &Scratch, name: &str, millis: u32) -> String {
    fs::create_dir_all(scratch.repo().join(".logos/records")).expect("made");
    plant(
        scratch,
        &format!(
            "+++\nlogos = 1\nkind = \"withdrawal\"\nat = 2026-12-31T20:00:00.{millis:03}Z\n\
             withdraws = \"sha256:{}\"\n\n[author]\nkind = \"person\"\n+++\n",
            name.trim_end_matches(".md")
        ),
    )
}

#[test]
fn another_authors_decision_is_withdrawn_by_the_operator_and_by_them() {
    let scratch = repository();
    let theirs = decide(&scratch, "Theirs.", "src/header.rs", &[]);
    let also = decide(&scratch, "Theirs too.", "src/header.rs", &[]);
    commit_as(&scratch, "other@example.com");
    plant_withdrawal(&scratch, &also);
    commit_as(&scratch, "other@example.com");
    assert_eq!(counts(&scratch, "src/header.rs"), (1, 0, 1), "by them");

    answer(&scratch, &["withdraw", &theirs]);

    assert_eq!(counts(&scratch, "src/header.rs"), (0, 0, 2));
}

#[test]
fn a_decision_replaced_stays_hidden_where_what_replaced_it_was_itself_replaced_and_withdrawn() {
    let scratch = repository();
    let first = decide(&scratch, "First.", "src/header.rs", &[]);
    let second = decide(
        &scratch,
        "Second.",
        "src/header.rs",
        &["--supersedes", &first],
    );
    let third = decide(
        &scratch,
        "Third.",
        "src/header.rs",
        &["--supersedes", &second],
    );
    scratch.commit_all();
    // One branch replaced the second and another withdrew it; merged, both
    // records are here.
    plant_withdrawal(&scratch, &second);

    let node = served_node(&scratch, "src/header.rs");
    assert_eq!(node["decisions"]["shown"][0]["record"], json!(third));
    assert_eq!(counts(&scratch, "src/header.rs"), (1, 1, 1));

    let said = answer(&scratch, &["withdraw", &third]);
    assert!(
        said.contains("stands again") && said.contains("First."),
        "{said}"
    );
    assert_eq!(counts(&scratch, "src/header.rs"), (1, 0, 2));
}

#[test]
fn a_decision_stays_replaced_however_many_replaced_the_withdrawn_one_after_it() {
    let scratch = repository();
    let first = decide(&scratch, "First.", "src/header.rs", &[]);
    let after =
        |what: &str, older: &str| decide(&scratch, what, "src/header.rs", &["--supersedes", older]);
    let second = after("Second.", &first);
    let third = after("Third.", &second);
    let fourth = after("Fourth.", &third);
    scratch.commit_all();
    plant_withdrawal(&scratch, &second);

    let node = served_node(&scratch, "src/header.rs");
    assert_eq!(node["decisions"]["shown"][0]["record"], json!(fourth));
    assert_eq!(
        counts(&scratch, "src/header.rs"),
        (1, 2, 1),
        "the fourth stands for the first as well"
    );
}

#[test]
fn no_number_of_another_authors_withdrawals_pushes_a_decision_out_of_an_answer() {
    let scratch = repository();
    let mine = decide(&scratch, "Mine.", "src/header.rs", &[]);
    scratch.commit_all();
    for millis in 0..200 {
        plant_withdrawal_at(&scratch, &mine, millis);
    }
    commit_as(&scratch, "other@example.com");

    let shown = served(
        &scratch,
        "node",
        &json!({ "part": "src/header.rs", "budget": 2_000 }),
    )["decisions"]["shown"][0]
        .clone();
    assert_eq!(shown["record"], json!(mine));
    let named = shown["withdrawn_by_someone_else"].as_array().map(Vec::len);
    assert_eq!((named, &shown["withdrawn_by_more"]), (Some(4), &json!(196)));
    let listed = answer(&scratch, &["decisions", "src/header.rs"]);
    assert!(listed.contains("and 196 more say the same"), "{listed}");
}

#[test]
fn digits_that_begin_two_records_names_are_refused_for_more_of_them() {
    let scratch = repository();
    let mine = decide(&scratch, "Mine.", "src/header.rs", &[]);
    let other = format!("{}{}.md", &mine[..4], "0".repeat(60));
    fs::write(scratch.repo().join(".logos/records").join(other), b"x").expect("written");

    let why = refused(&scratch, &["withdraw", &mine[..4]]);
    assert!(
        why.contains("begins the names of 2 records: give more of its digits"),
        "{why}"
    );
    answer(&scratch, &["withdraw", &mine[..12]]);
}

#[test]
fn a_staged_decision_gets_a_withdrawal_since_the_next_commit_would_bring_it_back() {
    let scratch = repository();
    let name = decide(&scratch, "Add one.", "src/header.rs", &[]);
    scratch.git(&["add", ".logos"]);

    let said = answer(&scratch, &["withdraw", &name]);

    assert!(said.contains("staged"), "{said}");
    assert_eq!(shared(&scratch).len(), 2);
    assert_eq!(counts(&scratch, "src/header.rs"), (0, 0, 1));
}

#[test]
fn a_record_is_named_by_the_digits_a_listing_shows_and_by_every_longer_form() {
    let scratch = repository();
    let name = decide(&scratch, "Add one.", "src/header.rs", &[]);
    scratch.commit_all();
    let hex = name.trim_end_matches(".md").to_owned();
    for written in [&hex[..12], &hex, &format!("sha256:{hex}"), &name] {
        let said = answer(&scratch, &["withdraw", written]);
        assert!(said.contains("Add one."), "{said}");
        let withdrawal = the_new(
            &BTreeMap::from([(name.clone(), Vec::new())]),
            &shared(&scratch),
        );
        fs::remove_file(scratch.repo().join(".logos/records").join(withdrawal)).expect("undone");
    }
}

#[test]
fn a_record_not_there_withdrawn_already_replaced_or_no_decision_is_refused() {
    let scratch = repository();
    let name = decide(&scratch, "Add one.", "src/header.rs", &[]);
    let old = decide(&scratch, "Old.", "src/header.rs", &[]);
    let new = decide(&scratch, "New.", "src/header.rs", &["--supersedes", &old]);
    scratch.commit_all();
    let before = shared(&scratch);
    answer(&scratch, &["withdraw", &name]);
    let withdrawal = the_new(&before, &shared(&scratch));

    let absent = "0".repeat(64);
    assert!(refused(&scratch, &["withdraw", &absent]).contains("no record"));
    assert!(refused(&scratch, &["withdraw", "not-hex"]).contains("no record"));
    assert!(refused(&scratch, &["withdraw", "a"]).contains("no record"));
    assert!(refused(&scratch, &["withdraw", &name]).contains("already withdrawn"));
    let replaced = refused(&scratch, &["withdraw", &old]);
    assert!(
        replaced.contains("superseded") && replaced.contains(&new[..12]),
        "{replaced}"
    );
    assert!(refused(&scratch, &["withdraw", &withdrawal]).contains("is a withdrawal"));
    let too_long = "x".repeat(8 * 1024 + 1);
    refused(&scratch, &["withdraw", &new, "--why", &too_long]);

    let reply = served_reply(&scratch, "withdraw", &json!({ "record": absent }));
    assert!(reply["error"]["message"].is_string(), "{reply}");
}

#[test]
fn a_record_that_is_a_link_is_refused_and_what_it_leads_to_left_as_it_is() {
    let scratch = repository();
    let name = decide(&scratch, "Add one.", "src/header.rs", &[]);
    let at = scratch.repo().join(".logos/records").join(&name);
    let elsewhere = scratch.cache("elsewhere.md");
    fs::rename(&at, &elsewhere).expect("moved");
    symlink(&elsewhere, &at).expect("linked");

    let said = refused(&scratch, &["withdraw", &name]);

    assert!(said.contains("link"), "{said}");
    assert!(elsewhere.exists());
    assert!(at.symlink_metadata().is_ok());
}

#[test]
fn two_branches_that_each_withdraw_a_decision_merge_with_no_conflict() {
    let scratch = repository();
    let name = decide(&scratch, "Add one.", "src/header.rs", &[]);
    scratch.commit_all();
    scratch.git(&["checkout", "-q", "-b", "other"]);
    answer(&scratch, &["withdraw", &name, "--why", "On the branch."]);
    scratch.commit_all();
    scratch.git(&["checkout", "-q", "-"]);
    answer(&scratch, &["withdraw", &name, "--why", "On main."]);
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
    assert_eq!(counts(&scratch, "src/header.rs"), (0, 0, 1));
}

#[test]
fn serve_withdraws_a_decision_and_says_what_was_done() {
    let scratch = repository();
    let name = decide(&scratch, "Add one.", "src/header.rs", &[]);
    let kept = decide(&scratch, "Keep it.", "src/header.rs", &[]);

    let deleted: Value = served(&scratch, "withdraw", &json!({ "record": name }));
    assert_eq!(
        deleted,
        json!({
            "record": name,
            "done": [{
                "how": "deleted",
                "place": "shared",
                "path": format!(".logos/records/{name}"),
                "said": "in no commit, so its file is deleted"
            }]
        })
    );

    scratch.commit_all();
    let before = shared(&scratch);
    let recorded = served(
        &scratch,
        "withdraw",
        &json!({ "record": kept, "why": "Not so.", "by": { "kind": "person" } }),
    );
    let withdrawal = the_new(&before, &shared(&scratch));
    assert_eq!(recorded["done"][0]["how"], json!("recorded"), "{recorded}");
    assert_eq!(
        recorded["done"][0]["path"],
        json!(format!(".logos/records/{withdrawal}")),
        "{recorded}"
    );
}

#[test]
fn no_tool_an_agent_is_given_withdraws_a_decision() {
    let scratch = repository();
    let name = decide(&scratch, "Add one.", "src/header.rs", &[]);
    let reply = reply_of(
        &scratch,
        "mcp",
        "tools/call",
        &json!({ "name": "withdraw", "arguments": { "record": name } }),
    );
    assert!(reply["error"]["message"].is_string(), "{reply}");
    assert_eq!(shared(&scratch).len(), 1);
}
