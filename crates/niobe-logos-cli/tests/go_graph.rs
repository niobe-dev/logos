// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The code graph of the `gocalls` fixture, scip-go's index joined to the
//! parts the syntax tier reads, each file placed by the `go.mod` the fixture
//! lists. The expected callers and links are the tables in the fixture's
//! README, worked out by hand from the source and the index.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use niobe_logos_cli::graph::{self, Compiled, File, Graph};
use niobe_logos_core::{Known, Label, LinkKind, NodeId, RepoPath, Sha256, Symbol};
use niobe_logos_scip::Scip;
use niobe_logos_syntax::{FileItems, Languages, Reading, Surroundings};

const CALLS: &str = "gocalls";

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../niobe-logos-scip/tests/fixtures")
        .join(name)
}

/// Every file the fixture holds, by its path from its root.
fn listing(name: &str) -> Vec<RepoPath> {
    fn walk(root: &Path, folder: &Path, found: &mut Vec<RepoPath>) {
        for entry in fs::read_dir(folder).expect("the fixture's folders are there") {
            let at = entry.expect("a folder's entry reads").path();
            if at.is_dir() {
                walk(root, &at, found);
            } else {
                let relative = at.strip_prefix(root).expect("below the root");
                let written = relative.to_str().expect("the fixture's names are UTF-8");
                found.push(RepoPath::new(written).expect("a path inside the fixture"));
            }
        }
    }
    let mut found = Vec::new();
    walk(&fixture(name), &fixture(name), &mut found);
    found.sort();
    found
}

struct Read {
    path: RepoPath,
    content: Sha256,
    items: FileItems,
}

fn read(name: &str) -> Vec<Read> {
    let languages = Languages::built_in();
    let listed = listing(name);
    let text = |path: &RepoPath| fs::read_to_string(fixture(name).join(path.as_str())).ok();
    let mut around = Surroundings::new(name);
    for (path, package) in languages.read_manifests(&listed, text) {
        around.add(&path, package);
    }
    listed
        .iter()
        .filter_map(|path| {
            let language = languages.of(path)?;
            let source = text(path).expect("the fixture is there");
            let items = language
                .read(&source, &language.place(path, &around), Reading::Whole)
                .expect("the fixture parses");
            Some(Read {
                path: path.clone(),
                content: Sha256::of(source.as_bytes()),
                items,
            })
        })
        .collect()
}

fn index(name: &str) -> Scip {
    let bytes = fs::read(fixture(name).join("index.scip")).expect("the index is there");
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

fn graph_of(read: &[Read], scip: &Scip, changed: &[&str]) -> Graph {
    graph::build(
        &files(read),
        &compiled(read, scip, changed),
        &Languages::built_in(),
    )
    .expect("a graph")
}

/// A node as the README writes it: a symbol, or a file or folder by its
/// path.
fn node(written: &str) -> NodeId {
    match written.starts_with("gomod ") {
        true => NodeId::Symbol(Box::new(
            Symbol::parse(written).expect("the README writes a symbol"),
        )),
        false => NodeId::Path(RepoPath::new(written).expect("the README writes a path")),
    }
}

/// Every function called, with the parts or files calling it.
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

/// The links at `level`, each its ends and its uses.
fn links(graph: &Graph, level: &str) -> Vec<(NodeId, NodeId, u64)> {
    graph
        .tree()
        .links_at(&node(level), graph.uses())
        .expect("links")
        .into_iter()
        .map(|link| {
            assert_eq!(link.through(), None, "no path is read from the text");
            (link.from().clone(), link.to().clone(), link.uses())
        })
        .collect()
}

fn links_written(name: &str, heading: &str) -> Vec<(NodeId, NodeId, u64)> {
    table(name, heading)
        .iter()
        .map(|row| {
            (
                node(&row[0]),
                node(&row[1]),
                row[2].parse().expect("a count of uses"),
            )
        })
        .collect()
}

/// The uses the graph holds of the repository's own symbols but the
/// parameters' and the values passed, which the README tables apart.
fn referenced(graph: &Graph) -> usize {
    graph
        .uses()
        .iter()
        .filter(|one| one.kind != LinkKind::Passes && !parameter(&one.to))
        .count()
}

fn parameter(id: &NodeId) -> bool {
    matches!(id, NodeId::Symbol(symbol) if symbol.to_string().ends_with(')'))
}

/// `id` with the module's prefix left off.
fn short(id: &NodeId) -> String {
    id.to_string()
        .replace("gomod example.com/gocalls . `example.com/gocalls/", "")
        .replace('`', "")
}

/// Each use of a parameter that is `known` so, as `from -> to @line`.
fn parameter_uses(graph: &Graph, known: &Known) -> Vec<String> {
    graph
        .uses()
        .iter()
        .filter(|one| one.kind == LinkKind::References && parameter(&one.to) && &one.known == known)
        .map(|one| {
            format!(
                "{} -> {} @{}",
                short(&one.from),
                short(&one.to),
                one.line.unwrap_or(0)
            )
        })
        .collect()
}

/// Each value passed, as `from -> to @line`.
fn passed(graph: &Graph) -> Vec<String> {
    graph
        .uses()
        .iter()
        .filter(|one| one.kind == LinkKind::Passes)
        .map(|one| {
            format!(
                "{} -> {} @{}",
                short(&one.from),
                short(&one.to),
                one.line.unwrap_or(0)
            )
        })
        .collect()
}

fn best_effort() -> Known {
    Known::BestEffort(Label::new("parameter-name").expect("a label"))
}

/// The parameters' uses the README lists, by the compiler and by the text
/// alike.
const NAMED: [&str; 5] = [
    "report/Describe(). -> report/Describe().(square) @15",
    "shapes/Square#Area(). -> shapes/Square#Area().(s) @19",
    "shapes/Square#Area(). -> shapes/Square#Area().(s) @19",
    "shapes/Total(). -> shapes/Total().(all) @9",
    "shapes/New(). -> shapes/New().(side) @24",
];

fn sorted(mut written: Vec<String>) -> Vec<String> {
    written.sort();
    written
}

fn named(written: &[&str]) -> Vec<String> {
    sorted(written.iter().map(|one| (*one).to_owned()).collect())
}

#[test]
fn every_reference_joins_a_go_part_and_each_caller_is_the_readmes() {
    let read = read(CALLS);
    let scip = index(CALLS);
    let graph = graph_of(&read, &scip, &[]);

    let expected: BTreeMap<NodeId, BTreeSet<NodeId>> = table(CALLS, "Callers")
        .iter()
        .map(|row| {
            let by = row[1]
                .split("``, ``")
                .map(|one| node(one.trim_matches('`')))
                .collect();
            (node(&row[0]), by)
        })
        .collect();
    assert_eq!(callers(&graph), expected);
    assert_eq!(
        referenced(&graph),
        17,
        "one use for each of the README's 17 references"
    );
    assert_eq!(
        sorted(parameter_uses(&graph, &Known::Exact)),
        named(&NAMED),
        "each parameter's uses, by the local scip-go defines where its name is written"
    );
    assert_eq!(
        sorted(passed(&graph)),
        named(&[
            "report/Describe(). -> shapes/Square#Area().(s) @15",
            "report/Named(). -> shapes/New().(side) @20",
            "report/Named(). -> report/Describe().(square) @22",
            "report/Named(). -> shapes/Total().(all) @22",
        ]),
        "the README's values passed, the value a method is called on to its receiver"
    );
    assert_eq!(
        graph
            .uses()
            .iter()
            .filter(|one| one.to
                == node("gomod example.com/gocalls . `example.com/gocalls/shapes`/Square#"))
            .count(),
        9,
        "`Square` named five times and its field `Side` four"
    );
    assert!(!graph.uses().iter().any(|one| one.kind == LinkKind::Imports));
    assert!(graph.uses().iter().all(|one| one.known == Known::Exact));
    assert_eq!(graph.counts().compiled, 4);
    assert_eq!(graph.counts().unjoined, 0);
}

#[test]
fn each_link_counts_the_uses_between_the_parts_under_its_ends() {
    let read = read(CALLS);
    let scip = index(CALLS);
    let graph = graph_of(&read, &scip, &[]);

    let at_root: Vec<(NodeId, NodeId, u64)> = graph
        .tree()
        .links_at(&NodeId::Path(RepoPath::root()), graph.uses())
        .expect("links")
        .into_iter()
        .map(|link| (link.from().clone(), link.to().clone(), link.uses()))
        .collect();
    assert_eq!(at_root, links_written(CALLS, "Links at the root"));
    assert_eq!(
        links(&graph, "shapes"),
        links_written(CALLS, "Links under `shapes`")
    );
}

#[test]
fn a_go_file_changed_since_the_compiler_read_it_has_no_uses_until_it_is_read_again() {
    let read = read(CALLS);
    let scip = index(CALLS);
    let graph = graph_of(&read, &scip, &["report/report.go"]);

    let report = |id: &NodeId| match id {
        NodeId::Path(path) => path.as_str() == "report/report.go",
        NodeId::Symbol(symbol) => symbol
            .to_string()
            .starts_with("gomod example.com/gocalls . `example.com/gocalls/report`/"),
    };
    assert!(
        !graph
            .uses()
            .iter()
            .any(|one| report(&one.from) && one.known != best_effort()),
        "the changed file has no use the compiler read"
    );
    assert_eq!(referenced(&graph), 17 - 8, "report.go's eight references");
    assert_eq!(
        parameter_uses(&graph, &best_effort()),
        ["report/Describe(). -> report/Describe().(square) @15"],
        "its parameter's use read from its text"
    );
    assert_eq!(
        sorted(parameter_uses(&graph, &Known::Exact)),
        named(&NAMED[1..])
    );
    assert!(
        passed(&graph).is_empty(),
        "no call the compiler still resolves passes a value"
    );
    assert_eq!(graph.counts().compiled, 3);
    assert_eq!(graph.counts().best_effort, 1);
    let text =
        graph::build(&files(&read), &HashMap::new(), &Languages::built_in()).expect("a graph");
    assert_eq!(
        sorted(parameter_uses(&text, &best_effort())),
        named(&NAMED),
        "from the text, each parameter's uses in its function's body"
    );
    assert_eq!(
        text.uses().len(),
        NAMED.len(),
        "and no other use of a Go file, nor a value passed"
    );
}

/// The rows of the README's table under `heading`, each cell's outer
/// backticks taken off.
fn table(name: &str, heading: &str) -> Vec<Vec<String>> {
    let readme =
        fs::read_to_string(fixture(name).join("README.md")).expect("the fixture's README is there");
    let section = readme
        .split("\n## ")
        .find(|section| section.starts_with(heading))
        .unwrap_or_else(|| panic!("the README has a section `{heading}`"));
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
