// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! What each commit changed, part by part, as a reader of history found it,
//! kept by the commit's name: a commit never changes, so what was found of
//! it is found again only where the reader changes.

use std::collections::{HashMap, HashSet};
use std::fmt;

use niobe_logos_core::CommitId;
use rusqlite::{Transaction, TransactionBehavior, params};

use crate::{Index, IndexError};

/// A commit as a reader of history found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryCommit {
    /// Its full name.
    pub id: CommitId,
    /// Its author's name, as written.
    pub author: String,
    /// When it was authored, in seconds since 1970.
    pub at: i64,
    /// Its subject line, as written.
    pub subject: String,
    /// Each part it changed, in the reader's order.
    pub parts: Vec<HistoryPart>,
    /// Each part it moved or renamed: the part as it was named before, and
    /// as it is named after.
    pub moves: Vec<(String, String)>,
    /// Why what it changed could not be read, where it could not; it then
    /// changed no part as far as the index knows.
    pub unread: Option<String>,
}

/// A part a commit changed, and how much.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryPart {
    /// The part, by its node as the reader writes it.
    pub node: String,
    /// The file it was in at that commit, from the repository's root.
    pub file: String,
    /// Lines the commit added to it.
    pub added: u64,
    /// Lines the commit removed from it.
    pub removed: u64,
}

impl Index {
    /// What `reader` found of each of `ids`, in the order given; `None` for
    /// one it has not read.
    pub fn history(
        &self,
        reader: &str,
        ids: &[CommitId],
    ) -> Result<Vec<Option<HistoryCommit>>, IndexError> {
        let wanted: HashSet<&str> = ids.iter().map(CommitId::as_str).collect();
        let mut found: HashMap<String, HistoryCommit> = HashMap::new();
        let read = |what: &dyn fmt::Display| self.failed("read the history", what);
        let mut statement = self
            .connection
            .prepare(
                "SELECT commit_id, author, at, subject, unread FROM history_commits
                 WHERE reader = ?1",
            )
            .map_err(|error| read(&error))?;
        let rows = statement
            .query_map(params![reader], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Option<String>>(4)?,
                ))
            })
            .map_err(|error| read(&error))?;
        for row in rows {
            let (id, author, at, subject, unread) = row.map_err(|error| read(&error))?;
            if !wanted.contains(id.as_str()) {
                continue;
            }
            let commit = CommitId::new(&id).map_err(|_| self.corrupt("a commit's name"))?;
            found.insert(
                id,
                HistoryCommit {
                    id: commit,
                    author,
                    at,
                    subject,
                    parts: Vec::new(),
                    moves: Vec::new(),
                    unread,
                },
            );
        }
        self.history_parts(reader, &mut found)?;
        self.history_moves(reader, &mut found)?;
        Ok(ids.iter().map(|id| found.remove(id.as_str())).collect())
    }

    fn history_parts(
        &self,
        reader: &str,
        found: &mut HashMap<String, HistoryCommit>,
    ) -> Result<(), IndexError> {
        let read = |what: &dyn fmt::Display| self.failed("read the history's parts", what);
        let mut statement = self
            .connection
            .prepare(
                "SELECT commit_id, node, file, added, removed FROM history_parts
                 WHERE reader = ?1 ORDER BY commit_id, place",
            )
            .map_err(|error| read(&error))?;
        let rows = statement
            .query_map(params![reader], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            })
            .map_err(|error| read(&error))?;
        for row in rows {
            let (id, node, file, added, removed) = row.map_err(|error| read(&error))?;
            if let Some(commit) = found.get_mut(&id) {
                commit.parts.push(HistoryPart {
                    node,
                    file,
                    added: u64::try_from(added).map_err(|_| self.corrupt("a count"))?,
                    removed: u64::try_from(removed).map_err(|_| self.corrupt("a count"))?,
                });
            }
        }
        Ok(())
    }

    fn history_moves(
        &self,
        reader: &str,
        found: &mut HashMap<String, HistoryCommit>,
    ) -> Result<(), IndexError> {
        let read = |what: &dyn fmt::Display| self.failed("read the history's moves", what);
        let mut statement = self
            .connection
            .prepare(
                "SELECT commit_id, old, new FROM history_moves
                 WHERE reader = ?1 ORDER BY commit_id, place",
            )
            .map_err(|error| read(&error))?;
        let rows = statement
            .query_map(params![reader], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|error| read(&error))?;
        for row in rows {
            let (id, old, new) = row.map_err(|error| read(&error))?;
            if let Some(commit) = found.get_mut(&id) {
                commit.moves.push((old, new));
            }
        }
        Ok(())
    }

    /// Keeps what `reader` found of `commits`, in one transaction, over what
    /// it found of them before.
    pub fn save_history(
        &mut self,
        reader: &str,
        commits: &[HistoryCommit],
    ) -> Result<(), IndexError> {
        let path = self.path.clone();
        let failed = |what: &dyn fmt::Display| IndexError::Sqlite {
            path: path.clone(),
            doing: "save the history",
            why: what.to_string(),
        };
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| failed(&error))?;
        write_history(&transaction, reader, commits).map_err(|error| failed(&error))?;
        transaction.commit().map_err(|error| failed(&error))
    }
}

fn write_history(
    transaction: &Transaction<'_>,
    reader: &str,
    commits: &[HistoryCommit],
) -> Result<(), rusqlite::Error> {
    let mut forget = [
        transaction.prepare("DELETE FROM history_parts WHERE reader = ?1 AND commit_id = ?2")?,
        transaction.prepare("DELETE FROM history_moves WHERE reader = ?1 AND commit_id = ?2")?,
    ];
    let mut commit_row = transaction.prepare(
        "INSERT OR REPLACE INTO history_commits (reader, commit_id, author, at, subject, unread)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    let mut part_row = transaction.prepare(
        "INSERT INTO history_parts (reader, commit_id, place, node, file, added, removed)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?;
    let mut move_row = transaction.prepare(
        "INSERT INTO history_moves (reader, commit_id, place, old, new)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for commit in commits {
        let id = commit.id.as_str();
        for statement in &mut forget {
            statement.execute(params![reader, id])?;
        }
        commit_row.execute(params![
            reader,
            id,
            commit.author,
            commit.at,
            commit.subject,
            commit.unread
        ])?;
        for (place, part) in commit.parts.iter().enumerate() {
            part_row.execute(params![
                reader,
                id,
                i64::try_from(place).unwrap_or(i64::MAX),
                part.node,
                part.file,
                i64::try_from(part.added).unwrap_or(i64::MAX),
                i64::try_from(part.removed).unwrap_or(i64::MAX),
            ])?;
        }
        for (place, (old, new)) in commit.moves.iter().enumerate() {
            move_row.execute(params![
                reader,
                id,
                i64::try_from(place).unwrap_or(i64::MAX),
                old,
                new
            ])?;
        }
    }
    Ok(())
}
