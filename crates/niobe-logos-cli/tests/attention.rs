// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The attention each part had, from the `attention` fixture: two sessions
//! Niobe recorded in its store and the `claude` CLI it ran recorded in its
//! transcripts, shared out over the tree and checked against the figures
//! the fixture's README works out by hand — the same from either record.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use common::{Scratch, index_into, lay_out_attention as laid_out, listed};
use niobe_logos_cli::attention::shared::{Edited, Shared};
use niobe_logos_cli::attention::{self, Environment};
use niobe_logos_cli::graph;
use niobe_logos_core::node::{Total, Tree};
use niobe_logos_core::{Attention, ModelId, NodeId, RepoPath, Symbol, Tokens};
use niobe_logos_index::Index;
use niobe_logos_syntax::Languages;

const OPUS: &str = "claude-opus-5-5";
const HAIKU: &str = "claude-haiku-5-5";

/// The tree of the repository and the attention shared out over it.
fn shared(scratch: &Scratch, config: PathBuf) -> (Tree, Shared) {
    let (tree, shared, _) = shared_and_read(scratch, config);
    (tree, shared)
}

/// The same, and how many turns reading the records said it read.
fn shared_and_read(scratch: &Scratch, config: PathBuf) -> (Tree, Shared, usize) {
    let root = scratch.repo();
    let cache = scratch.cache("cache");
    let listed = listed(&root);
    index_into(&cache, &root, &listed);
    let mut index = Index::open(&cache).expect("the index opens");
    let environment = Environment {
        config: Some(config.into()),
        home: None,
    };
    let brought = attention::bring_up_to_date(&root, &listed.paths, &mut index, &environment)
        .expect("the turns are read");
    let loaded = graph::load(&index, &root)
        .expect("the index reads")
        .expect("indexed");
    let tree = loaded
        .graph(&Languages::built_in())
        .expect("a graph")
        .tree()
        .clone();
    let kept = index.attention(&root).expect("the attention reads");
    let shared = Shared::new(&tree, &kept).expect("the turns settle");
    (tree, shared, brought.turns)
}

fn tokens(input: u64, output: u64, cache_write: u64, cache_read: u64) -> Tokens {
    Tokens {
        input,
        output,
        cache_write,
        cache_read,
    }
}

fn path(written: &str) -> NodeId {
    NodeId::Path(RepoPath::new(written).expect("a plain path"))
}

fn area() -> NodeId {
    NodeId::from(Symbol::parse("python repo . `src.shapes`/area().").expect("a symbol"))
}

/// Each model's tokens in `figure`.
fn by_model(figure: &Attention) -> BTreeMap<String, Tokens> {
    figure
        .iter()
        .map(|(model, tokens)| (model.as_str().to_owned(), *tokens))
        .collect()
}

fn models(opus: Tokens, haiku: Tokens) -> BTreeMap<String, Tokens> {
    BTreeMap::from([(OPUS.to_owned(), opus), (HAIKU.to_owned(), haiku)])
}

/// The figures the README works out.
fn as_the_readme_works_them_out(shared: &Shared) {
    assert_eq!(shared.turns(), 2, "two turns, each read once");
    assert_eq!(shared.tied(), 1);
    assert_eq!(
        by_model(&shared.own(&area())),
        models(tokens(30, 32, 262, 1142), tokens(3, 3, 4, 4))
    );
    assert_eq!(
        by_model(&shared.own(&path("src/shapes.py"))),
        models(tokens(31, 32, 262, 1142), tokens(3, 3, 4, 4))
    );
    assert_eq!(
        by_model(&shared.all(&path("src/shapes.py"))),
        models(tokens(61, 64, 524, 2284), tokens(6, 6, 8, 8))
    );
    assert_eq!(
        by_model(&shared.own(&path("src/report.py"))),
        models(tokens(31, 33, 263, 1143), tokens(3, 4, 4, 5))
    );
    assert_eq!(
        by_model(&shared.own(&path("src"))),
        models(tokens(31, 33, 263, 1143), tokens(3, 4, 4, 5))
    );
    assert_eq!(
        by_model(&shared.all(&path("src"))),
        models(tokens(123, 130, 1050, 4570), tokens(12, 14, 16, 18))
    );
    let ledger = |pick: fn(&niobe_logos_core::attention::Entry) -> Tokens| {
        shared
            .ledger()
            .iter()
            .map(|(model, entry)| (model.as_str().to_owned(), pick(entry)))
            .collect::<BTreeMap<_, _>>()
    };
    assert_eq!(
        ledger(|entry| entry.measured),
        models(tokens(130, 139, 1050, 4870), tokens(12, 14, 16, 18))
    );
    assert_eq!(
        ledger(|entry| entry.untied),
        models(tokens(7, 9, 0, 300), Tokens::default())
    );
    let one_edit = edited(1, 1, 1, 1);
    assert_eq!(shared.edited_own(&path("src/shapes.py")), one_edit);
    assert_eq!(shared.edited_all(&path("src/shapes.py")), one_edit);
    assert_eq!(
        shared.edited_own(&area()),
        Edited::default(),
        "an edit is its file's"
    );
    assert_eq!(shared.edited_all(&path("src")), one_edit);
    assert_eq!(shared.edited_own(&path("src")), Edited::default());
    assert_eq!(shared.edited_all(&path("src/report.py")), Edited::default());
}

const fn edited(edits: u64, counted: u64, added: u64, removed: u64) -> Edited {
    Edited {
        edits,
        counted,
        added,
        removed,
    }
}

#[test]
fn niobes_store_shares_each_turn_out_as_the_readme_works_it_and_the_clis_copy_is_left_unread() {
    let scratch = Scratch::new();
    let config = laid_out(&scratch, true);
    let (_, shared) = shared(&scratch, config);
    as_the_readme_works_them_out(&shared);
}

#[test]
fn the_clis_transcripts_alone_give_the_same_figures_as_niobes_store() {
    let scratch = Scratch::new();
    let config = laid_out(&scratch, false);
    let (_, shared) = shared(&scratch, config);
    as_the_readme_works_them_out(&shared);
}

#[test]
fn every_parts_figure_is_its_own_and_its_childrens_and_all_of_them_and_the_untied_are_the_total() {
    let scratch = Scratch::new();
    let config = laid_out(&scratch, true);
    let (tree, shared) = shared(&scratch, config);
    let mut given = Attention::default();
    let mut walk = vec![tree.root().id().clone()];
    while let Some(node) = walk.pop() {
        let mut summed = shared.own(&node);
        for child in tree.children(&node) {
            summed.add(&shared.all(child.id()));
            walk.push(child.id().clone());
        }
        assert_eq!(by_model(&summed), by_model(&shared.all(&node)), "{node}");
        given.add(&shared.own(&node));
    }
    for (model, entry) in shared.ledger().iter() {
        let mut tied = given.get(model).copied().unwrap_or_default();
        tied.add(&entry.untied);
        assert_eq!(tied, entry.measured, "{}", model.as_str());
    }
    assert!(
        ModelId::new(OPUS).is_ok_and(|opus| shared.ledger().get(&opus).is_some()),
        "the walk saw the figures"
    );
}

#[test]
fn turns_read_again_with_nothing_new_are_neither_lost_nor_counted_twice() {
    let scratch = Scratch::new();
    let config = laid_out(&scratch, true);
    let _ = shared(&scratch, config.clone());
    let (_, shared) = shared(&scratch, config);
    as_the_readme_works_them_out(&shared);
}

/// `logos` run in the fixture's repository, its caches and the CLI's config
/// directory the scratch's own.
fn logos(scratch: &Scratch, config: &Path, args: &[&str]) -> std::process::Command {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_logos"));
    command
        .args(args)
        .current_dir(scratch.repo())
        .env("LOGOS_CACHE_DIR", scratch.cache("cache"))
        .env("LOGOS_DATA_DIR", scratch.cache("data"))
        .env("CLAUDE_CONFIG_DIR", config);
    command
}

fn row(model: &str, figure: Tokens) -> serde_json::Value {
    serde_json::json!({
        "model": model,
        "input": figure.input,
        "output": figure.output,
        "cache_write": figure.cache_write,
        "cache_read": figure.cache_read,
    })
}

#[test]
fn a_parts_answer_carries_its_shares_and_the_ledger_they_come_out_of() {
    use std::io::Write as _;
    let scratch = Scratch::new();
    let config = laid_out(&scratch, true);
    let mut child = logos(&scratch, &config, &["serve"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("logos serve starts");
    let request = serde_json::json!({
        "jsonrpc": "2.0", "id": 1, "method": "node", "params": { "part": "src/shapes.py" }
    });
    let mut input = child.stdin.take().expect("its input");
    writeln!(input, "{request}").expect("the request is written");
    drop(input);
    let output = child.wait_with_output().expect("logos serve ends");
    let text = String::from_utf8(output.stdout).expect("UTF-8");
    let answer: serde_json::Value =
        serde_json::from_str(text.lines().next().expect("an answer")).expect("JSON");
    let attention = &answer["result"]["attention"];
    assert_eq!(attention["read"], true, "{answer}");
    assert_eq!(attention["rule"], "turn-places");
    assert_eq!(attention["turns_read"], 2);
    assert_eq!(attention["turns_tied"], 1);
    assert!(attention.get("unread").is_none(), "{attention}");
    assert_eq!(
        attention["own"],
        serde_json::json!([
            row(HAIKU, tokens(3, 3, 4, 4)),
            row(OPUS, tokens(31, 32, 262, 1142))
        ])
    );
    assert_eq!(
        attention["with_parts_under"],
        serde_json::json!([
            row(HAIKU, tokens(6, 6, 8, 8)),
            row(OPUS, tokens(61, 64, 524, 2284))
        ])
    );
    assert_eq!(
        attention["measured"],
        serde_json::json!([
            row(HAIKU, tokens(12, 14, 16, 18)),
            row(OPUS, tokens(130, 139, 1050, 4870))
        ])
    );
    assert_eq!(
        attention["untied"],
        serde_json::json!([
            row(HAIKU, tokens(0, 0, 0, 0)),
            row(OPUS, tokens(7, 9, 0, 300))
        ])
    );
}

#[test]
fn logos_attention_prints_a_parts_figures_the_parts_under_it_and_the_ledger() {
    let scratch = Scratch::new();
    let config = laid_out(&scratch, false);
    let output = logos(&scratch, &config, &["attention", "src"])
        .output()
        .expect("logos runs");
    let text = String::from_utf8(output.stdout).expect("UTF-8");
    assert!(output.status.success(), "{text}");
    let expected = "\
attention on src, shared out as an estimate: each turn's tokens shared among the places its calls worked on, a place once for each call that worked there
  2 turns read, 1 of them on a place in the repository
                                                  input       output  cache writes   cache reads
  with the parts under it
    claude-haiku-5-5                                 12           14            16            18
    claude-opus-5-5                                 123          130         1,050         4,570
  itself
    claude-haiku-5-5                                  3            4             4             5
    claude-opus-5-5                                  31           33           263         1,143
  under it, the models added together, the most first
    src/shapes.py                                    67           70           532         2,292
    src/report.py                                    34           37           267         1,148
  the repository, measured
    claude-haiku-5-5                                 12           14            16            18
    claude-opus-5-5                                 130          139         1,050         4,870
  of which no turn tied to code
    claude-haiku-5-5                                  0            0             0             0
    claude-opus-5-5                                   7            9             0           300
";
    assert_eq!(text, expected);
}

/// A transcript of one turn: a message the CLI wrote in two records, the
/// first with the usage it had streamed so far and the last with all of it,
/// reading one file twice and another once; then a prompt that spent
/// nothing.
fn written_by_hand(root: &Path) -> String {
    let root = root.to_string_lossy();
    let read = |id: &str, file: &str| {
        serde_json::json!({
            "type": "tool_use", "id": id, "name": "Read",
            "input": { "file_path": format!("{root}/{file}") }
        })
    };
    let assistant = |at: &str, content: serde_json::Value, input: u64, output: u64| {
        serde_json::json!({
            "type": "assistant", "isSidechain": false, "timestamp": at, "cwd": root,
            "message": {
                "id": "msg_1", "role": "assistant", "model": OPUS, "content": content,
                "usage": {
                    "input_tokens": input, "output_tokens": output,
                    "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0
                }
            }
        })
    };
    let lines = [
        serde_json::json!({
            "type": "user", "isSidechain": false, "timestamp": "2026-12-23T10:00:00.000Z",
            "cwd": root, "message": { "role": "user", "content": "Read them" }
        }),
        assistant(
            "2026-12-23T10:00:01.000Z",
            serde_json::json!([read("toolu_1", "src/report.py")]),
            3,
            1,
        ),
        assistant(
            "2026-12-23T10:00:02.000Z",
            serde_json::json!([
                read("toolu_2", "src/report.py"),
                read("toolu_3", "src/shapes.py")
            ]),
            30,
            6,
        ),
        serde_json::json!({
            "type": "user", "isSidechain": false, "timestamp": "2026-12-23T10:01:00.000Z",
            "cwd": root, "message": { "role": "user", "content": "/context" }
        }),
    ];
    lines.iter().map(|line| format!("{line}\n")).collect()
}

#[test]
fn an_edit_in_niobes_store_is_its_files_counted_where_it_says_a_file_outside_untied_and_an_agents_note_none()
 {
    let scratch = Scratch::new();
    let config = laid_out(&scratch, true);
    let root = scratch.repo();
    let events = [
        r#"{"type":"file_change","path":"src/report.py"}"#.to_owned(),
        format!(
            r#"{{"type":"file_change","path":"{}/src/report.py","added":4,"removed":0}}"#,
            root.to_string_lossy()
        ),
        r#"{"type":"file_change","path":"/elsewhere/notes.md","added":9,"removed":9}"#.to_owned(),
        r#"{"type":"file_change","path":"src/report.py","added":2,"removed":2,"scope":"agent_memory"}"#
            .to_owned(),
    ];
    let store = rusqlite::Connection::open(root.join(".niobe/sessions.db")).expect("opens");
    for (at, event) in events.iter().enumerate() {
        store
            .execute(
                "INSERT INTO events (session_id, seq, at, event) VALUES
                 (2, (SELECT max(seq) + 1 FROM events WHERE session_id = 2), ?1, ?2)",
                rusqlite::params![
                    1_798_059_700_000_i64 + i64::try_from(at).expect("small"),
                    event
                ],
            )
            .expect("the event is kept");
    }
    drop(store);

    let (_, shared) = shared(&scratch, config);

    assert_eq!(
        shared.edited_own(&path("src/report.py")),
        edited(2, 1, 4, 0),
        "two edits of it, one that said its lines"
    );
    assert_eq!(
        shared.edited_all(&path("src")),
        edited(3, 2, 5, 1),
        "and the fixture's edit of src/shapes.py"
    );
    assert_eq!(
        shared.edited_all(&NodeId::Path(RepoPath::root())),
        edited(3, 2, 5, 1),
        "nothing outside the repository or of the agent's own notes"
    );
    assert_eq!(
        shared.edited_untied(),
        edited(1, 1, 9, 9),
        "the file outside is counted apart; the agent's note is no edit to code"
    );
}

/// A transcript of one turn whose calls wrote a file new, edited it, and
/// failed an edit, each result as the CLI keeps it.
fn edits_by_hand(root: &Path) -> String {
    let root = root.to_string_lossy();
    let file = format!("{root}/src/report.py");
    let result = |id: &str, at: &str, kept: serde_json::Value| {
        serde_json::json!({
            "type": "user", "isSidechain": false, "timestamp": at, "cwd": root,
            "message": { "role": "user", "content": [
                { "type": "tool_result", "tool_use_id": id, "content": "done" }
            ] },
            "toolUseResult": kept
        })
    };
    let lines = [
        serde_json::json!({
            "type": "user", "isSidechain": false, "timestamp": "2026-12-23T10:00:00.000Z",
            "cwd": root, "message": { "role": "user", "content": "Write it" }
        }),
        serde_json::json!({
            "type": "assistant", "isSidechain": false, "timestamp": "2026-12-23T10:00:01.000Z",
            "cwd": root,
            "message": {
                "id": "msg_1", "role": "assistant", "model": OPUS,
                "content": [{ "type": "tool_use", "id": "toolu_1", "name": "Write",
                              "input": { "file_path": file, "content": "a\nb\nc\n" } }],
                "usage": { "input_tokens": 5, "output_tokens": 1,
                           "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 }
            }
        }),
        result(
            "toolu_1",
            "2026-12-23T10:00:02.000Z",
            serde_json::json!({ "type": "create", "filePath": file,
                                "content": "a\nb\nc\n", "structuredPatch": [] }),
        ),
        result(
            "toolu_2",
            "2026-12-23T10:00:03.000Z",
            serde_json::json!({ "filePath": file, "structuredPatch": [
                { "oldStart": 1, "oldLines": 2, "newStart": 1, "newLines": 3,
                  "lines": [" a", "-b", "+B", "+b2"] }
            ] }),
        ),
        result(
            "toolu_3",
            "2026-12-23T10:00:04.000Z",
            serde_json::json!("Error: String to replace not found in file."),
        ),
    ];
    lines.iter().map(|line| format!("{line}\n")).collect()
}

#[test]
fn an_edit_in_a_transcript_counts_what_its_patch_marks_or_every_line_written_new_and_a_failure_nothing()
 {
    let scratch = Scratch::new();
    let config = laid_out(&scratch, false);
    let projects = attention::claude::directory(&scratch.repo(), Some(config.clone().into()), None)
        .expect("a directory");
    fs::remove_dir_all(&projects).expect("the fixture's transcripts go");
    fs::create_dir_all(&projects).expect("made");
    fs::write(
        projects.join("5d1f6a0e-1111-4222-8333-944455556667.jsonl"),
        edits_by_hand(&scratch.repo()),
    )
    .expect("written");

    let (_, shared) = shared(&scratch, config);

    assert_eq!(
        shared.edited_own(&path("src/report.py")),
        edited(2, 2, 5, 1),
        "three lines written new, then two added and one removed"
    );
}

#[test]
fn a_message_counts_its_last_records_usage_a_place_once_for_each_call_and_a_turn_only_where_it_spent()
 {
    let scratch = Scratch::new();
    let config = laid_out(&scratch, false);
    let projects = attention::claude::directory(&scratch.repo(), Some(config.clone().into()), None)
        .expect("a directory");
    fs::remove_dir_all(&projects).expect("the fixture's transcripts go");
    fs::create_dir_all(&projects).expect("made");
    fs::write(
        projects.join("5d1f6a0e-1111-4222-8333-944455556666.jsonl"),
        written_by_hand(&scratch.repo()),
    )
    .expect("written");
    let (_, shared, read) = shared_and_read(&scratch, config);
    assert_eq!(
        (read, shared.turns(), shared.tied()),
        (1, 1, 1),
        "a turn that spent nothing is no turn"
    );
    let only_opus = |figure: Tokens| BTreeMap::from([(OPUS.to_owned(), figure)]);
    assert_eq!(
        by_model(&shared.own(&path("src/report.py"))),
        only_opus(tokens(20, 4, 0, 0)),
        "two calls read it of the three"
    );
    assert_eq!(
        by_model(&shared.own(&path("src/shapes.py"))),
        only_opus(tokens(10, 2, 0, 0))
    );
    let measured = shared
        .ledger()
        .get(&ModelId::new(OPUS).expect("a model"))
        .expect("measured")
        .measured;
    assert_eq!(measured, tokens(30, 6, 0, 0), "the last record's usage");
}

/// What reading the records of the repository in `scratch` brought, with
/// the CLI's transcripts read from `config`.
fn brought(scratch: &Scratch, config: PathBuf) -> attention::Brought {
    let root = scratch.repo();
    let cache = scratch.cache("cache");
    let listed = listed(&root);
    index_into(&cache, &root, &listed);
    let mut index = Index::open(&cache).expect("the index opens");
    let environment = Environment {
        config: Some(config.into()),
        home: None,
    };
    attention::bring_up_to_date(&root, &listed.paths, &mut index, &environment)
        .expect("the turns are read")
}

#[test]
fn a_store_committed_with_the_repository_is_not_read_as_niobes_and_says_why() {
    let scratch = Scratch::new();
    laid_out(&scratch, true);
    fs::remove_file(scratch.repo().join(".niobe/.gitignore")).expect("the ignore file goes");
    scratch.git(&["add", "-f", ".niobe/sessions.db"]);
    scratch.commit_all();

    let read = brought(&scratch, scratch.cache("no-transcripts"));

    assert_eq!(read.turns, 0, "{read:?}");
    let why = read.unread.expect("the store is said to be unread");
    assert!(why.contains("git lists"), "{why}");
}

#[test]
fn a_store_reached_through_a_linked_niobe_directory_is_not_read() {
    let scratch = Scratch::new();
    laid_out(&scratch, true);
    let elsewhere = scratch.cache("elsewhere");
    fs::rename(scratch.repo().join(".niobe"), &elsewhere).expect("the store moves out");
    std::os::unix::fs::symlink(&elsewhere, scratch.repo().join(".niobe")).expect("linked");

    let read = brought(&scratch, scratch.cache("no-transcripts"));

    assert_eq!(read.turns, 0, "{read:?}");
    let why = read.unread.expect("the store is said to be unread");
    assert!(why.contains("link"), "{why}");
}

/// Every model's measured tokens in the ledger the turns read add up to.
fn measured(shared: &Shared) -> BTreeMap<String, Tokens> {
    shared
        .ledger()
        .iter()
        .map(|(model, entry)| (model.as_str().to_owned(), entry.measured))
        .collect()
}

#[test]
fn a_session_past_the_events_read_at_once_is_said_partial_and_read_on_by_the_next_question() {
    let baseline = Scratch::new();
    let config = laid_out(&baseline, true);
    let (_, before) = shared(&baseline, config);

    let scratch = Scratch::new();
    let config = laid_out(&scratch, true);
    let mut store =
        rusqlite::Connection::open(scratch.repo().join(".niobe/sessions.db")).expect("opens");
    let added = 60_000_u64;
    let kept = store.transaction().expect("a transaction");
    {
        let mut insert = kept
            .prepare(
                "INSERT INTO events (session_id, seq, at, event) VALUES
                 (2, (SELECT max(seq) + 1 FROM events WHERE session_id = 2), 1798059800000, ?1)",
            )
            .expect("prepared");
        for _ in 0..added {
            insert
                .execute([r#"{"type":"user_message"}"#])
                .expect("kept");
            insert
                .execute([format!(
                    r#"{{"type":"usage","model":"{OPUS}","input":1,"output":2}}"#
                )])
                .expect("kept");
        }
    }
    kept.commit().expect("committed");
    drop(store);

    let first = brought(&scratch, config.clone());
    let why = first.unread.expect("the reading says it stopped short");
    assert!(
        why.contains("100,000 events") && why.contains("1 session"),
        "{why}"
    );
    let (_, shared) = shared(&scratch, config);
    let mut expected = measured(&before);
    let opus = expected.entry(OPUS.to_owned()).or_default();
    opus.input += added;
    opus.output += 2 * added;
    assert_eq!(
        measured(&shared),
        expected,
        "the next question read the rest, and nothing twice"
    );
}

/// The turns `serve`, asked for the root on `input`, says it read.
fn turns_served(
    input: &mut std::process::ChildStdin,
    output: &mut impl std::io::BufRead,
    id: u64,
) -> u64 {
    use std::io::Write as _;
    let request = serde_json::json!({
        "jsonrpc": "2.0", "id": id, "method": "node", "params": { "budget": 20_000 },
    });
    writeln!(input, "{request}").expect("the request is written");
    let mut line = String::new();
    output.read_line(&mut line).expect("an answer is read");
    let reply: serde_json::Value = serde_json::from_str(&line).expect("an answer is JSON");
    reply["result"]["attention"]["turns_read"]
        .as_u64()
        .unwrap_or_else(|| panic!("the answer counts its turns: {reply}"))
}

#[test]
fn a_server_counts_a_turn_another_process_read_first_as_the_disk_has_it() {
    let scratch = Scratch::new();
    let config = laid_out(&scratch, true);
    let mut server = logos(&scratch, &config, &["serve"])
        .env_remove("LOGOS_SESSION_FILE")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("the server starts");
    let mut input = server.stdin.take().expect("its input is piped");
    let mut output = std::io::BufReader::new(server.stdout.take().expect("its output is piped"));
    let before = turns_served(&mut input, &mut output, 1);

    one_more_turn(&scratch);
    let elsewhere = logos(&scratch, &config, &["node", "--json"])
        .env_remove("LOGOS_SESSION_FILE")
        .output()
        .expect("another logos runs");
    assert!(elsewhere.status.success(), "{elsewhere:?}");
    let after = turns_served(&mut input, &mut output, 2);
    one_more_turn(&scratch);
    let read_here = turns_served(&mut input, &mut output, 3);

    let _ = server.kill();
    let _ = server.wait();
    assert_eq!(
        after,
        before + 1,
        "the turn the other process read is counted"
    );
    assert_eq!(read_here, before + 2, "and the one it read itself");
}

/// A turn that spent tokens, added to the fixture's second session in
/// Niobe's store.
fn one_more_turn(scratch: &Scratch) {
    let store =
        rusqlite::Connection::open(scratch.repo().join(".niobe/sessions.db")).expect("opens");
    for event in [
        r#"{"type":"user_message"}"#.to_owned(),
        format!(r#"{{"type":"usage","model":"{OPUS}","input":1,"output":2}}"#),
    ] {
        store
            .execute(
                "INSERT INTO events (session_id, seq, at, event) VALUES
                 (2, (SELECT max(seq) + 1 FROM events WHERE session_id = 2), 1798059800000, ?1)",
                [event],
            )
            .expect("kept");
    }
}
