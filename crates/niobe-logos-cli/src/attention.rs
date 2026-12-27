// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The attention each part of the code has had: what each turn an agent
//! took in the repository spent, per model, shared out among the places its
//! calls worked on.
//!
//! Turns are read from where they were recorded — Niobe's store in the
//! repository (`niobe.rs`), and the `claude` CLI's own transcripts of the
//! sessions Niobe did not run (`claude.rs`) — with the places each call
//! named (`places.rs`), and kept in the index, never in the repository.
//! `shared.rs` shares each turn's tokens out over the tree as it stands
//! when asked.

pub mod claude;
pub mod niobe;
mod places;
pub mod shared;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;

use niobe_logos_core::RepoPath;
use niobe_logos_index::{AttentionChange, AttentionRead, AttentionTurn, Index, IndexError, Spent};
use serde_json::Value;

use places::Placer;

/// A tool call as it was recorded: the tool's name and its arguments.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    /// The tool, as the CLI names it: `Read`, `Edit`, `Bash`.
    pub tool: String,
    /// Its arguments, as the model wrote them.
    pub input: Value,
}

/// A file an agent's edit changed, as the session recorded it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The file, as the record names it: from the root the session ran in,
    /// or absolute.
    pub path: String,
    /// The lines added and removed, where the record said enough to count
    /// them.
    pub lines: Option<(u64, u64)>,
}

/// A turn as it was recorded: what each model spent, the calls made and the
/// files its edits changed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Turn {
    /// Each model's input, output, cache-write and cache-read tokens.
    pub spent: BTreeMap<String, [u64; 4]>,
    /// The calls, in the order made.
    pub calls: Vec<Call>,
    /// The files its edits changed, in the order changed.
    pub changes: Vec<Change>,
}

impl Turn {
    fn spend(&mut self, model: &str, tokens: [u64; 4]) {
        let kept = self.spent.entry(model.to_owned()).or_default();
        for (kept, more) in kept.iter_mut().zip(tokens) {
            *kept = kept.saturating_add(more);
        }
    }

    fn is_empty(&self) -> bool {
        self.spent.is_empty() && self.calls.is_empty() && self.changes.is_empty()
    }
}

/// What was read of one source since it was last read.
#[derive(Debug, Clone, PartialEq)]
pub struct Read {
    /// The source: `niobe:<session>` or `claude:<session>`.
    pub source: String,
    /// Where its reader left off.
    pub mark: String,
    /// The ordinal of its first turn read.
    pub from: u64,
    /// The turns read, from `from` on.
    pub turns: Vec<Turn>,
}

/// Where the CLI's config directory is, as the environment says.
#[derive(Debug, Clone, Default)]
pub struct Environment {
    /// `CLAUDE_CONFIG_DIR`.
    pub config: Option<OsString>,
    /// `HOME`.
    pub home: Option<OsString>,
}

impl Environment {
    /// The environment of this process.
    #[must_use]
    pub fn of_this_process() -> Self {
        Self {
            config: std::env::var_os("CLAUDE_CONFIG_DIR"),
            home: std::env::var_os("HOME"),
        }
    }
}

/// What a reading found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Brought {
    /// The sources read again.
    pub sources: usize,
    /// The turns read that spent tokens.
    pub turns: usize,
    /// Why Niobe's store could not be read, or read whole, where it could
    /// not.
    pub unread: Option<String>,
}

/// Reads every turn recorded of the repository at `root` since it was last
/// read into `index`, the places of its calls read against `listed`.
pub fn bring_up_to_date(
    root: &Path,
    listed: &[RepoPath],
    index: &mut Index,
    environment: &Environment,
) -> Result<Brought, IndexError> {
    let Some(snapshot) = index.snapshot(root)? else {
        return Ok(Brought::default());
    };
    let marks = index.attention_marks(root)?;
    let mark = |source: &str| marks.get(source).cloned();
    let (store, unread) = match niobe::read(root, listed, mark) {
        Ok(store) => {
            let partial = store.partial();
            (store, partial)
        }
        Err(why) => (niobe::Store::default(), Some(why.0)),
    };
    let mut read = store.read;
    if let Some(directory) =
        claude::directory(root, environment.config.clone(), environment.home.clone())
    {
        read.extend(claude::read(&directory, &store.conversations, mark));
    }
    let kept: Vec<AttentionRead> = {
        let mut placer = Placer::new(root, listed, &snapshot, index);
        read.iter()
            .map(|one| AttentionRead {
                source: one.source.clone(),
                mark: one.mark.clone(),
                from: one.from,
                turns: one
                    .turns
                    .iter()
                    .zip(one.from..)
                    .map(|(turn, ordinal)| kept_turn(&mut placer, turn, ordinal))
                    .collect(),
            })
            .collect()
    };
    let turns = kept
        .iter()
        .flat_map(|one| &one.turns)
        .filter(|turn| !turn.spent.is_empty())
        .count();
    index.save_attention(root, &kept)?;
    Ok(Brought {
        sources: kept.len(),
        turns,
        unread,
    })
}

fn kept_turn(placer: &mut Placer<'_>, turn: &Turn, ordinal: u64) -> AttentionTurn {
    AttentionTurn {
        ordinal,
        spent: turn
            .spent
            .iter()
            .map(|(model, [input, output, cache_write, cache_read])| Spent {
                model: model.clone(),
                input: *input,
                output: *output,
                cache_write: *cache_write,
                cache_read: *cache_read,
            })
            .collect(),
        places: turn
            .calls
            .iter()
            .flat_map(|call| placer.places(call))
            .collect(),
        changes: turn
            .changes
            .iter()
            .map(|change| AttentionChange {
                file: placer.file(&change.path),
                lines: change.lines,
            })
            .collect(),
    }
}
