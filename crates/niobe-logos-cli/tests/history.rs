// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The type of work and the lines each commit changed, read from git onto
//! the parts of a repository this test builds commit by commit, against
//! the counts `tests/fixtures/history/README.md` writes out by hand: a file
//! renamed, a function moved to another file, a commit typed by an emoji
//! and one not typed at all, and a decision whose code changed after it.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Output, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use common::Scratch;
use serde_json::{Value, json};

const LIB: &str = "\
//! Small conversions between units.

pub mod time;

/// Bytes in a kibibyte.
pub fn kibibytes(bytes: u64) -> u64 {
    bytes / 1024
}
";

const TIME: &str = "\
//! Time.

/// Whole minutes in `seconds`.
pub fn minutes(seconds: u64) -> u64 {
    seconds / 60
}

/// Whole hours in `seconds`.
pub fn hours(seconds: u64) -> u64 {
    seconds / 3600
}
";

/// What the README calls each commit, in the order they are made.
const SUBJECTS: [&str; 7] = [
    "feat: add the units",
    "fix(time): divide minutes as Euclid does",
    "🐛 divide hours as Euclid does",
    "refactor: name the module clock",
    "Move hours beside kibibytes",
    "docs: record how minutes divide",
    "perf: divide minutes by a constant",
];

fn logos(scratch: &Scratch, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_logos"));
    command
        .args(args)
        .current_dir(scratch.repo())
        .env("LOGOS_CACHE_DIR", scratch.cache("cache"))
        .env("CLAUDE_CONFIG_DIR", scratch.cache("claude"))
        .env("LOGOS_DATA_DIR", scratch.cache("data"));
    command
}

fn answer(scratch: &Scratch, args: &[&str]) -> String {
    let output: Output = logos(scratch, args).output().expect("logos runs");
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(
        output.status.success(),
        "logos {args:?} succeeds: {text}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    text
}

/// Everything staged committed as `subject`, made at `at` seconds.
fn commit(scratch: &Scratch, subject: &str, at: u64) {
    scratch.git(&["add", "-A"]);
    let date = format!("@{at} +0000");
    scratch.git(&[
        "-c",
        "user.name=A",
        "-c",
        "user.email=a@example.com",
        "commit",
        "-qm",
        subject,
        "--date",
        &date,
    ]);
}

/// The second of 1 January 2026, 10:00 UTC, the first commit's.
const FIRST: u64 = 1_767_261_600;

/// The repository the README counts, built commit by commit; the last
/// commit is made an hour after this moment, after the decision.
fn built() -> Scratch {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.write("Cargo.toml", b"[package]\nname = \"units\"\n");
    scratch.write("src/lib.rs", LIB.as_bytes());
    scratch.write("src/time.rs", TIME.as_bytes());
    commit(&scratch, SUBJECTS[0], FIRST);

    scratch.write(
        "src/time.rs",
        TIME.replace("seconds / 60", "seconds.div_euclid(60)")
            .as_bytes(),
    );
    commit(&scratch, SUBJECTS[1], FIRST + 86_400);

    let euclid = TIME
        .replace("seconds / 60", "seconds.div_euclid(60)")
        .replace("seconds / 3600", "seconds.div_euclid(3600)");
    scratch.write("src/time.rs", euclid.as_bytes());
    commit(&scratch, SUBJECTS[2], FIRST + 2 * 86_400);

    scratch.git(&["mv", "src/time.rs", "src/clock.rs"]);
    scratch.write(
        "src/lib.rs",
        LIB.replace("mod time", "mod clock").as_bytes(),
    );
    commit(&scratch, SUBJECTS[3], FIRST + 3 * 86_400);

    let hours = "\n/// Whole hours in `seconds`.\npub fn hours(seconds: u64) -> u64 {\n    seconds.div_euclid(3600)\n}\n";
    let clock = euclid.replace(hours, "");
    assert_ne!(clock, euclid, "the function is taken out");
    scratch.write("src/clock.rs", clock.as_bytes());
    let lib = format!("{}{hours}", LIB.replace("mod time", "mod clock"));
    scratch.write("src/lib.rs", lib.as_bytes());
    commit(&scratch, SUBJECTS[4], FIRST + 4 * 86_400);

    answer(
        &scratch,
        &[
            "decide",
            "Minutes divide as Euclid does.",
            "--about",
            "src/clock.rs:4",
        ],
    );
    commit(&scratch, SUBJECTS[5], FIRST + 5 * 86_400);

    scratch.write(
        "src/clock.rs",
        clock
            .replace("seconds.div_euclid(60)", "seconds / 60")
            .as_bytes(),
    );
    let later = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is past 1970")
        .as_secs()
        + 3600;
    commit(&scratch, SUBJECTS[6], later);
    scratch
}

/// The `node` answer for `part`, the root where it is empty, through
/// `logos serve`.
fn node(scratch: &Scratch, part: &str) -> Value {
    let mut child = logos(scratch, &["serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the server starts");
    let mut input = child.stdin.take().expect("its input is piped");
    let params = match part {
        "" => json!({ "budget": 20_000 }),
        _ => json!({ "part": part, "budget": 20_000 }),
    };
    let request = json!({ "jsonrpc": "2.0", "id": 1, "method": "node", "params": params });
    writeln!(input, "{request}").expect("the request is written");
    drop(input);
    let mut line = String::new();
    BufReader::new(child.stdout.take().expect("its output is piped"))
        .read_line(&mut line)
        .expect("a reply is read");
    let _ = child.wait();
    let reply: Value =
        serde_json::from_str(&line).unwrap_or_else(|_| panic!("a reply is JSON: {line:?}"));
    assert!(reply.get("result").is_some(), "{part} is answered: {reply}");
    reply["result"].clone()
}

/// A node's rows of one kind, `own` or `with_parts_under`, as the README
/// writes them: type of work, commits, lines added, lines removed.
fn rows(answer: &Value, kind: &str) -> Vec<(String, u64, u64, u64)> {
    answer["work"][kind]
        .as_array()
        .unwrap_or_else(|| panic!("{kind} is listed: {answer}"))
        .iter()
        .map(|row| {
            (
                row["work"].as_str().expect("a type of work").to_owned(),
                row["commits"].as_u64().expect("commits"),
                row["added"].as_u64().expect("lines added"),
                row["removed"].as_u64().expect("lines removed"),
            )
        })
        .collect()
}

fn row(work: &str, commits: u64, added: u64, removed: u64) -> (String, u64, u64, u64) {
    (work.to_owned(), commits, added, removed)
}

/// What `git log --numstat` counts each commit added and removed, renames
/// followed, by its full name.
fn numstat(scratch: &Scratch) -> BTreeMap<String, (u64, u64)> {
    let output = Command::new("git")
        .args(["log", "--no-merges", "-M", "--numstat", "--format=%x00%H"])
        .current_dir(scratch.repo())
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("git runs");
    let text = String::from_utf8(output.stdout).expect("git writes UTF-8 here");
    text.split('\0')
        .filter(|commit| !commit.is_empty())
        .map(|commit| {
            let mut lines = commit.lines();
            let id = lines.next().expect("the commit's name").to_owned();
            let counted = lines
                .filter(|line| !line.is_empty())
                .fold((0, 0), |(a, r), line| {
                    let mut fields = line.split('\t');
                    let added: u64 = fields.next().and_then(|n| n.parse().ok()).expect("added");
                    let removed: u64 = fields.next().and_then(|n| n.parse().ok()).expect("removed");
                    (a + added, r + removed)
                });
            (id, counted)
        })
        .collect()
}

/// The commit lines `logos history` printed: the short name, the type of
/// work and the lines added and removed.
fn listed(printed: &str) -> Vec<(String, String, u64, u64)> {
    printed
        .lines()
        .filter(|line| line.starts_with("  20"))
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let at = fields.iter().position(|field| field.starts_with('+'))?;
            let short = fields.get(at.checked_sub(1)?)?;
            let work = fields.get(1..at - 1)?.join(" ");
            let added = fields.get(at)?.strip_prefix('+')?.parse().ok()?;
            let removed = fields.get(at + 1)?.strip_prefix('−')?.parse().ok()?;
            Some(((*short).to_owned(), work, added, removed))
        })
        .collect()
}

#[test]
fn each_part_holds_the_commits_and_lines_the_readme_counts() {
    let scratch = built();
    let expected: [(&str, Vec<_>, Vec<_>); 7] = [
        (
            "",
            vec![row("feature", 1, 2, 0), row("docs", 1, 17, 0)],
            vec![
                row("feature", 1, 21, 0),
                row("bug fix", 2, 2, 2),
                row("performance", 1, 1, 1),
                row("refactoring", 1, 1, 1),
                row("docs", 1, 17, 0),
                row("unknown", 1, 5, 5),
            ],
        ),
        (
            "src",
            vec![],
            vec![
                row("feature", 1, 19, 0),
                row("bug fix", 2, 2, 2),
                row("performance", 1, 1, 1),
                row("refactoring", 1, 1, 1),
                row("unknown", 1, 5, 5),
            ],
        ),
        (
            "src/lib.rs",
            vec![
                row("feature", 1, 4, 0),
                row("refactoring", 1, 1, 1),
                row("unknown", 1, 1, 0),
            ],
            vec![
                row("feature", 1, 12, 0),
                row("bug fix", 1, 1, 1),
                row("refactoring", 1, 1, 1),
                row("unknown", 1, 5, 4),
            ],
        ),
        (
            "src/clock.rs",
            vec![
                row("feature", 1, 3, 0),
                row("refactoring", 1, 0, 0),
                row("unknown", 1, 0, 1),
            ],
            vec![
                row("feature", 1, 7, 0),
                row("bug fix", 1, 1, 1),
                row("performance", 1, 1, 1),
                row("refactoring", 1, 0, 0),
                row("unknown", 1, 0, 1),
            ],
        ),
        (
            "cargo repo . hours().",
            vec![
                row("feature", 1, 4, 0),
                row("bug fix", 1, 1, 1),
                row("unknown", 1, 4, 4),
            ],
            vec![
                row("feature", 1, 4, 0),
                row("bug fix", 1, 1, 1),
                row("unknown", 1, 4, 4),
            ],
        ),
        (
            "cargo repo . kibibytes().",
            vec![row("feature", 1, 4, 0)],
            vec![row("feature", 1, 4, 0)],
        ),
        (
            "cargo repo . clock/minutes().",
            vec![
                row("feature", 1, 4, 0),
                row("bug fix", 1, 1, 1),
                row("performance", 1, 1, 1),
            ],
            vec![
                row("feature", 1, 4, 0),
                row("bug fix", 1, 1, 1),
                row("performance", 1, 1, 1),
            ],
        ),
    ];
    for (part, own, all) in expected {
        let answer = node(&scratch, part);
        assert_eq!(answer["work"]["commits_read"], 7, "{part}: {answer}");
        assert_eq!(answer["work"]["commits_in_all"], 7, "{part}: {answer}");
        assert_eq!(rows(&answer, "own"), own, "the lines on {part:?} itself");
        assert_eq!(
            rows(&answer, "with_parts_under"),
            all,
            "the lines on {part:?} and under it"
        );
    }
}

#[test]
fn each_commit_changed_the_lines_git_numstat_counts() {
    let scratch = built();
    let counted = numstat(&scratch);
    let printed = answer(&scratch, &["history"]);
    let listed = listed(&printed);
    assert_eq!(listed.len(), 7, "{printed}");
    for (short, _, added, removed) in listed {
        let (_, git) = counted
            .iter()
            .find(|(id, _)| id.starts_with(&short))
            .unwrap_or_else(|| panic!("{short} is a commit git lists"));
        assert_eq!((added, removed), *git, "commit {short}: {printed}");
    }
}

#[test]
fn a_commit_typed_by_an_emoji_reads_as_the_type_its_emoji_stands_for() {
    let scratch = built();
    let printed = answer(&scratch, &["history", "cargo repo . hours()."]);
    let line = printed
        .lines()
        .find(|line| line.ends_with(SUBJECTS[2]))
        .unwrap_or_else(|| panic!("the emoji's commit is listed: {printed}"));
    assert!(line.contains(" bug fix "), "{line}");
}

#[test]
fn a_commit_typed_by_nothing_reads_as_unknown() {
    let scratch = built();
    let printed = answer(&scratch, &["history", "cargo repo . hours()."]);
    let line = printed
        .lines()
        .find(|line| line.ends_with(SUBJECTS[4]))
        .unwrap_or_else(|| panic!("the untyped commit is listed: {printed}"));
    assert!(line.contains(" unknown "), "{line}");
}

#[test]
fn a_decision_on_code_changed_since_names_the_commits_that_changed_it() {
    let scratch = built();
    let answer = node(&scratch, "cargo repo . clock/minutes().");
    let shown = &answer["decisions"]["shown"];
    assert_eq!(shown.as_array().map(Vec::len), Some(1), "{answer}");
    let since = &shown[0]["changed_since"];
    assert_eq!(since["left_out"], 0, "{answer}");
    let commits = since["commits"].as_array().expect("a list");
    assert_eq!(
        commits.len(),
        1,
        "only the commit after the record's: {answer}"
    );
    assert_eq!(commits[0]["subject"], SUBJECTS[6]);
    assert_eq!(commits[0]["work"], "performance");
    assert_eq!(commits[0]["author"], "A");
}

#[test]
fn history_lists_the_commits_newest_first_with_the_decisions_among_them_by_time() {
    let scratch = built();
    let printed = answer(&scratch, &["history", "src/clock.rs"]);
    let order: Vec<&str> = printed
        .lines()
        .filter(|line| line.starts_with("  20"))
        .map(|line| {
            SUBJECTS
                .iter()
                .find(|subject| line.ends_with(*subject))
                .copied()
                .unwrap_or("decision")
        })
        .collect();
    assert_eq!(
        order,
        [
            SUBJECTS[6],
            "decision",
            SUBJECTS[4],
            SUBJECTS[3],
            SUBJECTS[1],
            SUBJECTS[0]
        ],
        "{printed}"
    );
    assert!(
        printed.starts_with(
            "history of src/clock.rs: 5 of the 7 commits read changed it or a part under it\n"
        ),
        "{printed}"
    );
    assert!(
        printed.contains("  decision     Minutes divide as Euclid does.\n"),
        "{printed}"
    );
}

#[test]
fn a_read_reads_no_more_than_it_is_allowed_the_newest_first_and_keeps_them() {
    let scratch = built();
    let git = common::git();
    let mut index =
        niobe_logos_index::Index::open(&scratch.cache("cache")).expect("the index opens");
    let root = scratch.repo();
    let subjects = |history: &niobe_logos_cli::history::History| -> Vec<String> {
        history
            .commits
            .iter()
            .map(|commit| commit.subject.clone())
            .collect()
    };

    let first = niobe_logos_cli::history::read(
        &git,
        &mut index,
        &root,
        2,
        &niobe_logos_syntax::Languages::built_in(),
    )
    .expect("history reads");
    assert_eq!(first.total, 7);
    assert_eq!(first.read_now, 2);
    assert_eq!(subjects(&first), [SUBJECTS[6], SUBJECTS[5]]);

    let again = niobe_logos_cli::history::read(
        &git,
        &mut index,
        &root,
        1,
        &niobe_logos_syntax::Languages::built_in(),
    )
    .expect("history reads");
    assert_eq!(again.read_now, 1, "the two read before are kept");
    assert_eq!(subjects(&again), [SUBJECTS[6], SUBJECTS[5], SUBJECTS[4]]);

    let all = niobe_logos_cli::history::read(
        &git,
        &mut index,
        &root,
        7,
        &niobe_logos_syntax::Languages::built_in(),
    )
    .expect("history reads");
    assert_eq!(all.read_now, 4);
    assert_eq!(all.commits.len(), 7);
}
