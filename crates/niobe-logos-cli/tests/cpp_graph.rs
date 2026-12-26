// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The code graph of the `cppcalls` fixture, scip-clang's index joined to
//! the parts the syntax tier reads: a function or type by the part of its
//! name defined where scip-clang defines it, a file an `#include` or a
//! macro names by its node. The expected uses, callers and links are the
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
use niobe_logos_core::link::Use;
use niobe_logos_core::{Known, Label, LinkKind, NodeId, RepoPath, Sha256, Symbol};
use niobe_logos_scip::Scip;
use niobe_logos_syntax::{FileItems, Languages, Reading, Surroundings};

const CALLS: &str = "cppcalls";
const TOTAL: &str = "src/total.cpp";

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
/// path, the root by none.
fn node(written: &str) -> NodeId {
    if written.is_empty() {
        return NodeId::Path(RepoPath::root());
    }
    match written.starts_with(". . . ") {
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

/// Whether `id` names a parameter, whose symbol alone ends in `)`.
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

/// `id` with the empty manager and package left off.
fn short(id: &NodeId) -> String {
    id.to_string().replace(". . . ", "")
}

/// Each use of `kind` that is `known` so and reaches a parameter, as
/// `from -> to @line`, sorted.
fn reaching(graph: &Graph, kind: LinkKind, known: &Known) -> Vec<String> {
    let mut found: Vec<String> = graph
        .uses()
        .iter()
        .filter(|one| one.kind == kind && parameter(&one.to) && &one.known == known)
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

/// The parameters' uses the README lists, by the compiler and by the text
/// alike.
const NAMED: [&str; 8] = [
    "`$anonymous_namespace_c/util.c`/floor_of(). -> `$anonymous_namespace_c/util.c`/floor_of().(value) @11",
    "`$anonymous_namespace_c/util.c`/floor_of(). -> `$anonymous_namespace_c/util.c`/floor_of().(value) @11",
    "clamp(). -> clamp().(value) @16",
    "geo/Square#Square(). -> geo/Square#Square().(side) @8",
    "`$anonymous_namespace_src/total.cpp`/floor_of(). -> `$anonymous_namespace_src/total.cpp`/floor_of().(value) @9",
    "`$anonymous_namespace_src/total.cpp`/floor_of(). -> `$anonymous_namespace_src/total.cpp`/floor_of().(value) @9",
    "geo/total(). -> geo/total().(count) @16",
    "geo/total(). -> geo/total().(all) @17",
];

/// The values passed the README lists.
const PASSED: [&str; 5] = [
    "main(). -> geo/Square#Square().(side) @8",
    "main(). -> geo/total().(all) @10",
    "main(). -> geo/total().(count) @10",
    "clamp(). -> `$anonymous_namespace_c/util.c`/floor_of().(value) @16",
    "geo/total(). -> `$anonymous_namespace_src/total.cpp`/floor_of().(value) @23",
];

/// Every use, by its ends and kind, with how many there are, but those of
/// a parameter and the values passed, which the README tables apart.
fn uses(graph: &Graph) -> BTreeMap<(NodeId, NodeId, LinkKind), u64> {
    let mut counted = BTreeMap::new();
    for one in graph.uses().iter().filter(|one| referencing(one)) {
        *counted
            .entry((one.from.clone(), one.to.clone(), one.kind))
            .or_insert(0) += 1;
    }
    counted
}

fn kind(written: &str) -> LinkKind {
    match written {
        "calls" => LinkKind::Calls,
        "references" => LinkKind::References,
        "imports" => LinkKind::Imports,
        other => panic!("the README writes a kind of use: {other}"),
    }
}

#[test]
fn every_use_scip_clang_names_joins_the_part_or_file_the_readme_says() {
    let read = read(CALLS);
    let scip = index(CALLS);
    let graph = graph_of(&read, &scip, &[]);

    let expected: BTreeMap<(NodeId, NodeId, LinkKind), u64> = table(CALLS, "Joined")
        .iter()
        .map(|row| {
            (
                (node(&row[0]), node(&row[1]), kind(&row[2])),
                row[3].parse().expect("a count of uses"),
            )
        })
        .collect();
    assert_eq!(uses(&graph), expected);
    assert_eq!(referenced(&graph), 27);
    assert!(graph.uses().iter().all(|one| one.known == Known::Exact));
    assert_eq!(graph.counts().compiled, 7);
    assert_eq!(
        graph.counts().unjoined,
        0,
        "the standard library's names are none of the project's own"
    );
}

#[test]
fn each_parameter_is_used_where_scip_clang_names_its_local_and_passed_each_value_bound() {
    let read = read(CALLS);
    let scip = index(CALLS);
    let graph = graph_of(&read, &scip, &[]);

    assert_eq!(
        reaching(&graph, LinkKind::References, &Known::Exact),
        written(&NAMED),
        "a member initializer's value is a use of the constructor's parameter"
    );
    assert_eq!(
        reaching(&graph, LinkKind::Passes, &Known::Exact),
        written(&PASSED),
        "a variable built with arguments calls the constructor, and the call of `clamp` \
         scip-clang leaves out passes nothing"
    );
    assert_eq!(
        graph.uses().len(),
        27 + NAMED.len() + PASSED.len(),
        "nothing else"
    );
}

#[test]
fn each_caller_is_the_readmes_and_a_static_function_is_called_in_its_own_file() {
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
}

#[test]
fn each_link_counts_the_uses_between_the_parts_under_its_ends() {
    let read = read(CALLS);
    let scip = index(CALLS);
    let graph = graph_of(&read, &scip, &[]);

    assert_eq!(
        links(&graph, ""),
        links_written(CALLS, "Links under the root")
    );
    assert_eq!(
        links(&graph, "src"),
        links_written(CALLS, "Links under `src`")
    );
    assert_eq!(
        links(&graph, "include/geo"),
        links_written(CALLS, "Links under `include/geo`")
    );
}

#[test]
fn a_file_changed_since_the_compiler_read_it_has_no_uses_and_what_it_defines_is_placed_nowhere() {
    let read = read(CALLS);
    let scip = index(CALLS);
    let graph = graph_of(&read, &scip, &[TOTAL]);

    let total = node(TOTAL);
    let in_total = |id: &NodeId| *id == total || graph.tree().child_holding(&total, id).is_some();
    assert!(
        !graph
            .uses()
            .iter()
            .any(|one| in_total(&one.from) && one.known == Known::Exact)
    );
    assert_eq!(
        reaching(&graph, LinkKind::References, &best_effort()),
        written(&NAMED[4..]),
        "its parameters' uses are read from its text"
    );
    assert_eq!(
        reaching(&graph, LinkKind::Passes, &Known::Exact),
        written(&[PASSED[0], PASSED[3]]),
        "and nothing passes into or out of it"
    );
    assert_eq!(
        referenced(&graph),
        27 - 4 - 1,
        "total.cpp's four uses, and main's call of `total`, whose definition is not where it was"
    );
    assert_eq!(graph.counts().unjoined, 1, "main's call of `total`");
    assert_eq!(graph.counts().compiled, 6);
    assert_eq!(graph.counts().best_effort, 1);
    assert!(
        graph.uses().iter().any(|one| one.kind == LinkKind::Calls
            && one.to == node(". . . `$anonymous_namespace_c/util.c`/floor_of().")),
        "`floor_of` in util.c, now the only one placed, is still called by `clamp`"
    );
    let text =
        graph::build(&files(&read), &HashMap::new(), &Languages::built_in()).expect("a graph");
    assert_eq!(
        reaching(&text, LinkKind::References, &best_effort()),
        written(&NAMED),
        "the parameters' uses are read from the text"
    );
    assert_eq!(
        text.uses().len(),
        NAMED.len(),
        "and no other use of a C or C++ file"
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

#[test]
fn a_use_in_a_part_left_out_as_a_duplicate_is_from_its_own_file_not_the_part_kept() {
    let mut read = read(CALLS);
    let first = RepoPath::new("a/first.c").expect("a path");
    let source = "int main(void) {\n    return 0;\n}\n";
    let languages = Languages::built_in();
    let language = languages.of(&first).expect("C is read");
    let items = language
        .read(
            source,
            &language.place(&first, &Surroundings::new(CALLS)),
            Reading::Whole,
        )
        .expect("the file parses");
    read.insert(
        0,
        Read {
            path: first,
            content: Sha256::of(source.as_bytes()),
            items,
        },
    );
    let scip = index(CALLS);
    let graph = graph_of(&read, &scip, &[]);

    let main = node(". . . main().");
    assert_eq!(
        graph
            .tree()
            .child_holding(&node("a"), &main)
            .map(|kept| kept.id().clone()),
        Some(node("a/first.c")),
        "the first file's `main` is the one kept"
    );
    assert!(
        !graph.uses().iter().any(|one| one.from == main),
        "nothing in a/first.c uses anything"
    );
    let from_main_cpp = graph
        .uses()
        .iter()
        .filter(|one| one.from == node("src/main.cpp") && one.kind != LinkKind::Passes)
        .count();
    assert_eq!(
        from_main_cpp, 7,
        "its two imports and the five uses in its `main`"
    );
}
