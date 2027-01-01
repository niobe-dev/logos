// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! How long an agent's call waits on `logos hook pre-tool-use`, from the
//! process's start to its end, in a copy of this repository's Rust files
//! with two thousand decisions recorded: for a file with decisions, for one
//! changed since they were prepared, for a shell command naming one and one
//! naming sixteen that all changed, for a file in a folder with none, and
//! once a clone has brought more decisions than are prepared.
//!
//! Preparing them is measured beside it and reported, not held to a
//! budget: the CLI runs that behind the agent's work, and no call waits on
//! it.
//!
//! Timed only in an optimised build: `cargo test --release -p
//! niobe-logos-cli --test hook_budget`. `cargo xtask ci` runs it unless
//! `LOGOS_UNTIMED` is set, as CI sets it.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use common::deciding::{answer, commit_as, plant, shared};
use common::{Scratch, copied};
use serde_json::{Value, json};

/// The most a call waits.
const BUDGET: Duration = Duration::from_millis(30);

/// How many decisions are recorded, on a hundred files.
const DECISIONS: usize = 2_000;

fn hook(scratch: &Scratch, event: &str, more: Value) -> (String, Duration) {
    let mut input = json!({ "session_id": "s", "cwd": scratch.repo() });
    for (key, value) in more.as_object().expect("an object") {
        input[key] = value.clone();
    }
    let input = input.to_string();
    let started = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_logos"))
        .args(["hook", event])
        .current_dir(scratch.repo())
        .env("LOGOS_CACHE_DIR", scratch.cache("cache"))
        .env("CLAUDE_CONFIG_DIR", scratch.cache("claude"))
        .env("LOGOS_DATA_DIR", scratch.cache("data"))
        .env_remove("CLAUDE_PROJECT_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("logos starts");
    child
        .stdin
        .take()
        .expect("its input is piped")
        .write_all(input.as_bytes())
        .expect("the event is handed over");
    let output = child.wait_with_output().expect("logos ends");
    let took = started.elapsed();
    assert!(output.status.success());
    (String::from_utf8(output.stdout).expect("UTF-8"), took)
}

/// The median of 31 calls, each of a session of its own so that each is
/// told what it opens for the first time, and each answer holding `says`;
/// nothing said where that is empty.
fn median(scratch: &Scratch, call: &Value, says: &str) -> Duration {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let mut times: Vec<Duration> = (0..31)
        .map(|_| {
            let mut call = call.clone();
            let session = NEXT.fetch_add(1, Ordering::Relaxed);
            call["session_id"] = json!(format!("s-{session}"));
            let (said, took) = hook(scratch, "pre-tool-use", call);
            match says {
                "" => assert_eq!(said, ""),
                says => assert!(said.contains(says), "no {says}: {said}"),
            }
            took
        })
        .collect();
    times.sort();
    times[times.len() / 2]
}

#[allow(
    clippy::print_stderr,
    reason = "the figure a timed test measured is worth reading beside its verdict"
)]
fn report(what: &str, took: Duration) {
    eprintln!("{DECISIONS} decisions: {what}: {took:?}");
}

/// Records one decision on each of a hundred files and copies it until
/// there are [`DECISIONS`], each with words of its own.
fn decided(scratch: &Scratch, files: &[String]) {
    for file in files.iter().take(100) {
        answer_in(scratch, &["decide", "Number 0.", "--about", file]);
    }
    for text in shared(scratch).into_values() {
        let text = String::from_utf8(text).expect("a record is text");
        for at in 1..DECISIONS / 100 {
            plant(
                scratch,
                &text.replace("Number 0.", &format!("Number {at}.")),
            );
        }
    }
    assert_eq!(shared(scratch).len(), DECISIONS);
}

const AS_DECIDED: &str = r#"\"code\":\"as_decided\""#;
const CHANGED_SINCE: &str = r#"\"code\":\"changed_since\""#;

/// Gives the file at `path` one more function, so that it is not the one
/// decisions were prepared from.
fn added_to(path: &Path) {
    let mut text = std::fs::read(path).expect("it reads");
    text.extend_from_slice(b"\npub fn added_since() {}\n");
    std::fs::write(path, text).expect("it is changed");
}

/// Commits `count` decisions about the whole repository as someone else, so
/// that every call in it meets them all.
fn brought(scratch: &Scratch, count: usize) {
    let text = shared(scratch).into_values().next().expect("a record");
    let text = String::from_utf8(text).expect("a record is text");
    let (head, about) = text.split_once("[about]").expect("what it is about");
    let (_, author) = about.split_once("[author]").expect("who wrote it");
    let (_, number) = head.split_once("Number ").expect("what it decided");
    let (number, _) = number.split_once('.').expect("its end");
    let number = format!("Number {number}.");
    for at in 0..count {
        let head = head.replace(&number, &format!("Theirs {at}."));
        plant(
            scratch,
            &format!("{head}[about]\nanchored = \"root\"\n\n[author]{author}"),
        );
    }
    commit_as(scratch, "other@example.com");
}

fn answer_in(scratch: &Scratch, args: &[&str]) {
    std::fs::create_dir_all(scratch.repo().join("src")).expect("made");
    answer(scratch, args);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_call_waits_under_thirty_milliseconds_on_what_it_is_told() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = copied(&scratch, &source);
    decided(&scratch, &files);
    scratch.commit_all();
    let (_, prepared) = hook(&scratch, "session-start", json!({ "source": "startup" }));
    report("prepared", prepared);

    let largest = files
        .iter()
        .take(100)
        .filter(|file| {
            std::fs::metadata(scratch.repo().join(file)).is_ok_and(|found| found.len() < 31 * 1024)
        })
        .max_by_key(|file| {
            std::fs::metadata(scratch.repo().join(file)).map_or(0, |found| found.len())
        })
        .expect("a file");
    let at = scratch.repo().join(largest);
    let read = json!({ "tool_name": "Read", "tool_input": { "file_path": at } });
    let shell = json!({
        "tool_name": "Bash",
        "tool_input": { "command": format!("sed -n '1,80p' {largest} | grep -n fn") }
    });
    let none = json!({
        "tool_name": "Read", "tool_input": { "file_path": scratch.repo().join("src/new.rs") }
    });
    let mut took = vec![
        ("a file with decisions", median(&scratch, &read, AS_DECIDED)),
        (
            "a shell command naming it",
            median(&scratch, &shell, AS_DECIDED),
        ),
        ("a file with none", median(&scratch, &none, "")),
    ];
    added_to(&at);
    took.push((
        "the largest of those compared, changed since",
        median(&scratch, &read, CHANGED_SINCE),
    ));
    let sixteen: Vec<&str> = files.iter().take(16).map(String::as_str).collect();
    for file in &sixteen {
        added_to(&scratch.repo().join(file));
    }
    let every = json!({
        "tool_name": "Bash",
        "tool_input": { "command": format!("wc -l {}", sixteen.join(" ")) }
    });
    took.push((
        "a shell command naming sixteen, all changed since",
        median(&scratch, &every, CHANGED_SINCE),
    ));

    brought(&scratch, 2_500);
    let (_, prepared) = hook(&scratch, "user-prompt-submit", json!({}));
    report("prepared with 2,500 more a clone brought", prepared);
    took.push((
        "a file with decisions, 2,500 more brought",
        median(&scratch, &read, "500 more that others recorded"),
    ));

    for (what, took) in &took {
        report(what, *took);
    }
    for (what, took) in took {
        assert!(took < BUDGET, "{what}: {took:?}");
    }
}
