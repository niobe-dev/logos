// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The turns Niobe recorded in the repository's own store, `.niobe/sessions.db`,
//! opened read-only and only where it is a regular file in a `.niobe`
//! directory that is no link, and that git does not list.
//!
//! Niobe keeps `.niobe/` out of git, so a store git lists — committed, or
//! laid there unignored — is not Niobe's record of the work done on this
//! machine: what it holds would be shown as measured, so it is refused and
//! the answer says why. A store reached through a link may be any other
//! repository's or anyone's, and is refused the same way.
//!
//! A turn opens with the operator's prompt (`user_message`) and holds every
//! `usage` record, `tool_call_start` and `file_change` after it, a
//! sub-agent's among them, until the next. A change to one of the notes the
//! agent keeps for itself (`scope` `agent_memory`) is no change to the code. Each session is read from where the last reading left
//! off: its store is append-only, so the events kept since the last turn
//! read began are the only ones that can change what was read.
//!
//! Niobe names the CLI's own conversation each session carried on
//! (`session_meta`'s `backend_session`); the CLI keeps a transcript of the
//! same turns, which is left unread so that nothing is counted twice.

use std::collections::HashSet;
use std::path::Path;

use niobe_logos_core::RepoPath;

use rusqlite::{Connection, OpenFlags, params};
use serde_json::Value;

use super::{Call, Change, Read, Turn};

/// Where Niobe keeps a repository's sessions.
const STORE: &str = ".niobe/sessions.db";

/// The most bytes of one event read; a longer one is passed over.
const LONGEST_EVENT: usize = 16 * 1024 * 1024;

/// The store's path where there is one Niobe could have kept: a regular
/// file, not a link, in a `.niobe` directory that is not a link, and not a
/// file git lists.
fn store_of(root: &Path, listed: &[RepoPath]) -> Result<Option<std::path::PathBuf>, StoreError> {
    let directory = root.join(".niobe");
    let path = root.join(STORE);
    let Ok(found) = std::fs::symlink_metadata(&directory) else {
        return Ok(None);
    };
    if found.file_type().is_symlink() {
        return Err(StoreError(
            "`.niobe` is a link, so the store it leads to may be anyone's".to_owned(),
        ));
    }
    match std::fs::symlink_metadata(&path) {
        Err(_) => return Ok(None),
        Ok(found) if found.file_type().is_symlink() => {
            return Err(StoreError(format!(
                "`{STORE}` is a link, so the store it leads to may be anyone's"
            )));
        }
        Ok(found) if !found.is_file() => return Ok(None),
        Ok(_) => {}
    }
    if listed.iter().any(|one| one.as_str() == STORE) {
        return Err(StoreError(format!(
            "`{STORE}` is a file git lists — committed, or not ignored as Niobe ignores it — so it is not Niobe's record of this machine"
        )));
    }
    Ok(Some(path))
}

/// What was read of the store.
#[derive(Debug, Default)]
pub struct Store {
    /// Each session read since it was last read.
    pub read: Vec<Read>,
    /// The CLI conversations a session carried on.
    pub conversations: HashSet<String>,
}

/// Why the store could not be read.
#[derive(Debug)]
pub struct StoreError(pub String);

/// Reads the store of the repository at `root`, whose files git lists as
/// `listed`, each session from where `mark` says its last reading left off;
/// an empty store where there is none.
pub fn read(
    root: &Path,
    listed: &[RepoPath],
    mark: impl Fn(&str) -> Option<String>,
) -> Result<Store, StoreError> {
    let Some(path) = store_of(root, listed)? else {
        return Ok(Store::default());
    };
    let failed = |error: rusqlite::Error| StoreError(error.to_string());
    let connection = Connection::open_with_flags(
        &path,
        OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .map_err(failed)?;
    connection
        .busy_timeout(std::time::Duration::from_secs(2))
        .map_err(failed)?;
    let mut store = Store {
        read: Vec::new(),
        conversations: conversations(&connection).map_err(failed)?,
    };
    let sessions: Vec<(i64, i64)> = connection
        .prepare(
            "SELECT id, (SELECT MAX(seq) FROM events WHERE session_id = sessions.id)
             FROM sessions ORDER BY id",
        )
        .and_then(|mut statement| {
            statement
                .query_map([], |row| {
                    Ok((row.get(0)?, row.get::<_, Option<i64>>(1)?.unwrap_or(-1)))
                })?
                .collect()
        })
        .map_err(failed)?;
    for (id, last) in sessions {
        let source = format!("niobe:{id}");
        let left = mark(&source).and_then(|mark| Mark::parse(&mark));
        if left.as_ref().is_some_and(|left| left.last == last) {
            continue;
        }
        let from = left.unwrap_or(Mark {
            last: -1,
            turn_at: 0,
            ordinal: 0,
        });
        let (turns, turn_at) = session(&connection, id, &from).map_err(failed)?;
        let ordinal_after = from
            .ordinal
            .saturating_add(u64::try_from(turns.len().saturating_sub(1)).unwrap_or(u64::MAX));
        store.read.push(Read {
            source,
            mark: Mark {
                last,
                turn_at,
                ordinal: ordinal_after,
            }
            .written(),
            from: from.ordinal,
            turns,
        });
    }
    Ok(store)
}

/// Where a session's reading left off: its last event read, and the first
/// event and ordinal of the last turn read, from which it is read again.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Mark {
    last: i64,
    turn_at: i64,
    ordinal: u64,
}

impl Mark {
    fn parse(written: &str) -> Option<Self> {
        let mut parts = written.split(':');
        let mark = Self {
            last: parts.next()?.parse().ok()?,
            turn_at: parts.next()?.parse().ok()?,
            ordinal: parts.next()?.parse().ok()?,
        };
        parts.next().is_none().then_some(mark)
    }

    fn written(&self) -> String {
        format!("{}:{}:{}", self.last, self.turn_at, self.ordinal)
    }
}

/// The CLI conversations the store's sessions carried on, read through the
/// index the store keeps of them.
fn conversations(connection: &Connection) -> Result<HashSet<String>, rusqlite::Error> {
    let mut statement = connection.prepare(
        "SELECT json_extract(event, '$.backend_session') FROM events
         WHERE CASE WHEN json_valid(event) THEN json_extract(event, '$.type') END = 'session_meta'",
    )?;
    statement
        .query_map([], |row| row.get::<_, Option<String>>(0))?
        .filter_map(Result::transpose)
        .collect()
}

/// The turns of session `id` from the turn `from` names, and the first event
/// of the last of them.
fn session(
    connection: &Connection,
    id: i64,
    from: &Mark,
) -> Result<(Vec<Turn>, i64), rusqlite::Error> {
    let mut statement = connection.prepare(
        "SELECT seq, event FROM events
         WHERE session_id = ?1 AND seq >= ?2 AND json_valid(event)
         AND json_extract(event, '$.type')
             IN ('user_message', 'usage', 'tool_call_start', 'file_change')
         ORDER BY seq",
    )?;
    let rows = statement.query_map(params![id, from.turn_at], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut turns: Vec<Turn> = Vec::new();
    let mut turn_at = from.turn_at;
    for row in rows {
        let (seq, text) = row?;
        if text.len() > LONGEST_EVENT {
            continue;
        }
        let Ok(event) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let kind = event.get("type").and_then(Value::as_str);
        if kind == Some("user_message") && !turns.last().is_some_and(Turn::is_empty) {
            if !turns.is_empty() {
                turn_at = seq;
            }
            turns.push(Turn::default());
            continue;
        }
        if turns.is_empty() {
            turns.push(Turn::default());
        }
        let Some(turn) = turns.last_mut() else {
            continue;
        };
        match kind {
            Some("usage") => {
                if let Some(model) = event.get("model").and_then(Value::as_str) {
                    turn.spend(
                        model,
                        [
                            counted(&event, "input"),
                            counted(&event, "output"),
                            counted(&event, "cache_write"),
                            counted(&event, "cache_read"),
                        ],
                    );
                }
            }
            Some("tool_call_start") => {
                let tool = event
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let input = event
                    .get("input")
                    .and_then(Value::as_str)
                    .and_then(|input| serde_json::from_str(input).ok())
                    .unwrap_or(Value::Null);
                turn.calls.push(Call {
                    tool: tool.to_owned(),
                    input,
                });
            }
            Some("file_change") => turn.changes.extend(change(&event)),
            _ => {}
        }
    }
    Ok((turns, turn_at))
}

/// The change to a file of the project's a `file_change` event records.
fn change(event: &Value) -> Option<Change> {
    let scope = event.get("scope").and_then(Value::as_str);
    if scope.is_some_and(|scope| scope != "project") {
        return None;
    }
    let path = event.get("path").and_then(Value::as_str)?;
    let lines = |key: &str| event.get(key).and_then(Value::as_u64);
    Some(Change {
        path: path.to_owned(),
        lines: lines("added").zip(lines("removed")),
    })
}

/// The count `key` of `event` holds, none where it holds no count.
fn counted(event: &Value, key: &str) -> u64 {
    event.get(key).and_then(Value::as_u64).unwrap_or_default()
}
