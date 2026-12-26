// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The code graph of the `pycalls` fixture, scip-python's index of it
//! joined to the parts the syntax tier reads, and the uses the syntax tier
//! reads from the text held to the compiler's. The expected callers, links,
//! references left unjoined and uses read from the text are the tables in
//! the fixture's README, worked out by hand from the source and the index.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::PathBuf;

use niobe_logos_cli::graph::{self, Compiled, File, Graph};
use niobe_logos_core::{Known, LinkKind, NodeId, RepoPath, Sha256, Symbol};
use niobe_logos_scip::Scip;
use niobe_logos_syntax::{FileItems, Language, Languages, Python, ReadFile, Reading, Surroundings};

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
            let place = Python.place(&path, &Surroundings::new("pycalls"));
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

/// Whether `id` names a parameter, as `total().(shapes)` does.
fn parameter(id: &NodeId) -> bool {
    matches!(id, NodeId::Symbol(symbol) if symbol.to_string().ends_with(')'))
}

/// Each value passed as `from -> to`, the package's prefix left off, in
/// the order the graph holds them.
fn passed(graph: &Graph) -> Vec<String> {
    let short = |id: &NodeId| id.to_string().replace("python pycalls . ", "");
    graph
        .uses()
        .iter()
        .filter(|one| one.kind == LinkKind::Passes)
        .map(|one| format!("{} -> {}", short(&one.from), short(&one.to)))
        .collect()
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
            assert_eq!(
                link.through(),
                None,
                "every use in the fixture reaches its part directly"
            );
            (link.from().clone(), link.to().clone(), link.uses())
        })
        .collect()
}

#[test]
fn the_syntax_tiers_python_parts_join_the_compilers_but_for_modules_it_does_not_define() {
    let read = read();
    let scip = index();
    let graph = graph::build(
        &files(&read),
        &compiled(&read, &scip, &[]),
        &Languages::built_in(),
    )
    .expect("a graph");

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
        graph
            .uses()
            .iter()
            .filter(|one| one.kind != LinkKind::Passes)
            .count(),
        30,
        "one use for each of the README's 33 references but the three unjoined"
    );
    assert_eq!(
        passed(&graph),
        [
            "geometry/total(). -> `geometry.shape`/Shape#area().(self)",
            "report/describe(). -> `geometry.square`/Square#area().(self)",
            "stats/of_squares(). -> geometry/total().(shapes)",
        ],
        "the README's three values passed"
    );
    assert!(graph.uses().iter().all(|one| one.known == Known::Exact));
    assert_eq!(graph.counts().compiled, 5);
    assert_eq!(graph.counts().unjoined, 3);
}

#[test]
fn each_link_counts_the_uses_between_the_parts_under_its_ends() {
    let read = read();
    let scip = index();
    let graph = graph::build(
        &files(&read),
        &compiled(&read, &scip, &[]),
        &Languages::built_in(),
    )
    .expect("a graph");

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

/// Each use of `graph` by where it is, what it reaches and what it does,
/// with how many times it is made.
fn ends(graph: &Graph) -> BTreeMap<(NodeId, NodeId, String), usize> {
    let mut ends = BTreeMap::new();
    for one in graph.uses() {
        *ends
            .entry((one.from.clone(), one.to.clone(), format!("{:?}", one.kind)))
            .or_insert(0) += 1;
    }
    ends
}

/// What `left` holds that `right` does not, each as many times as it holds
/// it more.
fn less(
    left: &BTreeMap<(NodeId, NodeId, String), usize>,
    right: &BTreeMap<(NodeId, NodeId, String), usize>,
) -> BTreeMap<(NodeId, NodeId, String), usize> {
    left.iter()
        .filter_map(|(end, count)| {
            let more = count.saturating_sub(right.get(end).copied().unwrap_or(0));
            (more > 0).then(|| (end.clone(), more))
        })
        .collect()
}

#[test]
fn every_use_read_from_the_text_is_one_the_compiler_finds_but_three_imports_it_leaves_unjoined() {
    let read = read();
    let scip = index();
    let languages = Languages::built_in();
    let compiler =
        graph::build(&files(&read), &compiled(&read, &scip, &[]), &languages).expect("a graph");
    let text = graph::build(&files(&read), &HashMap::new(), &languages).expect("a graph");

    assert_eq!(
        text.uses().iter().filter(|one| !parameter(&one.to)).count(),
        22,
        "the README's 22 uses read from the text"
    );
    assert_eq!(
        text.uses().iter().filter(|one| parameter(&one.to)).count(),
        8,
        "the README's seven uses of parameters and one value passed, read from the text"
    );
    assert_eq!(
        passed(&text),
        ["stats/of_squares(). -> geometry/total().(shapes)"]
    );
    assert!(
        text.uses()
            .iter()
            .all(|one| matches!(one.known, Known::BestEffort(_)))
    );
    let imports = |from: &str, to: &str| ((path(from), path(to), "Imports".to_owned()), 1);
    assert_eq!(
        less(&ends(&text), &ends(&compiler)),
        BTreeMap::from([
            imports("geometry/__init__.py", "geometry/shape.py"),
            imports("geometry/__init__.py", "geometry/square.py"),
            imports("geometry/square.py", "geometry/shape.py"),
        ])
    );
    assert_eq!(
        less(&ends(&compiler), &ends(&text)).values().sum::<usize>(),
        6,
        "the README's six uses a type is needed for"
    );
    assert_eq!(
        callers(&text),
        expected(&[
            ("geometry/total().", &["stats/of_squares()."]),
            ("report/build().", &["report/named()."]),
        ])
    );
}

#[test]
fn a_python_file_changed_since_the_compiler_read_it_has_its_uses_from_the_text() {
    let read = read();
    let scip = index();
    let graph = graph::build(
        &files(&read),
        &compiled(&read, &scip, &["report.py"]),
        &Languages::built_in(),
    )
    .expect("a graph");

    let report = |id: &NodeId| match id {
        NodeId::Path(path) => path.as_str() == "report.py",
        NodeId::Symbol(symbol) => symbol.to_string().starts_with("python pycalls . report/"),
    };
    for one in graph.uses() {
        match report(&one.from) {
            true => assert!(matches!(one.known, Known::BestEffort(_)), "{one:?}"),
            false => assert_eq!(one.known, Known::Exact, "{one:?}"),
        }
    }
    assert_eq!(
        graph.uses().iter().filter(|one| report(&one.from)).count(),
        9,
        "report.py's eight uses read from the text, and its function's of its parameter"
    );
    assert_eq!(graph.counts().compiled, 4);
    assert_eq!(graph.counts().best_effort, 1);
    assert!(!callers(&graph).contains_key(&symbol("`geometry.square`/Square#area().")));
    assert!(callers(&graph).contains_key(&symbol("report/build().")));
}

/// The rows of the README's table under `heading`, each cell's backticks
/// taken off.
fn table(heading: &str) -> Vec<Vec<String>> {
    let readme =
        fs::read_to_string(fixture().join("README.md")).expect("the fixture's README is there");
    let section = readme
        .split("\n## ")
        .find(|section| section.starts_with(heading))
        .expect("the README has the section");
    section
        .lines()
        .filter(|line| line.starts_with("| ") && !line.starts_with("| ---"))
        .skip(1)
        .map(|line| {
            line.trim_matches('|')
                .split(" | ")
                .map(|cell| {
                    let cell = cell.trim();
                    cell.strip_prefix("``")
                        .and_then(|inner| inner.strip_suffix("``"))
                        .or_else(|| {
                            cell.strip_prefix('`')
                                .and_then(|inner| inner.strip_suffix('`'))
                        })
                        .unwrap_or(cell)
                        .to_owned()
                })
                .collect()
        })
        .collect()
}

#[test]
fn the_uses_read_from_the_text_are_the_ones_the_readme_works_out() {
    let read = read();
    let handed: Vec<ReadFile<'_>> = read
        .iter()
        .map(|file| ReadFile {
            path: &file.path,
            items: &file.items,
        })
        .collect();
    let resolution = Languages::built_in().resolve(&handed);
    let mut rows: Vec<Vec<String>> = resolution
        .resolved()
        .iter()
        .map(|one| {
            let used = one.used();
            let to = match &used.to {
                NodeId::Path(path) => path.as_str().to_owned(),
                NodeId::Symbol(symbol) => symbol.to_string(),
            };
            let Known::BestEffort(label) = &used.known else {
                panic!("a use read from the text is best effort");
            };
            vec![
                one.path().as_str().to_owned(),
                one.line().to_string(),
                to,
                label.as_str().to_owned(),
            ]
        })
        .collect();
    rows.sort();
    let mut expected = table("Read from the text");
    expected.sort();
    assert_eq!(rows, expected);
}
