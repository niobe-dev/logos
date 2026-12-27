// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A built graph as bytes the index keeps, and the key it is kept under.
//!
//! The key is the SHA-256 of everything the graph is built from: each
//! file's content with the reader that read it and where it lies, the
//! manifests, the generated files and the aliases beside them, each
//! compiler run, the languages that claim the files, and this program
//! itself — its length, its modification time and its inode — so that a
//! graph is only ever read back by the build that made it, from the files
//! it was made from. Where this program cannot be named, there is no key
//! and nothing is kept. The program is named by the file it was started
//! from as it is when the key is made, so one replaced in the moment
//! between starting and keeping a graph keeps it under its replacement's
//! name: an upgrade mid-question is the one way a build reads a graph
//! another built.
//!
//! The form is Logos's own, as the syntax tier's stores are: a count or a
//! number as LEB128, a text as its length and UTF-8 bytes, a hash as its 32
//! bytes. Each part named is written once, in a table the nodes and uses
//! name by place in it, as is each label. Reading never trusts a count: each
//! is held to the bytes left before anything is reserved for it, a place
//! past its table refuses the whole, and so do bytes left over.

use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;

use niobe_logos_core::link::{Known, LinkKind, Route, Use};
use niobe_logos_core::node::{Node, NodeId, NodeKind, Tree};
use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::{Label, RepoPath, Sha256, Symbol};
use niobe_logos_index::Snapshot;
use niobe_logos_syntax::Languages;

use super::{Counts, Graph};

/// The version of the form below, which the key names, so a graph
/// written in another is never read.
const FORM: &str = "graph/1";

/// What names a compiler run in the key: the indexer, the tool that ran
/// and when, which a later run of the indexer replaces.
pub(super) struct RunNamed<'a> {
    pub(super) indexer: &'a str,
    pub(super) tool: &'a str,
    pub(super) taken: i64,
}

/// The key of the graph built from `snapshot`, the compiler `runs` and
/// `languages` by this program; `None` where this program cannot be named.
pub(super) fn key<'a>(
    snapshot: &Snapshot,
    runs: impl Iterator<Item = RunNamed<'a>>,
    languages: &Languages,
) -> Option<Sha256> {
    let program = this_program()?;
    let mut key = Keyed(Hasher::new());
    key.text(FORM);
    key.bytes(&program);
    key.text(snapshot.head.as_ref().map_or("", |head| head.as_str()));
    key.count(snapshot.files.len());
    for file in &snapshot.files {
        key.text(file.path.as_str());
        key.bytes(file.content.bytes());
        key.text(&file.parser);
        key.text(&file.place);
    }
    key.count(snapshot.manifests.len());
    for manifest in &snapshot.manifests {
        key.text(manifest.path.as_str());
        key.maybe(manifest.package.as_deref());
    }
    key.count(snapshot.generated_files.len());
    for generated in &snapshot.generated_files {
        key.text(generated.path.as_str());
        key.bytes(generated.content.bytes());
        key.maybe(generated.schema.as_ref().map(RepoPath::as_str));
    }
    key.count(snapshot.aliases.len());
    for alias in &snapshot.aliases {
        key.text(&alias.scope);
        key.text(&alias.pattern);
        key.text(&alias.target);
        key.text(alias.config.as_str());
    }
    let mut counted = 0_usize;
    for run in runs {
        counted = counted.saturating_add(1);
        key.text(run.indexer);
        key.text(run.tool);
        key.bytes(&run.taken.to_le_bytes());
    }
    key.count(counted);
    for language in languages.iter() {
        key.text(language.name());
        key.text(language.parser());
    }
    Some(key.0.finish())
}

/// This program's length, modification time and inode, which change
/// whenever it is built again.
fn this_program() -> Option<Vec<u8>> {
    let metadata = std::env::current_exe().ok()?.metadata().ok()?;
    let mut named = Vec::with_capacity(32);
    named.extend_from_slice(&metadata.len().to_le_bytes());
    named.extend_from_slice(&metadata.mtime().to_le_bytes());
    named.extend_from_slice(&metadata.mtime_nsec().to_le_bytes());
    named.extend_from_slice(&metadata.ino().to_le_bytes());
    Some(named)
}

/// A key's bytes, each field framed by its length so that no two
/// sequences of fields hash alike.
struct Keyed(Hasher);

impl Keyed {
    fn count(&mut self, count: usize) {
        self.0.update(&(count as u64).to_le_bytes());
    }

    fn bytes(&mut self, bytes: &[u8]) {
        self.count(bytes.len());
        self.0.update(bytes);
    }

    fn text(&mut self, text: &str) {
        self.bytes(text.as_bytes());
    }

    fn maybe(&mut self, text: Option<&str>) {
        match text {
            None => self.0.update(&[0]),
            Some(text) => {
                self.0.update(&[1]);
                self.text(text);
            }
        }
    }
}

/// The bytes kept for `graph`, with the files a compiler read and the
/// content it read of each.
pub(super) fn encode(graph: &Graph, compiled: &[(RepoPath, Sha256)]) -> Vec<u8> {
    let mut ids: Table<'_, NodeId> = Table::default();
    let mut labels: Table<'_, Label> = Table::default();
    let nodes: Vec<(usize, NodeKind, Option<usize>)> = graph
        .tree
        .iter()
        .map(|node| {
            (
                ids.place(node.id()),
                node.kind(),
                node.parent().map(|parent| ids.place(parent)),
            )
        })
        .collect();
    let uses: Vec<[usize; 6]> = graph
        .uses
        .iter()
        .map(|one| {
            [
                ids.place(&one.from),
                ids.place(&one.to),
                link_tag(one.kind),
                match &one.known {
                    Known::Exact => 0,
                    Known::BestEffort(label) => labels.place(label).saturating_add(1),
                },
                match &one.route {
                    Route::Direct => 0,
                    Route::Unwritten => 1,
                    Route::Through(through) => ids.place(through).saturating_add(2),
                },
                one.line.map_or(0, |line| line.saturating_add(1)),
            ]
        })
        .collect();
    let mut out = Writer::default();
    out.count(ids.all.len());
    for id in &ids.all {
        match id {
            NodeId::Path(path) => {
                out.count(0);
                out.text(path.as_str());
            }
            NodeId::Symbol(symbol) => {
                out.count(1);
                out.text(&symbol.to_string());
            }
        }
    }
    out.count(labels.all.len());
    labels.all.iter().for_each(|label| out.text(label.as_str()));
    out.count(nodes.len());
    for (id, kind, parent) in nodes {
        out.count(id);
        out.count(kind_tag(kind));
        out.count(parent.map_or(0, |parent| parent.saturating_add(1)));
    }
    out.count(uses.len());
    uses.iter().flatten().for_each(|field| out.count(*field));
    let counts = &graph.counts;
    for count in [
        counts.compiled,
        counts.best_effort,
        counts.unjoined,
        counts.duplicates,
    ] {
        out.count(count);
    }
    out.count(compiled.len());
    for (path, content) in compiled {
        out.text(path.as_str());
        out.bytes.extend_from_slice(content.bytes());
    }
    out.bytes
}

/// The graph and the files a compiler read that [`encode`] wrote, or
/// `None` for bytes that are not one whole graph.
pub(super) fn decode(bytes: &[u8]) -> Option<(Graph, Vec<(RepoPath, Sha256)>)> {
    let mut read = Reader { bytes, at: 0 };
    let ids = read.many(Reader::id)?;
    let labels = read.many(|read| Label::new(&read.text()?).ok())?;
    let nodes = read.many(|read| {
        let id = ids.get(read.count()?)?.clone();
        let kind = kind_of(read.count()?)?;
        let parent = match read.count()? {
            0 => None,
            at => Some(ids.get(at - 1)?.clone()),
        };
        Node::new(id, kind, parent).ok()
    })?;
    let uses = read.many(|read| {
        let from = ids.get(read.count()?)?.clone();
        let to = ids.get(read.count()?)?.clone();
        let kind = link_of(read.count()?)?;
        let known = match read.count()? {
            0 => Known::Exact,
            at => Known::BestEffort(labels.get(at - 1)?.clone()),
        };
        let route = match read.count()? {
            0 => Route::Direct,
            1 => Route::Unwritten,
            at => Route::Through(ids.get(at - 2)?.clone()),
        };
        let line = read.count()?.checked_sub(1);
        Some(Use {
            from,
            to,
            kind,
            known,
            route,
            line,
        })
    })?;
    let counts = Counts {
        compiled: read.count()?,
        best_effort: read.count()?,
        unjoined: read.count()?,
        duplicates: read.count()?,
    };
    let compiled = read.many(|read| {
        let path = RepoPath::new(&read.text()?).ok()?;
        Some((path, read.hash()?))
    })?;
    let tree = Tree::new(nodes).ok()?;
    (read.at == bytes.len()).then_some((Graph { tree, uses, counts }, compiled))
}

/// Each distinct value once, in the order first seen, and where each is.
struct Table<'a, T> {
    all: Vec<&'a T>,
    at: HashMap<&'a T, usize>,
}

impl<T> Default for Table<'_, T> {
    fn default() -> Self {
        Self {
            all: Vec::new(),
            at: HashMap::new(),
        }
    }
}

impl<'a, T: Eq + std::hash::Hash> Table<'a, T> {
    fn place(&mut self, value: &'a T) -> usize {
        *self.at.entry(value).or_insert_with(|| {
            self.all.push(value);
            self.all.len() - 1
        })
    }
}

const fn kind_tag(kind: NodeKind) -> usize {
    match kind {
        NodeKind::Folder => 0,
        NodeKind::File => 1,
        NodeKind::Namespace => 2,
        NodeKind::Type => 3,
        NodeKind::Function => 4,
        NodeKind::Parameter => 5,
    }
}

const fn kind_of(tag: usize) -> Option<NodeKind> {
    Some(match tag {
        0 => NodeKind::Folder,
        1 => NodeKind::File,
        2 => NodeKind::Namespace,
        3 => NodeKind::Type,
        4 => NodeKind::Function,
        5 => NodeKind::Parameter,
        _ => return None,
    })
}

const fn link_tag(kind: LinkKind) -> usize {
    match kind {
        LinkKind::Calls => 0,
        LinkKind::References => 1,
        LinkKind::Imports => 2,
        LinkKind::Implements => 3,
        LinkKind::Passes => 4,
    }
}

const fn link_of(tag: usize) -> Option<LinkKind> {
    Some(match tag {
        0 => LinkKind::Calls,
        1 => LinkKind::References,
        2 => LinkKind::Imports,
        3 => LinkKind::Implements,
        4 => LinkKind::Passes,
        _ => return None,
    })
}

#[derive(Default)]
struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    fn count(&mut self, mut count: usize) {
        loop {
            let low = (count & 0x7f) as u8;
            count >>= 7;
            match count {
                0 => {
                    self.bytes.push(low);
                    return;
                }
                _ => self.bytes.push(low | 0x80),
            }
        }
    }

    fn text(&mut self, text: &str) {
        self.count(text.len());
        self.bytes.extend_from_slice(text.as_bytes());
    }
}

struct Reader<'b> {
    bytes: &'b [u8],
    at: usize,
}

impl Reader<'_> {
    fn count(&mut self) -> Option<usize> {
        let mut count = 0_usize;
        for shift in (0..usize::BITS).step_by(7) {
            let byte = *self.bytes.get(self.at)?;
            self.at += 1;
            let low = usize::from(byte & 0x7f);
            count |= low
                .checked_shl(shift)
                .filter(|shifted| shifted >> shift == low)?;
            if byte & 0x80 == 0 {
                return Some(count);
            }
        }
        None
    }

    fn take(&mut self, length: usize) -> Option<&[u8]> {
        let end = self.at.checked_add(length)?;
        let taken = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(taken)
    }

    fn text(&mut self) -> Option<String> {
        let length = self.count()?;
        String::from_utf8(self.take(length)?.to_vec()).ok()
    }

    fn hash(&mut self) -> Option<Sha256> {
        let bytes: [u8; 32] = self.take(32)?.try_into().ok()?;
        Some(Sha256::from_bytes(bytes))
    }

    fn id(&mut self) -> Option<NodeId> {
        match self.count()? {
            0 => RepoPath::new(&self.text()?).ok().map(NodeId::Path),
            1 => Symbol::parse(&self.text()?)
                .ok()
                .map(|symbol| NodeId::Symbol(Box::new(symbol))),
            _ => None,
        }
    }

    /// A count and that many of what `one` reads, the count held to the
    /// bytes left, since each takes at least one.
    fn many<T>(&mut self, mut one: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let count = self.count()?;
        if count > self.bytes.len().saturating_sub(self.at) {
            return None;
        }
        let mut all = Vec::with_capacity(count);
        for _ in 0..count {
            all.push(one(self)?);
        }
        Some(all)
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        reason = "test helpers: a failed expectation is the test failing"
    )]

    use niobe_logos_index::{GeneratedFile, ImportAlias, Indexed, PackageFile, Snapshot, Stat};

    use super::*;

    fn path(written: &str) -> NodeId {
        NodeId::Path(RepoPath::new(written).expect("a path"))
    }

    fn symbol(written: &str) -> NodeId {
        NodeId::from(Symbol::parse(&format!(". demo . {written}")).expect("a symbol"))
    }

    /// A graph with every kind of part, a use of every kind and every way
    /// a use is known and comes, and a use of a part outside the tree.
    fn graph() -> Graph {
        let node =
            |id: NodeId, kind, parent: Option<NodeId>| Node::new(id, kind, parent).expect("a node");
        let nodes = vec![
            node(path(""), NodeKind::Folder, None),
            node(path("src"), NodeKind::Folder, Some(path(""))),
            node(path("src/a.rs"), NodeKind::File, Some(path("src"))),
            node(symbol("a/"), NodeKind::Namespace, Some(path("src/a.rs"))),
            node(symbol("a/Shape#"), NodeKind::Type, Some(symbol("a/"))),
            node(symbol("a/area()."), NodeKind::Function, Some(symbol("a/"))),
            node(
                symbol("a/area().(side)"),
                NodeKind::Parameter,
                Some(symbol("a/area().")),
            ),
        ];
        let one = |from, to, kind, known, route, line| Use {
            from,
            to,
            kind,
            known,
            route,
            line,
        };
        let guessed = Known::BestEffort(Label::new("parameter-name").expect("a label"));
        let uses = vec![
            one(
                symbol("a/area()."),
                symbol("a/Shape#"),
                LinkKind::References,
                Known::Exact,
                Route::Direct,
                Some(3),
            ),
            one(
                symbol("a/area()."),
                symbol("a/area().(side)"),
                LinkKind::References,
                guessed.clone(),
                Route::Unwritten,
                Some(4),
            ),
            one(
                path("src/a.rs"),
                symbol("b/elsewhere()."),
                LinkKind::Calls,
                guessed,
                Route::Through(symbol("a/")),
                None,
            ),
            one(
                symbol("a/area()."),
                symbol("a/area().(side)"),
                LinkKind::Passes,
                Known::Exact,
                Route::Unwritten,
                Some(9),
            ),
            one(
                symbol("a/Shape#"),
                symbol("a/"),
                LinkKind::Implements,
                Known::Exact,
                Route::Direct,
                Some(1),
            ),
            one(
                path("src/a.rs"),
                symbol("a/"),
                LinkKind::Imports,
                Known::Exact,
                Route::Direct,
                Some(1),
            ),
        ];
        Graph {
            tree: Tree::new(nodes).expect("a tree"),
            uses,
            counts: Counts {
                compiled: 1,
                best_effort: 2,
                unjoined: 300,
                duplicates: 4,
            },
        }
    }

    fn compiled() -> Vec<(RepoPath, Sha256)> {
        vec![(
            RepoPath::new("src/a.rs").expect("a path"),
            Sha256::of(b"fn area() {}"),
        )]
    }

    #[test]
    fn a_graph_reads_back_as_it_was_kept() {
        let kept = graph();

        let (read, files) = decode(&encode(&kept, &compiled())).expect("reads back");

        assert_eq!(
            read.tree.iter().collect::<Vec<_>>(),
            kept.tree.iter().collect::<Vec<_>>()
        );
        assert_eq!(read.uses, kept.uses);
        assert_eq!(read.counts, kept.counts);
        assert_eq!(files, compiled());
    }

    #[test]
    fn a_kept_graph_cut_short_anywhere_or_with_a_byte_left_over_is_refused() {
        let bytes = encode(&graph(), &compiled());

        for cut in 0..bytes.len() {
            assert!(decode(&bytes[..cut]).is_none(), "cut at {cut}");
        }
        let mut longer = bytes;
        longer.push(0);
        assert!(decode(&longer).is_none());
    }

    /// A graph of the root alone, its node naming the id at `place` in a
    /// table of one.
    fn root_named_at(place: usize) -> Vec<u8> {
        let mut out = Writer::default();
        out.count(1);
        out.count(0);
        out.text("");
        out.count(0);
        out.count(1);
        out.count(place);
        out.count(kind_tag(NodeKind::Folder));
        out.count(0);
        (0..6).for_each(|_| out.count(0));
        out.bytes
    }

    #[test]
    fn a_place_past_its_table_is_refused() {
        assert!(decode(&root_named_at(0)).is_some());
        assert!(decode(&root_named_at(1)).is_none());
    }

    fn snapshot() -> Snapshot {
        let stat = Stat {
            size: 1,
            modified: 2,
            changed: 3,
            inode: 4,
        };
        Snapshot {
            head: None,
            taken: 5,
            listed: 1,
            files: vec![Indexed {
                path: RepoPath::new("src/a.rs").expect("a path"),
                content: Sha256::of(b"fn area() {}"),
                parser: "rust/4".to_owned(),
                place: "4:demo".to_owned(),
                stat,
                overlaid: false,
            }],
            skipped: Vec::new(),
            manifests: vec![PackageFile {
                path: RepoPath::new("Cargo.toml").expect("a path"),
                package: Some("demo".to_owned()),
            }],
            unread: None,
            generated: None,
            generated_files: vec![GeneratedFile {
                path: RepoPath::new("src/a_pb.rs").expect("a path"),
                content: Sha256::of(b"generated"),
                schema: None,
            }],
            aliases: vec![ImportAlias {
                scope: String::new(),
                pattern: "@/*".to_owned(),
                target: "src/*".to_owned(),
                config: RepoPath::new("tsconfig.json").expect("a path"),
            }],
        }
    }

    /// A change to one thing a graph is built from.
    type Change = fn(&mut Snapshot);

    fn keyed(snapshot: &Snapshot, taken: i64) -> Option<Sha256> {
        let runs = [RunNamed {
            indexer: "rust-analyzer",
            tool: "rust-analyzer 1.0.0",
            taken,
        }];
        key(snapshot, runs.into_iter(), &Languages::built_in())
    }

    #[test]
    fn the_key_is_the_same_for_the_same_files_and_moves_with_anything_a_graph_is_built_from() {
        let key = keyed(&snapshot(), 1).expect("this program is named");
        assert_eq!(keyed(&snapshot(), 1), Some(key));
        let mut looked_again = snapshot();
        looked_again.taken = 6;
        looked_again.files[0].stat.modified = 7;
        assert_eq!(
            keyed(&looked_again, 1),
            Some(key),
            "a stat names no file's content"
        );

        let changes: [(&str, Change); 8] = [
            ("content", |s| {
                s.files[0].content = Sha256::of(b"fn other() {}")
            }),
            ("parser", |s| s.files[0].parser = "rust/5".to_owned()),
            ("place", |s| s.files[0].place = "4:other".to_owned()),
            ("manifest", |s| s.manifests[0].package = None),
            ("generated", |s| {
                s.generated_files[0].content = Sha256::of(b"again")
            }),
            ("schema", |s| {
                s.generated_files[0].schema = Some(RepoPath::new("a.proto").expect("a path"));
            }),
            ("alias", |s| s.aliases[0].target = "lib/*".to_owned()),
            ("head", |s| {
                s.head = Some(niobe_logos_core::CommitId::new(&"a".repeat(40)).expect("a commit"));
            }),
        ];
        for (what, change) in changes {
            let mut changed = snapshot();
            change(&mut changed);
            assert_ne!(keyed(&changed, 1), Some(key), "{what}");
        }
        assert_ne!(keyed(&snapshot(), 2), Some(key), "a later run");
    }
}
