// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The code graph of the `javacalls` fixture, scip-java's index joined to
//! the parts the syntax tier reads, each file in the namespaces its
//! `package` declaration names. The expected callers and links are the
//! tables in the fixture's README, worked out by hand from the source and
//! the index.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use niobe_logos_cli::graph::{self, Compiled, File, Graph};
use niobe_logos_core::{Known, Label, LinkKind, NodeId, RepoPath, Sha256, Symbol, Use};
use niobe_logos_scip::Scip;
use niobe_logos_syntax::{FileItems, Languages, Reading, Surroundings};

const CALLS: &str = "javacalls";
const MIXED: &str = "javakotlin";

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
    index_in(name, "index.scip")
}

fn index_in(name: &str, file: &str) -> Scip {
    let bytes = fs::read(fixture(name).join(file)).expect("the index is there");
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

/// What the compilers read of each file, as of the content the file has
/// now unless `changed` names it, which reads as edited since.
fn compiled<'a>(
    read: &[Read],
    scips: &[&'a Scip],
    changed: &[&str],
) -> HashMap<RepoPath, Compiled<'a>> {
    scips
        .iter()
        .flat_map(|scip| scip.documents())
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

fn graph_of(read: &[Read], scips: &[&Scip], changed: &[&str]) -> Graph {
    graph::build(
        &files(read),
        &compiled(read, scips, changed),
        &Languages::built_in(),
    )
    .expect("a graph")
}

/// A node as the README writes it: a symbol, or a file or folder by its
/// path.
fn node(written: &str) -> NodeId {
    match written.starts_with("maven ") {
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

const SQUARE: &str = "maven . . com/example/shapes/Square#";
const SHAPES: &str = "src/main/java/com/example/shapes";
const EXAMPLE: &str = "src/main/java/com/example";
const REPORT: &str = "src/main/java/com/example/report/Report.java";

fn parameter(id: &NodeId) -> bool {
    matches!(id, NodeId::Symbol(symbol) if symbol.to_string().ends_with(')'))
}

/// A use the README's tables of references list: neither one of a
/// parameter nor a value passed, which it tables apart.
fn referencing(one: &Use) -> bool {
    one.kind != LinkKind::Passes && !parameter(&one.to)
}

fn referenced(graph: &Graph) -> usize {
    graph.uses().iter().filter(|one| referencing(one)).count()
}

/// `id` with the package's prefix left off.
fn short(id: &NodeId) -> String {
    id.to_string().replace("maven . . com/example/", "")
}

/// Each use of a parameter that is `known` so, as `from -> to @line`,
/// sorted.
fn parameter_uses(graph: &Graph, known: &Known) -> Vec<String> {
    let mut found: Vec<String> = graph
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
        .collect();
    found.sort();
    found
}

/// Each value passed, as `from -> to @line`, sorted.
fn passed(graph: &Graph) -> Vec<String> {
    let mut found: Vec<String> = graph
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
        .collect();
    found.sort();
    found
}

fn best_effort() -> Known {
    Known::BestEffort(Label::new("parameter-name").expect("a label"))
}

fn written(lines: &[&str]) -> Vec<String> {
    let mut found: Vec<String> = lines.iter().map(|one| (*one).to_owned()).collect();
    found.sort();
    found
}

/// The values passed the `javacalls` README lists.
const PASSED: [&str; 7] = [
    "App#main(). -> report/Report#named().(side) @10",
    "shapes/Square#of(). -> shapes/Square#`<init>`().(side) @19",
    "shapes/SquareTest#area(). -> shapes/Square#of().(side) @13",
    "report/Report#named(). -> shapes/Square#of().(side) @16",
    "report/Report#named(). -> report/Report#describe().(square) @17",
    "report/Report#named(). -> shapes/Shapes#total().(shapes) @17",
    "report/Report#named(). -> shapes/Square#`<init>`().(side) @17",
];

/// The parameters' uses the `javacalls` README lists, by the compiler and
/// by the text alike.
const NAMED: [&str; 7] = [
    "report/Report#describe(). -> report/Report#describe().(square) @12",
    "report/Report#describe(). -> report/Report#describe().(square) @12",
    "report/Report#named(). -> report/Report#named().(side) @16",
    "report/Report#named(). -> report/Report#named().(side) @17",
    "shapes/Shapes#total(). -> shapes/Shapes#total().(shapes) @11",
    "shapes/Square#`<init>`(). -> shapes/Square#`<init>`().(side) @10",
    "shapes/Square#of(). -> shapes/Square#of().(side) @19",
];

#[test]
fn every_reference_joins_a_java_part_and_each_caller_is_the_readmes() {
    let read = read(CALLS);
    let scip = index(CALLS);
    let graph = graph_of(&read, &[&scip], &[]);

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
        31,
        "one use for each of the README's 37 references but the six guesses"
    );
    assert_eq!(
        parameter_uses(&graph, &Known::Exact),
        written(&NAMED),
        "each parameter's uses, by the local scip-java defines where its name is written"
    );
    assert_eq!(
        passed(&graph),
        written(&PASSED),
        "the README's values passed"
    );
    assert_eq!(
        graph
            .uses()
            .iter()
            .filter(|one| one.to == node(SQUARE))
            .count(),
        10,
        "`Square` named six times and its field `side` four"
    );
    assert!(
        !graph
            .uses()
            .iter()
            .any(|one| one.to == node("maven . . com/example/shapes/SquareTest#")),
        "a method imported from JUnit, guessed under the test, names no part"
    );
    assert_eq!(
        graph
            .uses()
            .iter()
            .filter(|one| one.to == node("maven . . com/example/shapes/Unit#"))
            .count(),
        4,
        "`Unit` named once, its unwritten `values()` once and its constructor twice"
    );
    let from_files = graph
        .uses()
        .iter()
        .filter(|one| referencing(one) && matches!(one.from, NodeId::Path(_)))
        .count();
    assert_eq!(from_files, 3, "the three types named on import lines");
    assert!(!graph.uses().iter().any(|one| one.kind == LinkKind::Imports));
    assert!(graph.uses().iter().all(|one| one.known == Known::Exact));
    assert_eq!(graph.counts().compiled, 7);
    assert_eq!(
        graph.counts().unjoined,
        0,
        "a guess is none of the project's own"
    );
}

#[test]
fn each_link_counts_the_uses_between_the_parts_under_its_ends() {
    let read = read(CALLS);
    let scip = index(CALLS);
    let graph = graph_of(&read, &[&scip], &[]);

    assert_eq!(
        links(&graph, EXAMPLE),
        links_written(CALLS, "Links under `src/main/java/com/example`")
    );
    assert_eq!(
        links(&graph, SHAPES),
        links_written(CALLS, "Links under `src/main/java/com/example/shapes`")
    );
    assert_eq!(
        links(&graph, "src"),
        links_written(CALLS, "Links under `src`")
    );
}

#[test]
fn a_java_file_changed_since_the_compiler_read_it_has_no_uses_until_it_is_read_again() {
    let read = read(CALLS);
    let scip = index(CALLS);
    let graph = graph_of(&read, &[&scip], &[REPORT]);

    let report = |id: &NodeId| match id {
        NodeId::Path(path) => path.as_str() == REPORT,
        NodeId::Symbol(symbol) => symbol
            .to_string()
            .starts_with("maven . . com/example/report/"),
    };
    assert!(
        !graph
            .uses()
            .iter()
            .any(|one| report(&one.from) && one.known != best_effort()),
        "the changed file has no use the compiler read"
    );
    assert_eq!(
        referenced(&graph),
        31 - 12,
        "Report.java's twelve references"
    );
    assert_eq!(
        parameter_uses(&graph, &best_effort()),
        written(&NAMED[..4]),
        "its parameters' uses read from its text"
    );
    assert_eq!(parameter_uses(&graph, &Known::Exact), written(&NAMED[4..]));
    assert_eq!(
        passed(&graph),
        written(&PASSED[..3]),
        "only the calls the compiler still resolves pass a value, to a parameter the changed \
         file's text still holds among them"
    );
    assert_eq!(graph.counts().compiled, 6);
    assert_eq!(graph.counts().best_effort, 1);
    let text =
        graph::build(&files(&read), &HashMap::new(), &Languages::built_in()).expect("a graph");
    assert_eq!(
        parameter_uses(&text, &best_effort()),
        written(&NAMED),
        "from the text, each parameter's uses in its method's body"
    );
    assert_eq!(
        text.uses().len(),
        NAMED.len(),
        "and no other use of a Java file, nor a value passed"
    );
}

#[test]
fn java_beside_kotlin_joins_both_ways_and_a_guessed_kotlin_name_as_a_best_effort() {
    let read = read(MIXED);
    let java = index(MIXED);
    let kotlin = index_in(MIXED, "kotlin.scip");
    let graph = graph_of(&read, &[&java, &kotlin], &[]);

    let mut uses: Vec<(NodeId, NodeId, LinkKind, Known)> = graph
        .uses()
        .iter()
        .filter(|one| referencing(one))
        .map(|one| {
            (
                one.from.clone(),
                one.to.clone(),
                one.kind,
                one.known.clone(),
            )
        })
        .collect();
    uses.sort();
    let mut expected: Vec<(NodeId, NodeId, LinkKind, Known)> = table(MIXED, "Joined")
        .iter()
        .map(|row| {
            let kind = match row[2].as_str() {
                "calls" => LinkKind::Calls,
                "references" => LinkKind::References,
                other => panic!("the README writes a kind of use: {other}"),
            };
            let known = match row[3].as_str() {
                "exact" => Known::Exact,
                label => Known::BestEffort(Label::new(label).expect("the README writes a label")),
            };
            (node(&row[0]), node(&row[1]), kind, known)
        })
        .collect();
    expected.sort();
    assert_eq!(uses, expected);
    assert_eq!(
        parameter_uses(&graph, &Known::Exact),
        written(&[
            "app/Units#label(). -> app/Units#label().(value) @10",
            "shapes/largest(). -> shapes/largest().(shapes) @18",
        ])
    );
    assert_eq!(
        passed(&graph),
        written(&[
            "app/App#main(). -> app/Units#label().(value) @15",
            "app/App#main(). -> shapes/largest().(shapes) @14",
            "shapes/Square#inUnits(). -> app/Units#label().(value) @15",
        ]),
        "each language's calls pass values to the other's parameters"
    );
    let jvm = Known::BestEffort(Label::new("jvm-name").expect("a label"));
    assert_eq!(
        graph
            .uses()
            .iter()
            .filter(|one| one.kind == LinkKind::Passes && one.known == jvm)
            .count(),
        1,
        "the value passed to a Kotlin function the Java's index guessed is a best effort as the \
         call is"
    );
    assert_eq!(graph.counts().compiled, 3);
    assert_eq!(
        graph.counts().unjoined,
        0,
        "`ShapeKt` is a guess, none of the project's own"
    );
    assert_eq!(
        links(&graph, "src/main"),
        links_written(MIXED, "Links under `src/main`")
    );
    assert_eq!(
        links(&graph, "src/main/java/com/example/app"),
        links_written(MIXED, "Links under `src/main/java/com/example/app`")
    );
}

#[test]
fn java_beside_kotlin_with_no_kotlin_index_joins_a_guessed_name_to_the_kotlin_part() {
    let read = read(MIXED);
    let java = index(MIXED);
    let graph = graph_of(&read, &[&java], &[]);

    let jvm = Known::BestEffort(Label::new("jvm-name").expect("a label"));
    let reached: BTreeSet<NodeId> = graph
        .uses()
        .iter()
        .filter(|one| one.known == jvm && one.kind != LinkKind::Passes)
        .map(|one| one.to.clone())
        .collect();
    assert_eq!(
        reached,
        [
            "maven . . com/example/shapes/largest().",
            "maven . . com/example/shapes/Square#inUnits().",
            "maven . . com/example/shapes/Shape#area().",
        ]
        .into_iter()
        .map(node)
        .collect(),
        "the parts the syntax tier reads stand for what the Kotlin analysis would name"
    );
    assert_eq!(graph.counts().compiled, 2);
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
