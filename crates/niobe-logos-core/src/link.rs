// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! How the parts of the code use one another, and those uses rolled up to
//! the links between the parts one level shows.
//!
//! A use is read at the finest part an analysis can name — a function
//! calling a function — and shown at whatever level a person is looking at:
//! the folders under the root, the files of one folder. A link between two
//! parts is every use from inside one to inside the other.

use std::collections::BTreeMap;
use std::fmt;

use crate::label::Label;
use crate::node::{NodeId, NodeKind, Tree};

/// What one part does with another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LinkKind {
    /// Calls it.
    Calls,
    /// Names it without calling it: a type in a signature, a constant read.
    References,
    /// Brings its name into scope.
    Imports,
    /// Implements it, as a type implements a trait or an interface.
    Implements,
    /// Passes a value to it, as a call's argument binds to a parameter.
    Passes,
}

/// How a use is known.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Known {
    /// Read from an analysis that resolved the name, such as a compiler's.
    Exact,
    /// Guessed by the rule named, from the text alone, and possibly wrong.
    BestEffort(Label),
}

/// One use of a part by another, at the finest parts an analysis named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    /// The part using.
    pub from: NodeId,
    /// The part used.
    pub to: NodeId,
    /// What the use does.
    pub kind: LinkKind,
    /// How it is known.
    pub known: Known,
    /// The way the name came to where it is used.
    pub route: Route,
    /// The line of the file holding `from` the use is written on, counted
    /// from 1; `None` where what read it named no line.
    pub line: Option<usize>,
}

/// The way a name came to where it is used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// Written with a path to where the part is, or brought in from there.
    Direct,
    /// Written with a path through this namespace or file, which is not
    /// where the part is: a re-export, or a module that gathers others.
    Through(NodeId),
    /// No path names it, as a method called on a value names none; the use
    /// says nothing of the way, so it neither makes a link pass through a
    /// part nor keeps it from doing so.
    Unwritten,
}

/// Every use from inside one part to inside another, as one level shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    from: NodeId,
    to: NodeId,
    uses: u64,
    exact: u64,
    by_kind: BTreeMap<LinkKind, u64>,
    direct: u64,
    passed: BTreeMap<NodeId, u64>,
    through: Option<NodeId>,
}

impl Link {
    /// The part the uses come from.
    #[must_use]
    pub const fn from(&self) -> &NodeId {
        &self.from
    }

    /// The part they reach.
    #[must_use]
    pub const fn to(&self) -> &NodeId {
        &self.to
    }

    /// How many uses the link stands for; never zero.
    #[must_use]
    pub const fn uses(&self) -> u64 {
        self.uses
    }

    /// How many of them an analysis resolved exactly. The link is as sure
    /// as its least sure use, so it is exact only where this is all of them.
    #[must_use]
    pub const fn exact(&self) -> u64 {
        self.exact
    }

    /// Whether every use behind the link was resolved exactly.
    #[must_use]
    pub const fn is_exact(&self) -> bool {
        self.exact == self.uses
    }

    /// How many uses of each kind, a kind with none left out.
    #[must_use]
    pub const fn by_kind(&self) -> &BTreeMap<LinkKind, u64> {
        &self.by_kind
    }

    /// How many uses behind the link were written with a path straight to
    /// where their part is.
    #[must_use]
    pub const fn direct(&self) -> u64 {
        self.direct
    }

    /// Each part a use behind the link was written through, with how many
    /// were; a use with no path written ([`Route::Unwritten`]) is in none.
    #[must_use]
    pub const fn passed(&self) -> &BTreeMap<NodeId, u64> {
        &self.passed
    }

    /// The part the uses behind the link were brought in through: the
    /// narrowest part holding every part one of them was written through,
    /// where at least one was and none came directly, and where that part is
    /// under the level and neither end of the link, either of which says
    /// nothing of the way. A use with no path written says nothing either.
    #[must_use]
    pub const fn through(&self) -> Option<&NodeId> {
        self.through.as_ref()
    }
}

/// Why uses could not be rolled up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkError {
    /// A use, or the level, names a part the tree does not hold.
    Unknown(NodeId),
    /// A use comes from a folder, which holds no code to use anything with.
    FromFolder(NodeId),
}

impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(id) => write!(f, "{id} is not in the tree"),
            Self::FromFolder(id) => write!(f, "a use comes from the folder {id}"),
        }
    }
}

impl std::error::Error for LinkError {}

impl Tree {
    /// The links between the children of `level`, each every use from inside
    /// one to inside another, ordered by the two parts. A use inside one
    /// child, or from or to a part outside `level`, is no link at this level,
    /// and nor is a value passed to a parameter, which the call passing it
    /// already counts between the same two parts.
    ///
    /// A use naming a part the tree does not hold is refused rather than
    /// dropped, since the counts would no longer be every use handed in.
    pub fn links_at(&self, level: &NodeId, uses: &[Use]) -> Result<Vec<Link>, LinkError> {
        self.known(level)?;
        let mut links: BTreeMap<(NodeId, NodeId), Link> = BTreeMap::new();
        for one in uses {
            self.check(one)?;
            if one.kind == LinkKind::Passes {
                continue;
            }
            let ends = (
                self.child_holding(level, &one.from),
                self.child_holding(level, &one.to),
            );
            let (Some(from), Some(to)) = ends else {
                continue;
            };
            if from.id() == to.id() {
                continue;
            }
            let key = (from.id().clone(), to.id().clone());
            match links.get_mut(&key) {
                Some(link) => link.add(one),
                None => {
                    links.insert(key.clone(), Link::first(key, one));
                }
            }
        }
        Ok(links
            .into_values()
            .map(|mut link| {
                link.through = self.passed_through(level, &link);
                link
            })
            .collect())
    }

    /// The part `link`'s uses passed through, as [`Link::through`] says.
    fn passed_through(&self, level: &NodeId, link: &Link) -> Option<NodeId> {
        if link.direct > 0 {
            return None;
        }
        let mut parts = link.passed.keys();
        let first = parts.next()?;
        let mut holding = self.get(first)?.id();
        for part in parts {
            holding = self.holding_both(holding, part)?.id();
        }
        let under_level = self.child_holding(level, holding).is_some();
        (under_level && holding != &link.from && holding != &link.to).then(|| holding.clone())
    }

    /// A use whose every part is in the tree and which comes from code.
    fn check(&self, one: &Use) -> Result<(), LinkError> {
        let from = self.known(&one.from)?;
        self.known(&one.to)?;
        if let Route::Through(part) = &one.route {
            self.known(part)?;
        }
        if from == NodeKind::Folder {
            return Err(LinkError::FromFolder(one.from.clone()));
        }
        Ok(())
    }

    /// The kind of the part `id` names, where the tree holds it.
    fn known(&self, id: &NodeId) -> Result<NodeKind, LinkError> {
        self.get(id)
            .map(crate::node::Node::kind)
            .ok_or_else(|| LinkError::Unknown(id.clone()))
    }
}

impl Link {
    /// The link one use makes between the two parts it joins.
    fn first((from, to): (NodeId, NodeId), one: &Use) -> Self {
        let mut link = Self {
            from,
            to,
            uses: 0,
            exact: 0,
            by_kind: BTreeMap::new(),
            direct: 0,
            passed: BTreeMap::new(),
            through: None,
        };
        link.add(one);
        link
    }

    /// Counts one more use in.
    fn add(&mut self, one: &Use) {
        self.uses = self.uses.saturating_add(1);
        if one.known == Known::Exact {
            self.exact = self.exact.saturating_add(1);
        }
        let kind = self.by_kind.entry(one.kind).or_insert(0);
        *kind = kind.saturating_add(1);
        match &one.route {
            Route::Direct => self.direct = self.direct.saturating_add(1),
            Route::Through(part) => {
                let passed = self.passed.entry(part.clone()).or_insert(0);
                *passed = passed.saturating_add(1);
            }
            Route::Unwritten => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Known, Link, LinkError, LinkKind, Route, Use};
    use crate::label::Label;
    use crate::node::{Node, NodeId, NodeKind, Tree};
    use crate::path::RepoPath;
    use crate::symbol::Symbol;

    fn path(written: &str) -> NodeId {
        NodeId::Path(RepoPath::new(written).expect("a plain path"))
    }

    fn symbol(written: &str) -> NodeId {
        NodeId::from(Symbol::parse(written).expect("a symbol in the form"))
    }

    fn node(id: &NodeId, kind: NodeKind, parent: Option<&NodeId>) -> Node {
        Node::new(id.clone(), kind, parent.cloned()).expect("the node is named as its kind is")
    }

    /// `codegen/emit.rs` with `emit()`, `mir/mod.rs` re-exporting
    /// `mir/facts.rs` with `Facts`, and `types/check.rs` with `check()`.
    struct Repo {
        tree: Tree,
        emit: NodeId,
        mir_mod: NodeId,
        facts: NodeId,
        check: NodeId,
    }

    fn repo() -> Repo {
        let root = path("");
        let [codegen, mir, types] = [path("codegen"), path("mir"), path("types")];
        let emit_rs = path("codegen/emit.rs");
        let mir_mod = path("mir/mod.rs");
        let facts_rs = path("mir/facts.rs");
        let check_rs = path("types/check.rs");
        let emit = symbol("cargo example . codegen/emit/emit().");
        let facts = symbol("cargo example . mir/facts/Facts#");
        let check = symbol("cargo example . types/check/check().");
        let tree = Tree::new(vec![
            node(&root, NodeKind::Folder, None),
            node(&codegen, NodeKind::Folder, Some(&root)),
            node(&mir, NodeKind::Folder, Some(&root)),
            node(&types, NodeKind::Folder, Some(&root)),
            node(&emit_rs, NodeKind::File, Some(&codegen)),
            node(&mir_mod, NodeKind::File, Some(&mir)),
            node(&facts_rs, NodeKind::File, Some(&mir)),
            node(&check_rs, NodeKind::File, Some(&types)),
            node(&emit, NodeKind::Function, Some(&emit_rs)),
            node(&facts, NodeKind::Type, Some(&facts_rs)),
            node(&check, NodeKind::Function, Some(&check_rs)),
        ])
        .expect("the nodes make a tree");
        Repo {
            tree,
            emit,
            mir_mod,
            facts,
            check,
        }
    }

    fn exact(from: &NodeId, to: &NodeId, kind: LinkKind, via: Option<&NodeId>) -> Use {
        let route = via.map_or(Route::Direct, |part| Route::Through(part.clone()));
        Use {
            from: from.clone(),
            to: to.clone(),
            kind,
            known: Known::Exact,
            route,
            line: None,
        }
    }

    fn guessed(from: &NodeId, to: &NodeId, kind: LinkKind) -> Use {
        Use {
            known: Known::BestEffort(Label::new("same-name").expect("a plain label")),
            ..exact(from, to, kind, None)
        }
    }

    fn pair(link: &Link) -> (&NodeId, &NodeId) {
        (link.from(), link.to())
    }

    #[test]
    fn uses_roll_up_to_one_link_per_pair_of_children_with_their_counts() {
        let repo = repo();
        let uses = [
            exact(
                &repo.emit,
                &repo.facts,
                LinkKind::Calls,
                Some(&repo.mir_mod),
            ),
            exact(
                &repo.emit,
                &repo.facts,
                LinkKind::References,
                Some(&repo.mir_mod),
            ),
            guessed(&repo.emit, &repo.check, LinkKind::Calls),
            exact(&repo.facts, &repo.check, LinkKind::Calls, None),
        ];
        let links = repo
            .tree
            .links_at(&path(""), &uses)
            .expect("every use is in the tree");
        let pairs: Vec<_> = links.iter().map(pair).collect();
        assert_eq!(
            pairs,
            [
                (&path("codegen"), &path("mir")),
                (&path("codegen"), &path("types")),
                (&path("mir"), &path("types")),
            ]
        );
        let to_mir = &links[0];
        assert_eq!(
            (to_mir.uses(), to_mir.exact(), to_mir.is_exact()),
            (2, 2, true)
        );
        assert_eq!(to_mir.by_kind().get(&LinkKind::Calls), Some(&1));
        assert_eq!(to_mir.by_kind().get(&LinkKind::References), Some(&1));
        assert_eq!(to_mir.by_kind().get(&LinkKind::Imports), None);
        let to_types = &links[1];
        assert_eq!(
            (to_types.uses(), to_types.exact(), to_types.is_exact()),
            (1, 0, false)
        );
    }

    #[test]
    fn a_link_passes_through_a_part_only_where_every_use_behind_it_does() {
        let repo = repo();
        let all_through = [
            exact(
                &repo.emit,
                &repo.facts,
                LinkKind::Calls,
                Some(&repo.mir_mod),
            ),
            exact(
                &repo.emit,
                &repo.facts,
                LinkKind::Calls,
                Some(&repo.mir_mod),
            ),
        ];
        let links = repo
            .tree
            .links_at(&path(""), &all_through)
            .expect("in the tree");
        assert_eq!(links[0].through(), Some(&repo.mir_mod));
        let one_direct = [
            all_through[0].clone(),
            exact(&repo.emit, &repo.facts, LinkKind::Calls, None),
        ];
        let links = repo
            .tree
            .links_at(&path(""), &one_direct)
            .expect("in the tree");
        assert_eq!(links[0].through(), None);
    }

    #[test]
    fn uses_through_two_parts_pass_through_the_narrowest_part_holding_both() {
        let repo = repo();
        let mir_facts = path("mir/facts.rs");
        let through = |part: &NodeId| exact(&repo.emit, &repo.check, LinkKind::Calls, Some(part));
        let both_in_mir = [
            through(&repo.mir_mod),
            through(&mir_facts),
            through(&mir_facts),
        ];
        let links = repo
            .tree
            .links_at(&path(""), &both_in_mir)
            .expect("in the tree");
        assert_eq!(links[0].through(), Some(&path("mir")));
        assert_eq!(
            links[0].passed().iter().collect::<Vec<_>>(),
            [(&mir_facts, &2), (&repo.mir_mod, &1)]
        );
        assert_eq!(links[0].direct(), 0);
        let only_the_root_holds_both = [through(&repo.mir_mod), through(&path("codegen/emit.rs"))];
        let links = repo
            .tree
            .links_at(&path(""), &only_the_root_holds_both)
            .expect("in the tree");
        assert_eq!(links[0].through(), None);
        let into_the_end_itself = [exact(
            &repo.emit,
            &repo.facts,
            LinkKind::Calls,
            Some(&path("mir")),
        )];
        let links = repo
            .tree
            .links_at(&path(""), &into_the_end_itself)
            .expect("in the tree");
        assert_eq!(
            links[0].through(),
            None,
            "a link to mir through mir says nothing"
        );
    }

    #[test]
    fn a_use_with_no_path_written_neither_makes_a_link_pass_through_nor_keeps_it_from_it() {
        let repo = repo();
        let unwritten = Use {
            route: Route::Unwritten,
            ..exact(&repo.emit, &repo.facts, LinkKind::Calls, None)
        };
        let through = exact(
            &repo.emit,
            &repo.facts,
            LinkKind::References,
            Some(&repo.mir_mod),
        );
        let level = path("");
        let mixed = [unwritten.clone(), through, unwritten.clone()];
        let links = repo.tree.links_at(&level, &mixed).expect("in the tree");
        assert_eq!(links[0].through(), Some(&repo.mir_mod));
        assert_eq!(links[0].uses(), 3);
        let links = repo
            .tree
            .links_at(&level, &[unwritten.clone(), unwritten])
            .expect("in the tree");
        assert_eq!(links[0].through(), None);
    }

    #[test]
    fn a_use_inside_one_child_or_outside_the_level_is_no_link_there() {
        let repo = repo();
        let uses = [
            exact(&repo.emit, &repo.facts, LinkKind::Calls, None),
            exact(&repo.facts, &repo.check, LinkKind::Calls, None),
        ];
        assert_eq!(repo.tree.links_at(&path("mir"), &uses), Ok(Vec::new()));
        let inside = [exact(&repo.emit, &repo.emit, LinkKind::Calls, None)];
        assert_eq!(repo.tree.links_at(&path(""), &inside), Ok(Vec::new()));
    }

    #[test]
    fn a_value_passed_with_a_call_is_counted_once_as_the_call() {
        let repo = repo();
        let uses = [
            exact(&repo.emit, &repo.check, LinkKind::Calls, None),
            exact(&repo.emit, &repo.check, LinkKind::Passes, None),
        ];

        let links = repo.tree.links_at(&path(""), &uses).expect("in the tree");

        assert_eq!(links.len(), 1);
        assert_eq!(links[0].uses(), 1);
    }

    #[test]
    fn a_use_naming_a_part_the_tree_does_not_hold_is_refused_not_dropped() {
        let repo = repo();
        let stray = symbol("cargo example . gone().");
        let uses = [exact(&repo.emit, &stray, LinkKind::Calls, None)];
        assert_eq!(
            repo.tree.links_at(&path(""), &uses),
            Err(LinkError::Unknown(stray.clone()))
        );
        let through_stray = [exact(
            &repo.emit,
            &repo.check,
            LinkKind::Calls,
            Some(&stray),
        )];
        assert_eq!(
            repo.tree.links_at(&path(""), &through_stray),
            Err(LinkError::Unknown(stray.clone()))
        );
        assert_eq!(
            repo.tree.links_at(&stray, &[]),
            Err(LinkError::Unknown(stray))
        );
    }

    #[test]
    fn a_use_from_a_folder_is_refused() {
        let repo = repo();
        let uses = [exact(&path("mir"), &repo.check, LinkKind::Imports, None)];
        assert_eq!(
            repo.tree.links_at(&path(""), &uses),
            Err(LinkError::FromFolder(path("mir")))
        );
    }
}
