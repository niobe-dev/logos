// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The code graph of the `pycalls` fixture, scip-python's index of it
//! joined to the parts the syntax tier reads. The expected callers, links
//! and references left unjoined are the tables in the fixture's README,
//! worked out by hand from the source and the index.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::PathBuf;

use niobe_logos_cli::graph::{self, Compiled, File, Graph};
use niobe_logos_core::{Known, LinkKind, NodeId, RepoPath, Sha256, Symbol};
use niobe_logos_scip::Scip;
use niobe_logos_syntax::{FileItems, Language, Python, Reading};

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../niobe-logos-scip/tests/fixtures/pycalls")
}

const FILES: [&str; 5] = [
    "geometry/__init__.py",
    "geometry/shape.py",
    "geometry/square.py",
    "report.py",
    "stats.py",
];

struct Read {
    path: RepoPath,
    content: Sha256,
    items: FileItems,
}

fn read() -> Vec<Read> {
    FILES
        .iter()
        .map(|written| {
            let path = RepoPath::new(written).expect("a path the test writes is one");
            let text = fs::read_to_string(fixture().join(written)).expect("the fixture is there");
            let place = Python.place(&path, "pycalls");
            let items = Python
                .read(&text, &place, Reading::Whole)
                .expect("the fixture parses");
            Read {
                path,
                content: Sha256::of(text.as_bytes()),
                items,
            }
        })
        .collect()
}

fn index() -> Scip {
    let bytes = fs::read(fixture().join("index.scip")).expect("the index is there");
    niobe_logos_scip::read(&bytes).expect("the index reads")
}

fn files(read: &[Read]) -> Vec<File<'_>> {
    read.iter()
        .map(|file| File {
            path: &file.path,
            content: file.content,
            items: &file.items,
        })
        .collect()
}

/// What the compiler read of each file, as of the content the file has now
/// unless `changed` names it, which reads as edited since.
fn compiled<'a>(
    read: &[Read],
    scip: &'a Scip,
    changed: &[&str],
) -> HashMap<RepoPath, Compiled<'a>> {
    scip.documents()
        .iter()
        .filter_map(|document| {
            let file = read.iter().find(|file| &file.path == document.path())?;
            let content = match changed.contains(&file.path.as_str()) {
                true => Sha256::of(b"what the file held when the compiler read it"),
                false => file.content,
            };
            Some((file.path.clone(), Compiled { content, document }))
        })
        .collect()
}

fn symbol(descriptors: &str) -> NodeId {
    let symbol = Symbol::parse(&format!("python pycalls . {descriptors}"))
        .expect("a symbol the test writes");
    NodeId::Symbol(Box::new(symbol))
}

fn path(written: &str) -> NodeId {
    NodeId::Path(RepoPath::new(written).expect("a path the test writes is one"))
}

/// Every function called, with the functions calling it.
fn callers(graph: &Graph) -> BTreeMap<NodeId, BTreeSet<NodeId>> {
    let mut callers: BTreeMap<NodeId, BTreeSet<NodeId>> = BTreeMap::new();
    for one in graph
        .uses()
        .iter()
        .filter(|one| one.kind == LinkKind::Calls)
    {
        callers
            .entry(one.to.clone())
            .or_default()
            .insert(one.from.clone());
    }
    callers
}

fn expected(rows: &[(&str, &[&str])]) -> BTreeMap<NodeId, BTreeSet<NodeId>> {
    rows.iter()
        .map(|(called, by)| (symbol(called), by.iter().map(|one| symbol(one)).collect()))
        .collect()
}

/// The links at `level`, each its ends and its uses.
fn links(graph: &Graph, level: &str) -> Vec<(NodeId, NodeId, u64)> {
    graph
        .tree()
        .links_at(&path(level), graph.uses())
        .expect("links")
        .into_iter()
        .map(|link| {
            assert_eq!(link.through(), None, "no Python use names a module");
            (link.from().clone(), link.to().clone(), link.uses())
        })
        .collect()
}

#[test]
fn the_syntax_tiers_python_parts_join_the_compilers_but_for_modules_it_does_not_define() {
    let read = read();
    let scip = index();
    let graph = graph::build(&files(&read), &compiled(&read, &scip, &[])).expect("a graph");

    assert_eq!(
        callers(&graph),
        expected(&[
            ("`geometry.shape`/Shape#area().", &["geometry/total()."]),
            ("geometry/total().", &["stats/of_squares()."]),
            ("`geometry.square`/Square#area().", &["report/describe()."]),
            ("report/build().", &["report/named()."]),
        ])
    );
    assert_eq!(
        graph.uses().len(),
        30,
        "one use for each of the README's 33 references but the three unjoined"
    );
    assert!(graph.uses().iter().all(|one| one.known == Known::Exact));
    assert_eq!(graph.counts().compiled, 5);
    assert_eq!(graph.counts().unjoined, 3);
}

#[test]
fn each_link_counts_the_uses_between_the_parts_under_its_ends() {
    let read = read();
    let scip = index();
    let graph = graph::build(&files(&read), &compiled(&read, &scip, &[])).expect("a graph");

    let root = RepoPath::root();
    let at_root: Vec<(NodeId, NodeId, u64)> = graph
        .tree()
        .links_at(&NodeId::Path(root), graph.uses())
        .expect("links")
        .into_iter()
        .map(|link| (link.from().clone(), link.to().clone(), link.uses()))
        .collect();
    assert_eq!(
        at_root,
        vec![
            (path("report.py"), path("geometry"), 8),
            (path("stats.py"), path("geometry"), 6),
        ]
    );
    assert_eq!(
        links(&graph, "geometry"),
        vec![
            (path("geometry/__init__.py"), path("geometry/shape.py"), 3),
            (path("geometry/__init__.py"), path("geometry/square.py"), 1),
            (path("geometry/square.py"), path("geometry/shape.py"), 2),
        ]
    );
}

#[test]
fn without_the_compiler_python_has_no_uses() {
    let read = read();
    let graph = graph::build(&files(&read), &HashMap::new()).expect("a graph");

    assert!(graph.uses().is_empty());
    assert!(links(&graph, "geometry").is_empty());
    assert_eq!(graph.counts().compiled, 0);
}

#[test]
fn a_python_file_changed_since_the_compiler_read_it_loses_its_uses() {
    let read = read();
    let scip = index();
    let graph =
        graph::build(&files(&read), &compiled(&read, &scip, &["report.py"])).expect("a graph");

    let report = |id: &NodeId| match id {
        NodeId::Path(path) => path.as_str() == "report.py",
        NodeId::Symbol(symbol) => symbol.to_string().starts_with("python pycalls . report/"),
    };
    assert!(graph.uses().iter().all(|one| !report(&one.from)));
    assert!(graph.uses().iter().all(|one| one.known == Known::Exact));
    assert_eq!(graph.counts().compiled, 4);
    assert!(!callers(&graph).contains_key(&symbol("`geometry.square`/Square#area().")));
    assert!(!callers(&graph).contains_key(&symbol("report/build().")));
}
