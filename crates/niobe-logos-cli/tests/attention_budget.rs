// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! How long attention takes to read Niobe's store: all of it, as the first
//! question after Logos is installed reads it, and again after one more
//! turn, as every later question does.
//!
//! The store is laid out to the shape of a real one a year of work on
//! Niobe left: 113 sessions and 374,000 events, every kind of event as
//! many as that store held and each as long on average, from the
//! `tool_call_end`s of nearly five kilobytes that make up most of its bytes
//! to the `assistant_delta`s of fifty. Only the kinds attention reads,
//! prompts, usage, tool calls and file changes, are read into turns, but
//! every event is looked at to find them.
//!
//! Timed only in an optimised build: `cargo test --release -p
//! niobe-logos-cli --test attention_budget`. `cargo xtask ci` runs it
//! unless `LOGOS_UNTIMED` is set, as CI sets it.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::path::Path;
use std::time::{Duration, Instant};

use common::{Scratch, index_into, listed};
use niobe_logos_cli::attention::{self, Environment};
use niobe_logos_index::Index;
use rusqlite::{Connection, params};

/// The most reading the whole store may take: two and a half times the
/// 734 ms measured on an Apple M2 Pro at a load of 20.
const WHOLE_WITHIN: Duration = Duration::from_secs(2);

/// The most reading one more turn may take: the 3 ms measured on the same
/// machine is less than a scheduler's slice on a loaded one, so it is given
/// two of them.
const ONE_MORE_WITHIN: Duration = Duration::from_millis(20);

/// The sessions the store holds.
const SESSIONS: usize = 113;

/// Each kind of event the store holds: how many, and how long each is on
/// average in bytes, as the store the shape is taken from held them.
const KINDS: &[(&str, usize, usize)] = &[
    ("user_message", 347, 201),
    ("usage", 30_643, 188),
    ("tool_call_start", 66_918, 1_091),
    ("file_change", 1_779, 3_346),
    ("tool_call_end", 66_915, 4_858),
    ("assistant_delta", 121_954, 50),
    ("agent_progress", 26_674, 160),
    ("context", 20_734, 76),
    ("assistant_message", 10_242, 319),
    ("test_run", 6_480, 94),
    ("permission_request", 3_894, 2_782),
    ("permission_response", 3_893, 98),
    ("mcp_servers", 1_449, 9_882),
    ("notice", 12_078, 100),
];

/// An event of `kind`, padded to about `long` bytes, the `n`th laid out.
fn event(kind: &str, long: usize, n: usize) -> String {
    let body = match kind {
        "user_message" => format!(r#""text":"prompt {n}""#),
        "usage" => r#""model":"claude-opus-5-5","input":12,"output":340,"cache_write":900,"cache_read":40000"#.to_owned(),
        "tool_call_start" => format!(
            r#""name":"Read","input":"{{\"file_path\":\"crates/c{}/src/lib.rs\"}}""#,
            n % 12
        ),
        "file_change" => format!(
            r#""scope":"project","path":"crates/c{}/src/lib.rs","added":6,"removed":2"#,
            n % 12
        ),
        _ => String::new(),
    };
    let head = format!(r#"{{"type":"{kind}","#);
    let pad = long.saturating_sub(head.len() + body.len() + 12);
    format!(
        r#"{head}{body}{}"pad":"{}"}}"#,
        if body.is_empty() { "" } else { "," },
        "x".repeat(pad)
    )
}

/// Every event the store holds, by kind and average length, in an order
/// mixed by a fixed seed so each session holds every kind.
fn mixed() -> Vec<(usize, &'static str, usize)> {
    let mut all: Vec<(usize, &'static str, usize)> = KINDS
        .iter()
        .flat_map(|&(kind, many, long)| (0..many).map(move |n| (n, kind, long)))
        .collect();
    let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
    for at in (1..all.len()).rev() {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let other = usize::try_from(seed >> 33).expect("fits") % (at + 1);
        all.swap(at, other);
    }
    all
}

/// Niobe's store, laid out in the repository at `root` to the shape above,
/// with the indexes Niobe's schema keeps on it.
fn lay_out_store(root: &Path) -> usize {
    let connection = Connection::open(root.join(".niobe/sessions.db")).expect("the store opens");
    connection
        .execute_batch(
            "CREATE TABLE sessions (id INTEGER PRIMARY KEY AUTOINCREMENT, started_at INTEGER NOT NULL);
             CREATE TABLE events (session_id INTEGER NOT NULL REFERENCES sessions (id),
                 seq INTEGER NOT NULL, at INTEGER NOT NULL, event TEXT NOT NULL,
                 PRIMARY KEY (session_id, seq)) WITHOUT ROWID;
             CREATE INDEX events_usage_windows ON events (at)
             WHERE CASE WHEN json_valid(event) THEN json_extract(event, '$.type') END = 'usage_windows';
             CREATE INDEX events_session_meta ON events (session_id)
             WHERE CASE WHEN json_valid(event) THEN json_extract(event, '$.type') END = 'session_meta';
             BEGIN;",
        )
        .expect("the schema is laid out");
    let all = mixed();
    let each = all.len().div_ceil(SESSIONS);
    {
        let mut session = connection
            .prepare("INSERT INTO sessions (id, started_at) VALUES (?1, ?2)")
            .expect("prepared");
        let mut insert = connection
            .prepare("INSERT INTO events VALUES (?1, ?2, ?3, ?4)")
            .expect("prepared");
        for (id, events) in all.chunks(each).enumerate() {
            let id = i64::try_from(id + 1).expect("fits");
            session.execute(params![id, id]).expect("a session");
            insert
                .execute(params![id, 0, 0, event("user_message", 201, 0)])
                .expect("an event");
            for (seq, &(n, kind, long)) in events.iter().enumerate() {
                let seq = i64::try_from(seq + 1).expect("fits");
                insert
                    .execute(params![id, seq, seq, event(kind, long, n)])
                    .expect("an event");
            }
        }
    }
    connection.execute_batch("COMMIT;").expect("committed");
    all.len()
}

/// A small repository holding a store laid out to the shape above.
fn with_store(scratch: &Scratch) -> usize {
    scratch.git(&["init", "-q"]);
    for n in 0..12 {
        scratch.write(
            &format!("crates/c{n}/src/lib.rs"),
            format!("pub fn f{n}() {{}}\n").as_bytes(),
        );
    }
    scratch.commit_all();
    scratch.age();
    scratch.write(".niobe/.gitignore", b"*\n");
    lay_out_store(&scratch.repo())
}

/// Reads what the store holds since it was last read into `cache`, and how
/// many turns that spent tokens it read and how long it took.
fn brought(scratch: &Scratch, cache: &Path) -> (usize, Duration) {
    let root = scratch.repo();
    let asked = listed(&root);
    let mut index = Index::open(cache).expect("the index opens");
    let environment = Environment {
        config: Some(scratch.cache("claude").into()),
        home: None,
    };
    let started = Instant::now();
    let brought = attention::bring_up_to_date(&root, &asked.paths, &mut index, &environment)
        .expect("the store is read");
    let took = started.elapsed();
    assert_eq!(brought.unread, None);
    (brought.turns, took)
}

#[allow(
    clippy::print_stderr,
    reason = "the figure a timed test measured is worth reading beside its verdict"
)]
fn report(what: &str, took: Duration) {
    eprintln!("Niobe's store, {SESSIONS} sessions of a year's shape: {what}: {took:?}");
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timed only in an optimised build")]
fn the_whole_store_is_read_within_two_seconds_and_one_more_turn_within_twenty_milliseconds() {
    let scratch = Scratch::new();
    let events = with_store(&scratch);
    let root = scratch.repo();

    let whole = (0..3)
        .map(|n| {
            let cache = scratch.cache(&format!("whole{n}"));
            index_into(&cache, &root, &listed(&root));
            let (turns, took) = brought(&scratch, &cache);
            assert!(turns > 0, "the store's turns are read");
            took
        })
        .min()
        .expect("three runs");

    let cache = scratch.cache("warm");
    index_into(&cache, &root, &listed(&root));
    brought(&scratch, &cache);
    let connection = Connection::open(root.join(".niobe/sessions.db")).expect("the store opens");
    let last = i64::try_from(SESSIONS).expect("fits");
    let mut seq = 1_000_000_i64;
    let mut times: Vec<Duration> = (0..11)
        .map(|round| {
            for (kind, long) in [("user_message", 201), ("usage", 188)] {
                seq += 1;
                connection
                    .execute(
                        "INSERT INTO events VALUES (?1, ?2, ?3, ?4)",
                        params![last, seq, seq, event(kind, long, round)],
                    )
                    .expect("an event");
            }
            brought(&scratch, &cache).1
        })
        .collect();
    times.sort();
    let one_more = times[times.len() / 2];

    report(&format!("all {events} events, the fastest of 3"), whole);
    report("after one more turn, the median of 11", one_more);
    assert!(whole < WHOLE_WITHIN, "{whole:?}");
    assert!(one_more < ONE_MORE_WITHIN, "{one_more:?}");
}
