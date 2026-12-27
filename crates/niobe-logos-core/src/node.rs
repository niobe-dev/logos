// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The parts of a codebase and the tree they make.
//!
//! Folders and files are the levels in nearly every language, so they are
//! the levels here, whatever a language calls them; inside a file are the
//! lower-level parts — namespaces, types and functions. Every figure Logos
//! shows on a part is its own plus everything under it, which
//! [`Tree::rolled_up`] works out once for the whole tree.

use std::collections::BTreeMap;
use std::fmt;

use crate::path::RepoPath;
use crate::symbol::Symbol;

/// What kind of part a node is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeKind {
    /// A folder, the repository's root among them.
    Folder,
    /// A file.
    File,
    /// A namespace inside a file, such as a Rust `mod { … }` written inline.
    Namespace,
    /// A struct, enum, union, trait, class, interface or type alias.
    Type,
    /// A function or a method.
    Function,
    /// A parameter of a function, named by its symbol under the function's
    /// and holding nothing.
    Parameter,
}

impl NodeKind {
    /// Whether a node of this kind may hold one of `child`'s.
    #[must_use]
    pub const fn holds(self, child: Self) -> bool {
        match self {
            Self::Folder => matches!(child, Self::Folder | Self::File),
            Self::File | Self::Namespace => {
                matches!(child, Self::Namespace | Self::Type | Self::Function)
            }
            Self::Type => matches!(child, Self::Type | Self::Function),
            Self::Function => matches!(child, Self::Type | Self::Function | Self::Parameter),
            Self::Parameter => false,
        }
    }

    /// Whether a node of this kind is named by its path rather than a
    /// symbol.
    #[must_use]
    pub const fn by_path(self) -> bool {
        matches!(self, Self::Folder | Self::File)
    }
}

/// Which part a node is: a folder or file by its path, anything inside a
/// file by its symbol.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeId {
    /// A folder or a file.
    Path(RepoPath),
    /// A namespace, a type or a function. Boxed, since an id keys every map
    /// of the graph and a path is a fraction of a symbol's size.
    Symbol(Box<Symbol>),
}

impl From<RepoPath> for NodeId {
    fn from(path: RepoPath) -> Self {
        Self::Path(path)
    }
}

impl From<Symbol> for NodeId {
    fn from(symbol: Symbol) -> Self {
        Self::Symbol(Box::new(symbol))
    }
}

impl fmt::Display for NodeId {
    /// The path as git writes it or the symbol in its form. Neither holds a
    /// control character, which their constructors refuse.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Path(path) => f.write_str(path.as_str()),
            Self::Symbol(symbol) => write!(f, "{symbol}"),
        }
    }
}

/// A part of the codebase: which it is, what kind, and the part holding it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    id: NodeId,
    kind: NodeKind,
    parent: Option<NodeId>,
}

impl Node {
    /// A node, where `id` names a part of `kind`: a path for a folder or a
    /// file, a symbol for anything inside a file. `parent` is `None` for the
    /// root of a tree alone.
    pub fn new(id: NodeId, kind: NodeKind, parent: Option<NodeId>) -> Result<Self, NodeError> {
        let by_path = matches!(id, NodeId::Path(_));
        if by_path != kind.by_path() {
            return Err(NodeError::Named { kind });
        }
        Ok(Self { id, kind, parent })
    }

    /// Which part this is.
    #[must_use]
    pub const fn id(&self) -> &NodeId {
        &self.id
    }

    /// What kind of part it is.
    #[must_use]
    pub const fn kind(&self) -> NodeKind {
        self.kind
    }

    /// The part holding it, or `None` for the root.
    #[must_use]
    pub const fn parent(&self) -> Option<&NodeId> {
        self.parent.as_ref()
    }

    /// The part's own name: a path's last part, empty for the root, or a
    /// symbol's last descriptor's name.
    #[must_use]
    pub fn name(&self) -> &str {
        match &self.id {
            NodeId::Path(path) => path.name().unwrap_or(""),
            NodeId::Symbol(symbol) => symbol.name().as_str(),
        }
    }
}

/// Why a node could not be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeError {
    /// A folder or a file named by a symbol, or a part inside a file named
    /// by a path.
    Named {
        /// The kind the node was to be.
        kind: NodeKind,
    },
}

impl fmt::Display for NodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Named { kind } if kind.by_path() => {
                write!(f, "a {kind:?} is named by its path, not a symbol")
            }
            Self::Named { kind } => write!(f, "a {kind:?} is named by a symbol, not a path"),
        }
    }
}

impl std::error::Error for NodeError {}

/// A figure that adds up the tree: tokens, lines changed, a count.
///
/// Adding saturates: a figure never wraps, it stops at its largest value.
pub trait Total: Clone + Default {
    /// Adds `other` into this figure.
    fn add(&mut self, other: &Self);
}

impl Total for u64 {
    fn add(&mut self, other: &Self) {
        *self = self.saturating_add(*other);
    }
}

/// The parts of a codebase as one tree: one root, each other part held by
/// exactly one that may hold it, no cycle. Checked once, when it is built.
#[derive(Debug, Clone)]
pub struct Tree {
    nodes: Vec<Node>,
    index: BTreeMap<NodeId, usize>,
    children: Vec<Vec<usize>>,
    parent: Vec<Option<usize>>,
    root: usize,
    leaves_first: Vec<usize>,
}

impl Tree {
    /// The tree `nodes` make, or why they make none.
    pub fn new(nodes: Vec<Node>) -> Result<Self, TreeError> {
        if nodes.is_empty() {
            return Err(TreeError::Empty);
        }
        let index = index_of(&nodes)?;
        let root = root_of(&nodes, &index)?;
        let parent = parents_of(&nodes, &index)?;
        let mut children = vec![Vec::new(); nodes.len()];
        for &at in index.values() {
            if let Some(above) = parent[at] {
                children[above].push(at);
            }
        }
        let leaves_first = leaves_first(root, &children);
        if leaves_first.len() < nodes.len() {
            let mut reached = vec![false; nodes.len()];
            leaves_first.iter().for_each(|&at| reached[at] = true);
            if let Some((id, _)) = index.iter().find(|&(_, &at)| !reached[at]) {
                return Err(TreeError::Cycle(id.clone()));
            }
        }
        Ok(Self {
            nodes,
            index,
            children,
            parent,
            root,
            leaves_first,
        })
    }

    /// The root.
    #[must_use]
    pub fn root(&self) -> &Node {
        &self.nodes[self.root]
    }

    /// How many nodes the tree holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Never true: a tree holds at least its root.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        false
    }

    /// Every node, in the order the tree was built from, so that the
    /// nodes it yields build the same tree again.
    pub fn iter(&self) -> impl Iterator<Item = &Node> {
        self.nodes.iter()
    }

    /// The node `id` names, where the tree holds one.
    #[must_use]
    pub fn get(&self, id: &NodeId) -> Option<&Node> {
        self.index.get(id).map(|&at| &self.nodes[at])
    }

    /// The nodes `id` holds directly, ordered by id; none where the tree
    /// holds no such node.
    pub fn children(&self, id: &NodeId) -> impl Iterator<Item = &Node> {
        self.index
            .get(id)
            .into_iter()
            .flat_map(|&at| self.children[at].iter().map(|&child| &self.nodes[child]))
    }

    /// The child of `level` that is `id` or holds it, or `None` where `id`
    /// is `level` itself, is not under it, or either is not in the tree.
    #[must_use]
    pub fn child_holding(&self, level: &NodeId, id: &NodeId) -> Option<&Node> {
        let level = *self.index.get(level)?;
        let mut at = *self.index.get(id)?;
        while let Some(above) = self.parent[at] {
            if above == level {
                return Some(&self.nodes[at]);
            }
            at = above;
        }
        None
    }

    /// The narrowest node that is or holds both `one` and `other`; `None`
    /// where either is not in the tree.
    #[must_use]
    pub fn holding_both(&self, one: &NodeId, other: &NodeId) -> Option<&Node> {
        let mut above_one = Vec::new();
        let mut at = Some(*self.index.get(one)?);
        while let Some(here) = at {
            above_one.push(here);
            at = self.parent[here];
        }
        let mut at = Some(*self.index.get(other)?);
        while let Some(here) = at {
            if above_one.contains(&here) {
                return Some(&self.nodes[here]);
            }
            at = self.parent[here];
        }
        None
    }

    /// Each node's figure: its own, from `own`, plus everything under it. A
    /// node `own` does not name counts as nothing of its own.
    ///
    /// A figure on a node the tree does not hold is refused rather than
    /// dropped, since the root's figure would no longer be the sum of what
    /// was handed in.
    pub fn rolled_up<T: Total>(
        &self,
        own: &BTreeMap<NodeId, T>,
    ) -> Result<BTreeMap<NodeId, T>, UnknownNode> {
        let mut sums = vec![T::default(); self.nodes.len()];
        for (id, figure) in own {
            let at = self.index.get(id).ok_or_else(|| UnknownNode(id.clone()))?;
            sums[*at] = figure.clone();
        }
        for &at in &self.leaves_first {
            if let Some(above) = self.parent[at] {
                let figure = sums[at].clone();
                sums[above].add(&figure);
            }
        }
        Ok(self
            .nodes
            .iter()
            .zip(sums)
            .map(|(node, sum)| (node.id.clone(), sum))
            .collect())
    }
}

/// Where each node sits in `nodes`, by id, or the first id two share.
fn index_of(nodes: &[Node]) -> Result<BTreeMap<NodeId, usize>, TreeError> {
    let mut index = BTreeMap::new();
    for (at, node) in nodes.iter().enumerate() {
        if index.insert(node.id.clone(), at).is_some() {
            return Err(TreeError::Duplicate(node.id.clone()));
        }
    }
    Ok(index)
}

/// The one node without a parent.
fn root_of(nodes: &[Node], index: &BTreeMap<NodeId, usize>) -> Result<usize, TreeError> {
    let mut roots = index.values().filter(|&&at| nodes[at].parent.is_none());
    match (roots.next(), roots.next()) {
        (None, _) => Err(TreeError::NoRoot),
        (Some(&root), None) => Ok(root),
        (Some(&first), Some(&second)) => Err(TreeError::TwoRoots(
            nodes[first].id.clone(),
            nodes[second].id.clone(),
        )),
    }
}

/// Where each node's parent sits, each checked to be in the tree, of a kind
/// that holds the node's and, for a folder or file, the folder its path is
/// directly inside. Read in the order of the ids, so the error a set of nodes
/// gets does not hang on the order they came in.
fn parents_of(
    nodes: &[Node],
    index: &BTreeMap<NodeId, usize>,
) -> Result<Vec<Option<usize>>, TreeError> {
    let mut parent = vec![None; nodes.len()];
    for &at in index.values() {
        let node = &nodes[at];
        let Some(above_id) = &node.parent else {
            continue;
        };
        let Some(&above) = index.get(above_id) else {
            return Err(TreeError::MissingParent {
                child: node.id.clone(),
                parent: above_id.clone(),
            });
        };
        if !nodes[above].kind.holds(node.kind) {
            return Err(TreeError::CannotHold {
                child: node.id.clone(),
                parent: above_id.clone(),
            });
        }
        if let (NodeId::Path(path), NodeId::Path(folder)) = (&node.id, above_id)
            && path.parent().as_ref() != Some(folder)
        {
            return Err(TreeError::Outside {
                child: node.id.clone(),
                parent: above_id.clone(),
            });
        }
        parent[at] = Some(above);
    }
    Ok(parent)
}

/// Every node the root reaches, each after everything under it.
fn leaves_first(root: usize, children: &[Vec<usize>]) -> Vec<usize> {
    let mut order = vec![root];
    let mut next = 0;
    while let Some(&at) = order.get(next) {
        order.extend_from_slice(&children[at]);
        next += 1;
    }
    order.reverse();
    order
}

/// Why nodes could not be made into a tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeError {
    /// No nodes at all.
    Empty,
    /// Two nodes are the same part.
    Duplicate(NodeId),
    /// No node is without a parent.
    NoRoot,
    /// Two nodes are without a parent.
    TwoRoots(NodeId, NodeId),
    /// A node's parent is not in the tree.
    MissingParent {
        /// The node.
        child: NodeId,
        /// The parent it names.
        parent: NodeId,
    },
    /// A node is held by a kind that may not hold it, such as a function
    /// holding a file.
    CannotHold {
        /// The node.
        child: NodeId,
        /// The node holding it.
        parent: NodeId,
    },
    /// A folder or file whose path is not directly inside its parent's.
    Outside {
        /// The node.
        child: NodeId,
        /// The folder it names as its parent.
        parent: NodeId,
    },
    /// Nodes that the root does not reach, which can only be a cycle: the
    /// least of them by id.
    Cycle(NodeId),
}

impl fmt::Display for TreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("there are no nodes"),
            Self::Duplicate(id) => write!(f, "{id} is in the tree twice"),
            Self::NoRoot => f.write_str("every node has a parent, so none is the root"),
            Self::TwoRoots(first, second) => {
                write!(f, "{first} and {second} both have no parent")
            }
            Self::MissingParent { child, parent } => {
                write!(f, "{child} is held by {parent}, which is not in the tree")
            }
            Self::CannotHold { child, parent } => {
                write!(f, "{parent} is of a kind that cannot hold {child}")
            }
            Self::Outside { child, parent } => {
                write!(f, "{child} is not directly inside {parent}")
            }
            Self::Cycle(id) => write!(f, "{id} is on a cycle the root does not reach"),
        }
    }
}

impl std::error::Error for TreeError {}

/// A figure handed in for a node the tree does not hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownNode(pub NodeId);

impl fmt::Display for UnknownNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} is not in the tree", self.0)
    }
}

impl std::error::Error for UnknownNode {}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{Node, NodeError, NodeId, NodeKind, Total, Tree, TreeError, UnknownNode};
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

    /// The root, `src`, `src/lib.rs`, a type in it and a method of that
    /// type, and `README.md`.
    fn small() -> (Tree, [NodeId; 6]) {
        let ids = [
            path(""),
            path("src"),
            path("src/lib.rs"),
            symbol("cargo example . Header#"),
            symbol("cargo example . Header#read()."),
            path("README.md"),
        ];
        let [root, src, lib, header, read, readme] = &ids;
        let tree = Tree::new(vec![
            node(read, NodeKind::Function, Some(header)),
            node(root, NodeKind::Folder, None),
            node(lib, NodeKind::File, Some(src)),
            node(readme, NodeKind::File, Some(root)),
            node(src, NodeKind::Folder, Some(root)),
            node(header, NodeKind::Type, Some(lib)),
        ])
        .expect("the nodes make a tree");
        (tree, ids)
    }

    #[test]
    fn nodes_make_a_tree_with_one_root_whatever_order_they_come_in() {
        let (tree, [root, src, lib, header, read, readme]) = small();
        assert_eq!(tree.len(), 6);
        assert_eq!(tree.root().id(), &root);
        let under_root: Vec<_> = tree.children(&root).map(Node::id).collect();
        assert_eq!(under_root, [&readme, &src]);
        assert_eq!(
            tree.children(&lib).map(Node::id).collect::<Vec<_>>(),
            [&header]
        );
        assert_eq!(tree.get(&read).map(Node::name), Some("read"));
        assert_eq!(tree.get(&lib).map(Node::name), Some("lib.rs"));
        assert_eq!(tree.root().name(), "");
    }

    #[test]
    fn the_child_of_a_level_holding_a_node_is_found_by_walking_up() {
        let (tree, [root, src, lib, header, read, readme]) = small();
        let found = |level: &NodeId, id: &NodeId| tree.child_holding(level, id).map(Node::id);
        assert_eq!(found(&root, &read), Some(&src));
        assert_eq!(found(&root, &readme), Some(&readme));
        assert_eq!(found(&src, &header), Some(&lib));
        assert_eq!(found(&lib, &read), Some(&header));
        assert_eq!(found(&root, &root), None);
        assert_eq!(found(&src, &readme), None);
        assert_eq!(found(&root, &path("docs")), None);
    }

    #[test]
    fn a_folder_or_file_is_named_by_its_path_and_anything_inside_a_file_by_a_symbol() {
        assert_eq!(
            Node::new(symbol("cargo example . a/"), NodeKind::Folder, None),
            Err(NodeError::Named {
                kind: NodeKind::Folder
            })
        );
        assert_eq!(
            Node::new(path("src/lib.rs"), NodeKind::Function, None),
            Err(NodeError::Named {
                kind: NodeKind::Function
            })
        );
        assert!(Node::new(symbol("cargo example . tests/"), NodeKind::Namespace, None).is_ok());
    }

    #[test]
    fn each_kind_holds_only_the_kinds_below_it() {
        use NodeKind::{File, Folder, Function, Namespace, Type};
        let holds = [
            (Folder, [Folder, File].as_slice()),
            (File, &[Namespace, Type, Function]),
            (Namespace, &[Namespace, Type, Function]),
            (Type, &[Type, Function]),
            (Function, &[Type, Function]),
        ];
        for (parent, children) in holds {
            for child in [Folder, File, Namespace, Type, Function] {
                assert_eq!(
                    parent.holds(child),
                    children.contains(&child),
                    "{parent:?} holding {child:?}"
                );
            }
        }
    }

    #[test]
    fn nodes_that_make_no_tree_are_refused_with_the_reason() {
        let root = path("");
        let src = path("src");
        let lib = path("src/lib.rs");
        let read = symbol("cargo example . read().");
        assert_eq!(Tree::new(Vec::new()).err(), Some(TreeError::Empty));
        assert_eq!(
            Tree::new(vec![
                node(&root, NodeKind::Folder, None),
                node(&root, NodeKind::Folder, None)
            ])
            .err(),
            Some(TreeError::Duplicate(root.clone()))
        );
        assert_eq!(
            Tree::new(vec![
                node(&root, NodeKind::Folder, None),
                node(&src, NodeKind::Folder, None)
            ])
            .err(),
            Some(TreeError::TwoRoots(root.clone(), src.clone()))
        );
        assert_eq!(
            Tree::new(vec![
                node(&root, NodeKind::Folder, None),
                node(&lib, NodeKind::File, Some(&src))
            ])
            .err(),
            Some(TreeError::MissingParent {
                child: lib.clone(),
                parent: src.clone()
            })
        );
        assert_eq!(
            Tree::new(vec![
                node(&root, NodeKind::Folder, None),
                node(&read, NodeKind::Function, Some(&root)),
            ])
            .err(),
            Some(TreeError::CannotHold {
                child: read.clone(),
                parent: root.clone()
            })
        );
        assert_eq!(
            Tree::new(vec![
                node(&root, NodeKind::Folder, None),
                node(&lib, NodeKind::File, Some(&root))
            ])
            .err(),
            Some(TreeError::Outside {
                child: lib.clone(),
                parent: root.clone()
            })
        );
    }

    #[test]
    fn a_cycle_is_refused_and_no_root_is_said_as_such() {
        let root = path("");
        let a = symbol("cargo example . a/");
        let b = symbol("cargo example . b/");
        let lib = path("lib.rs");
        assert_eq!(
            Tree::new(vec![
                node(&root, NodeKind::Folder, None),
                node(&lib, NodeKind::File, Some(&root)),
                node(&a, NodeKind::Namespace, Some(&b)),
                node(&b, NodeKind::Namespace, Some(&a)),
            ])
            .err(),
            Some(TreeError::Cycle(a.clone()))
        );
        assert_eq!(
            Tree::new(vec![
                node(&a, NodeKind::Namespace, Some(&b)),
                node(&b, NodeKind::Namespace, Some(&a)),
            ])
            .err(),
            Some(TreeError::NoRoot)
        );
    }

    #[test]
    fn a_parents_figure_is_its_own_plus_its_childrens() {
        let (tree, [root, src, lib, header, read, readme]) = small();
        let own = BTreeMap::from([
            (read.clone(), 5_u64),
            (header.clone(), 2),
            (src.clone(), 1),
            (readme.clone(), 7),
        ]);
        let sums = tree
            .rolled_up(&own)
            .expect("every figure is on a node of the tree");
        assert_eq!(sums[&read], 5);
        assert_eq!(sums[&header], 7);
        assert_eq!(sums[&lib], 7);
        assert_eq!(sums[&src], 8);
        assert_eq!(sums[&readme], 7);
        assert_eq!(sums[&root], 15);
        assert_eq!(sums.len(), 6);
    }

    #[test]
    fn a_figure_on_a_node_the_tree_does_not_hold_is_refused_not_dropped() {
        let (tree, _) = small();
        let stray = path("docs");
        let own = BTreeMap::from([(stray.clone(), 3_u64)]);
        assert_eq!(tree.rolled_up(&own), Err(UnknownNode(stray)));
    }

    #[test]
    fn a_sum_stops_at_the_largest_figure_rather_than_wrapping() {
        let (tree, [root, _, _, header, read, readme]) = small();
        let own = BTreeMap::from([(read, u64::MAX), (header, 1), (readme, u64::MAX)]);
        let sums = tree
            .rolled_up(&own)
            .expect("every figure is on a node of the tree");
        assert_eq!(sums[&root], u64::MAX);
    }

    /// Adds as a person would, from a figure's own and its children's.
    #[derive(Debug, Clone, Default, PartialEq)]
    struct Pair(u64, u64);

    impl Total for Pair {
        fn add(&mut self, other: &Self) {
            self.0 = self.0.saturating_add(other.0);
            self.1 = self.1.saturating_add(other.1);
        }
    }

    #[test]
    fn over_random_trees_every_node_is_its_own_plus_its_children_and_the_root_is_everything() {
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..200 {
            let size = usize::try_from(next() % 60).expect("small") + 1;
            let mut paths = vec![String::new()];
            let mut nodes = vec![node(&path(""), NodeKind::Folder, None)];
            for at in 1..size {
                let parent = usize::try_from(next() % at as u64).expect("small");
                let written = match paths[parent].as_str() {
                    "" => format!("d{at}"),
                    above => format!("{above}/d{at}"),
                };
                nodes.push(node(
                    &path(&written),
                    NodeKind::Folder,
                    Some(&path(&paths[parent])),
                ));
                paths.push(written);
            }
            let tree = Tree::new(nodes).expect("every generated folder is inside its parent");
            let big = |n: u64| match n % 5 {
                0 => u64::MAX - n % 3,
                _ => n % 1_000,
            };
            let mut own = BTreeMap::new();
            for written in &paths {
                if next() % 3 != 0 {
                    own.insert(path(written), Pair(big(next()), next() % 1_000));
                }
            }
            let sums = tree
                .rolled_up(&own)
                .expect("every figure is on a node of the tree");
            for written in &paths {
                let id = path(written);
                let mut expected = own.get(&id).cloned().unwrap_or_default();
                for child in tree.children(&id) {
                    expected.add(&sums[child.id()]);
                }
                assert_eq!(sums[&id], expected, "{written}");
            }
            let mut everything = Pair::default();
            own.values().for_each(|figure| everything.add(figure));
            assert_eq!(sums[&path("")], everything);
        }
    }
}
