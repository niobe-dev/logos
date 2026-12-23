// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The work each part of the tree as it stands saw: each commit read put on
//! the part it changed — followed through the renames and moves since, and
//! where that part is gone, on the narrowest part still there that held it
//! — then counted per type of work, the part's own and with everything
//! under it.
//!
//! Lines add up the tree. Commits do not: a commit is counted once on each
//! part however many of the parts under it it changed, so a module's count
//! is of the commits that changed it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use niobe_logos_core::node::{Total, Tree};
use niobe_logos_core::work::{Changes, CodeChanges, WorkType};
use niobe_logos_core::{NodeId, NonEmpty, RepoPath, Symbol};
use niobe_logos_index::HistoryCommit;

use crate::history::History;

/// A commit read, as the work it did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    /// What was read of it.
    pub commit: HistoryCommit,
    /// The type of work its subject states.
    pub work: WorkType,
}

/// The work each part saw.
#[derive(Debug, Clone)]
pub struct Worked {
    done: Vec<Done>,
    /// Each commit's changes, by the part of the tree they were put on.
    placed: Vec<Vec<(NodeId, u64, u64)>>,
    own: BTreeMap<NodeId, Seen>,
    all: BTreeMap<NodeId, Seen>,
    total: usize,
}

/// The commits a part saw and their lines, per type of work.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Seen {
    by_work: BTreeMap<WorkType, (BTreeSet<usize>, u64, u64)>,
}

impl Total for Seen {
    fn add(&mut self, other: &Self) {
        for (work, (commits, added, removed)) in &other.by_work {
            let mine = self.by_work.entry(*work).or_default();
            mine.0.extend(commits.iter().copied());
            mine.1 = mine.1.saturating_add(*added);
            mine.2 = mine.2.saturating_add(*removed);
        }
    }
}

impl Seen {
    fn changes(&self) -> CodeChanges {
        let mut changes = CodeChanges::default();
        for (work, (commits, added, removed)) in &self.by_work {
            changes.add(&CodeChanges::one(
                *work,
                Changes {
                    commits: u64::try_from(commits.len()).unwrap_or(u64::MAX),
                    added: *added,
                    removed: *removed,
                },
            ));
        }
        changes
    }
}

/// A commit that changed a part, and the lines it changed there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Touched<'a> {
    /// The commit.
    pub done: &'a Done,
    /// Lines it added to the part and the parts under it.
    pub added: u64,
    /// Lines it removed from them.
    pub removed: u64,
}

impl Worked {
    /// The work `history` did on the parts of `tree`.
    #[must_use]
    pub fn new(tree: &Tree, history: &History) -> Self {
        let done: Vec<Done> = history
            .commits
            .iter()
            .map(|commit| Done {
                work: WorkType::of_subject(&commit.subject),
                commit: commit.clone(),
            })
            .collect();
        let mut aliases: HashMap<String, String> = HashMap::new();
        let mut placed = Vec::with_capacity(done.len());
        let mut own: BTreeMap<NodeId, Seen> = BTreeMap::new();
        for (at, one) in done.iter().enumerate() {
            for (old, new) in &one.commit.moves {
                let now = aliases.get(new).cloned().unwrap_or_else(|| new.clone());
                aliases.insert(old.clone(), now);
            }
            let mut rows: BTreeMap<NodeId, (u64, u64)> = BTreeMap::new();
            for part in &one.commit.parts {
                let node = placed_on(tree, &part.node, &part.file, &aliases);
                let row = rows.entry(node).or_default();
                row.0 = row.0.saturating_add(part.added);
                row.1 = row.1.saturating_add(part.removed);
            }
            for (node, (added, removed)) in &rows {
                let mine = own
                    .entry(node.clone())
                    .or_default()
                    .by_work
                    .entry(one.work)
                    .or_default();
                mine.0.insert(at);
                mine.1 = mine.1.saturating_add(*added);
                mine.2 = mine.2.saturating_add(*removed);
            }
            placed.push(
                rows.into_iter()
                    .map(|(node, (added, removed))| (node, added, removed))
                    .collect(),
            );
        }
        let all = tree.rolled_up(&own).unwrap_or_default();
        Self {
            done,
            placed,
            own,
            all,
            total: history.total,
        }
    }

    /// The work on `node` alone, the parts under it left out.
    #[must_use]
    pub fn own(&self, node: &NodeId) -> CodeChanges {
        self.own.get(node).map(Seen::changes).unwrap_or_default()
    }

    /// The work on `node` and everything under it.
    #[must_use]
    pub fn all(&self, node: &NodeId) -> CodeChanges {
        self.all.get(node).map(Seen::changes).unwrap_or_default()
    }

    /// How many commits were read.
    #[must_use]
    pub fn read(&self) -> usize {
        self.done.len()
    }

    /// How many commits there are, merges left out.
    #[must_use]
    pub const fn total(&self) -> usize {
        self.total
    }

    /// The oldest commit read, where any was.
    #[must_use]
    pub fn oldest(&self) -> Option<&Done> {
        self.done.last()
    }

    /// The commits that changed `node` or a part under it, newest first,
    /// with the lines each changed there.
    #[must_use]
    pub fn touching(&self, tree: &Tree, node: &NodeId) -> Vec<Touched<'_>> {
        let mut under: HashMap<&NodeId, bool> = HashMap::new();
        let mut found = Vec::new();
        for (done, rows) in self.done.iter().zip(&self.placed) {
            let mut added = 0_u64;
            let mut removed = 0_u64;
            let mut hit = false;
            for (part, part_added, part_removed) in rows {
                let inside = *under
                    .entry(part)
                    .or_insert_with(|| is_under(tree, part, node));
                if inside {
                    hit = true;
                    added = added.saturating_add(*part_added);
                    removed = removed.saturating_add(*part_removed);
                }
            }
            if hit {
                found.push(Touched {
                    done,
                    added,
                    removed,
                });
            }
        }
        found
    }
}

/// Whether `part` is `node` or under it in `tree`.
fn is_under(tree: &Tree, part: &NodeId, node: &NodeId) -> bool {
    let mut at = Some(part);
    while let Some(id) = at {
        if id == node {
            return true;
        }
        at = tree.get(id).and_then(|found| found.parent());
    }
    false
}

/// The part of `tree` a change to `node`, in `file`, at a commit is put on:
/// the part it is now, through `aliases`, where the tree holds it; else the
/// narrowest part around it the tree still holds in the same file; else the
/// file, or the nearest folder around it the tree holds.
pub(crate) fn placed_on(
    tree: &Tree,
    node: &str,
    file: &str,
    aliases: &HashMap<String, String>,
) -> NodeId {
    let now = |written: &str| {
        aliases
            .get(written)
            .cloned()
            .unwrap_or_else(|| written.to_owned())
    };
    let file_now = RepoPath::new(&now(file)).ok();
    let node_now = now(node);
    if let Ok(symbol) = Symbol::parse(&node_now) {
        let id = NodeId::from(symbol.clone());
        if tree.get(&id).is_some() {
            return id;
        }
        let file_id = file_now.clone().map(NodeId::Path);
        for around in enclosing(&symbol) {
            let id = NodeId::from(around);
            if tree.get(&id).is_some()
                && file_id
                    .as_ref()
                    .is_some_and(|file| is_under(tree, &id, file))
            {
                return id;
            }
        }
    } else if let Ok(path) = RepoPath::new(&node_now) {
        return nearest(tree, path);
    }
    match file_now {
        Some(path) => nearest(tree, path),
        None => NodeId::Path(RepoPath::root()),
    }
}

/// The symbols around `symbol`, the narrowest first.
fn enclosing(symbol: &Symbol) -> Vec<Symbol> {
    let descriptors: Vec<_> = symbol.descriptors().iter().cloned().collect();
    (1..descriptors.len())
        .rev()
        .filter_map(|keep| {
            let kept = NonEmpty::from_vec(descriptors.get(..keep)?.to_vec())?;
            Symbol::new(symbol.manager(), symbol.package(), kept).ok()
        })
        .collect()
}

/// `path`, or the nearest folder around it, that `tree` holds; the root
/// where none is.
fn nearest(tree: &Tree, path: RepoPath) -> NodeId {
    let mut at = Some(path);
    while let Some(path) = at {
        let id = NodeId::Path(path.clone());
        if tree.get(&id).is_some() {
            return id;
        }
        at = path.parent();
    }
    NodeId::Path(RepoPath::root())
}

#[cfg(test)]
mod tests {
    use super::*;
    use niobe_logos_core::NodeKind;
    use niobe_logos_core::node::Node;

    fn id(written: &str) -> NodeId {
        match Symbol::parse(written) {
            Ok(symbol) => NodeId::from(symbol),
            Err(_) => {
                NodeId::Path(RepoPath::new(written).unwrap_or_else(|_| unreachable!("a path")))
            }
        }
    }

    /// The root, `src`, `src/lib.rs` and the module `outer` inside it,
    /// holding the function `kept`.
    fn tree() -> Tree {
        let nodes = [
            ("", NodeKind::Folder, None),
            ("src", NodeKind::Folder, Some("")),
            ("src/lib.rs", NodeKind::File, Some("src")),
            (
                "cargo units . outer/",
                NodeKind::Namespace,
                Some("src/lib.rs"),
            ),
            (
                "cargo units . outer/kept().",
                NodeKind::Function,
                Some("cargo units . outer/"),
            ),
        ];
        Tree::new(
            nodes
                .into_iter()
                .map(|(written, kind, parent)| {
                    let node_id = match written {
                        "" => NodeId::Path(RepoPath::root()),
                        _ => id(written),
                    };
                    let parent = parent.map(|parent| match parent {
                        "" => NodeId::Path(RepoPath::root()),
                        _ => id(parent),
                    });
                    Node::new(node_id, kind, parent).unwrap_or_else(|_| unreachable!("a node"))
                })
                .collect(),
        )
        .unwrap_or_else(|_| unreachable!("a tree"))
    }

    #[test]
    fn a_change_to_a_part_since_gone_lands_on_the_narrowest_part_still_there_around_it() {
        let tree = tree();
        let none = HashMap::new();
        assert_eq!(
            placed_on(&tree, "cargo units . outer/kept().", "src/lib.rs", &none),
            id("cargo units . outer/kept().")
        );
        assert_eq!(
            placed_on(&tree, "cargo units . outer/gone().", "src/lib.rs", &none),
            id("cargo units . outer/")
        );
        assert_eq!(
            placed_on(&tree, "cargo units . other/gone().", "src/lib.rs", &none),
            id("src/lib.rs"),
            "nothing around it is left, so the file"
        );
        assert_eq!(
            placed_on(&tree, "src/gone.rs", "src/gone.rs", &none),
            id("src"),
            "a file since gone, the folder it was in"
        );
    }

    #[test]
    fn a_change_to_a_part_since_moved_lands_where_it_is_now() {
        let tree = tree();
        let moved = HashMap::from([
            (
                "cargo units . time/hours().".to_owned(),
                "cargo units . outer/kept().".to_owned(),
            ),
            ("src/time.rs".to_owned(), "src/lib.rs".to_owned()),
        ]);
        assert_eq!(
            placed_on(&tree, "cargo units . time/hours().", "src/time.rs", &moved),
            id("cargo units . outer/kept().")
        );
        assert_eq!(
            placed_on(&tree, "src/time.rs", "src/time.rs", &moved),
            id("src/lib.rs")
        );
    }
}
