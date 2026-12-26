// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The code graph of the `tscalls` and `tsmerge` fixtures, scip-typescript's
//! index of each joined to the parts the syntax tier reads, each file placed
//! among the `package.json` and `tsconfig.json` files the fixture lists. The
//! expected callers and links are the tables in the fixtures' READMEs,
//! worked out by hand from the source and the index.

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

const CALLS: &str = "tscalls";
const MERGE: &str = "tsmerge";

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

/// The fixture's root and every `package.json` it lists with the name each
/// holds.
fn surroundings(name: &str) -> Surroundings {
    let text = |path: &RepoPath| fs::read_to_string(fixture(name).join(path.as_str())).ok();
    let mut around = Surroundings::new(name);
    for (path, package) in Languages::built_in().read_manifests(&listing(name), text) {
        around.add(&path, package);
    }
    around
}

fn read(name: &str) -> Vec<Read> {
    let languages = Languages::built_in();
    let listed = listing(name);
    let text = |path: &RepoPath| fs::read_to_string(fixture(name).join(path.as_str())).ok();
    let around = surroundings(name);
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

/// The values passed with calls in the `tscalls` fixture, as its README's
/// table lists them.
const PASSED: [&str; 5] = [
    "report . src/`report.ts`/build. -> @calls/shapes . src/`square.ts`/Square#`<constructor>`().(side) @10",
    "report . src/`report.ts`/named(). -> report . src/`report.ts`/describe().(square) @13",
    "report . src/`report.ts`/named(). -> @calls/shapes . src/`index.ts`/total().(shapes) @13",
    ". . scripts/`run.ts`/main(). -> @calls/shapes . src/`index.ts`/total().(shapes) @7",
    ". . scripts/`run.ts`/main(). -> @calls/shapes . src/`square.ts`/Square#`<constructor>`().(side) @7",
];

/// The uses of its own parameters each function makes, read from the text,
/// as `function -> parameter @line`, the manager left off.
fn named_in_text(graph: &Graph) -> Vec<String> {
    let label = Known::BestEffort(Label::new("parameter-name").expect("a label"));
    let short = |id: &NodeId| id.to_string().replace("npm ", "");
    graph
        .uses()
        .iter()
        .filter(|one| one.known == label)
        .map(|one| {
            assert_eq!(one.kind, LinkKind::References);
            format!(
                "{} -> {} @{}",
                short(&one.from),
                short(&one.to),
                one.line.unwrap_or(0)
            )
        })
        .collect()
}

/// The uses the graph holds but the values passed with calls, which the
/// README's tables of references leave out.
fn referenced(graph: &Graph) -> usize {
    graph
        .uses()
        .iter()
        .filter(|one| one.kind != LinkKind::Passes)
        .count()
}

/// Each value passed as `from -> to`, the manager left off, in the order
/// the graph holds them.
fn passed(graph: &Graph) -> Vec<String> {
    let short = |id: &NodeId| id.to_string().replace("npm ", "");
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
    match written.starts_with("npm ") {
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

#[test]
fn every_reference_joins_a_typescript_or_javascript_part_and_each_caller_is_the_readmes() {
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
        29,
        "one use for each of the README's 29 references"
    );
    assert_eq!(
        passed(&graph),
        PASSED,
        "the README's values passed, each where the compiler resolved the call"
    );
    assert_eq!(
        graph
            .uses()
            .iter()
            .filter(|one| one.kind == LinkKind::Imports)
            .count(),
        8,
        "the README's eight references on an import or re-export line"
    );
    assert!(graph.uses().iter().all(|one| one.known == Known::Exact));
    assert_eq!(graph.counts().compiled, 6);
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
        links(&graph, "packages"),
        links_written(CALLS, "Links under `packages`")
    );
    assert_eq!(
        links(&graph, "packages/shapes/src"),
        links_written(CALLS, "Links under `packages/shapes/src`")
    );
}

#[test]
fn a_typescript_file_changed_since_the_compiler_read_it_has_no_uses_until_it_is_read_again() {
    let read = read(CALLS);
    let scip = index(CALLS);
    let graph = graph_of(&read, &scip, &["packages/report/src/report.ts"]);

    let report = |id: &NodeId| match id {
        NodeId::Path(path) => path.as_str() == "packages/report/src/report.ts",
        NodeId::Symbol(symbol) => symbol
            .to_string()
            .starts_with("npm report . src/`report.ts`/"),
    };
    assert_eq!(
        named_in_text(&graph),
        ["report . src/`report.ts`/describe(). -> report . src/`report.ts`/describe().(square) @7"],
        "the changed file's parameters are named as the text reads them"
    );
    assert!(
        !graph
            .uses()
            .iter()
            .any(|one| report(&one.from) && one.kind != LinkKind::References),
        "and it calls and imports nothing the compiler read"
    );
    assert_eq!(
        referenced(&graph),
        29 - 11 + 1,
        "report.ts's eleven references gone, and its parameter's one use read from the text"
    );
    assert_eq!(
        passed(&graph),
        PASSED[3..],
        "only the calls the compiler still resolves pass a value"
    );
    assert_eq!(graph.counts().compiled, 5);
    assert_eq!(graph.counts().best_effort, 1);
    let text =
        graph::build(&files(&read), &HashMap::new(), &Languages::built_in()).expect("a graph");
    assert_eq!(
        named_in_text(&text),
        [
            "report . src/`report.ts`/describe(). -> report . src/`report.ts`/describe().(square) @7",
            "@calls/shapes . src/`index.ts`/total(). -> @calls/shapes . src/`index.ts`/total().(shapes) @8",
        ],
        "with no compiler, each parameter's uses are read from its function's text, and the \
         constructor's `side`, used as `this.side` in another method, has none there"
    );
    assert!(
        passed(&text).is_empty(),
        "and no call is resolved to pass a value"
    );
    let mut by_path: Vec<(String, String)> = text
        .uses()
        .iter()
        .filter(|one| one.kind != LinkKind::References)
        .map(|one| {
            assert_eq!(one.kind, LinkKind::Imports);
            assert_eq!(
                one.known,
                Known::BestEffort(Label::new("import-path").expect("a label"))
            );
            (one.from.to_string(), one.to.to_string())
        })
        .collect();
    by_path.sort();
    assert_eq!(
        by_path,
        [
            (
                "packages/report/src/legacy.js",
                "packages/report/src/report.ts"
            ),
            (
                "packages/shapes/src/index.ts",
                "packages/shapes/src/shape.ts"
            ),
            (
                "packages/shapes/src/index.ts",
                "packages/shapes/src/square.ts"
            ),
            (
                "packages/shapes/src/square.ts",
                "packages/shapes/src/shape.ts"
            ),
            ("scripts/run.ts", "packages/shapes/src/index.ts"),
        ]
        .map(|(from, to)| (from.to_owned(), to.to_owned())),
        "with no compiler, only an import written as a path from the file's folder joins, to \
         the file it names"
    );
}

/// `source` read as the file at `written` in the `tscalls` fixture.
fn read_written(written: &str, source: &str) -> Read {
    let languages = Languages::built_in();
    let path = RepoPath::new(written).expect("a path inside the fixture");
    let language = languages.of(&path).expect("a language claims it");
    let items = language
        .read(
            source,
            &language.place(&path, &surroundings(CALLS)),
            Reading::Whole,
        )
        .expect("a small source reads");
    Read {
        path,
        content: Sha256::of(source.as_bytes()),
        items,
    }
}

#[test]
fn a_component_no_compiler_reads_is_joined_by_the_path_it_is_imported_by_and_imports_by() {
    let mut read = read(CALLS);
    let run = read
        .iter_mut()
        .find(|file| file.path.as_str() == "scripts/run.ts")
        .expect("the fixture holds scripts/run.ts");
    let source = fs::read_to_string(fixture(CALLS).join("scripts/run.ts")).expect("it is there");
    let lines = source.lines().count();
    *run = read_written(
        "scripts/run.ts",
        &format!("{source}import Panel from \"./Panel.vue\";\n"),
    );
    read.push(read_written(
        "scripts/Panel.vue",
        "<template><p>{{ shown }}</p></template>\n<script setup lang=\"ts\">\nimport { total } from \"../packages/shapes/src/index\";\nfunction shown(): number {\n  return 1;\n}\n</script>\n",
    ));
    let scip = index(CALLS);
    let graph = graph_of(&read, &scip, &[]);

    let import_path = Known::BestEffort(Label::new("import-path").expect("a label"));
    let joined: Vec<(String, String)> = graph
        .uses()
        .iter()
        .filter(|one| one.known == import_path)
        .map(|one| (one.from.to_string(), one.to.to_string()))
        .collect();
    assert_eq!(
        joined,
        [
            ("scripts/run.ts", "scripts/Panel.vue"),
            ("scripts/Panel.vue", "packages/shapes/src/index.ts"),
        ]
        .map(|(from, to)| (from.to_owned(), to.to_owned())),
        "the compiled file's import of the component on line {}, and the component's own",
        lines.saturating_add(1)
    );
    assert_eq!(
        referenced(&graph),
        29 + 2,
        "the compiler's 29, none of them joined again by path"
    );
    assert!(
        graph
            .tree()
            .get(&node("npm . . scripts/`Panel.vue`/shown()."))
            .is_some(),
        "the component's function is a part of it"
    );
}

#[test]
fn an_mdx_page_imports_by_path_and_each_section_uses_the_components_it_writes() {
    let mut read = read(CALLS);
    read.push(read_written(
        "scripts/Panel.vue",
        "<script setup lang=\"ts\">\nfunction shown(): number {\n  return 1;\n}\n</script>\n",
    ));
    read.push(read_written(
        "scripts/guide.mdx",
        "import Panel from './Panel.vue'\nimport { total } from '../packages/shapes/src/index'\n\n\
         # Guide\n\n## Showing\n\n<Panel />\n\n## Counting\n\nNo component here.\n",
    ));
    let scip = index(CALLS);
    let graph = graph_of(&read, &scip, &[]);

    let import_path = Known::BestEffort(Label::new("import-path").expect("a label"));
    let joined: Vec<(String, String, LinkKind)> = graph
        .uses()
        .iter()
        .filter(|one| one.known == import_path)
        .map(|one| (one.from.to_string(), one.to.to_string(), one.kind))
        .collect();
    assert_eq!(
        joined,
        [
            ("scripts/guide.mdx", "scripts/Panel.vue", LinkKind::Imports),
            (
                "scripts/guide.mdx",
                "packages/shapes/src/index.ts",
                LinkKind::Imports
            ),
            (
                "npm . . scripts/`guide.mdx`/Guide/Showing/",
                "scripts/Panel.vue",
                LinkKind::References
            ),
        ]
        .map(|(from, to, kind)| (from.to_owned(), to.to_owned(), kind)),
        "the page's two imports, and the one section that writes the component"
    );
    assert!(
        graph
            .tree()
            .get(&node("npm . . scripts/`guide.mdx`/Guide/Counting/"))
            .is_some(),
        "a section with no component is a part all the same"
    );
}

#[test]
fn a_name_written_once_is_one_use_of_the_declaration_it_names_not_of_what_merges_into_it() {
    let read = read(MERGE);
    let scip = index(MERGE);
    let graph = graph_of(&read, &scip, &[]);

    assert_eq!(
        referenced(&graph),
        14,
        "one use for each of the README's fourteen references"
    );
    assert_eq!(
        passed(&graph),
        ["merge . src/`user.ts`/use(). -> merge . src/`core.ts`/over().(a) @7"],
        "the overloaded function's parameter is the one its body is declared with"
    );
    assert!(
        !graph.uses().iter().any(|one| one.to == node("src/core.ts")),
        "`Both` is a use of the interface, a part, not of the file the `const` is in"
    );
    let mut at_src = links(&graph, "src");
    at_src.sort();
    let mut written = links_written(MERGE, "Links under `src`");
    written.sort();
    assert_eq!(at_src, written);
    assert_eq!(graph.counts().compiled, 3);
    assert_eq!(graph.counts().unjoined, 0);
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
