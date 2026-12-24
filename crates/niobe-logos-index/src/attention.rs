// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! What each turn an agent took in a repository spent, per model, the
//! places its calls worked on and the files its edits changed, as read from
//! where the turn was recorded.
//!
//! A source is one record of turns — a Niobe session, a transcript the CLI
//! kept — named as its reader names it, with a mark the reader reads again
//! to say where it left off. The index keeps what was read and never reads a
//! source itself; a turn read again replaces what was kept of it.

use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};

use crate::{Index, IndexError};

/// One model's tokens in a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spent {
    /// The model, as the record names it.
    pub model: String,
    /// Input tokens read fresh.
    pub input: u64,
    /// Output tokens written.
    pub output: u64,
    /// Input tokens written to the cache.
    pub cache_write: u64,
    /// Input tokens read from the cache.
    pub cache_read: u64,
}

/// A turn: what it spent and where its calls worked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttentionTurn {
    /// Where it comes in its source, from 0.
    pub ordinal: u64,
    /// What each model spent, a model once.
    pub spent: Vec<Spent>,
    /// Each place a call worked on, a place once for each call that worked
    /// there.
    pub places: Vec<AttentionPlace>,
    /// Each file an edit changed, once for each edit.
    pub changes: Vec<AttentionChange>,
}

/// A file an edit changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttentionChange {
    /// The file, from the repository's root; none where it is outside the
    /// checkout or not a file git lists.
    pub file: Option<String>,
    /// The lines it added and removed, where the record said enough to
    /// count them.
    pub lines: Option<(u64, u64)>,
}

/// A place a call worked on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttentionPlace {
    /// The part, file or folder, by its node as the reader writes it.
    pub node: String,
    /// The file or folder it was in, from the repository's root.
    pub file: String,
}

/// What was read of a source since it was last read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttentionRead {
    /// The source, as its reader names it.
    pub source: String,
    /// Where the reader left off, for it to read again.
    pub mark: String,
    /// The turns read, each replacing what was kept of a turn of its
    /// ordinal; every turn kept from `from` on is dropped first.
    pub turns: Vec<AttentionTurn>,
    /// The first ordinal read again.
    pub from: u64,
}

/// A kept turn and the source it was read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptTurn {
    /// The source.
    pub source: String,
    /// The turn.
    pub turn: AttentionTurn,
}

impl Index {
    /// Where the reader of each source of the repository at `root` left off.
    pub fn attention_marks(&self, root: &Path) -> Result<HashMap<String, String>, IndexError> {
        let key = root.as_os_str().as_encoded_bytes();
        let read = |what: &dyn fmt::Display| self.failed("read the attention read", what);
        let mut statement = self
            .connection
            .prepare(
                "SELECT source, mark FROM attention_sources
                 JOIN repositories ON repositories.id = attention_sources.repository
                 WHERE root = ?1",
            )
            .map_err(|error| read(&error))?;
        statement
            .query_map(params![key], |row| Ok((row.get(0)?, row.get(1)?)))
            .and_then(Iterator::collect)
            .map_err(|error| read(&error))
    }

    /// Every turn kept of the repository at `root`, by source and ordinal.
    pub fn attention(&self, root: &Path) -> Result<Vec<KeptTurn>, IndexError> {
        let key = root.as_os_str().as_encoded_bytes();
        let read = |what: &dyn fmt::Display| self.failed("read the attention", what);
        let Some(id) = self
            .connection
            .query_row(
                "SELECT id FROM repositories WHERE root = ?1",
                params![key],
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map_err(|error| read(&error))?
        else {
            return Ok(Vec::new());
        };
        let mut turns: Vec<KeptTurn> = Vec::new();
        let mut at: HashMap<(String, u64), usize> = HashMap::new();
        let mut place = |source: String, ordinal: u64, turns: &mut Vec<KeptTurn>| {
            *at.entry((source.clone(), ordinal)).or_insert_with(|| {
                turns.push(KeptTurn {
                    source,
                    turn: AttentionTurn {
                        ordinal,
                        spent: Vec::new(),
                        places: Vec::new(),
                        changes: Vec::new(),
                    },
                });
                turns.len() - 1
            })
        };
        let mut spent = self
            .connection
            .prepare(
                "SELECT source, ordinal, model, input, output, cache_write, cache_read
                 FROM attention_spent WHERE repository = ?1 ORDER BY source, ordinal, model",
            )
            .map_err(|error| read(&error))?;
        let rows = spent
            .query_map(params![id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    Spent {
                        model: row.get(2)?,
                        input: count(row.get(3)?),
                        output: count(row.get(4)?),
                        cache_write: count(row.get(5)?),
                        cache_read: count(row.get(6)?),
                    },
                ))
            })
            .map_err(|error| read(&error))?;
        for row in rows {
            let (source, ordinal, spent) = row.map_err(|error| read(&error))?;
            let index = place(source, count(ordinal), &mut turns);
            turns[index].turn.spent.push(spent);
        }
        let mut places = self
            .connection
            .prepare(
                "SELECT source, ordinal, node, file FROM attention_places
                 WHERE repository = ?1 ORDER BY source, ordinal, place",
            )
            .map_err(|error| read(&error))?;
        let rows = places
            .query_map(params![id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    AttentionPlace {
                        node: row.get(2)?,
                        file: row.get(3)?,
                    },
                ))
            })
            .map_err(|error| read(&error))?;
        for row in rows {
            let (source, ordinal, node) = row.map_err(|error| read(&error))?;
            let index = place(source, count(ordinal), &mut turns);
            turns[index].turn.places.push(node);
        }
        let mut changes = self
            .connection
            .prepare(
                "SELECT source, ordinal, file, added, removed FROM attention_changes
                 WHERE repository = ?1 ORDER BY source, ordinal, change",
            )
            .map_err(|error| read(&error))?;
        let rows = changes
            .query_map(params![id], |row| {
                let added: Option<i64> = row.get(3)?;
                let removed: Option<i64> = row.get(4)?;
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    AttentionChange {
                        file: row.get(2)?,
                        lines: added.zip(removed).map(|(a, r)| (count(a), count(r))),
                    },
                ))
            })
            .map_err(|error| read(&error))?;
        for row in rows {
            let (source, ordinal, change) = row.map_err(|error| read(&error))?;
            let index = place(source, count(ordinal), &mut turns);
            turns[index].turn.changes.push(change);
        }
        turns.sort_by(|a, b| {
            (a.source.as_str(), a.turn.ordinal).cmp(&(b.source.as_str(), b.turn.ordinal))
        });
        Ok(turns)
    }

    /// Keeps what was read of each source of the repository at `root`, in
    /// one transaction. A repository never indexed is refused.
    pub fn save_attention(
        &mut self,
        root: &Path,
        read: &[AttentionRead],
    ) -> Result<(), IndexError> {
        let path = self.path.clone();
        let failed = |what: &dyn fmt::Display| IndexError::Sqlite {
            path: path.clone(),
            doing: "save the attention",
            why: what.to_string(),
        };
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| failed(&error))?;
        let key = root.as_os_str().as_encoded_bytes();
        let id: Option<i64> = transaction
            .query_row(
                "SELECT id FROM repositories WHERE root = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| failed(&error))?;
        let Some(id) = id else {
            return Err(IndexError::Unindexed {
                root: root.to_path_buf(),
            });
        };
        write_attention(&transaction, id, read).map_err(|error| failed(&error))?;
        transaction.commit().map_err(|error| failed(&error))
    }
}

/// A count SQLite holds as a signed integer; a negative one, which nothing
/// writes, reads as none.
fn count(stored: i64) -> u64 {
    u64::try_from(stored).unwrap_or_default()
}

/// A count as SQLite holds it, the largest it can where it is larger.
fn stored(count: u64) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}

fn write_attention(
    transaction: &Transaction<'_>,
    id: i64,
    read: &[AttentionRead],
) -> Result<(), rusqlite::Error> {
    let mut forget_spent = transaction.prepare(
        "DELETE FROM attention_spent WHERE repository = ?1 AND source = ?2 AND ordinal >= ?3",
    )?;
    let mut forget_places = transaction.prepare(
        "DELETE FROM attention_places WHERE repository = ?1 AND source = ?2 AND ordinal >= ?3",
    )?;
    let mut forget_changes = transaction.prepare(
        "DELETE FROM attention_changes WHERE repository = ?1 AND source = ?2 AND ordinal >= ?3",
    )?;
    let mut mark = transaction.prepare(
        "INSERT INTO attention_sources (repository, source, mark) VALUES (?1, ?2, ?3)
         ON CONFLICT (repository, source) DO UPDATE SET mark = excluded.mark",
    )?;
    let mut spent = transaction.prepare(
        "INSERT INTO attention_spent
         (repository, source, ordinal, model, input, output, cache_write, cache_read)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT (repository, source, ordinal, model) DO UPDATE SET
         input = input + excluded.input, output = output + excluded.output,
         cache_write = cache_write + excluded.cache_write,
         cache_read = cache_read + excluded.cache_read",
    )?;
    let mut place = transaction.prepare(
        "INSERT INTO attention_places (repository, source, ordinal, place, node, file)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    let mut change = transaction.prepare(
        "INSERT INTO attention_changes (repository, source, ordinal, change, file, added, removed)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?;
    for source in read {
        let from = stored(source.from);
        forget_spent.execute(params![id, source.source, from])?;
        forget_places.execute(params![id, source.source, from])?;
        forget_changes.execute(params![id, source.source, from])?;
        mark.execute(params![id, source.source, source.mark])?;
        for turn in &source.turns {
            let ordinal = stored(turn.ordinal);
            for model in &turn.spent {
                spent.execute(params![
                    id,
                    source.source,
                    ordinal,
                    model.model,
                    stored(model.input),
                    stored(model.output),
                    stored(model.cache_write),
                    stored(model.cache_read),
                ])?;
            }
            for (at, node) in turn.places.iter().enumerate() {
                let at = u64::try_from(at).unwrap_or(u64::MAX);
                place.execute(params![
                    id,
                    source.source,
                    ordinal,
                    stored(at),
                    node.node,
                    node.file
                ])?;
            }
            for (at, one) in turn.changes.iter().enumerate() {
                let at = u64::try_from(at).unwrap_or(u64::MAX);
                change.execute(params![
                    id,
                    source.source,
                    ordinal,
                    stored(at),
                    one.file,
                    one.lines.map(|(added, _)| stored(added)),
                    one.lines.map(|(_, removed)| stored(removed)),
                ])?;
            }
        }
    }
    Ok(())
}
