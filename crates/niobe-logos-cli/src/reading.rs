// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The reading answers: a part as a card, the parts a text names, and every
//! use of a part, each read off the code graph and saying where every fact
//! in it came from, whether it is exact or a best effort, and what it left
//! out.
//!
//! A use is exact where the compiler read the file it is written in as that
//! file is now. Who uses a part is everything found only where no file's
//! uses are the syntax tier's: a use written in such a file may be one the
//! text alone did not reach, so the answer says so rather than call the
//! count complete.
//!
//! Each takes the part's id and the graph already loaded, so a program
//! holding the graph answers without reading the repository again; naming
//! a part, and refusing a name several parts carry, is the caller's.

use std::collections::BTreeMap;

use niobe_logos_core::link::{Known as CoreKnown, LinkKind, Route, Use};
use niobe_logos_core::node::{NodeKind, Tree};
use niobe_logos_core::{NodeId, RepoPath};
use niobe_logos_proto::answer::{
    CardRead, FindRead, Found, How, Known, Lines, Provenance, Ref, RefsRead, UsedBy, User,
};
use niobe_logos_syntax::Item;

use crate::graph::{Graph, Loaded};

/// The most parts a card names among those using it.
pub const USERS_SHOWN: usize = 5;

/// The most parts `find` lists.
pub const FOUND_SHOWN: usize = 50;

/// The most uses `refs` lists.
pub const REFS_SHOWN: usize = 200;

/// The most characters of a signature an answer carries.
const SIGNATURE_MOST: usize = 2_000;

/// What no card says yet, and why: Logos reads a file's parts down to its
/// functions and types.
const PARAMETERS_UNREAD: &str =
    "parameters and their types: Logos reads parts down to functions and types, and no further";

/// A kind of part in the word every answer names it by.
#[must_use]
pub const fn kind(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Folder => "folder",
        NodeKind::File => "file",
        NodeKind::Namespace => "module",
        NodeKind::Type => "type",
        NodeKind::Function => "function",
    }
}

/// The card of the part `id` in `graph`, built from `loaded`; `None` where
/// the graph holds no such part.
#[must_use]
pub fn card(loaded: &Loaded, graph: &Graph, id: &NodeId) -> Option<CardRead> {
    let tree = graph.tree();
    let node = tree.get(id)?;
    let file = file_of(tree, id);
    let item = file.as_ref().and_then(|path| item_in(loaded, path, id));
    let uses = uses_into(tree, graph.uses(), id);
    let grade = Grade::of(loaded, graph, file.as_ref(), &uses);
    let unread = match node.kind().by_path() {
        true => Vec::new(),
        false => vec![PARAMETERS_UNREAD.to_owned()],
    };
    Some(CardRead {
        part: id.to_string(),
        kind: kind(node.kind()).to_owned(),
        name: node.name().to_owned(),
        parent: node.parent().map(ToString::to_string),
        at: item.map(|(path, item)| lines(path, item)),
        signature: item.map(|(_, item)| bounded(item.signature())),
        provenance: Provenance::Derived,
        known: grade.known(),
        best_effort_because: grade.because,
        used_by: used_by(tree, &uses),
        unread,
    })
}

/// The parts of `graph` whose name holds `text`, its letters' case aside:
/// a name that is the text first, then one starting with it, then the
/// rest, each in the order the parts' ids sort.
#[must_use]
pub fn find(loaded: &Loaded, graph: &Graph, text: &str) -> FindRead {
    let tree = graph.tree();
    let wanted = text.to_lowercase();
    let mut matched: Vec<(u8, &NodeId)> = Vec::new();
    let mut walk = vec![tree.root().id()];
    while let Some(at) = walk.pop() {
        for child in tree.children(at) {
            if let Some(rank) = rank(child.name(), &wanted) {
                matched.push((rank, child.id()));
            }
            walk.push(child.id());
        }
    }
    matched.sort();
    let total = matched.len();
    let found = matched
        .into_iter()
        .take(FOUND_SHOWN)
        .filter_map(|(_, id)| {
            let node = tree.get(id)?;
            let at = file_of(tree, id)
                .and_then(|path| item_in(loaded, &path, id).map(|(path, item)| lines(path, item)));
            Some(Found {
                part: id.to_string(),
                kind: kind(node.kind()).to_owned(),
                name: node.name().to_owned(),
                at,
                provenance: Provenance::Derived,
            })
        })
        .collect::<Vec<_>>();
    FindRead {
        text: text.to_owned(),
        left_out: total.saturating_sub(found.len()),
        total,
        found,
    }
}

/// Where a part named `name` ranks for the lowercased text `wanted`: 0
/// where the name is the text, a function's `()` aside, 1 where it starts
/// with it, 2 where it holds it, and `None` where it does not.
fn rank(name: &str, wanted: &str) -> Option<u8> {
    let name = name.to_lowercase();
    let bare = name.strip_suffix("()").unwrap_or(&name);
    match (bare == wanted || name == wanted, name.starts_with(wanted)) {
        (true, _) => Some(0),
        (false, true) => Some(1),
        (false, false) => name.contains(wanted).then_some(2),
    }
}

/// Every use of the part `id` in `graph`, from outside it, in the order of
/// the files and lines they are written on; `None` where the graph holds
/// no such part.
#[must_use]
pub fn refs(loaded: &Loaded, graph: &Graph, id: &NodeId) -> Option<RefsRead> {
    let tree = graph.tree();
    let node = tree.get(id)?;
    let uses = uses_into(tree, graph.uses(), id);
    let grade = Grade::of(loaded, graph, file_of(tree, id).as_ref(), &uses);
    let mut all: Vec<Ref> = uses.iter().map(|one| written(tree, one)).collect();
    all.sort_by(|one, other| {
        (&one.path, one.line, &one.from).cmp(&(&other.path, other.line, &other.from))
    });
    let total = all.len();
    let exact = uses
        .iter()
        .filter(|one| one.known == CoreKnown::Exact)
        .count();
    all.truncate(REFS_SHOWN);
    Some(RefsRead {
        part: id.to_string(),
        kind: kind(node.kind()).to_owned(),
        known: grade.known(),
        best_effort_because: grade.because,
        left_out: total.saturating_sub(all.len()),
        refs: all,
        total,
        exact,
    })
}

/// Every use of `id` or of a part under it from a part outside it.
fn uses_into<'a>(tree: &Tree, uses: &'a [Use], id: &NodeId) -> Vec<&'a Use> {
    uses.iter()
        .filter(|one| inside(tree, id, &one.to) && !inside(tree, id, &one.from))
        .collect()
}

/// Whether `id` is `part` or under it.
fn inside(tree: &Tree, part: &NodeId, id: &NodeId) -> bool {
    id == part || tree.child_holding(part, id).is_some()
}

/// The file holding `id`, or `id` itself where it is a file; `None` for a
/// folder.
fn file_of(tree: &Tree, id: &NodeId) -> Option<RepoPath> {
    let mut at = tree.get(id)?;
    loop {
        if let NodeId::Path(path) = at.id() {
            return match at.kind() {
                NodeKind::File => Some(path.clone()),
                _ => None,
            };
        }
        at = tree.get(at.parent()?)?;
    }
}

/// The parts using another, each with its uses counted, the most first.
fn used_by(tree: &Tree, uses: &[&Use]) -> UsedBy {
    let mut by_part: BTreeMap<&NodeId, (u64, u64)> = BTreeMap::new();
    let mut counts = [0_u64; 4];
    for one in uses {
        let (all, exact) = by_part.entry(&one.from).or_default();
        *all = all.saturating_add(1);
        if one.known == CoreKnown::Exact {
            *exact = exact.saturating_add(1);
        }
        let slot = match one.kind {
            LinkKind::Calls => 0,
            LinkKind::References => 1,
            LinkKind::Imports => 2,
            LinkKind::Implements => 3,
        };
        counts[slot] = counts[slot].saturating_add(1);
    }
    let parts = by_part.len();
    let mut ranked: Vec<(&NodeId, (u64, u64))> = by_part.into_iter().collect();
    ranked.sort_by(|(one, (one_uses, _)), (other, (other_uses, _))| {
        other_uses.cmp(one_uses).then_with(|| one.cmp(other))
    });
    let users: Vec<User> = ranked
        .into_iter()
        .take(USERS_SHOWN)
        .map(|(id, (all, exact))| User {
            part: id.to_string(),
            kind: tree
                .get(id)
                .map_or("part", |node| kind(node.kind()))
                .to_owned(),
            uses: all,
            exact,
            known: if exact == all {
                Known::Exact
            } else {
                Known::BestEffort
            },
            provenance: Provenance::Derived,
        })
        .collect();
    let [calls, references, imports, implements] = counts;
    let exact = uses
        .iter()
        .filter(|one| one.known == CoreKnown::Exact)
        .count() as u64;
    UsedBy {
        parts,
        uses: uses.len() as u64,
        exact,
        calls,
        references,
        imports,
        implements,
        provenance: Provenance::Derived,
        left_out: parts.saturating_sub(users.len()),
        users,
    }
}

/// One use as `refs` lists it.
fn written(tree: &Tree, one: &Use) -> Ref {
    let (known, rule) = match &one.known {
        CoreKnown::Exact => (Known::Exact, None),
        CoreKnown::BestEffort(label) => (Known::BestEffort, Some(label.as_str().to_owned())),
    };
    Ref {
        from: one.from.to_string(),
        how: match one.kind {
            LinkKind::Calls => How::Calls,
            LinkKind::References => How::References,
            LinkKind::Imports => How::Imports,
            LinkKind::Implements => How::Implements,
        },
        path: file_of(tree, &one.from).map(|path| path.as_str().to_owned()),
        line: one.line,
        known,
        rule,
        through: match &one.route {
            Route::Through(part) => Some(part.to_string()),
            Route::Direct | Route::Unwritten => None,
        },
        provenance: Provenance::Derived,
    }
}

/// Whether an answer made of uses of a part is exact, and why not where it
/// is not.
struct Grade {
    because: Vec<String>,
}

impl Grade {
    /// The grade of an answer about the part in the file at `file` made of
    /// `uses`: a best effort where the compiler did not read that file as
    /// it is now, where a use was read from the text alone, or where any
    /// file's uses were, since a use written there may have been missed.
    fn of(loaded: &Loaded, graph: &Graph, file: Option<&RepoPath>, uses: &[&Use]) -> Self {
        let mut because = Vec::new();
        if let Some(file) = file {
            match loaded.compiled_now(file) {
                Some(true) => {}
                Some(false) => because.push(format!(
                    "{} has changed since a compiler read it, so what it holds is read from the text alone",
                    file.as_str()
                )),
                None => because.push(format!(
                    "no compiler has read {}, so what it holds is read from the text alone",
                    file.as_str()
                )),
            }
        }
        let guessed = uses
            .iter()
            .filter(|one| one.known != CoreKnown::Exact)
            .count();
        match (guessed, uses.len()) {
            (0, _) => {}
            (1, 1) => because.push("its one use is read from the text alone".to_owned()),
            (guessed, all) if guessed == all => {
                because.push(format!(
                    "all {all} of its uses are read from the text alone"
                ));
            }
            (guessed, all) => because.push(format!(
                "{guessed} of its {all} uses {} read from the text alone",
                if guessed == 1 { "is" } else { "are" }
            )),
        }
        let unseen = graph.counts().best_effort;
        if unseen > 0 {
            because.push(format!(
                "{unseen} {} uses are read from the text alone, so a use written there may be missing",
                if unseen == 1 { "file's" } else { "files'" }
            ));
        }
        Self { because }
    }

    fn known(&self) -> Known {
        match self.because.is_empty() {
            true => Known::Exact,
            false => Known::BestEffort,
        }
    }
}

/// The part `id` as the syntax tier read it in the file at `path`, where
/// it is one inside that file.
fn item_in<'a>(
    loaded: &'a Loaded,
    path: &RepoPath,
    id: &NodeId,
) -> Option<(&'a RepoPath, &'a Item)> {
    let NodeId::Symbol(symbol) = id else {
        return None;
    };
    let (path, items) = loaded.files().find(|(held, _)| *held == path)?;
    let item = items
        .items()
        .iter()
        .find(|item| item.symbol() == symbol.as_ref())?;
    Some((path, item))
}

/// Where `item` is in the file at `path`.
fn lines(path: &RepoPath, item: &Item) -> Lines {
    Lines {
        path: path.as_str().to_owned(),
        first: item.span().first_line(),
        last: item.span().last_line(),
    }
}

/// `signature` cut to [`SIGNATURE_MOST`] characters, marked where it was
/// cut.
fn bounded(signature: &str) -> String {
    match signature.char_indices().nth(SIGNATURE_MOST) {
        Some((at, _)) => format!("{}…", &signature[..at]),
        None => signature.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::rank;

    #[test]
    fn a_name_that_is_the_text_ranks_before_one_opening_with_it_and_one_holding_it() {
        assert_eq!(rank("load()", "load"), Some(0));
        assert_eq!(rank("Load", "load"), Some(0));
        assert_eq!(rank("loaded", "load"), Some(1));
        assert_eq!(rank("unload", "load"), Some(2));
        assert_eq!(rank("read", "load"), None);
    }
}
