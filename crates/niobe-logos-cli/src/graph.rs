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
//!
//! Where a language names its parts otherwise than its compiler, as C++'s
//! syntax tier cannot write scip-clang's hash of a function's type, a
//! compiler's symbol reaches the part of its name defined where the
//! compiler defines it, in a file whose content is what the compiler read,
//! or else the narrowest part holding that definition, or else that file.
//!
//! A use is from the narrowest part holding it that the tree holds in its
//! file: a part left out as a duplicate is another file's, so a use in it
//! is its own file's.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::path::Path;

use niobe_logos_core::link::{Known, LinkKind, Route, Use};
use niobe_logos_core::node::{Node, NodeError, NodeId, NodeKind, Tree, TreeError};
use niobe_logos_core::symbol::Descriptor;
use niobe_logos_core::{Label, NonEmpty, RepoPath, Sha256, Symbol};
use niobe_logos_index::{
    GeneratedFile, ImportAlias, Index, IndexError, PackageFile, Precise, Snapshot,
};
use niobe_logos_scip::{Document, Occurrence, Role};
use niobe_logos_syntax::{
    Candidate, Endpoint, FileItems, Item, Language, Languages, Parameter, ReadFile, Reference,
    Root, Rule,
};

mod aliased;
mod generated;
mod jni;
mod kept;
mod passed;
mod warm;

pub use warm::{Came, Warm, WarmError, warm};

/// What the reading answers take of the files a graph was built from.
pub trait Files {
    /// What the syntax tier read of the file at `path`, where it read it.
    fn items(&self, path: &RepoPath) -> Option<&FileItems>;

    /// Whether a compiler read the file at `path` as it is now: `None`
    /// where none read it, and `Some(false)` where one read it and it has
    /// changed since.
    fn compiled_now(&self, path: &RepoPath) -> Option<bool>;
}

impl Files for Loaded {
    fn items(&self, path: &RepoPath) -> Option<&FileItems> {
        self.files()
            .find(|(held, _)| *held == path)
            .map(|(_, items)| items)
    }

    fn compiled_now(&self, path: &RepoPath) -> Option<bool> {
        Self::compiled_now(self, path)
    }
}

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
    /// When it started, in nanoseconds since the epoch.
    pub taken: i64,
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

    /// Whether a compiler read the file at `path` as it is now: `None` where
    /// none read it, and `Some(false)` where one read it and it has changed
    /// since.
    #[must_use]
    pub fn compiled_now(&self, path: &RepoPath) -> Option<bool> {
        let compiled = self
            .documents
            .iter()
            .find(|(compiled, _, _)| compiled == path)?;
        Some(content_now(&self.snapshot, path) == Some(compiled.1))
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
        let beside = Beside {
            generated: &self.snapshot.generated_files,
            aliases: &self.snapshot.aliases,
            manifests: &self.snapshot.manifests,
        };
        build_with(&files, &compiled, languages, &beside)
    }
}

/// The key of the graph `index` holds the makings of for the repository at
/// `root`, read by `languages`: the one it is kept under, which moves with
/// any file, compiler run, language or build of Logos it is made from;
/// `None` where it was never indexed or this program cannot be named.
pub fn key_now(
    index: &Index,
    root: &Path,
    languages: &Languages,
) -> Result<Option<Sha256>, IndexError> {
    let Some(snapshot) = index.snapshot(root)? else {
        return Ok(None);
    };
    let runs = index.precise_runs(root)?;
    let named = runs.iter().map(|run| kept::RunNamed {
        indexer: &run.indexer,
        tool: &run.tool,
        taken: run.taken,
    });
    Ok(kept::key(&snapshot, named, languages))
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
            taken,
            files,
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
            taken,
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

/// The content of the file at `path` in `snapshot`, read or generated,
/// whose files are each in path order.
fn content_now(snapshot: &Snapshot, path: &RepoPath) -> Option<Sha256> {
    let read = snapshot
        .files
        .binary_search_by(|file| file.path.cmp(path))
        .ok()
        .and_then(|at| snapshot.files.get(at))
        .map(|file| file.content);
    read.or_else(|| {
        snapshot
            .generated_files
            .binary_search_by(|file| file.path.cmp(path))
            .ok()
            .and_then(|at| snapshot.generated_files.get(at))
            .map(|file| file.content)
    })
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
    build_with(files, compiled, languages, &Beside::default())
}

/// What the repository holds beside the files read that the graph joins
/// uses through.
#[derive(Debug, Clone, Copy, Default)]
pub struct Beside<'a> {
    /// The files a generator wrote, each with the schema it names.
    pub generated: &'a [GeneratedFile],
    /// The aliases an import may name a file through, in the order tried.
    pub aliases: &'a [ImportAlias],
    /// The manifests listed, each with the package it names: a
    /// `package.json`'s name is a workspace package an import may name.
    pub manifests: &'a [PackageFile],
}

/// The graph of `files` as [`build`] makes it, and, from what is `beside`
/// them, a use of what one of the files a generator wrote defines being one
/// of the schema it was written from, and an import through an alias or of
/// a workspace package's name being one of the file it names, best effort,
/// where `compiled` holds what the compiler read of the file with the
/// content it has now.
pub fn build_with(
    files: &[File<'_>],
    compiled: &HashMap<RepoPath, Compiled<'_>>,
    languages: &Languages,
    beside: &Beside<'_>,
) -> Result<Graph, GraphError> {
    let generated = beside.generated;
    let mut counts = Counts::default();
    let (nodes, parts) = nodes(files, &mut counts)?;
    let tree = Tree::new(nodes).map_err(GraphError::Tree)?;
    let parts = Parts::of(files, parts);
    let defined = defined(compiled);
    let aliases = Aliases::of(files, compiled, languages, &tree);
    let schemas = generated::Schemas::of(files, compiled, generated, &tree);
    let mut uses = Vec::new();
    let mut guessed: BTreeSet<&RepoPath> = BTreeSet::new();
    let placed = passed::Placed::of(files, &tree);
    for (at, file) in files.iter().enumerate() {
        match compiled.get(file.path) {
            Some(read) if read.content == file.content => {
                counts.compiled = counts.compiled.saturating_add(1);
                let lines = Lines::of(file, read.document);
                let joining = Joining {
                    parts: &parts,
                    aliases: &aliases,
                    schemas: &schemas,
                    tree: &tree,
                    language: languages.of(file.path),
                    defined: &defined,
                    lines: &lines,
                };
                exact(file, read.document, &joining, &mut uses, &mut counts);
                passed::exact(placed.in_file(at), read.document, &mut uses);
            }
            Some(_) | None => {
                counts.best_effort = counts.best_effort.saturating_add(1);
                guessed.insert(file.path);
                passed::best_effort(placed.in_file(at), &mut uses);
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
    let aliased = aliased::Aliased::of(beside.aliases, beside.manifests);
    uses.extend(imported_paths(files, compiled, &parts, &aliased));
    uses.extend(http_paths(files, &parts));
    uses.extend(jni::uses(files, &parts));
    let passes = passed::passes(files, &placed, &tree, &uses);
    uses.extend(passes);
    Ok(Graph { tree, uses, counts })
}

/// The extensions a bundler tries, in order, after a path written without
/// one: the script files first, then the components no compiler reads.
const TRIED: [&str; 11] = [
    "ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs", "vue", "svelte", "astro",
];

/// Each import written as a path from the importing file's folder, or as
/// a specifier an alias or a workspace package's name makes a path of the
/// repository's, joined to the file it names, best effort and labelled by
/// how it was found, wherever the compiler did not join it: from a file it
/// did not read as it is now, or to one it never read, such as a component.
fn imported_paths(
    files: &[File<'_>],
    compiled: &HashMap<RepoPath, Compiled<'_>>,
    parts: &Parts,
    aliased: &aliased::Aliased<'_>,
) -> Vec<Use> {
    let present: HashSet<&RepoPath> = files.iter().map(|file| file.path).collect();
    let mut joined = Vec::new();
    for file in files {
        let read = compiled
            .get(file.path)
            .is_some_and(|read| read.content == file.content);
        for reference in file.items.references() {
            let Some((target, rule)) =
                reference
                    .candidates()
                    .iter()
                    .find_map(|candidate| match candidate.path().root() {
                        Root::Folder => {
                            named_file(file.path, candidate.path().segments(), &present)
                                .map(|target| (target, Rule::ImportPath))
                        }
                        Root::Specifier => {
                            aliased.reached(file.path, candidate.path().segments(), &present)
                        }
                        Root::This | Root::Other(_) => None,
                    })
            else {
                continue;
            };
            let Some(label) = rule.label() else {
                continue;
            };
            if read && compiled.contains_key(&target) {
                continue;
            }
            let from = reference.from().map_or_else(
                || NodeId::Path(file.path.clone()),
                |symbol| NodeId::Symbol(Box::new(symbol.clone())),
            );
            let to = NodeId::Path(target);
            if parts.holds(&from, &to) {
                joined.push(Use {
                    from,
                    to,
                    kind: reference.kind(),
                    known: Known::BestEffort(label.clone()),
                    route: Route::Direct,
                    line: Some(reference.line()),
                });
            }
        }
    }
    joined
}

/// Each HTTP route a file requests, joined to the parts that serve a route
/// it meets, by its method and path, best effort, whichever language each
/// is written in: no compiler follows a request to its handler. A part that serves
/// what it requests itself is not joined to itself, and a route a Go test
/// file serves, a stand-in for the handler under test, serves no request.
fn http_paths(files: &[File<'_>], parts: &Parts) -> Vec<Use> {
    let Some(label) = Rule::HttpPath.label() else {
        return Vec::new();
    };
    let mut served = Served::default();
    for file in files.iter().filter(|file| !go_test(file.path)) {
        for endpoint in file.items.endpoints() {
            if endpoint.role() == niobe_logos_syntax::Role::Serves {
                served.add(endpoint, endpoint_node(file, endpoint));
            }
        }
    }
    let mut seen: HashSet<(NodeId, NodeId)> = HashSet::new();
    let mut joined = Vec::new();
    for file in files {
        for request in file.items.endpoints() {
            if request.role() != niobe_logos_syntax::Role::Requests {
                continue;
            }
            let from = endpoint_node(file, request);
            let meeting: Vec<&Handler<'_>> = served
                .meeting(request.path())
                .filter(|(server, to)| {
                    *to != from && server.meets(request) && parts.holds(&from, to)
                })
                .collect();
            let Some(closest) = meeting
                .iter()
                .map(|(server, _)| apart(server.path(), request.path()))
                .min()
                .filter(|closest| *closest <= 1)
            else {
                continue;
            };
            let joined_to: Vec<&NodeId> = meeting
                .iter()
                .filter(|(server, _)| apart(server.path(), request.path()) == closest)
                .map(|(_, to)| to)
                .collect();
            if closest > 0 && joined_to.len() > VAGUE {
                continue;
            }
            for to in joined_to {
                if seen.insert((from.clone(), (*to).clone())) {
                    joined.push(Use {
                        from: from.clone(),
                        to: (*to).clone(),
                        kind: LinkKind::Calls,
                        known: Known::BestEffort(label.clone()),
                        route: Route::Direct,
                        line: Some(request.line()),
                    });
                }
            }
        }
    }
    joined
}

/// Whether a file is one Go builds only for its tests, by its name.
fn go_test(path: &RepoPath) -> bool {
    path.name().is_some_and(|name| name.ends_with("_test.go"))
}

/// The most handlers a request is joined to where it meets each only by a
/// parameter on one side: past it the request names none of them, as a
/// path built from a choice the code makes at run time does not.
const VAGUE: usize = 3;

/// How many places of two paths that meet hold a parameter in one and a
/// segment in the other: a request is joined to the handlers it is
/// fewest apart from, and to none it is more than one apart from, as a
/// router takes `/shapes/latest` over
/// `/shapes/{id}` for the request it names and `/shapes/{id}` for one
/// whose segment there is a parameter too.
fn apart(one: &[String], other: &[String]) -> usize {
    one.iter()
        .zip(other)
        .filter(|(one, other)| (one.as_str() == "*") != (other.as_str() == "*"))
        .count()
}

/// The part a route is served or requested from, or its file.
fn endpoint_node(file: &File<'_>, endpoint: &Endpoint) -> NodeId {
    endpoint.from().map_or_else(
        || NodeId::Path(file.path.clone()),
        |symbol| NodeId::Symbol(Box::new(symbol.clone())),
    )
}

/// The routes served, by the segment each writes at each place of a path
/// of its length, so that a request is held against the routes that write
/// what it writes at one place, or a parameter there, rather than all.
#[derive(Default)]
struct Served<'a> {
    written: HashMap<(usize, usize, String), Vec<Handler<'a>>>,
    wild: HashMap<(usize, usize), Vec<Handler<'a>>>,
}

/// A route served, and the part serving it.
type Handler<'a> = (&'a Endpoint, NodeId);

impl<'a> Served<'a> {
    fn add(&mut self, endpoint: &'a Endpoint, node: NodeId) {
        let length = endpoint.path().len();
        for (at, segment) in endpoint.path().iter().enumerate() {
            let held = (endpoint, node.clone());
            match segment.as_str() {
                "*" => self.wild.entry((length, at)).or_default().push(held),
                written => self
                    .written
                    .entry((length, at, written.to_owned()))
                    .or_default()
                    .push(held),
            }
        }
    }

    /// The routes that may meet a request for `path`: those writing its
    /// first written segment at its place, or a parameter there.
    fn meeting(&self, path: &[String]) -> impl Iterator<Item = &Handler<'a>> {
        let length = path.len();
        let first = path
            .iter()
            .enumerate()
            .find(|(_, segment)| segment.as_str() != "*");
        let written =
            first.and_then(|(at, segment)| self.written.get(&(length, at, segment.clone())));
        let wild = first.and_then(|(at, _)| self.wild.get(&(length, at)));
        written.into_iter().chain(wild).flatten()
    }
}

/// The file of `present` a path written from `importer`'s folder names: the
/// file itself, a `.ts` one written as the `.js` it compiles to, the file
/// with one of [`TRIED`] after it, or the `index` file of the folder it is.
fn named_file(
    importer: &RepoPath,
    segments: &[String],
    present: &HashSet<&RepoPath>,
) -> Option<RepoPath> {
    let mut names: Vec<String> = importer
        .parent()
        .map(|folder| folder.parts().map(str::to_owned).collect())
        .unwrap_or_default();
    for segment in segments {
        if segment == ".." {
            names.pop()?;
        } else {
            names.push(segment.clone());
        }
    }
    file_at(&names.join("/"), present)
}

/// The file of `present` that `written`, a path from the root, names: the
/// file itself, a `.ts` one written as the `.js` it compiles to, the file
/// with one of [`TRIED`] after it, or the `index` file of the folder it is.
fn file_at(written: &str, present: &HashSet<&RepoPath>) -> Option<RepoPath> {
    let found = |path: &str| {
        RepoPath::new(path)
            .ok()
            .filter(|path| present.contains(path))
    };
    let compiled_from = written.rsplit_once('.').and_then(|(stem, extension)| {
        let instead: &[&str] = match extension {
            "js" => &["ts", "tsx"],
            "jsx" => &["tsx"],
            "mjs" => &["mts"],
            "cjs" => &["cts"],
            _ => &[],
        };
        instead
            .iter()
            .find_map(|extension| found(&format!("{stem}.{extension}")))
    });
    found(written)
        .or(compiled_from)
        .or_else(|| {
            TRIED
                .iter()
                .find_map(|extension| found(&format!("{written}.{extension}")))
        })
        .or_else(|| {
            TRIED
                .iter()
                .find_map(|extension| found(&format!("{written}/index.{extension}")))
        })
}

/// The folders, files and parts of `files`, each parameter under the
/// function it is one of, and the symbols of the parts kept. A part named as one an earlier file named already is left out,
/// since a tree holds a node once, and a part it holds is held by its own
/// file instead, as a member of a C# type's second `partial` part is.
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
        let mut kept: HashSet<&Symbol> = HashSet::new();
        for item in file.items.items() {
            if !parts.insert(item.symbol().clone()) {
                counts.duplicates = counts.duplicates.saturating_add(1);
                continue;
            }
            kept.insert(item.symbol());
            let held = item
                .parent()
                .filter(|parent| kept.contains(parent))
                .and_then(|parent| kinds.get(parent).map(|kind| (parent, *kind)))
                .filter(|(_, kind)| kind.holds(item.kind()));
            let parent = match held {
                Some((parent, _)) => NodeId::Symbol(Box::new(parent.clone())),
                None => file_id.clone(),
            };
            let id = NodeId::Symbol(Box::new(item.symbol().clone()));
            nodes.push(node(id, item.kind(), Some(parent))?);
        }
        for parameter in file.items.parameters().unwrap_or_default() {
            let function = parameter.function();
            let holds = kept.contains(function)
                && kinds
                    .get(function)
                    .is_some_and(|kind| kind.holds(NodeKind::Parameter));
            if !holds {
                continue;
            }
            if !parts.insert(parameter.symbol().clone()) {
                counts.duplicates = counts.duplicates.saturating_add(1);
                continue;
            }
            let id = NodeId::Symbol(Box::new(parameter.symbol().clone()));
            let parent = NodeId::Symbol(Box::new(function.clone()));
            nodes.push(node(id, NodeKind::Parameter, Some(parent))?);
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
            Root::Folder | Root::Specifier => return None,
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

/// Where a compiler's symbols are defined, for the languages that join
/// them by where the compiler defines them: each symbol with every node it
/// was found defined as, the file it was, and whether the node is the part
/// itself or the narrowest holding its definition — the file, where no part
/// does, as for a variable or an enumerator written at the top of a file.
/// A part left out of the tree as a duplicate holds nothing.
struct Aliases(HashMap<Symbol, Vec<Alias>>);

/// A node a compiler's symbol was found defined as.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Alias {
    path: RepoPath,
    node: NodeId,
    itself: bool,
}

impl Aliases {
    fn of(
        files: &[File<'_>],
        compiled: &HashMap<RepoPath, Compiled<'_>>,
        languages: &Languages,
        tree: &Tree,
    ) -> Self {
        let mut aliases: HashMap<Symbol, Vec<Alias>> = HashMap::new();
        for file in files {
            let Some(language) = languages.of(file.path).filter(|one| one.joins_by_place()) else {
                continue;
            };
            let Some(read) = compiled
                .get(file.path)
                .filter(|read| read.content == file.content)
            else {
                continue;
            };
            let here: Vec<&Item> = file
                .items
                .items()
                .iter()
                .filter(|item| placed(tree, file.path, item.symbol()).is_some())
                .collect();
            let parameters: Vec<&Parameter> = file
                .items
                .parameters()
                .unwrap_or_default()
                .iter()
                .filter(|parameter| placed(tree, file.path, parameter.symbol()).is_some())
                .collect();
            let definitions: Vec<(&Occurrence, &Symbol)> = read
                .document
                .occurrences()
                .iter()
                .filter(|occurrence| occurrence.role() == Role::Definition)
                .map(|occurrence| (occurrence, read.document.symbol(occurrence)))
                .filter(|(_, symbol)| {
                    !matches!(
                        symbol.descriptors().last(),
                        Descriptor::Namespace(_) | Descriptor::Macro(_)
                    )
                })
                .collect();
            let lines: Vec<usize> = definitions
                .iter()
                .map(|(occurrence, _)| occurrence.line())
                .collect();
            let mut at = vec![None; definitions.len()];
            holding_each(&here, &lines, |which, holding| {
                if let (Some(slot), Some((occurrence, symbol))) =
                    (at.get_mut(which), definitions.get(which))
                {
                    let alias = parameter_at(file.path, &parameters, occurrence, symbol)
                        .unwrap_or_else(|| {
                            defined_at(
                                file.path,
                                holding,
                                occurrence.line(),
                                language.defined_as(symbol),
                            )
                        });
                    *slot = Some(alias);
                }
            });
            for ((_, symbol), alias) in definitions.iter().zip(at) {
                let Some(alias) = alias else {
                    continue;
                };
                let found = aliases.entry((*symbol).clone()).or_default();
                if !found.contains(&alias) {
                    found.push(alias);
                }
            }
        }
        Self(aliases)
    }

    /// The node `symbol` is defined as, and whether it is the part itself,
    /// for a use written in the file at `path`: the one node it is
    /// everywhere, or else the one in that file, as a function `static` in
    /// two files is, or else the one part it is wherever it is one, as a
    /// type written in parts across files is, the tree keeping the first;
    /// none where none of them says.
    fn reached(&self, symbol: &Symbol, path: &RepoPath) -> Option<(NodeId, bool)> {
        let found = self.0.get(symbol)?;
        let first = found.first()?;
        let same = |one: &Alias| one.node == first.node && one.itself == first.itself;
        if found.iter().all(same) {
            return Some((first.node.clone(), first.itself));
        }
        let mut here = found.iter().filter(|one| one.path == *path);
        if let (Some(one), None) = (here.next(), here.next()) {
            return Some((one.node.clone(), one.itself));
        }
        let mut parts = found.iter().filter(|one| one.itself);
        let part = parts.next()?;
        parts
            .all(|one| one.node == part.node)
            .then(|| (part.node.clone(), true))
    }

    /// The node the nearest owner of `symbol` the compiler defines is
    /// defined as, for a use written in the file at `path`: for a member
    /// the compiler names and never defines, as a record's positional
    /// property or a default constructor is, the type that has it
    /// unwritten. Never the member itself.
    fn owner(&self, symbol: &Symbol, path: &RepoPath) -> Option<NodeId> {
        let mut descriptors: Vec<Descriptor> = symbol.descriptors().iter().cloned().collect();
        descriptors.pop();
        while let Some(owner) = NonEmpty::from_vec(descriptors.clone()) {
            let owner = Symbol::new(symbol.manager(), symbol.package(), owner).ok()?;
            if let Some((node, _)) = self.reached(&owner, path) {
                return Some(node);
            }
            descriptors.pop();
        }
        None
    }
}

/// The parts of `here`, in the order the file holds them, that hold each of
/// `lines`, the outermost first, handed to `each` with the line's place in
/// `lines`: found in one pass over the parts rather than one for each line,
/// where every part's lines lie inside its parent's or apart from them, as
/// a syntax tree's do and [`FileItems::narrowest_each`] reads them.
fn holding_each<'a>(here: &[&'a Item], lines: &[usize], mut each: impl FnMut(usize, &[&'a Item])) {
    let mut order: Vec<usize> = (0..lines.len()).collect();
    order.sort_by_key(|&at| lines.get(at).copied().unwrap_or_default());
    let mut open: Vec<&Item> = Vec::new();
    let mut next = here.iter().copied().peekable();
    for at in order {
        let Some(&line) = lines.get(at) else {
            continue;
        };
        while let Some(item) = next.next_if(|item| item.span().first_line() <= line) {
            while open
                .last()
                .is_some_and(|last| last.span().last_line() < item.span().first_line())
            {
                open.pop();
            }
            open.push(item);
        }
        while open
            .last()
            .is_some_and(|last| last.span().last_line() < line)
        {
            open.pop();
        }
        each(at, &open);
    }
}

/// The parameter a compiler defines `symbol` as, where it names one by its
/// own descriptor, as scip-dotnet does, rather than as a local: the one of
/// its name whose name is written where the compiler defines it, of a
/// function that is a part. A parameter of a function that is none, as a
/// primary constructor is, is none, and joins what holds it.
fn parameter_at(
    path: &RepoPath,
    parameters: &[&Parameter],
    occurrence: &Occurrence,
    symbol: &Symbol,
) -> Option<Alias> {
    let Descriptor::Parameter(name) = symbol.descriptors().last() else {
        return None;
    };
    let found = parameters.iter().find(|parameter| {
        parameter.symbol().name() == name
            && parameter.name().line() == occurrence.line()
            && parameter.name().starts_at(occurrence.column())
    })?;
    Some(Alias {
        path: path.clone(),
        node: NodeId::Symbol(Box::new(found.symbol().clone())),
        itself: true,
    })
}

/// What a definition on `line` of the file at `path` is, among the parts
/// `holding` it, the outermost first: the narrowest of the `name` the
/// language says the part has, or else the narrowest, or else the file.
fn defined_at(path: &RepoPath, holding: &[&Item], line: usize, name: Option<String>) -> Alias {
    let node = |item: &&Item| NodeId::Symbol(Box::new(item.symbol().clone()));
    let named = name.and_then(|name| {
        holding
            .iter()
            .rev()
            .find(|item| item.span().holds(line, line) && item.symbol().name().as_str() == name)
            .map(node)
    });
    let (node, itself) = match named {
        Some(node) => (node, true),
        None => (
            holding
                .last()
                .filter(|item| item.span().holds(line, line))
                .map(node)
                .unwrap_or_else(|| NodeId::Path(path.clone())),
            false,
        ),
    };
    Alias {
        path: path.clone(),
        node,
        itself,
    }
}

/// The compiler's uses in `file`, from `document`, each exact: one for each
/// place a name is written, however many declarations the compiler names
/// there. A file the compiler names is a use of that file's node; a name
/// the language says is declared rather than used outside every function's
/// body, written there, is no use.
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
        let in_function = joining
            .lines
            .narrowest(first.line())
            .is_some_and(|item| item.kind() == NodeKind::Function);
        let mut declared: Vec<Declared> = Vec::new();
        for written in place.iter().map(|occurrence| document.symbol(occurrence)) {
            let language = joining.language;
            if let Some((path, kind)) = language.and_then(|language| language.file_named(written)) {
                files_named(file, first, joining, (path, kind), uses, counts);
                continue;
            }
            if matches!(written.descriptors().last(), Descriptor::Namespace(_))
                || (!in_function
                    && language
                        .is_some_and(|language| language.declared_outside_functions(written)))
            {
                continue;
            }
            if let Some((to, itself, by)) = joining.schemas.reached(written) {
                declared.push(Declared {
                    adds: false,
                    to: Some(to),
                    itself,
                    ours: true,
                    symbol: written.clone(),
                    by: Some(by),
                });
                continue;
            }
            declared.push(declaration(file, written, &renamed, joining));
        }
        if declared.is_empty() {
            continue;
        }
        match chosen(declared) {
            Chosen::Reached {
                symbol,
                to,
                itself,
                by,
            } => {
                uses.push(joined(file, first, joining, (&symbol, itself), to, by));
            }
            Chosen::Unjoined => counts.unjoined = counts.unjoined.saturating_add(1),
            Chosen::Outside => {}
        }
    }
}

/// The declaration a compiler's `written` symbol names, in `file`.
fn declaration(
    file: &File<'_>,
    written: &Symbol,
    renamed: &impl Fn(&Symbol) -> Symbol,
    joining: &Joining<'_>,
) -> Declared {
    let guessed = joining
        .language
        .is_some_and(|language| language.guessed(written, &|one| joining.defined.contains(one)));
    let meant = guessed
        .then(|| joining.language?.meant(written, &|one| joining.known(one)))
        .flatten();
    let (symbol, by, guessed) = match meant {
        Some((meant, rule)) => (meant, rule.label(), false),
        None => (renamed(written), None, guessed),
    };
    let written = match by {
        Some(_) => &symbol,
        None => written,
    };
    let aliased = match guessed {
        true => None,
        false => joining.aliases.reached(written, file.path),
    };
    let (to, itself) = match (guessed, aliased) {
        (true, _) => (None, false),
        (false, Some((to, itself))) => (Some(to), itself),
        (false, None) => {
            let to = joining.parts.reached(&symbol);
            let itself = matches!(&to, Some(NodeId::Symbol(to)) if **to == symbol);
            // A member defined in a file changed since the compiler read it
            // is where nothing says, and joins nothing; only one it never
            // defined is its owner's.
            let unwritten = !joining.defined.contains(written);
            match to {
                Some(to) => (Some(to), itself),
                None if unwritten => (joining.aliases.owner(written, file.path), false),
                None => (None, false),
            }
        }
    };
    Declared {
        adds: joining
            .language
            .is_some_and(|language| language.adds_to_another(written)),
        to,
        itself,
        ours: !guessed && joining.parts.packages.contains(symbol.package()),
        symbol,
        by,
    }
}

/// The use of the file at `path`, named where `at` is written in `file`,
/// of `kind`: none where it is the file itself, as a macro used where it is
/// defined is, and unjoined where the tree holds no such file.
fn files_named(
    file: &File<'_>,
    at: &Occurrence,
    joining: &Joining<'_>,
    (path, kind): (RepoPath, LinkKind),
    uses: &mut Vec<Use>,
    counts: &mut Counts,
) {
    if path == *file.path {
        return;
    }
    let to = NodeId::Path(path);
    if joining.tree.get(&to).is_none() {
        counts.unjoined = counts.unjoined.saturating_add(1);
        return;
    }
    uses.push(Use {
        from: from(file, at, joining),
        to,
        kind,
        known: Known::Exact,
        route: Route::Unwritten,
        line: Some(at.line()),
    });
}

/// The narrowest part of the tree holding where `at` is written in `file`,
/// or the file: a part left out of it as a duplicate is another file's
/// part, as each C program's `main` is the first's.
fn from(file: &File<'_>, at: &Occurrence, joining: &Joining<'_>) -> NodeId {
    joining
        .lines
        .narrowest(at.line())
        .and_then(|item| placed(joining.tree, file.path, item.symbol()))
        .unwrap_or_else(|| NodeId::Path(file.path.clone()))
}

/// The node of the part `symbol` names, where the tree holds it in the
/// file at `path` rather than as one an earlier file named.
fn placed(tree: &Tree, path: &RepoPath, symbol: &Symbol) -> Option<NodeId> {
    let id = NodeId::Symbol(Box::new(symbol.clone()));
    tree.child_holding(&NodeId::Path(path.clone()), &id)
        .is_some()
        .then_some(id)
}

/// What a use is joined among: the parts, the parts the compiler's
/// symbols are defined as, the tree, the language of the file it is written
/// in, and every symbol the compiler defined.
struct Joining<'a> {
    parts: &'a Parts,
    aliases: &'a Aliases,
    schemas: &'a generated::Schemas,
    tree: &'a Tree,
    language: Option<&'a dyn Language>,
    defined: &'a HashSet<&'a Symbol>,
    lines: &'a Lines<'a>,
}

/// Each line of one file the compiler names something on, with the
/// narrowest part holding it, and the references the syntax tier read on
/// each line: worked out once for the file, so that joining its occurrences
/// goes over its parts and references once rather than once for each.
struct Lines<'a> {
    narrowest: HashMap<usize, &'a Item>,
    references: HashMap<usize, Vec<&'a Reference>>,
}

impl<'a> Lines<'a> {
    fn of(file: &File<'a>, document: &Document) -> Self {
        let mut lines: Vec<usize> = document
            .occurrences()
            .iter()
            .map(Occurrence::line)
            .collect();
        lines.sort_unstable();
        lines.dedup();
        let narrowest = lines
            .iter()
            .zip(file.items.narrowest_each(&lines))
            .filter_map(|(&line, item)| Some((line, item?)))
            .collect();
        let mut references: HashMap<usize, Vec<&'a Reference>> = HashMap::new();
        for reference in file.items.references() {
            references
                .entry(reference.line())
                .or_default()
                .push(reference);
        }
        Self {
            narrowest,
            references,
        }
    }

    /// The narrowest part holding `line`, as [`FileItems::narrowest`]
    /// finds it.
    fn narrowest(&self, line: usize) -> Option<&'a Item> {
        self.narrowest.get(&line).copied()
    }

    /// The references read on `line`, in the order the file holds them.
    fn references(&self, line: usize) -> &[&'a Reference] {
        self.references.get(&line).map_or(&[], Vec::as_slice)
    }
}

impl Joining<'_> {
    /// Whether a compiler defines `symbol` or the tree holds a part of that
    /// name.
    fn known(&self, symbol: &Symbol) -> bool {
        self.defined.contains(symbol) || self.parts.symbols.contains(symbol)
    }
}

/// One declaration the compiler names where a name is written.
struct Declared {
    /// Whether it adds to a declaration made elsewhere.
    adds: bool,
    /// The part it reaches.
    to: Option<NodeId>,
    /// Whether that part is the declaration itself rather than one holding
    /// it.
    itself: bool,
    /// Whether it is in one of the packages the files are read as.
    ours: bool,
    /// What it names, by the package the syntax tier names it by.
    symbol: Symbol,
    /// The rule the language read a guess at its name by, where one did.
    by: Option<Label>,
}

/// What a name written once is a use of.
enum Chosen {
    /// The declaration named, by the package the syntax tier names it by,
    /// the part it reaches and whether that part is the declaration itself.
    Reached {
        symbol: Symbol,
        to: NodeId,
        itself: bool,
        by: Option<Label>,
    },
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
    let at = pool
        .iter()
        .position(|one| one.itself)
        .or_else(|| pool.iter().position(|one| one.to.is_some()));
    match at.and_then(|at| pool.into_iter().nth(at)) {
        Some(Declared {
            symbol,
            to: Some(to),
            itself,
            by,
            ..
        }) => Chosen::Reached {
            symbol,
            to,
            itself,
            by,
        },
        Some(_) | None if unjoined => Chosen::Unjoined,
        Some(_) | None => Chosen::Outside,
    }
}

/// The use of `symbol`, reaching `to` — the declaration itself where
/// `itself` says — written at `at` in `file`: from the narrowest part
/// holding it, of the kind the text and the part reached say: a best
/// effort where a rule read the name from a guess.
fn joined(
    file: &File<'_>,
    at: &Occurrence,
    joining: &Joining<'_>,
    (symbol, itself): (&Symbol, bool),
    to: NodeId,
    by: Option<Label>,
) -> Use {
    let parts = joining.parts;
    let from = from(file, at, joining);
    let written_as = written_path(joining.lines, at, symbol.name().as_str());
    let function = itself
        && joining
            .tree
            .get(&to)
            .is_some_and(|node| node.kind() == NodeKind::Function);
    let kind = kind(
        written_as
            .as_ref()
            .map(|written| written.kind)
            .or_else(|| imported_on(joining.lines, at.line())),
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
        known: by.map_or(Known::Exact, Known::BestEffort),
        route,
        line: Some(at.line()),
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

fn written_path<'a>(lines: &Lines<'a>, occurrence: &Occurrence, name: &str) -> Option<Written<'a>> {
    lines
        .references(occurrence.line())
        .iter()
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
fn imported_on(lines: &Lines<'_>, line: usize) -> Option<LinkKind> {
    lines
        .references(line)
        .iter()
        .any(|reference| reference.kind() == LinkKind::Imports)
        .then_some(LinkKind::Imports)
}

/// What a use does: what the line's path does where it imports or
/// implements, else a call where the part is a function — named as a
/// method, or reached by its own name where the syntax tier reads it as a
/// function, as a `const` holding an arrow function is — else a naming.
fn kind(written: Option<LinkKind>, symbol: &Symbol, function: bool) -> LinkKind {
    match written {
        Some(kind @ (LinkKind::Imports | LinkKind::Implements)) => kind,
        Some(LinkKind::Calls | LinkKind::References | LinkKind::Passes) | None => {
            match symbol.descriptors().last() {
                Descriptor::Method { .. } => LinkKind::Calls,
                _ if function => LinkKind::Calls,
                _ => LinkKind::References,
            }
        }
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
            NodeKind::Type | NodeKind::Function | NodeKind::Parameter => {
                at = tree.get(at.parent()?)?;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use niobe_logos_core::RepoPath;

    use super::named_file;

    fn path(text: &str) -> RepoPath {
        RepoPath::new(text).unwrap_or_else(|error| panic!("`{text}` is a path: {error}"))
    }

    #[test]
    fn a_generated_files_content_now_is_the_one_its_snapshot_kept() {
        let content = niobe_logos_core::Sha256::of(b"package shapesv1\n");
        let snapshot = niobe_logos_index::Snapshot {
            head: None,
            taken: 0,
            listed: 1,
            files: Vec::new(),
            skipped: Vec::new(),
            manifests: Vec::new(),
            unread: None,
            generated: None,
            generated_files: vec![niobe_logos_index::GeneratedFile {
                path: path("gen/shapes.pb.go"),
                content,
                schema: None,
            }],
            aliases: Vec::new(),
        };

        assert_eq!(
            super::content_now(&snapshot, &path("gen/shapes.pb.go")),
            Some(content)
        );
        assert_eq!(
            super::content_now(&snapshot, &path("gen/other.pb.go")),
            None
        );
    }

    /// The file `written`, a path from `src/app/main.ts`'s folder, names
    /// among a listing that holds what a TypeScript project would.
    fn named(written: &str) -> Option<String> {
        let listed = [
            "src/app/view.ts",
            "src/app/view.vue",
            "src/app/widget.tsx",
            "src/app/legacy.js",
            "src/lib/index.ts",
            "src/lib/format.mts",
            "src/Counter.vue",
            "top.ts",
        ]
        .map(path);
        let present: HashSet<&RepoPath> = listed.iter().collect();
        let segments: Vec<String> = written.split('/').map(str::to_owned).collect();
        named_file(&path("src/app/main.ts"), &segments, &present)
            .map(|found| found.as_str().to_owned())
    }

    #[test]
    fn a_path_written_from_the_importers_folder_names_the_file_as_a_bundler_finds_it() {
        assert_eq!(named("view.vue").as_deref(), Some("src/app/view.vue"));
        assert_eq!(named("view").as_deref(), Some("src/app/view.ts"));
        assert_eq!(named("view.js").as_deref(), Some("src/app/view.ts"));
        assert_eq!(named("widget.js").as_deref(), Some("src/app/widget.tsx"));
        assert_eq!(named("legacy.js").as_deref(), Some("src/app/legacy.js"));
        assert_eq!(named("../lib").as_deref(), Some("src/lib/index.ts"));
        assert_eq!(
            named("../lib/format.mjs").as_deref(),
            Some("src/lib/format.mts")
        );
        assert_eq!(named("../Counter.vue").as_deref(), Some("src/Counter.vue"));
        assert_eq!(named("../../top").as_deref(), Some("top.ts"));
    }

    #[test]
    fn a_path_climbing_above_the_root_or_naming_no_file_listed_names_none() {
        assert_eq!(named("../../../top"), None);
        assert_eq!(named("missing"), None);
        assert_eq!(named("../lib/index.css"), None);
    }
}
