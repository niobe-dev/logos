// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The turns the `claude` CLI kept in its own transcripts of the
//! repository: `projects/<the root, each character but a letter or a digit
//! written as ->/<session>.jsonl` under its config directory
//! (`CLAUDE_CONFIG_DIR`, else `~/.claude`).
//!
//! A turn opens with a prompt — a `user` record that is no tool's result and
//! not the CLI's own — and holds each request after it. A request is one
//! `assistant` message, written as one record for each of its blocks, each
//! repeating its usage, so a message's tokens are those of its last record.
//! A sub-agent's messages are kept in a file of their own under
//! `<session>/subagents/`, and each is the turn's whose prompt came last
//! before it. A file an edit changed is read off the result the CLI kept of
//! the call (`toolUseResult`): the lines its patch adds and removes, or
//! every line of a file written new.
//!
//! Only regular files are read, each to [`LONGEST_FILE`], a line to
//! [`LONGEST_LINE`], and no more than [`MOST_FILES`] sessions; a transcript
//! is read again whole where its length or its time changed.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs::{self, File, Metadata};
use std::io::{BufRead, BufReader, Read as _};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::Value;

use super::{Call, Change, Read, Turn};

/// The most bytes of one transcript read.
const LONGEST_FILE: u64 = 256 * 1024 * 1024;

/// The most bytes of one record read; a longer one is passed over.
const LONGEST_LINE: usize = 16 * 1024 * 1024;

/// The most transcripts read, and the most sub-agents' files of each.
const MOST_FILES: usize = 4096;

/// The directory the CLI keeps the transcripts of the sessions run at
/// `root` in, as `config` and `home` place its config directory.
#[must_use]
pub fn directory(root: &Path, config: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let config = match config.map(PathBuf::from) {
        Some(config) if config.is_absolute() => config,
        _ => PathBuf::from(home?).join(".claude"),
    };
    if !config.is_absolute() {
        return None;
    }
    let escaped: String = root
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    Some(config.join("projects").join(escaped))
}

/// Each transcript in `directory` whose length or time is not what `mark`
/// says it was, but those of `skipped` conversations, read whole.
pub fn read(
    directory: &Path,
    skipped: &HashSet<String>,
    mark: impl Fn(&str) -> Option<String>,
) -> Vec<Read> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut sessions: Vec<(String, PathBuf, Metadata)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let session = name.strip_suffix(".jsonl")?.to_owned();
            let found = fs::symlink_metadata(entry.path()).ok()?;
            found
                .file_type()
                .is_file()
                .then(|| (session, entry.path(), found))
        })
        .collect();
    sessions.sort_by(|a, b| a.0.cmp(&b.0));
    sessions.truncate(MOST_FILES);
    let mut read = Vec::new();
    for (session, path, found) in sessions {
        if skipped.contains(&session) {
            continue;
        }
        let side = directory.join(&session).join("subagents");
        let written = marked(&found, &side);
        let source = format!("claude:{session}");
        if mark(&source).as_deref() == Some(written.as_str()) {
            continue;
        }
        read.push(Read {
            source,
            mark: written,
            from: 0,
            turns: transcript(&path, &side),
        });
    }
    read
}

/// What says a transcript changed: its length and time, and its sub-agents'.
fn marked(found: &Metadata, side: &Path) -> String {
    let stamp = |found: &Metadata| {
        let at = found
            .modified()
            .ok()
            .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |at| at.as_nanos());
        format!("{}:{at}", found.len())
    };
    let mut written = stamp(found);
    for (_, found) in side_files(side) {
        written.push('/');
        written.push_str(&stamp(&found));
    }
    written
}

/// The sub-agents' transcripts in `side`, by name.
fn side_files(side: &Path) -> Vec<(PathBuf, Metadata)> {
    let Ok(entries) = fs::read_dir(side) else {
        return Vec::new();
    };
    let mut files: Vec<(PathBuf, Metadata)> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".jsonl"))
        .filter_map(|entry| {
            let found = fs::symlink_metadata(entry.path()).ok()?;
            found.file_type().is_file().then(|| (entry.path(), found))
        })
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files.truncate(MOST_FILES);
    files
}

/// A request read: its turn, its model and its tokens.
struct Request {
    turn: usize,
    model: String,
    tokens: [u64; 4],
}

/// The turns of the transcript at `path`, with its sub-agents' in `side`.
fn transcript(path: &Path, side: &Path) -> Vec<Turn> {
    let mut turns: Vec<Turn> = Vec::new();
    let mut opened: Vec<String> = Vec::new();
    let mut requests: Vec<Request> = Vec::new();
    let mut by_id: HashMap<String, usize> = HashMap::new();
    for record in records(path) {
        match record.get("type").and_then(Value::as_str) {
            Some("user") if is_prompt(&record) => {
                turns.push(Turn::default());
                opened.push(stamp(&record).to_owned());
            }
            Some("assistant") => {
                if turns.is_empty() {
                    turns.push(Turn::default());
                    opened.push(String::new());
                }
                let turn = turns.len() - 1;
                take(&record, turn, &mut turns, &mut requests, &mut by_id);
            }
            Some("user") => {
                if let (Some(change), Some(turn)) = (change(&record), turns.last_mut()) {
                    turn.changes.push(change);
                }
            }
            _ => {}
        }
    }
    for (file, _) in side_files(side) {
        let mut by_id: HashMap<String, usize> = HashMap::new();
        for record in records(&file) {
            let kind = record.get("type").and_then(Value::as_str);
            let at = stamp(&record);
            let Some(turn) = opened.iter().rposition(|opened| opened.as_str() <= at) else {
                continue;
            };
            match kind {
                Some("assistant") => {
                    take(&record, turn, &mut turns, &mut requests, &mut by_id);
                }
                Some("user") => {
                    if let (Some(change), Some(turn)) = (change(&record), turns.get_mut(turn)) {
                        turn.changes.push(change);
                    }
                }
                _ => {}
            }
        }
    }
    for request in requests {
        if let Some(turn) = turns.get_mut(request.turn) {
            turn.spend(&request.model, request.tokens);
        }
    }
    turns
}

/// Takes an assistant record's calls into `turn` and its usage as its
/// message's, replacing what an earlier record of the message said.
fn take(
    record: &Value,
    turn: usize,
    turns: &mut [Turn],
    requests: &mut Vec<Request>,
    by_id: &mut HashMap<String, usize>,
) {
    let message = record.get("message").unwrap_or(&Value::Null);
    if let Some(blocks) = message.get("content").and_then(Value::as_array) {
        for block in blocks {
            if block.get("type").and_then(Value::as_str) == Some("tool_use") {
                let tool = block
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if let Some(at) = turns.get_mut(turn) {
                    at.calls.push(Call {
                        tool: tool.to_owned(),
                        input: block.get("input").cloned().unwrap_or(Value::Null),
                    });
                }
            }
        }
    }
    let model = message
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let Some(usage) = message.get("usage") else {
        return;
    };
    if model.is_empty() || model.starts_with('<') {
        return;
    }
    let count = |key: &str| usage.get(key).and_then(Value::as_u64).unwrap_or_default();
    let tokens = [
        count("input_tokens"),
        count("output_tokens"),
        count("cache_creation_input_tokens"),
        count("cache_read_input_tokens"),
    ];
    let request = Request {
        turn,
        model: model.to_owned(),
        tokens,
    };
    match message.get("id").and_then(Value::as_str) {
        Some(id) => match by_id.get(id) {
            Some(&at) => {
                if let Some(kept) = requests.get_mut(at) {
                    kept.tokens = request.tokens;
                }
            }
            None => {
                by_id.insert(id.to_owned(), requests.len());
                requests.push(request);
            }
        },
        None => requests.push(request),
    }
}

/// The file a tool's result says an edit changed, and the lines it added
/// and removed: those its patch marks, or every line of a file written new,
/// whose patch is empty. A result with neither, a failed call's among them,
/// changed nothing.
fn change(record: &Value) -> Option<Change> {
    let result = record.get("toolUseResult")?;
    let path = result.get("filePath").and_then(Value::as_str)?;
    let patch = result.get("structuredPatch").and_then(Value::as_array);
    let content = result.get("content").and_then(Value::as_str);
    let created = result.get("type").and_then(Value::as_str) == Some("create");
    let lines = match (patch, content) {
        (_, Some(content)) if created => (
            u64::try_from(content.lines().count()).unwrap_or(u64::MAX),
            0,
        ),
        (Some(patch), _) => patched(patch),
        (None, _) => return None,
    };
    Some(Change {
        path: path.to_owned(),
        lines: Some(lines),
    })
}

/// The lines the hunks of a patch add and remove, by the mark each opens
/// with.
fn patched(patch: &[Value]) -> (u64, u64) {
    let mut added = 0_u64;
    let mut removed = 0_u64;
    let lines = patch
        .iter()
        .filter_map(|hunk| hunk.get("lines").and_then(Value::as_array))
        .flatten()
        .filter_map(Value::as_str);
    for line in lines {
        if line.starts_with('+') {
            added = added.saturating_add(1);
        } else if line.starts_with('-') {
            removed = removed.saturating_add(1);
        }
    }
    (added, removed)
}

/// Whether a `user` record is a prompt: not the CLI's own, not a
/// sub-agent's, and not a tool's result.
fn is_prompt(record: &Value) -> bool {
    let flag = |key: &str| record.get(key).and_then(Value::as_bool) == Some(true);
    if flag("isMeta") || flag("isSidechain") {
        return false;
    }
    match record
        .get("message")
        .and_then(|message| message.get("content"))
    {
        Some(Value::String(_)) => true,
        Some(Value::Array(blocks)) => !blocks
            .iter()
            .any(|block| block.get("type").and_then(Value::as_str) == Some("tool_result")),
        _ => false,
    }
}

/// When a record was written, as the CLI stamps it, which sorts as the time.
fn stamp(record: &Value) -> &str {
    record
        .get("timestamp")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// Each record of the transcript at `path` that reads as JSON, in order.
fn records(path: &Path) -> impl Iterator<Item = Value> {
    let file = File::open(path).ok();
    let mut reader = file.map(|file| BufReader::new(file.take(LONGEST_FILE)));
    let mut line = Vec::new();
    std::iter::from_fn(move || {
        let reader = reader.as_mut()?;
        loop {
            line.clear();
            let read = reader
                .by_ref()
                .take(u64::try_from(LONGEST_LINE).unwrap_or(u64::MAX) + 1)
                .read_until(b'\n', &mut line)
                .ok()?;
            if read == 0 {
                return None;
            }
            if line.len() > LONGEST_LINE {
                skip_line(reader);
                continue;
            }
            if let Ok(record) = serde_json::from_slice::<Value>(&line) {
                return Some(record);
            }
        }
    })
}

/// Passes over the rest of a line too long to read.
fn skip_line(reader: &mut impl BufRead) {
    let mut rest = Vec::new();
    while reader
        .by_ref()
        .take(64 * 1024)
        .read_until(b'\n', &mut rest)
        .is_ok_and(|read| read > 0)
    {
        if rest.last() == Some(&b'\n') {
            return;
        }
        rest.clear();
    }
}
