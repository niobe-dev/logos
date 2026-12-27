// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A repository's graph read back from the index where it was kept, and
//! built and kept where it was not, beside the files it was read from,
//! each read back only once an answer asks for it.
//!
//! A graph is kept under the key [`super::kept`] makes of everything it is
//! built from, so a file changed since, a compiler run since or another
//! build of Logos names another key and has the graph built again: one
//! kept is never read back for files it was not built from.

use std::cell::OnceCell;
use std::fmt;
use std::path::Path;

use niobe_logos_core::{RepoPath, Sha256};
use niobe_logos_index::{Index, IndexError, Snapshot};
use niobe_logos_syntax::{FileItems, Languages};

use super::kept::{self, RunNamed};
use super::{Files, Graph, GraphError, Loaded, content_now, load};

/// Where a graph came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Came {
    /// Read back from the index, kept there for these very files.
    Kept,
    /// Built from what the index holds of the files.
    Built,
}

/// The files a graph was built from, as the index holds them, each file's
/// parts read back from its store the first time they are asked for.
#[derive(Debug)]
pub struct Warm<'i> {
    index: &'i Index,
    snapshot: Snapshot,
    /// What the syntax tier read of each of the snapshot's files, by place
    /// in it: unset until asked for, `None` where its store is gone or does
    /// not read back.
    read: Vec<OnceCell<Option<FileItems>>>,
    compiled: Vec<(RepoPath, Sha256)>,
    came: Came,
}

impl Warm<'_> {
    /// Where the graph came from.
    #[must_use]
    pub const fn came(&self) -> Came {
        self.came
    }
}

impl Files for Warm<'_> {
    fn items(&self, path: &RepoPath) -> Option<&FileItems> {
        let at = self
            .snapshot
            .files
            .binary_search_by(|file| file.path.cmp(path))
            .ok()?;
        let file = self.snapshot.files.get(at)?;
        self.read
            .get(at)?
            .get_or_init(|| {
                self.index
                    .stored(&file.content, &file.parser, &file.place)
                    .ok()
                    .flatten()
                    .and_then(|facts| FileItems::decode(&facts).ok())
            })
            .as_ref()
    }

    fn compiled_now(&self, path: &RepoPath) -> Option<bool> {
        let (_, content) = self
            .compiled
            .iter()
            .find(|(compiled, _)| compiled == path)?;
        Some(content_now(&self.snapshot, path) == Some(*content))
    }
}

/// Why a graph could be neither read back nor built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WarmError {
    /// The index could not be read.
    Index(IndexError),
    /// What it holds made no graph.
    Graph(GraphError),
}

impl fmt::Display for WarmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Index(error) => error.fmt(f),
            Self::Graph(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for WarmError {}

impl From<IndexError> for WarmError {
    fn from(error: IndexError) -> Self {
        Self::Index(error)
    }
}

impl From<GraphError> for WarmError {
    fn from(error: GraphError) -> Self {
        Self::Graph(error)
    }
}

/// The graph of the repository at `root` as `index` last indexed it,
/// read back where it was kept for these files and built and kept where
/// not, its uses resolved by `languages`; `None` where it was never
/// indexed.
///
/// A graph that cannot be kept is built again next time and answers all
/// the same, so a failure to keep one is not this read's failure.
pub fn warm<'i>(
    index: &'i Index,
    root: &Path,
    languages: &Languages,
) -> Result<Option<(Warm<'i>, Graph)>, WarmError> {
    let Some(snapshot) = index.snapshot(root)? else {
        return Ok(None);
    };
    let runs = index.precise_runs(root)?;
    let named = runs.iter().map(|run| RunNamed {
        indexer: &run.indexer,
        tool: &run.tool,
        taken: run.taken,
    });
    if let Some(key) = kept::key(&snapshot, named, languages)
        && let Some(bytes) = index.kept_graph(root, &key)?
        && let Some((graph, compiled)) = kept::decode(&bytes)
    {
        let read = snapshot.files.iter().map(|_| OnceCell::new()).collect();
        let warm = Warm {
            index,
            snapshot,
            read,
            compiled,
            came: Came::Kept,
        };
        return Ok(Some((warm, graph)));
    }
    let Some(loaded) = load(index, root)? else {
        return Ok(None);
    };
    let graph = loaded.graph(languages)?;
    let compiled: Vec<(RepoPath, Sha256)> = loaded
        .documents
        .iter()
        .map(|(path, content, _)| (path.clone(), *content))
        .collect();
    let named = loaded.runs.iter().map(|run| RunNamed {
        indexer: &run.indexer,
        tool: &run.tool,
        taken: run.taken,
    });
    if let Some(key) = kept::key(&loaded.snapshot, named, languages) {
        let _ = index.keep_graph(root, &key, &kept::encode(&graph, &compiled));
    }
    Ok(Some((built(index, loaded, compiled), graph)))
}

/// The files of `loaded`, each already read.
fn built(index: &Index, loaded: Loaded, compiled: Vec<(RepoPath, Sha256)>) -> Warm<'_> {
    let Loaded {
        snapshot, items, ..
    } = loaded;
    let read: Vec<OnceCell<Option<FileItems>>> =
        snapshot.files.iter().map(|_| OnceCell::new()).collect();
    for (path, _, items) in items {
        let at = snapshot
            .files
            .binary_search_by(|file| file.path.cmp(&path))
            .ok();
        if let Some(cell) = at.and_then(|at| read.get(at)) {
            let _ = cell.set(Some(items));
        }
    }
    Warm {
        index,
        snapshot,
        read,
        compiled,
        came: Came::Built,
    }
}
