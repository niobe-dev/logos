// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The reports `code-proof` left in the repository, placed on the tree as
//! the index reads it now: each on the functions it checked, standing while
//! they read as the run read them, and brought in by the commit that first
//! added it, where one did.

use std::collections::{HashMap, HashSet};

use niobe_logos_cli::freshness::Now;
use niobe_logos_cli::graph::Loaded;
use niobe_logos_cli::proofs::{self, Report, Reports};
use niobe_logos_core::node::Tree;
use niobe_logos_core::{NodeId, RepoPath, Sha256};
use niobe_logos_repo::Root;
use niobe_logos_syntax::FileItems;

use crate::origin::{Origin, Origins};
use crate::{Failure, Place as Here, deciding, failed};

/// A report on one part, and how that part stands against what the run
/// checked.
pub(crate) struct Proven<'a> {
    pub(crate) report: &'a Report,
    pub(crate) node: NodeId,
    /// How the part stands, in words.
    pub(crate) stands: String,
    /// Whether it reads as the run read it; none where that is not known.
    pub(crate) unchanged: Option<bool>,
    /// Where the report came from: the commit that first added it and
    /// whose that was, or that no commit on the way to the one checked out
    /// did.
    pub(crate) origin: Origin,
}

/// Every run's report in the repository, its source named by a file the
/// index holds.
pub(crate) fn read(here: &Here, loaded: &Loaded) -> Result<Reports, Failure> {
    let held: HashSet<&RepoPath> = loaded.files().map(|(path, _)| path).collect();
    let root = Root::open(&here.root).map_err(failed)?;
    Ok(proofs::read(&root, &|path| held.contains(path)))
}

/// Each report of `reports` on each part it is on; a report whose source
/// the index does not hold on the root, standing nowhere it can be said.
pub(crate) fn placed<'a>(
    here: &Here,
    loaded: &Loaded,
    reports: &'a Reports,
) -> Result<Vec<Proven<'a>>, Failure> {
    let files: HashMap<&RepoPath, &FileItems> = loaded.files().collect();
    let contents: HashMap<&RepoPath, &Sha256> = loaded
        .snapshot()
        .files
        .iter()
        .map(|file| (&file.path, &file.content))
        .collect();
    let now = Now::new(loaded.files());
    let introduced = introduced(here, reports)?;
    let mut proven = Vec::new();
    for report in &reports.reports {
        let brought = introduced.of(&report.path);
        let Some((source, file)) = report
            .source
            .as_ref()
            .and_then(|source| files.get(source).map(|file| (source, *file)))
        else {
            proven.push(Proven {
                report,
                node: NodeId::Path(RepoPath::root()),
                stands: "not known: it names no file the index holds".to_owned(),
                unchanged: None,
                origin: brought,
            });
            continue;
        };
        let file_now = proofs::file_as_it_was(report, contents.get(source).copied());
        for placed in proofs::placed(report, file, &here.languages) {
            let (stands, unchanged) = match &placed.anchor {
                Some(anchor) => {
                    let freshness = anchor
                        .freshness(&now.seen(anchor, |path| deciding::on_disk(&here.root, path)));
                    (
                        deciding::standing(anchor.part(), &freshness),
                        Some(deciding::unchanged(&freshness)),
                    )
                }
                None => by_file(file_now, &placed.node, source),
            };
            proven.push(Proven {
                report,
                node: placed.node,
                stands,
                unchanged,
                origin: brought.clone(),
            });
        }
    }
    Ok(proven)
}

/// How a part the run kept no copy of stands, by its file's bytes.
fn by_file(file_now: Option<bool>, node: &NodeId, source: &RepoPath) -> (String, Option<bool>) {
    let is_file = *node == NodeId::Path(source.clone());
    match (file_now, is_file) {
        (Some(true), _) => ("as it was: its file holds the bytes the run checked".to_owned(), Some(true)),
        (Some(false), true) => ("its file changed since".to_owned(), Some(false)),
        (Some(false), false) => (
            "its file changed since, and the run kept no copy of it to say whether the function did"
                .to_owned(),
            None,
        ),
        (None, _) => (
            "not known: the run kept no copy of its source and named no hash of it".to_owned(),
            None,
        ),
    }
}

/// Where each report came from; nothing asked of git where there are none.
fn introduced(here: &Here, reports: &Reports) -> Result<Origins, Failure> {
    if reports.reports.is_empty() {
        return Ok(Origins::default());
    }
    let runs = RepoPath::new(proofs::RUNS).map_err(failed)?;
    Origins::read(here.git.as_ref(), &here.root, &runs)
}

/// The reports on `level` and every part under it, the part itself first,
/// then by part and run.
pub(crate) fn under<'a, 'b>(
    tree: &Tree,
    level: &NodeId,
    proven: &'b [Proven<'a>],
) -> Vec<&'b Proven<'a>> {
    let mut found: Vec<&Proven<'a>> = proven
        .iter()
        .filter(|one| one.node == *level || tree.child_holding(level, &one.node).is_some())
        .collect();
    found.sort_by(|one, other| {
        (one.node != *level, one.node.to_string(), &one.report.run).cmp(&(
            other.node != *level,
            other.node.to_string(),
            &other.report.run,
        ))
    });
    found
}
