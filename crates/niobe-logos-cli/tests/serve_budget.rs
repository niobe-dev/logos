// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! How long `logos serve` takes to answer on a warm index, from the request
//! written to the answer read, in a copy of this repository's Rust files
//! indexed beforehand: a part read through its four facets (`node`) and a
//! level of the graph laid out (`drawn`), as Niobe's Logos view asks them,
//! for the root and for a part under it, each asked again of a server that
//! kept what it read for the answer before; and a decision recorded
//! (`decide`), its record on disk when the answer comes.
//!
//! Timed only in an optimised build: `cargo test --release -p
//! niobe-logos-cli --test serve_budget`. `cargo xtask ci` runs it unless
//! `LOGOS_UNTIMED` is set, as CI sets it.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Output, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use common::{Scratch, copied};
use serde_json::{Value, json};

/// The most tokens each answer may take: what Niobe's Logos view asks for.
const BUDGET: u32 = 20_000;

/// The most a `node` or `drawn` answer may take: two and a half times the
/// slowest median measured on an Apple M2 Pro under a load of 13 to 18,
/// 81 ms for `crates/niobe-logos-cli`'s level laid out.
const ANSWER_WITHIN: Duration = Duration::from_millis(200);

/// The most a `decide` answer may take, its record on disk: two and a half
/// times the 103 ms measured on the same machine at a load of 33.
const DECIDE_WITHIN: Duration = Duration::from_millis(250);

/// The part under the root each request is also made of.
const UNDER: &str = "crates/niobe-logos-cli";

/// Held while a test times, so the tests of this binary take turns rather
/// than share the cores they are timed on.
static TURN: Mutex<()> = Mutex::new(());

/// `logos` with `args`, run in the scratch repository on its own caches,
/// reading no transcripts but the scratch's own.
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

fn succeeded(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// A running `logos serve`, asked one request at a time.
struct Server {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    next: u64,
}

impl Server {
    fn start(scratch: &Scratch) -> Self {
        let mut child = logos(scratch, &["serve"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("the server starts");
        let input = child.stdin.take().expect("its input is piped");
        let output = BufReader::new(child.stdout.take().expect("its output is piped"));
        Self {
            child,
            input,
            output,
            next: 1,
        }
    }

    /// The answer to `method` with `params`, and how long it took from the
    /// request written to the answer read.
    fn ask(&mut self, method: &str, params: &Value) -> (Value, Duration) {
        let request =
            json!({ "jsonrpc": "2.0", "id": self.next, "method": method, "params": params });
        self.next += 1;
        let started = Instant::now();
        writeln!(self.input, "{request}").expect("the request is written");
        let mut line = String::new();
        self.output.read_line(&mut line).expect("an answer is read");
        let took = started.elapsed();
        let reply: Value = serde_json::from_str(&line).expect("an answer is JSON");
        assert!(reply.get("error").is_none(), "{method} {params}: {reply}");
        (reply["result"].clone(), took)
    }

    /// The median of eleven answers to `method` with `params`, after one
    /// that warms what the first answer reads for the first time.
    fn median(&mut self, method: &str, params: &Value) -> Duration {
        self.ask(method, params);
        let mut times: Vec<Duration> = (0..11).map(|_| self.ask(method, params).1).collect();
        times.sort();
        times[times.len() / 2]
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A copy of this repository's Rust files, committed and indexed.
fn warm() -> Scratch {
    let scratch = Scratch::new();
    copied(
        &scratch,
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
    );
    succeeded(
        &logos(&scratch, &["index"])
            .output()
            .expect("logos index runs"),
    );
    scratch
}

#[allow(
    clippy::print_stderr,
    reason = "the figure a timed test measured is worth reading beside its verdict"
)]
fn report(what: &str, took: Duration) {
    eprintln!("this repository's Rust files, from logos serve: {what}: {took:?}");
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_part_read_and_a_level_laid_out_are_answered_from_a_warm_index_within_a_fifth_of_a_second() {
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = warm();
    let mut server = Server::start(&scratch);
    let root_node = server.median("node", &json!({ "budget": BUDGET }));
    let part_node = server.median("node", &json!({ "part": UNDER, "budget": BUDGET }));
    let root_level = server.median("drawn", &json!({ "budget": BUDGET }));
    let structure = server.median("structure", &json!({ "budget": BUDGET }));
    let part_level = server.median("drawn", &json!({ "at": UNDER, "budget": BUDGET }));

    report("node of the root, the median of 11", root_node);
    report(&format!("node of {UNDER}, the median of 11"), part_node);
    report("the root's level laid out, the median of 11", root_level);
    report(
        "what the repository is made of laid out, the median of 11",
        structure,
    );
    report(
        &format!("{UNDER}'s level laid out, the median of 11"),
        part_level,
    );
    for took in [root_node, part_node, root_level, part_level, structure] {
        assert!(took < ANSWER_WITHIN, "{took:?}");
    }
}

/// The records kept in the repository.
fn records(scratch: &Scratch) -> usize {
    fs::read_dir(scratch.repo().join(".logos/records")).map_or(0, Iterator::count)
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn a_decision_is_recorded_on_disk_from_a_warm_index_within_a_quarter_of_a_second() {
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let scratch = warm();
    let mut server = Server::start(&scratch);
    let mut round = 0;
    let mut decide = || {
        round += 1;
        let before = records(&scratch);
        let asked = json!({
            "what": format!("Decision {round}: a card lists a part's uses before its links."),
            "why": "Uses are what a reader asks first.",
            "about": "crates/niobe-logos-cli/src/reading.rs",
        });
        let (_, took) = server.ask("decide", &asked);
        assert_eq!(records(&scratch), before + 1, "the record is on disk");
        took
    };
    decide();
    let mut times: Vec<Duration> = (0..11).map(|_| decide()).collect();
    times.sort();
    let took = times[times.len() / 2];

    report("a decision recorded, the median of 11", took);
    assert!(took < DECIDE_WITHIN, "{took:?}");
}
