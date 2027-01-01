// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! How long a text takes to find over ten thousand decisions, in a copy of
//! this repository's Rust files indexed beforehand: one every decision
//! holds, one a single decision holds in its reason and one none does, asked
//! of `logos serve` from the request written to the answer read, and of
//! `logos find` from the process's start to its end.
//!
//! Timed only in an optimised build: `cargo test --release -p
//! niobe-logos-cli --test find_budget`. `cargo xtask ci` runs it unless
//! `LOGOS_UNTIMED` is set, as CI sets it.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use common::deciding::{answer, plant, shared};
use common::{Scratch, copied};
use serde_json::{Value, json};

/// The most an answer may take: about twice the slowest median measured on
/// an Apple M2 Pro under a load of 15 to 28, 1.6 s. Most of it is opening and
/// reading ten thousand files, which a plain loop over them took 0.6 s to do
/// on the same machine, so a search that went over the records once for each
/// of them would pass it many times over.
const BUDGET: Duration = Duration::from_secs(3);

/// How many decisions are recorded, on a hundred files.
const DECISIONS: usize = 10_000;

fn logos(scratch: &Scratch, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_logos"));
    command
        .args(args)
        .current_dir(scratch.repo())
        .env("LOGOS_CACHE_DIR", scratch.cache("cache"))
        .env("LOGOS_DATA_DIR", scratch.cache("data"))
        .env("CLAUDE_CONFIG_DIR", scratch.cache("claude"))
        .env_remove("LOGOS_SESSION_FILE");
    command
}

/// Records one decision on each of a hundred files and copies it until
/// there are [`DECISIONS`], each with words of its own and a reason a
/// paragraph long, one of them naming a slab.
fn decided(scratch: &Scratch, files: &[String]) {
    let why = "Measured on the largest repository kept here, \
               twice, with a cold cache and with a warm one. "
        .repeat(6);
    std::fs::create_dir_all(scratch.repo().join("src")).expect("made");
    for file in files.iter().take(100) {
        let what = "Number 0 is kept in an arena.";
        answer(scratch, &["decide", what, "--why", &why, "--about", file]);
    }
    for (copy, text) in shared(scratch).into_values().enumerate() {
        let text = String::from_utf8(text).expect("a record is text");
        for at in 1..DECISIONS / 100 {
            let text = text.replace("Number 0 ", &format!("Number {at} "));
            let text = match (copy, at) {
                (0, 1) => text.replacen("a warm one", "a slab", 1),
                _ => text,
            };
            plant(scratch, &text);
        }
    }
    assert_eq!(shared(scratch).len(), DECISIONS);
}

fn median(mut times: Vec<Duration>) -> Duration {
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

fn check(found: &Value, text: &str, total: usize) {
    assert_eq!(found["decisions"]["total"], total, "{text}");
    assert_eq!(found["decisions"]["unreadable"], 0);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_text_is_found_over_ten_thousand_decisions_within_its_budget() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = copied(&scratch, &source);
    decided(&scratch, &files);
    scratch.commit_all();

    let asked = [("arena", DECISIONS), ("a slab", 1), ("no such words", 0)];
    let mut took = Vec::new();

    let mut server = logos(&scratch, &["serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the server starts");
    let mut input = server.stdin.take().expect("its input is piped");
    let mut output = BufReader::new(server.stdout.take().expect("its output is piped"));
    for (text, total) in asked {
        let request =
            json!({ "jsonrpc": "2.0", "id": 1, "method": "find", "params": { "text": text } });
        let times: Vec<Duration> = (0..6)
            .map(|_| {
                let started = Instant::now();
                writeln!(input, "{request}").expect("the request is written");
                let mut line = String::new();
                output.read_line(&mut line).expect("an answer is read");
                let took = started.elapsed();
                let reply: Value = serde_json::from_str(&line).expect("an answer is JSON");
                check(&reply["result"], text, total);
                took
            })
            .collect();
        report(&format!("served, `{text}`, the first"), times[0]);
        took.push((format!("served, `{text}`"), median(times[1..].to_vec())));
    }
    drop(input);
    server.wait().expect("the server ends with its input");

    for (text, total) in asked {
        let times = (0..5)
            .map(|_| {
                let started = Instant::now();
                let output = logos(&scratch, &["find", text, "--json"])
                    .output()
                    .expect("logos runs");
                let took = started.elapsed();
                assert!(output.status.success(), "{output:?}");
                let found = serde_json::from_slice(&output.stdout).expect("JSON");
                check(&found, text, total);
                took
            })
            .collect();
        took.push((format!("`logos find {text}`"), median(times)));
    }

    for (what, took) in &took {
        report(what, *took);
    }
    for (what, took) in took {
        assert!(took < BUDGET, "{what}: {took:?}");
    }
}
