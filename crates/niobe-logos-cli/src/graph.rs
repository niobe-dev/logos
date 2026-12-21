// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The code graph: the parts of the repository in a tree — its folders and
//! files, and the parts each file's syntax names — and the uses between them,
//! each from the compiler where its answer covers the file as it is now, and
//! from the syntax tier otherwise.
//!
//! The compiler names what each name reaches, through a trait, a generic or a
//! re-export; it does not say the way a name came. That way is read from the
//! path the file writes on the same line: the longest module the path names
//! before the part's own name. A path through the module that holds the part
//! is direct, and through any other module — a re-export, a module gathering
//! others — the use came through that module. A use no path is written for,
//! such as a method called on a value, says nothing of the way.
//!
//! A file whose content is not what the compiler read, or which it never
//! read, has its uses from the syntax tier, each marked best effort.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::path::Path;

use niobe_logos_core::link::{Known, LinkKind, Route, Use};
use niobe_logos_core::node::{Node, NodeError, NodeId, NodeKind, Tree, TreeError};
use niobe_logos_core::symbol::Descriptor;
use niobe_logos_core::{NonEmpty, RepoPath, Sha256, Symbol};
use niobe_logos_index::{Index, IndexError, Precise, Snapshot};
use niobe_logos_scip::{Document, Occurrence, Role};
use niobe_logos_syntax::{Candidate, FileItems, Language, Languages, ReadFile, Root};

/// What the index holds of a repository, read back to build its graph from.
#[derive(Debug, Clone)]
pub struct Loaded {
    snapshot: Snapshot,
    items: Vec<(RepoPath, Sha256, FileItems)>,
    documents: Vec<(RepoPath, Sha256, Document)>,
    runs: Vec<Run>,
    undecodable: usize,
}

/// A compiler-grade indexer's last run over the repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// The program that ran.
    pub indexer: String,
    /// The indexer and its version, as it named itself.
    pub tool: String,
    /// The commit checked out when it ran.
    pub head: Option<niobe_logos_core::CommitId>,
    /// The files it described.
    pub files: usize,
    /// Of those, the files whose content is still what it read.
    pub still: usize,
}

impl Loaded {
    /// The snapshot the files were read in.
    #[must_use]
    pub const fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    /// Each compiler-grade indexer's last run, by the indexer's name; none
    /// where none ran.
    #[must_use]
    pub fn runs(&self) -> &[Run] {
        &self.runs
    }

    /// Each file the syntax tier read, with its parts.
    pub fn files(&self) -> impl Iterator<Item = (&RepoPath, &FileItems)> {
        self.items.iter().map(|(path, _, items)| (path, items))
    }

    /// How many stored records could not be read back, each file's left out
    /// or left to the syntax tier.
    #[must_use]
    pub const fn undecodable(&self) -> usize {
        self.undecodable
    }

    /// The graph of what was read, the syntax tier's uses resolved by the
    /// language of `languages` that claims each file.
    pub fn graph(&self, languages: &Languages) -> Result<Graph, GraphError> {
        let files: Vec<File<'_>> = self
            .items
            .iter()
            .map(|(path, content, items)| File {
                path,
                content: *content,
                items,
            })
            .collect();
        let compiled: HashMap<RepoPath, Compiled<'_>> = self
            .documents
            .iter()
            .map(|(path, content, document)| {
                (
                    path.clone(),
                    Compiled {
                        content: *content,
                        document,
                    },
                )
            })
            .collect();
        build(&files, &compiled, languages)
    }
}

/// Reads back from `index` what it holds of the repository at `root`;
/// `None` where it was never indexed.
pub fn load(index: &Index, root: &Path) -> Result<Option<Loaded>, IndexError> {
    let Some(snapshot) = index.snapshot(root)? else {
        return Ok(None);
    };
    let mut undecodable = 0_usize;
    let mut items = Vec::with_capacity(snapshot.files.len());
    for file in &snapshot.files {
        let decoded = index
            .stored(&file.content, &file.parser, &file.place)?
            .and_then(|facts| FileItems::decode(&facts).ok());
        match decoded {
            Some(decoded) => items.push((file.path.clone(), file.content, decoded)),
            None => undecodable = undecodable.saturating_add(1),
        }
    }
    let mut documents = Vec::new();
    let mut runs = Vec::new();
    for precise in index.precise(root)? {
        let Precise {
            indexer,
            tool,
            head,
            files,
            ..
        } = precise;
        let count = files.len();
        let mut still = 0_usize;
        for file in files {
            if content_now(&snapshot, &file.path) == Some(file.content) {
                still = still.saturating_add(1);
            }
            match Document::decode(&file.document) {
                Ok(document) => documents.push((file.path, file.content, document)),
                Err(_) => undecodable = undecodable.saturating_add(1),
            }
        }
        runs.push(Run {
            indexer,
            tool,
            head,
            files: count,
            still,
        });
    }
    Ok(Some(Loaded {
        snapshot,
        items,
        documents,
        runs,
        undecodable,
    }))
}

/// The content of the file at `path` in `snapshot`, whose files are in path
/// order.
fn content_now(snapshot: &Snapshot, path: &RepoPath) -> Option<Sha256> {
    snapshot
        .files
        .binary_search_by(|file| file.path.cmp(path))
        .ok()
        .and_then(|at| snapshot.files.get(at))
        .map(|file| file.content)
}

/// One file the syntax tier read.
#[derive(Debug, Clone, Copy)]
pub struct File<'a> {
    /// Where it is.
    pub path: &'a RepoPath,
    /// The SHA-256 of its bytes as they are now.
    pub content: Sha256,
    /// What its syntax holds.
    pub items: &'a FileItems,
}

/// What the compiler read of one file.
#[derive(Debug, Clone, Copy)]
pub struct Compiled<'a> {
    /// The SHA-256 of the bytes it read.
    pub content: Sha256,
    /// What it said of them.
    pub document: &'a Document,
}

/// The tree of the repository's parts and every use between them.
#[derive(Debug, Clone)]
pub struct Graph {
    tree: Tree,
    uses: Vec<Use>,
    counts: Counts,
}

impl Graph {
    /// The parts, from the repository's root down.
    #[must_use]
    pub const fn tree(&self) -> &Tree {
        &self.tree
    }

    /// Every use, the compiler's and the syntax tier's, in the order of the
    /// files and of the uses in each.
    #[must_use]
    pub fn uses(&self) -> &[Use] {
        &self.uses
    }

    /// What the graph was built from.
    #[must_use]
    pub const fn counts(&self) -> &Counts {
        &self.counts
    }
}

/// What a graph was built from, in counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// The files whose uses are the compiler's.
    pub compiled: usize,
    /// The files whose uses are the syntax tier's: changed since the
    /// compiler read them, or never read by it.
    pub best_effort: usize,
    /// The compiler's uses of a name in one of the repository's packages
    /// that reaches no part of the tree, as one the syntax tier does not read
    /// as a part does not. A name in another package, such as the standard
    /// library's, is no part of the repository and is not counted.
    pub unjoined: usize,
    /// The parts left out of the tree because an earlier file named a part
    /// so already, as two files read as one module do.
    pub duplicates: usize,
}

/// Why a graph could not be built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphError {
    /// A node could not be made.
    Node(NodeError),
    /// The nodes made no tree.
    Tree(TreeError),
}

impl fmt::Display for GraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Node(error) => error.fmt(f),
            Self::Tree(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for GraphError {}

/// The graph of `files`, each file's uses the compiler's where `compiled`
/// holds what it read of the file with the content the file has now, and
/// otherwise the syntax tier's, resolved by the language of `languages`
/// that claims the file.
pub fn build(
    files: &[File<'_>],
    compiled: &HashMap<RepoPath, Compiled<'_>>,
    languages: &Languages,
) -> Result<Graph, GraphError> {
    let mut counts = Counts::default();
    let (nodes, parts) = nodes(files, &mut counts)?;
    let tree = Tree::new(nodes).map_err(GraphError::Tree)?;
    let parts = Parts::of(files, parts);
    let defined = defined(compiled);
    let mut uses = Vec::new();
    let mut guessed: BTreeSet<&RepoPath> = BTreeSet::new();
    for file in files {
        match compiled.get(file.path) {
            Some(read) if read.content == file.content => {
                counts.compiled = counts.compiled.saturating_add(1);
                let joining = Joining {
                    parts: &parts,
                    tree: &tree,
                    language: languages.of(file.path),
                    defined: &defined,
                };
                exact(file, read.document, &joining, &mut uses, &mut counts);
            }
            Some(_) | None => {
                counts.best_effort = counts.best_effort.saturating_add(1);
                guessed.insert(file.path);
            }
        }
    }
    if !guessed.is_empty() {
        let read: Vec<ReadFile<'_>> = files
            .iter()
            .map(|file| ReadFile {
                path: file.path,
                items: file.items,
            })
            .collect();
        let resolution = languages.resolve(&read);
        uses.extend(
            resolution
                .resolved()
                .iter()
                .filter(|resolved| guessed.contains(resolved.path()))
                .filter(|resolved| parts.holds(&resolved.used().from, &resolved.used().to))
                .map(|resolved| resolved.used().clone()),
        );
    }
    Ok(Graph { tree, uses, counts })
}

/// The folders, files and parts of `files`, and the symbols of the parts
/// kept. A part named as one an earlier file named already is left out,
/// since a tree holds a node once.
fn nodes(
    files: &[File<'_>],
    counts: &mut Counts,
) -> Result<(Vec<Node>, HashSet<Symbol>), GraphError> {
    let mut nodes = vec![node(
        NodeId::Path(RepoPath::root()),
        NodeKind::Folder,
        None,
    )?];
    let mut folders: HashSet<RepoPath> = HashSet::new();
    let mut parts: HashSet<Symbol> = HashSet::new();
    for file in files {
        let mut missing = Vec::new();
        let mut above = file.path.parent();
        while let Some(folder) = above {
            if folder.is_root() || !folders.insert(folder.clone()) {
                break;
            }
            above = folder.parent();
            missing.push(folder);
        }
        for folder in missing {
            let parent = folder.parent().map(NodeId::Path);
            nodes.push(node(NodeId::Path(folder), NodeKind::Folder, parent)?);
        }
        let file_id = NodeId::Path(file.path.clone());
        let parent = file.path.parent().map(NodeId::Path);
        nodes.push(node(file_id.clone(), NodeKind::File, parent)?);
        let kinds: HashMap<&Symbol, NodeKind> = file
            .items
            .items()
            .iter()
            .map(|item| (item.symbol(), item.kind()))
            .collect();
        for item in file.items.items() {
            if !parts.insert(item.symbol().clone()) {
                counts.duplicates = counts.duplicates.saturating_add(1);
                continue;
            }
            let held = item
                .parent()
                .and_then(|parent| kinds.get(parent).map(|kind| (parent, *kind)))
                .filter(|(_, kind)| kind.holds(item.kind()));
            let parent = match held {
                Some((parent, _)) => NodeId::Symbol(Box::new(parent.clone())),
                None => file_id.clone(),
            };
            let id = NodeId::Symbol(Box::new(item.symbol().clone()));
            nodes.push(node(id, item.kind(), Some(parent))?);
        }
    }
    Ok((nodes, parts))
}

fn node(id: NodeId, kind: NodeKind, parent: Option<NodeId>) -> Result<Node, GraphError> {
    Node::new(id, kind, parent).map_err(GraphError::Node)
}

/// The parts of the tree, by what a compiler's symbol and a written path
/// name them with.
struct Parts {
    /// The symbols of the parts in the tree.
    symbols: HashSet<Symbol>,
    /// The file or inline namespace each module is, by its package and its
    /// path from the crate's root; the first file read as a module where two
    /// are.
    modules: HashMap<(String, Vec<String>), NodeId>,
    /// The package each name a path writes a library with stands for.
    libraries: HashMap<String, String>,
    /// The packages the files are read as.
    packages: HashSet<String>,
}

impl Parts {
    fn of(files: &[File<'_>], symbols: HashSet<Symbol>) -> Self {
        let mut modules = HashMap::new();
        let mut libraries = HashMap::new();
        let mut packages = HashSet::new();
        for file in files {
            let package = file.items.package().to_owned();
            packages.insert(package.clone());
            libraries.insert(package.replace('-', "_"), package.clone());
            modules
                .entry((package.clone(), file.items.module().to_vec()))
                .or_insert_with(|| NodeId::Path(file.path.clone()));
            for item in file.items.items() {
                if item.kind() != NodeKind::Namespace || !symbols.contains(item.symbol()) {
                    continue;
                }
                if let Some(names) = namespaces(item.symbol().descriptors().iter()) {
                    modules
                        .entry((package.clone(), names))
                        .or_insert_with(|| NodeId::Symbol(Box::new(item.symbol().clone())));
                }
            }
        }
        Self {
            symbols,
            modules,
            libraries,
            packages,
        }
    }

    /// Whether both ends of a use are in the tree, as the syntax tier's
    /// always are but for a part left out as a duplicate.
    fn holds(&self, from: &NodeId, to: &NodeId) -> bool {
        let known = |id: &NodeId| match id {
            NodeId::Path(_) => true,
            NodeId::Symbol(symbol) => self.symbols.contains(symbol),
        };
        known(from) && known(to)
    }

    /// The part a compiler's symbol names, or the nearest part holding it:
    /// a field is its type's, an impl block the module's it is written in.
    fn reached(&self, symbol: &Symbol) -> Option<NodeId> {
        let mut descriptors: Vec<Descriptor> = symbol.descriptors().iter().cloned().collect();
        loop {
            let all = NonEmpty::from_vec(descriptors.clone())?;
            let names = namespaces(all.iter());
            let candidate = Symbol::new(symbol.manager(), symbol.package(), all).ok()?;
            if self.symbols.contains(&candidate) {
                return Some(NodeId::Symbol(Box::new(candidate)));
            }
            if let Some(names) = names
                && let Some(module) = self.modules.get(&(symbol.package().to_owned(), names))
            {
                return Some(module.clone());
            }
            descriptors.pop();
        }
    }

    /// The module a written path names, where it names one.
    fn module(&self, package: &str, root: &Root, names: &[String]) -> Option<&NodeId> {
        let package = match root {
            Root::This => package,
            Root::Other(library) => self.libraries.get(library)?,
        };
        self.modules.get(&(package.to_owned(), names.to_vec()))
    }
}

/// The names of a module's descriptors, where every one is a namespace.
fn namespaces<'a>(descriptors: impl Iterator<Item = &'a Descriptor>) -> Option<Vec<String>> {
    descriptors
        .map(|descriptor| match descriptor {
            Descriptor::Namespace(name) => Some(name.as_str().to_owned()),
            _ => None,
        })
        .collect()
}

/// Every symbol a document the compiler wrote defines, as of whatever
/// content it read.
fn defined<'a>(compiled: &'a HashMap<RepoPath, Compiled<'_>>) -> HashSet<&'a Symbol> {
    compiled
        .values()
        .flat_map(|read| {
            read.document
                .occurrences()
                .iter()
                .filter(|occurrence| occurrence.role() == Role::Definition)
                .map(|occurrence| read.document.symbol(occurrence))
        })
        .collect()
}

/// The compiler's uses in `file`, from `document`, each exact: one for each
/// place a name is written, however many declarations the compiler names
/// there.
fn exact(
    file: &File<'_>,
    document: &Document,
    joining: &Joining<'_>,
    uses: &mut Vec<Use>,
    counts: &mut Counts,
) {
    let renamed = packages(file, document);
    let named = document.occurrences().chunk_by(|one, next| {
        (one.line(), one.column(), one.role()) == (next.line(), next.column(), next.role())
    });
    for place in named {
        let Some(first) = place.first() else {
            continue;
        };
        if first.role() == Role::Definition {
            continue;
        }
        let declared: Vec<Declared> = place
            .iter()
            .map(|occurrence| document.symbol(occurrence))
            .filter(|written| !matches!(written.descriptors().last(), Descriptor::Namespace(_)))
            .map(|written| {
                let symbol = renamed(written);
                let guessed = joining.language.is_some_and(|language| {
                    language.guessed(written, &|one| joining.defined.contains(one))
                });
                Declared {
                    adds: joining
                        .language
                        .is_some_and(|language| language.adds_to_another(written)),
                    to: (!guessed).then(|| joining.parts.reached(&symbol)).flatten(),
                    ours: !guessed && joining.parts.packages.contains(symbol.package()),
                    symbol,
                }
            })
            .collect();
        match chosen(declared) {
            Chosen::Reached { symbol, to } => uses.push(joined(file, first, joining, &symbol, to)),
            Chosen::Unjoined => counts.unjoined = counts.unjoined.saturating_add(1),
            Chosen::Outside => {}
        }
    }
}

/// What a use is joined among: the parts, the tree, the language of the
/// file it is written in, and every symbol the compiler defined.
struct Joining<'a> {
    parts: &'a Parts,
    tree: &'a Tree,
    language: Option<&'a dyn Language>,
    defined: &'a HashSet<&'a Symbol>,
}

/// One declaration the compiler names where a name is written.
struct Declared {
    /// Whether it adds to a declaration made elsewhere.
    adds: bool,
    /// The part it reaches.
    to: Option<NodeId>,
    /// Whether it is in one of the packages the files are read as.
    ours: bool,
    /// What it names, by the package the syntax tier names it by.
    symbol: Symbol,
}

/// What a name written once is a use of.
enum Chosen {
    /// The declaration named, by the package the syntax tier names it by,
    /// and the part it reaches.
    Reached { symbol: Symbol, to: NodeId },
    /// One of the repository's own, which no part answers to.
    Unjoined,
    /// None of the repository's own.
    Outside,
}

/// The declaration a name written once is a use of: among those that add
/// to none where one is named, reached or not — a use of a library's
/// `Window` is not one of the file that adds to it — or else among those
/// that add to another, as a field only the addition declares is; the
/// first that is a part itself, or else the first held in one.
fn chosen(declared: Vec<Declared>) -> Chosen {
    let (own, adding): (Vec<_>, Vec<_>) = declared.into_iter().partition(|one| !one.adds);
    let pool = match own.is_empty() {
        true => adding,
        false => own,
    };
    let unjoined = pool.iter().any(|one| one.to.is_none() && one.ours);
    let itself = |one: &Declared| matches!(&one.to, Some(NodeId::Symbol(to)) if **to == one.symbol);
    let at = pool
        .iter()
        .position(itself)
        .or_else(|| pool.iter().position(|one| one.to.is_some()));
    match at.and_then(|at| pool.into_iter().nth(at)) {
        Some(Declared {
            symbol,
            to: Some(to),
            ..
        }) => Chosen::Reached { symbol, to },
        Some(_) | None if unjoined => Chosen::Unjoined,
        Some(_) | None => Chosen::Outside,
    }
}

/// The use of `symbol`, reaching `to`, written at `at` in `file`: from the
/// narrowest part holding it, of the kind the text and the part reached say.
fn joined(
    file: &File<'_>,
    at: &Occurrence,
    joining: &Joining<'_>,
    symbol: &Symbol,
    to: NodeId,
) -> Use {
    let parts = joining.parts;
    let from = file
        .items
        .narrowest(at.line(), at.line())
        .map(|item| item.symbol())
        .filter(|symbol| parts.symbols.contains(*symbol))
        .map_or_else(
            || NodeId::Path(file.path.clone()),
            |symbol| NodeId::Symbol(Box::new(symbol.clone())),
        );
    let written_as = written_path(file, at, symbol.name().as_str());
    let function = matches!(&to, NodeId::Symbol(reached) if **reached == *symbol)
        && joining
            .tree
            .get(&to)
            .is_some_and(|node| node.kind() == NodeKind::Function);
    let kind = kind(
        written_as
            .as_ref()
            .map(|written| written.kind)
            .or_else(|| imported_on(file, at.line())),
        symbol,
        function,
    );
    let route = written_as.map_or(Route::Unwritten, |written| {
        route(
            file,
            parts,
            joining.tree,
            (&from, &to),
            written.candidate,
            written.at,
        )
    });
    Use {
        from,
        to,
        kind,
        known: Known::Exact,
        route,
    }
}

/// The compiler's symbol with the package the syntax tier names its
/// package by: where Cargo's name for a package is not its directory's, the
/// definitions in a file say which name the compiler gave the package the
/// file is read as.
fn packages<'a>(file: &File<'_>, document: &'a Document) -> impl Fn(&Symbol) -> Symbol + 'a {
    let ours = file.items.package().to_owned();
    let theirs: Option<String> = document
        .occurrences()
        .iter()
        .filter(|occurrence| occurrence.role() == Role::Definition)
        .map(|occurrence| document.symbol(occurrence).package().to_owned())
        .find(|package| *package != ours);
    move |symbol: &Symbol| match &theirs {
        Some(theirs) if symbol.package() == theirs => {
            Symbol::new(symbol.manager(), &ours, symbol.descriptors().clone())
                .unwrap_or_else(|_| symbol.clone())
        }
        Some(_) | None => symbol.clone(),
    }
}

/// A path the file writes on an occurrence's line that names the part's
/// own name, and where in the path it does.
struct Written<'a> {
    candidate: &'a Candidate,
    at: usize,
    kind: LinkKind,
}

fn written_path<'a>(file: &File<'a>, occurrence: &Occurrence, name: &str) -> Option<Written<'a>> {
    file.items
        .references()
        .iter()
        .filter(|reference| reference.line() == occurrence.line())
        .find_map(|reference| {
            reference.candidates().iter().find_map(|candidate| {
                let at = candidate
                    .path()
                    .segments()
                    .iter()
                    .rposition(|segment| segment == name)?;
                Some(Written {
                    candidate,
                    at,
                    kind: reference.kind(),
                })
            })
        })
}

/// Imports, where the syntax tier read an import on the line, though no
/// path it wrote there names the part: a Python module the compiler names
/// by its `__init__:`.
fn imported_on(file: &File<'_>, line: usize) -> Option<LinkKind> {
    file.items
        .references()
        .iter()
        .any(|reference| reference.line() == line && reference.kind() == LinkKind::Imports)
        .then_some(LinkKind::Imports)
}

/// What a use does: what the line's path does where it imports or
/// implements, else a call where the part is a function — named as a
/// method, or reached by its own name where the syntax tier reads it as a
/// function, as a `const` holding an arrow function is — else a naming.
fn kind(written: Option<LinkKind>, symbol: &Symbol, function: bool) -> LinkKind {
    match written {
        Some(kind @ (LinkKind::Imports | LinkKind::Implements)) => kind,
        Some(LinkKind::Calls | LinkKind::References) | None => match symbol.descriptors().last() {
            Descriptor::Method { .. } => LinkKind::Calls,
            _ if function => LinkKind::Calls,
            _ => LinkKind::References,
        },
    }
}

/// The way a use came, from the longest module its path names before the
/// part's own name: direct where that module holds the part, through it
/// otherwise, unsaid where the path names no module.
///
/// A path through the module the use is written in, or one around it other
/// than the crate's root, is unsaid too: `super::` from an inline module or
/// from `mod tests;` reaches a name the module above brought in by its own
/// import, whose use says the way. The root is around every module, and a
/// path through it names the crate's own re-exports, so it says the way.
fn route(
    file: &File<'_>,
    parts: &Parts,
    tree: &Tree,
    (from, to): (&NodeId, &NodeId),
    candidate: &Candidate,
    at: usize,
) -> Route {
    let segments = candidate.path().segments();
    let before = segments.get(..at).unwrap_or_default();
    let named = (0..=before.len()).rev().find_map(|length| {
        let names = before.get(..length).unwrap_or_default();
        parts
            .module(file.items.package(), candidate.path().root(), names)
            .map(|module| (names, module))
    });
    let Some((names, named)) = named else {
        return Route::Unwritten;
    };
    let around = matches!(candidate.path().root(), Root::This)
        && !names.is_empty()
        && file.items.module().starts_with(names);
    if around || named == from || tree.child_holding(named, from).is_some() {
        return Route::Unwritten;
    }
    match holder(tree, to) {
        Some(holder) if holder == named => Route::Direct,
        Some(_) | None => Route::Through(named.clone()),
    }
}

/// The file or namespace a part is in, the part itself where it is one.
fn holder<'a>(tree: &'a Tree, id: &NodeId) -> Option<&'a NodeId> {
    let mut at = tree.get(id)?;
    loop {
        match at.kind() {
            NodeKind::File | NodeKind::Namespace => return Some(at.id()),
            NodeKind::Folder => return None,
            NodeKind::Type | NodeKind::Function => at = tree.get(at.parent()?)?,
        }
    }
}
