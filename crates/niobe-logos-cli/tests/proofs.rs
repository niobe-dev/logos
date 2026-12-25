// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The reports `code-proof` leaves in a repository, read from the `proofs`
//! fixture: three runs laid out as `code-proof` lays them out, written by
//! hand to its report template, on a crate of two functions — landing on
//! the functions their headlines name, standing until those change, held
//! to a decision's rule, attributed to the commit that brought them, and
//! read to a bound.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use common::Scratch;
use niobe_logos_core::Sha256;
use serde_json::{Value, json};

const PERCENT: &str = "cargo repo . percent().";
const LEFT: &str = "cargo repo . left().";

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/proofs")
}

fn logos(scratch: &Scratch, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_logos"));
    command
        .args(args)
        .current_dir(scratch.repo())
        .env("LOGOS_CACHE_DIR", scratch.cache("cache"))
        .env("LOGOS_DATA_DIR", scratch.cache("data"))
        .env("CLAUDE_CONFIG_DIR", scratch.cache("claude"));
    command
}

fn printed(scratch: &Scratch, args: &[&str]) -> String {
    let output = logos(scratch, args).output().expect("logos runs");
    let text = String::from_utf8(output.stdout).expect("UTF-8");
    assert!(
        output.status.success(),
        "{text}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    text
}

fn head(scratch: &Scratch) -> String {
    let output = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(scratch.repo())
        .output()
        .expect("git runs");
    String::from_utf8(output.stdout)
        .expect("a name")
        .trim()
        .to_owned()
}

/// The crate committed, and the three runs laid out beside it as
/// `code-proof` lays them out: kept out of git, the `percent` run with its
/// unchanged copy of the source and `percent-of-left` with an altered one,
/// which is a variant and never what the run checked.
fn laid_out() -> Scratch {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    for name in ["Cargo.toml", "src/lib.rs"] {
        scratch.write(
            name,
            &fs::read(fixture().join("repo").join(name)).expect("a fixture file"),
        );
    }
    scratch.commit_all();
    scratch.age();
    let commit = head(&scratch);
    let source = fs::read(scratch.repo().join("src/lib.rs")).expect("the source");
    let sha256 = Sha256::of(&source).to_string();
    let sha256 = sha256.strip_prefix(Sha256::PREFIX).expect("a prefix");
    for run in ["percent", "percent-of-left", "no-headline"] {
        for (template, name) in [("INPUT.md.txt", "INPUT.md"), ("REPORT.md.txt", "REPORT.md")] {
            let text =
                fs::read_to_string(fixture().join("runs").join(run).join(template)).expect("a run");
            scratch.write(
                &format!(".code-proof/breeze/{run}/{name}"),
                text.replace("{commit}", &commit)
                    .replace("{sha256}", sha256)
                    .as_bytes(),
            );
        }
    }
    scratch.write(".code-proof/breeze/percent/lib.rs", &source);
    let altered = String::from_utf8(source.clone())
        .expect("UTF-8")
        .replace(".min(100)", ".min(98)");
    scratch.write(
        ".code-proof/breeze/percent-of-left/lib_altered.rs",
        altered.as_bytes(),
    );
    let exclude = scratch.repo().join(".git/info/exclude");
    let mut excluded = fs::read_to_string(&exclude).unwrap_or_default();
    excluded.push_str(".code-proof/breeze/\n");
    fs::write(exclude, excluded).expect("excluded");
    scratch
}

/// `percent`'s body changed on disk, nothing else.
fn percent_changed(scratch: &Scratch) {
    let path = scratch.repo().join("src/lib.rs");
    let text = fs::read_to_string(&path).expect("the source");
    fs::write(&path, text.replace(".min(100)", ".min(99)")).expect("changed");
}

/// The node answer `logos serve` gives for `part`.
fn node(scratch: &Scratch, part: &str) -> Value {
    let mut child = logos(scratch, &["serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("logos serve starts");
    let request = json!({
        "jsonrpc": "2.0", "id": 1, "method": "node", "params": { "part": part, "budget": 20000 }
    });
    let mut input = child.stdin.take().expect("its input");
    writeln!(input, "{request}").expect("the request is written");
    drop(input);
    let output = child.wait_with_output().expect("logos serve ends");
    let text = String::from_utf8(output.stdout).expect("UTF-8");
    let answer: Value =
        serde_json::from_str(text.lines().next().expect("an answer")).expect("JSON");
    answer["result"].clone()
}

/// What the listing says of the report `run` on `part`: its outcome line,
/// then the line that says how the part stands.
fn listed<'a>(text: &'a str, run: &str, part: &str) -> (&'a str, &'a str) {
    let lines: Vec<&str> = text.lines().collect();
    let on = format!("    on {part}: ");
    lines
        .windows(2)
        .find(|pair| pair[0].contains(&format!("(run {run})")) && pair[1].starts_with(&on))
        .map(|pair| (pair[0], pair[1].trim_start_matches(&on)))
        .unwrap_or_else(|| panic!("no report {run} on {part} in:\n{text}"))
}

#[test]
fn each_report_lands_on_the_functions_its_headline_names_and_stands_until_they_change() {
    let scratch = laid_out();
    let text = printed(&scratch, &["proofs"]);
    assert!(
        text.starts_with(
            "proofs on the repository's root: 3 on it of 2 runs read from .code-proof/breeze;"
        ),
        "{text}"
    );
    let (outcome, stands) = listed(&text, "percent", PERCENT);
    assert!(
        outcome.ends_with(": no bug found in the encoding"),
        "{outcome}"
    );
    assert_eq!(stands, "as it was");
    let (outcome, stands) = listed(&text, "percent-of-left", PERCENT);
    assert!(outcome.ends_with(": bug suspected"), "{outcome}");
    assert_eq!(
        stands,
        "as it was: its file holds the bytes the run checked"
    );
    let (_, stands) = listed(&text, "percent-of-left", LEFT);
    assert_eq!(
        stands,
        "as it was: its file holds the bytes the run checked"
    );
    assert!(
        text.contains(
            "  run no-headline not read: its report opens with no `— breeze lane:` headline\n"
        ),
        "{text}"
    );
    assert!(
        text.contains("not committed: on this machine only"),
        "{text}"
    );
    assert!(
        text.contains("    not checked: termination, overflow of the cast, and every caller.\n"),
        "{text}"
    );

    percent_changed(&scratch);
    let text = printed(&scratch, &["proofs", "src/lib.rs"]);
    assert_eq!(
        listed(&text, "percent", PERCENT).1,
        "its body changed since"
    );
    assert_eq!(
        listed(&text, "percent-of-left", LEFT).1,
        "its file changed since, and the run kept no copy of it to say whether the function did"
    );
}

#[test]
fn a_rule_held_by_a_proof_shows_its_outcome_and_goes_stale_with_its_function() {
    let scratch = laid_out();
    printed(
        &scratch,
        &[
            "decide",
            "A share is a percent of at most 100.",
            "--about",
            PERCENT,
            "--rule",
            "A share is never past 100 percent.",
            "--proof",
            ".code-proof/breeze/percent/REPORT.md",
        ],
    );
    let answer = node(&scratch, "src/lib.rs");
    let proofs = &answer["proofs"];
    assert_eq!(proofs["total"], 3, "{proofs}");
    assert_eq!(proofs["unreadable"], 1);
    assert_eq!(proofs["left_out"], 0);
    let percent = proofs["shown"]
        .as_array()
        .expect("a list")
        .iter()
        .find(|one| one["report"] == ".code-proof/breeze/percent/REPORT.md")
        .expect("the percent run");
    assert_eq!(percent["part"], PERCENT);
    assert_eq!(percent["outcome"], "no bug found in the encoding");
    assert_eq!(percent["unchanged"], true);
    assert_eq!(percent["checked_at"], head(&scratch));
    assert_eq!(
        percent["introduced"],
        json!({ "said": "not committed yet", "whose": "not_committed" })
    );
    assert_eq!(
        percent["quoted"]["not_checked"],
        json!({ "text": "termination, and the callers.", "cut": false })
    );
    let held = &answer["decisions"]["shown"][0]["rule_held"];
    assert_eq!(
        held,
        &json!({
            "by": "proof",
            "report": ".code-proof/breeze/percent/REPORT.md",
            "found": true,
            "outcome": "no bug found in the encoding",
            "parts": [{ "part": PERCENT, "stands": "as it was", "unchanged": true }]
        })
    );

    percent_changed(&scratch);
    let answer = node(&scratch, "src/lib.rs");
    assert_eq!(
        answer["decisions"]["shown"][0]["rule_held"]["parts"],
        json!([{ "part": PERCENT, "stands": "its body changed since", "unchanged": false }])
    );
}

#[test]
fn a_report_committed_is_attributed_to_the_commit_that_brought_it() {
    let scratch = laid_out();
    fs::write(scratch.repo().join(".git/info/exclude"), "").expect("no longer excluded");
    scratch.commit_all();
    let brought = head(&scratch);
    let answer = node(&scratch, PERCENT);
    let percent = answer["proofs"]["shown"]
        .as_array()
        .expect("a list")
        .iter()
        .find(|one| one["report"] == ".code-proof/breeze/percent/REPORT.md")
        .expect("the percent run")
        .clone();
    assert_eq!(
        percent["introduced"],
        json!({ "commit": brought, "said": "added in that commit, by you", "whose": "yours" })
    );
    let text = printed(&scratch, &["proofs", PERCENT]);
    let short: String = brought.chars().take(12).collect();
    assert!(text.contains(&format!("added by you in {short}")), "{text}");
}

#[test]
fn a_report_another_author_committed_is_shown_as_theirs() {
    let scratch = laid_out();
    fs::write(scratch.repo().join(".git/info/exclude"), "").expect("no longer excluded");
    scratch.git(&["add", "-A"]);
    scratch.git(&[
        "-c",
        "user.name=Other",
        "-c",
        "user.email=other@example.com",
        "commit",
        "-qm",
        "their reports",
    ]);
    let answer = node(&scratch, PERCENT);
    let percent = answer["proofs"]["shown"]
        .as_array()
        .expect("a list")
        .iter()
        .find(|one| one["report"] == ".code-proof/breeze/percent/REPORT.md")
        .expect("the percent run")
        .clone();
    assert_eq!(percent["introduced"]["whose"], "someone_else");
    let text = printed(&scratch, &["proofs", PERCENT]);
    assert!(
        text.contains("added by someone else, other@example.com, in "),
        "{text}"
    );
}

#[test]
fn a_report_past_its_bound_or_behind_a_link_is_not_read_and_its_text_is_shown_defused() {
    let scratch = laid_out();
    let huge = format!(
        "# percent — breeze lane: inconclusive\n{}",
        "x".repeat(300 * 1024)
    );
    scratch.write(
        ".code-proof/breeze/huge/INPUT.md",
        b"Source: `src/lib.rs`.\n",
    );
    scratch.write(".code-proof/breeze/huge/REPORT.md", huge.as_bytes());
    let outside = scratch.cache("outside");
    fs::create_dir_all(&outside).expect("a folder outside");
    fs::write(
        outside.join("REPORT.md"),
        "# left — breeze lane: bug confirmed\n",
    )
    .expect("written");
    std::os::unix::fs::symlink(&outside, scratch.repo().join(".code-proof/breeze/linked"))
        .expect("a link");
    scratch.write(
        ".code-proof/breeze/loud/INPUT.md",
        b"Source: `src/lib.rs`.\n",
    );
    scratch.write(
        ".code-proof/breeze/loud/REPORT.md",
        "# left\u{1b}[2J — breeze lane: bug suspected\n".as_bytes(),
    );
    let text = printed(&scratch, &["proofs"]);
    assert!(
        text.contains("  run huge not read: `.code-proof/breeze/huge/REPORT.md` is "),
        "{text}"
    );
    assert!(text.contains("past the 262144 read"), "{text}");
    assert!(!text.contains("(run linked)"), "a link is no run: {text}");
    assert!(
        !text.contains('\u{1b}'),
        "an escape reaches no terminal: {text}"
    );
    assert!(text.contains("(run loud): bug suspected"), "{text}");
}
