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
    way: Way,
}

/// The way the uses behind a link came, as far as they have been counted.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Way {
    /// None of them said.
    Unsaid,
    /// Every one that said came through this part.
    Through(NodeId),
    /// One came directly, or two came through different parts.
    Mixed,
}

impl Way {
    fn of(route: &Route) -> Self {
        match route {
            Route::Direct => Self::Mixed,
            Route::Through(part) => Self::Through(part.clone()),
            Route::Unwritten => Self::Unsaid,
        }
    }

    fn and(self, route: &Route) -> Self {
        match (self, Self::of(route)) {
            (Self::Mixed, _) | (_, Self::Mixed) => Self::Mixed,
            (Self::Unsaid, other) | (other, Self::Unsaid) => other,
            (Self::Through(one), Self::Through(two)) if one == two => Self::Through(one),
            (Self::Through(_), Self::Through(_)) => Self::Mixed,
        }
    }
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

    /// The part the uses behind the link were brought in through, where
    /// at least one says it was and every one that says how came through
    /// it; `None` where any came directly or through another part, or none
    /// says. A use with no path written ([`Route::Unwritten`]) says nothing.
    #[must_use]
    pub const fn through(&self) -> Option<&NodeId> {
        match &self.way {
            Way::Through(part) => Some(part),
            Way::Unsaid | Way::Mixed => None,
        }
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
    /// child, or from or to a part outside `level`, is no link at this level.
    ///
    /// A use naming a part the tree does not hold is refused rather than
    /// dropped, since the counts would no longer be every use handed in.
    pub fn links_at(&self, level: &NodeId, uses: &[Use]) -> Result<Vec<Link>, LinkError> {
        self.known(level)?;
        let mut links: BTreeMap<(NodeId, NodeId), Link> = BTreeMap::new();
        for one in uses {
            self.check(one)?;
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
        Ok(links.into_values().collect())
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
        Self {
            from,
            to,
            uses: 1,
            exact: u64::from(one.known == Known::Exact),
            by_kind: BTreeMap::from([(one.kind, 1)]),
            way: Way::of(&one.route),
        }
    }

    /// Counts one more use in, keeping the part passed through only while
    /// every use shares it.
    fn add(&mut self, one: &Use) {
        self.uses = self.uses.saturating_add(1);
        if one.known == Known::Exact {
            self.exact = self.exact.saturating_add(1);
        }
        let kind = self.by_kind.entry(one.kind).or_insert(0);
        *kind = kind.saturating_add(1);
        self.way = std::mem::replace(&mut self.way, Way::Mixed).and(&one.route);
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
