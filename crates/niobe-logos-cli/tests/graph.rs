// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The code graph of the `calls` fixture, the compiler's index of it joined
//! to what the syntax tier reads. The expected callers and links are the
//! tables in the fixture's README, worked out by hand from the source and
//! the index.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::PathBuf;

use niobe_logos_cli::graph::{self, Compiled, File, Graph};
use niobe_logos_core::{Known, LinkKind, NodeId, NodeKind, RepoPath, Sha256, Symbol};
use niobe_logos_scip::Scip;
use niobe_logos_syntax::{FileItems, Languages, place, read_rust};

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../niobe-logos-scip/tests/fixtures/calls")
}

const FILES: [&str; 6] = [
    "src/lib.rs",
    "src/facade.rs",
    "src/geometry.rs",
    "src/geometry/square.rs",
    "src/report.rs",
    "src/stats.rs",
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
            let place = place(&path, "calls");
            let module: Vec<&str> = place.module().iter().map(String::as_str).collect();
            let items = read_rust(&text, place.package(), &module).expect("the fixture parses");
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
    let symbol =
        Symbol::parse(&format!("cargo calls . {descriptors}")).expect("a symbol the test writes");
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

#[test]
fn the_compiler_finds_the_callers_through_a_trait_a_generic_and_a_re_export() {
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
            (
                "geometry/Shape#area().",
                &["geometry/total().", "stats/largest()."]
            ),
            ("geometry/Shape#sides().", &["geometry/total()."]),
            ("geometry/total().", &["stats/of_squares()."]),
            ("geometry/square/impl#[Square]new().", &["report/build()."]),
            (
                "geometry/square/impl#[Square][Shape]area().",
                &["report/describe()."]
            ),
            ("report/build().", &["report/named/built()."]),
        ])
    );
    assert_eq!(
        graph
            .uses()
            .iter()
            .filter(|one| !parameter(&one.to))
            .count(),
        30,
        "one use for each reference the README lists"
    );
    assert!(graph.uses().iter().all(|one| one.known == Known::Exact));
    assert_eq!(graph.counts().compiled, 6);
    assert_eq!(graph.counts().unjoined, 0);
}

/// Whether `id` names a parameter, as `total().(all)` does.
fn parameter(id: &NodeId) -> bool {
    matches!(id, NodeId::Symbol(symbol) if symbol.to_string().ends_with(')'))
}

/// Each use reaching a parameter as `kind from -> to line`, the package's
/// prefix left off, sorted.
fn reaching_parameters(graph: &Graph) -> Vec<String> {
    let short = |id: &NodeId| id.to_string().replace("cargo calls . ", "");
    let mut listed: Vec<String> = graph
        .uses()
        .iter()
        .filter(|one| parameter(&one.to))
        .map(|one| {
            let kind = match one.kind {
                LinkKind::Passes => "passes",
                LinkKind::References => "names",
                LinkKind::Calls | LinkKind::Imports | LinkKind::Implements => "other",
            };
            let line = one
                .line
                .map_or_else(|| "-".to_owned(), |line| line.to_string());
            format!("{kind} {} -> {} {line}", short(&one.from), short(&one.to))
        })
        .collect();
    listed.sort();
    listed
}

#[test]
fn each_parameter_is_named_by_its_function_and_passed_a_value_by_each_call_as_the_readme_lists() {
    let read = read();
    let scip = index();
    let graph = graph::build(
        &files(&read),
        &compiled(&read, &scip, &[]),
        &Languages::built_in(),
    )
    .expect("a graph");

    let parameters = graph
        .tree()
        .children(&symbol("geometry/total()."))
        .map(|node| (node.kind(), node.name().to_owned()))
        .collect::<Vec<_>>();
    assert_eq!(parameters, [(NodeKind::Parameter, "all".to_owned())]);
    assert_eq!(
        reaching_parameters(&graph),
        [
            "names geometry/square/impl#[Square][Shape]area(). -> \
             geometry/square/impl#[Square][Shape]area().(self) 23",
            "names geometry/square/impl#[Square][Shape]area(). -> \
             geometry/square/impl#[Square][Shape]area().(self) 23",
            "names geometry/square/impl#[Square]new(). -> \
             geometry/square/impl#[Square]new().(side) 17",
            "names geometry/total(). -> geometry/total().(all) 21",
            "names report/describe(). -> report/describe().(square) 15",
            "names stats/largest(). -> stats/largest().(all) 16",
            "names stats/of_squares(). -> stats/of_squares().(all) 11",
            "passes geometry/total(). -> geometry/Shape#area().(self) 21",
            "passes report/build(). -> geometry/square/impl#[Square]new().(side) 10",
            "passes report/describe(). -> geometry/square/impl#[Square][Shape]area().(self) 15",
            "passes stats/largest(). -> geometry/Shape#area().(self) 16",
            "passes stats/of_squares(). -> geometry/total().(all) 11",
        ]
    );
    assert!(
        graph
            .uses()
            .iter()
            .filter(|one| parameter(&one.to))
            .all(|one| one.known == Known::Exact)
    );
}

#[test]
fn without_the_compiler_a_parameter_is_named_and_passed_a_value_best_effort() {
    let read = read();
    let graph =
        graph::build(&files(&read), &HashMap::new(), &Languages::built_in()).expect("a graph");

    assert_eq!(
        reaching_parameters(&graph),
        [
            "names geometry/square/impl#[Square][Shape]area(). -> \
             geometry/square/impl#[Square][Shape]area().(self) 23",
            "names geometry/square/impl#[Square][Shape]area(). -> \
             geometry/square/impl#[Square][Shape]area().(self) 23",
            "names geometry/square/impl#[Square]new(). -> \
             geometry/square/impl#[Square]new().(side) 17",
            "names geometry/total(). -> geometry/total().(all) 21",
            "names report/describe(). -> report/describe().(square) 15",
            "names stats/largest(). -> stats/largest().(all) 16",
            "names stats/of_squares(). -> stats/of_squares().(all) 11",
            "passes report/build(). -> geometry/square/impl#[Square]new().(side) 10",
            "passes stats/of_squares(). -> geometry/total().(all) 11",
        ]
    );
}

#[test]
fn without_the_compiler_the_syntax_tier_answers_each_use_best_effort() {
    let read = read();
    let graph =
        graph::build(&files(&read), &HashMap::new(), &Languages::built_in()).expect("a graph");

    assert_eq!(
        callers(&graph),
        expected(&[
            ("geometry/square/impl#[Square]new().", &["report/build()."]),
            ("geometry/total().", &["stats/of_squares()."]),
            ("report/build().", &["report/named/built()."]),
        ])
    );
    assert!(!graph.uses().is_empty());
    assert!(
        graph
            .uses()
            .iter()
            .all(|one| matches!(one.known, Known::BestEffort(_)))
    );
    let links = graph
        .tree()
        .links_at(&path("src"), graph.uses())
        .expect("links");
    assert!(!links.is_empty());
    assert!(
        links
            .iter()
            .all(|link| link.exact() == 0 && !link.is_exact())
    );
    assert_eq!(graph.counts().best_effort, 6);
}

#[test]
fn each_link_under_src_counts_the_uses_between_the_parts_under_its_ends() {
    let read = read();
    let scip = index();
    let graph = graph::build(
        &files(&read),
        &compiled(&read, &scip, &[]),
        &Languages::built_in(),
    )
    .expect("a graph");

    let links: Vec<(NodeId, NodeId, u64, Option<NodeId>)> = graph
        .tree()
        .links_at(&path("src"), graph.uses())
        .expect("links")
        .into_iter()
        .map(|link| {
            (
                link.from().clone(),
                link.to().clone(),
                link.uses(),
                link.through().cloned(),
            )
        })
        .collect();

    let facade = Some(path("src/facade.rs"));
    assert_eq!(
        links,
        vec![
            (path("src/facade.rs"), path("src/geometry"), 1, None),
            (path("src/facade.rs"), path("src/geometry.rs"), 1, None),
            (path("src/geometry"), path("src/geometry.rs"), 2, None),
            (
                path("src/report.rs"),
                path("src/geometry"),
                7,
                facade.clone()
            ),
            (path("src/report.rs"), path("src/geometry.rs"), 1, facade),
            (path("src/stats.rs"), path("src/geometry"), 2, None),
            (path("src/stats.rs"), path("src/geometry.rs"), 5, None),
        ]
    );
}

#[test]
fn a_file_changed_since_the_compiler_read_it_has_its_uses_from_the_syntax_tier() {
    let read = read();
    let scip = index();
    let graph = graph::build(
        &files(&read),
        &compiled(&read, &scip, &["src/report.rs"]),
        &Languages::built_in(),
    )
    .expect("a graph");

    let report = |id: &NodeId| match id {
        NodeId::Path(path) => path.as_str() == "src/report.rs",
        NodeId::Symbol(symbol) => symbol.to_string().starts_with("cargo calls . report/"),
    };
    for one in graph.uses() {
        match report(&one.from) {
            true => assert!(matches!(one.known, Known::BestEffort(_)), "{one:?}"),
            false => assert_eq!(one.known, Known::Exact, "{one:?}"),
        }
    }
    assert!(graph.uses().iter().any(|one| !report(&one.from)));
    assert_eq!(graph.counts().compiled, 5);
    assert_eq!(graph.counts().best_effort, 1);
    let written = callers(&graph);
    assert_eq!(
        written.get(&symbol("geometry/square/impl#[Square]new().")),
        expected(&[("geometry/square/impl#[Square]new().", &["report/build()."])])
            .get(&symbol("geometry/square/impl#[Square]new().")),
        "a call through a re-export is found from the text"
    );
    assert!(
        !written.contains_key(&symbol("geometry/square/impl#[Square][Shape]area().")),
        "and one on a value is not"
    );
}
