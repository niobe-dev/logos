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
//! Each takes the part's id, the graph already loaded and the files it was
//! built from — every file read back whole, or a kept graph's files each
//! read back as an answer asks for it — so a program holding the graph
//! answers without reading the repository again; naming a part, and
//! refusing a name several parts carry, is the caller's.

use std::collections::{BTreeMap, HashSet};

use niobe_logos_core::link::{Known as CoreKnown, LinkKind, Route, Use};
use niobe_logos_core::node::{NodeKind, Tree};
use niobe_logos_core::{NodeId, RepoPath};
use niobe_logos_proto::answer::{
    CardParameter, CardRead, Found, How, Known, Lines, Provenance, Ref, RefsRead, UsedBy, User,
};
use niobe_logos_syntax::{FileItems, Item, Parameter, Span};

use crate::graph::{Files, Graph};

/// The most parts a card names among those using it.
pub const USERS_SHOWN: usize = 5;

/// The most parts a text names that are listed.
pub const FOUND_SHOWN: usize = 50;

/// The most uses `refs` lists.
pub const REFS_SHOWN: usize = 200;

/// The most parameters a card lists.
pub const PARAMETERS_SHOWN: usize = 50;

/// The most characters of a signature an answer carries.
const SIGNATURE_MOST: usize = 2_000;

/// What a card of a part in a file whose language Logos reads no
/// parameters of does not say, and why.
const PARAMETERS_UNREAD: &str = "parameters and their types: Logos reads this language's parts \
     down to functions and types, and no further";

/// A kind of part in the word every answer names it by.
#[must_use]
pub const fn kind(kind: NodeKind) -> &'static str {
    match kind {
        NodeKind::Folder => "folder",
        NodeKind::File => "file",
        NodeKind::Namespace => "module",
        NodeKind::Type => "type",
        NodeKind::Function => "function",
        NodeKind::Parameter => "parameter",
    }
}

/// The card of the part `id` in `graph`, built from the `files` it was
/// built from; `None` where the graph holds no such part.
#[must_use]
pub fn card(files: &impl Files, graph: &Graph, id: &NodeId) -> Option<CardRead> {
    let tree = graph.tree();
    let node = tree.get(id)?;
    let file = file_of(tree, id);
    let read = file.as_ref().and_then(|path| read_in(files, path));
    let held = read.and_then(|(path, items)| held(items, id).map(|held| (path, held)));
    let uses = uses_into(tree, graph.uses(), id);
    let grade = Grade::of(files, graph, file.as_ref(), &uses);
    let parameters_read = read.and_then(|(_, items)| items.parameters());
    let unread = match node.kind() {
        NodeKind::Folder | NodeKind::File | NodeKind::Parameter => Vec::new(),
        NodeKind::Namespace | NodeKind::Type | NodeKind::Function => match parameters_read {
            Some(_) => Vec::new(),
            None => vec![PARAMETERS_UNREAD.to_owned()],
        },
    };
    let all: Vec<&Parameter> = match (node.kind(), id, read) {
        (NodeKind::Function, NodeId::Symbol(function), Some((_, items))) => items
            .parameters()
            .unwrap_or_default()
            .iter()
            .filter(|parameter| parameter.function() == function.as_ref())
            .collect(),
        _ => Vec::new(),
    };
    let parameters: Vec<CardParameter> = all
        .iter()
        .take(PARAMETERS_SHOWN)
        .filter_map(|parameter| {
            let (path, _) = read?;
            Some(CardParameter {
                part: parameter.symbol().to_string(),
                name: parameter.symbol().name().as_str().to_owned(),
                written: parameter.written().to_owned(),
                at: span_lines(path, parameter.span()),
            })
        })
        .collect();
    Some(CardRead {
        part: id.to_string(),
        kind: kind(node.kind()).to_owned(),
        name: node.name().to_owned(),
        parent: node.parent().map(ToString::to_string),
        at: held.map(|(path, held)| span_lines(path, held.span())),
        signature: held.map(|(_, held)| bounded(held.written())),
        provenance: Provenance::Derived,
        known: grade.known(),
        best_effort_because: grade.because,
        used_by: used_by(tree, &uses),
        parameters_left_out: all.len().saturating_sub(parameters.len()),
        parameters,
        unread,
    })
}

/// The parts a text names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    /// Those listed, [`FOUND_SHOWN`] at most.
    pub found: Vec<Found>,
    /// How many there are.
    pub total: usize,
}

/// The parts of `graph` whose name holds `text`, its letters' case aside:
/// a name that is the text first, then one starting with it, then the
/// rest, each in the order the parts' ids sort.
#[must_use]
pub fn named(files: &impl Files, graph: &Graph, text: &str) -> Named {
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
            let at = file_of(tree, id).and_then(|path| {
                let (path, items) = read_in(files, &path)?;
                held(items, id).map(|held| span_lines(path, held.span()))
            });
            Some(Found {
                part: id.to_string(),
                kind: kind(node.kind()).to_owned(),
                name: node.name().to_owned(),
                at,
                provenance: Provenance::Derived,
            })
        })
        .collect();
    Named { found, total }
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
pub fn refs(files: &impl Files, graph: &Graph, id: &NodeId) -> Option<RefsRead> {
    let tree = graph.tree();
    let node = tree.get(id)?;
    let uses = uses_into(tree, graph.uses(), id);
    let grade = Grade::of(files, graph, file_of(tree, id).as_ref(), &uses);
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

/// Every use of `id` or of a part under it from a part outside it, but a
/// value passed to a parameter under it, which rides on the call to it
/// already counted.
fn uses_into<'a>(tree: &Tree, uses: &'a [Use], id: &NodeId) -> Vec<&'a Use> {
    let under = under(tree, id);
    uses.iter()
        .filter(|one| one.kind != LinkKind::Passes || &one.to == id)
        .filter(|one| under.contains(&one.to) && !under.contains(&one.from))
        .collect()
}

/// `id` and every part under it, gathered once so that each use's ends
/// are looked up rather than each walked up the tree.
fn under<'t>(tree: &'t Tree, id: &'t NodeId) -> HashSet<&'t NodeId> {
    let mut under = HashSet::from([id]);
    let mut walk = vec![id];
    while let Some(at) = walk.pop() {
        for child in tree.children(at) {
            under.insert(child.id());
            walk.push(child.id());
        }
    }
    under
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
    let mut counts = [0_u64; 5];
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
            LinkKind::Passes => 4,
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
    let [calls, references, imports, implements, passes] = counts;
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
        passes,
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
            LinkKind::Passes => How::Passes,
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
    fn of(files: &impl Files, graph: &Graph, file: Option<&RepoPath>, uses: &[&Use]) -> Self {
        let mut because = Vec::new();
        if let Some(file) = file {
            match files.compiled_now(file) {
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

/// What the syntax read of the file at `path`.
fn read_in<'a>(files: &'a impl Files, path: &'a RepoPath) -> Option<(&'a RepoPath, &'a FileItems)> {
    files.items(path).map(|items| (path, items))
}

/// A part of a file as the syntax read it: an item, or a function's
/// parameter.
#[derive(Clone, Copy)]
enum Held<'a> {
    Item(&'a Item),
    Parameter(&'a Parameter),
}

impl Held<'_> {
    const fn span(&self) -> &Span {
        match self {
            Self::Item(item) => item.span(),
            Self::Parameter(parameter) => parameter.span(),
        }
    }

    /// Its signature, or the parameter as written.
    fn written(&self) -> &str {
        match self {
            Self::Item(item) => item.signature(),
            Self::Parameter(parameter) => parameter.written(),
        }
    }
}

/// The part `id` names among `items`.
fn held<'a>(items: &'a FileItems, id: &NodeId) -> Option<Held<'a>> {
    let NodeId::Symbol(symbol) = id else {
        return None;
    };
    let item = items
        .items()
        .iter()
        .find(|item| item.symbol() == symbol.as_ref())
        .map(Held::Item);
    item.or_else(|| {
        items
            .parameters()
            .unwrap_or_default()
            .iter()
            .find(|parameter| parameter.symbol() == symbol.as_ref())
            .map(Held::Parameter)
    })
}

/// Where `span` is in the file at `path`.
fn span_lines(path: &RepoPath, span: &Span) -> Lines {
    Lines {
        path: path.as_str().to_owned(),
        first: span.first_line(),
        last: span.last_line(),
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
