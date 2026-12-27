// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The code graph of the `gogen` fixture: hand-written Go using the code
//! protoc's plugins write from a schema, scip-go's index joined to the
//! parts the syntax tier reads, the generated files read as indexing reads
//! them — left out of the tree, each kept with the schema it names. The
//! expected joins are the table in the fixture's README, worked out by hand
//! from the source and the schema.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use niobe_logos_cli::graph::{self, Compiled, File, Graph};
use niobe_logos_core::{Known, LinkKind, NodeId, RepoPath, Sha256, Symbol};
use niobe_logos_index::{GeneratedFile, Indexed, Snapshot, Stat};
use niobe_logos_scip::Scip;
use niobe_logos_syntax::{FileItems, Languages, Reading, Surroundings, generated};

const NAME: &str = "gogen";

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../niobe-logos-scip/tests/fixtures")
        .join(NAME)
}

/// Every file the fixture holds, by its path from its root.
fn listing() -> Vec<RepoPath> {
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
    walk(&fixture(), &fixture(), &mut found);
    found.sort();
    found
}

struct Read {
    path: RepoPath,
    content: Sha256,
    items: FileItems,
}

fn bytes(path: &RepoPath) -> Vec<u8> {
    fs::read(fixture().join(path.as_str())).expect("the fixture is there")
}

/// The files the syntax tier reads, the generated ones left out as
/// indexing leaves them.
fn read() -> Vec<Read> {
    let languages = Languages::built_in();
    let listed = listing();
    let text = |path: &RepoPath| fs::read_to_string(fixture().join(path.as_str())).ok();
    let mut around = Surroundings::new(NAME);
    for (path, package) in languages.read_manifests(&listed, text) {
        around.add(&path, package);
    }
    listed
        .iter()
        .filter(|path| generated::source(path).is_none())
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

/// The generated files as indexing keeps them.
fn written() -> Vec<GeneratedFile> {
    listing()
        .into_iter()
        .filter(|path| generated::source(path).is_some())
        .map(|path| {
            let bytes = bytes(&path);
            let head = bytes.get(..generated::HEAD).unwrap_or(&bytes);
            let schema = generated::schema_named(&String::from_utf8_lossy(head))
                .map(|named| RepoPath::new(named).expect("the fixture names a path"));
            GeneratedFile {
                content: Sha256::of(&bytes),
                path,
                schema,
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

/// What the compiler read of each file, read or generated, as of the
/// content it has now unless `changed` names it.
fn compiled<'a>(
    read: &[Read],
    written: &[GeneratedFile],
    scip: &'a Scip,
    changed: &[&str],
) -> HashMap<RepoPath, Compiled<'a>> {
    scip.documents()
        .iter()
        .filter_map(|document| {
            let path = document.path();
            let content = read
                .iter()
                .find(|file| &file.path == path)
                .map(|file| file.content)
                .or_else(|| {
                    written
                        .iter()
                        .find(|file| &file.path == path)
                        .map(|file| file.content)
                })?;
            let content = match changed.contains(&path.as_str()) {
                true => Sha256::of(b"what the file held when the compiler read it"),
                false => content,
            };
            Some((path.clone(), Compiled { content, document }))
        })
        .collect()
}

fn graph_of(changed: &[&str]) -> Graph {
    let read = read();
    let written = written();
    let scip = index();
    graph::build_with(
        &files(&read),
        &compiled(&read, &written, &scip, changed),
        &Languages::built_in(),
        &graph::Beside {
            generated: &written,
            ..graph::Beside::default()
        },
    )
    .expect("a graph")
}

/// A node as the README writes it: a symbol, or a file by its path.
fn node(written: &str) -> NodeId {
    match written.contains(' ') {
        true => NodeId::Symbol(Box::new(
            Symbol::parse(written).expect("the README writes a symbol"),
        )),
        false => NodeId::Path(RepoPath::new(written).expect("the README writes a path")),
    }
}

/// Every use joined to a schema, as (from, to, kind).
fn joins(graph: &Graph) -> BTreeSet<(NodeId, NodeId, LinkKind)> {
    graph
        .uses()
        .iter()
        .filter(|one| matches!(&one.known, Known::BestEffort(rule) if rule.as_str() == "generated-from"))
        .map(|one| (one.from.clone(), one.to.clone(), one.kind))
        .collect()
}

const SERVER_AREA: &str = "gomod example.com/gogen . `example.com/gogen/server`/Server#Area().";
const MEASURE: &str = "gomod example.com/gogen . `example.com/gogen/client`/Measure().";
const ROUTE: &str = "gomod example.com/gogen . `example.com/gogen/client`/Route().";
const PARTS: &str = "gomod example.com/gogen . `example.com/gogen/client`/Parts().";
const SCHEMA_OF: &str = "gomod example.com/gogen . `example.com/gogen/client`/Schema().";

const SHAPE: &str = "protobuf . . shapes/v1/Shape#";
const CORNER: &str = "protobuf . . shapes/v1/Shape#Corner#";
const KIND: &str = "protobuf . . shapes/v1/Kind#";
const REQUEST: &str = "protobuf . . shapes/v1/AreaRequest#";
const RESPONSE: &str = "protobuf . . shapes/v1/AreaResponse#";
const SERVICE: &str = "protobuf . . shapes/v1/ShapeService#";
const RPC: &str = "protobuf . . shapes/v1/ShapeService#Area().";
const REQUEST_PARAMETER: &str = "protobuf . . shapes/v1/ShapeService#Area().(request)";
const NOTE: &str = "protobuf . . plain/Note#";
const SCHEMA: &str = "proto/shapes/v1/shapes.proto";

#[test]
fn a_use_of_generated_code_reaches_the_schema_part_the_generator_named_it_after() {
    use LinkKind::{Calls, Passes, References};
    let expected: BTreeSet<(NodeId, NodeId, LinkKind)> = [
        (SERVER_AREA, REQUEST, References),
        (SERVER_AREA, REQUEST, Calls),
        (SERVER_AREA, RESPONSE, References),
        (SERVER_AREA, SHAPE, References),
        (SERVER_AREA, SHAPE, Calls),
        (SERVER_AREA, KIND, References),
        (MEASURE, SERVICE, Calls),
        (MEASURE, RPC, Calls),
        (MEASURE, REQUEST_PARAMETER, Passes),
        (MEASURE, REQUEST, References),
        (MEASURE, SHAPE, References),
        (MEASURE, RESPONSE, References),
        (ROUTE, RPC, References),
        (SCHEMA_OF, SCHEMA, References),
        (PARTS, CORNER, References),
        (PARTS, NOTE, References),
    ]
    .into_iter()
    .map(|(from, to, kind)| (node(from), node(to), kind))
    .collect();

    assert_eq!(joins(&graph_of(&[])), expected);
}

#[test]
fn a_use_of_code_generated_from_a_schema_the_repository_does_not_hold_stays_unjoined() {
    let graph = graph_of(&[]);
    let extra = graph
        .uses()
        .iter()
        .filter(
            |one| matches!(&one.to, NodeId::Symbol(symbol) if symbol.to_string().contains("Extra")),
        )
        .count();

    assert_eq!(extra, 0);
    assert_eq!(
        graph.counts().unjoined,
        3,
        "extra.Extra, named twice, and its field Size"
    );
}

#[test]
fn a_generated_file_changed_since_the_compiler_read_it_joins_nothing() {
    let changed = joins(&graph_of(&["gen/plain/plain.pb.go"]));

    assert!(
        !changed.iter().any(|(_, to, _)| *to == node(NOTE)),
        "no use reaches the schema of a file the compiler read otherwise"
    );
    assert!(changed.iter().any(|(_, to, _)| *to == node(CORNER)));
}

#[test]
fn without_the_generated_files_kept_no_use_reaches_a_schema() {
    let read = read();
    let written = written();
    let scip = index();
    let graph = graph::build(
        &files(&read),
        &compiled(&read, &written, &scip, &[]),
        &Languages::built_in(),
    )
    .expect("a graph");

    assert_eq!(joins(&graph), BTreeSet::new());
}

/// A snapshot holding the fixture's read files and its generated files, the
/// generated file at `changed` with other bytes.
fn snapshot(changed: Option<&str>) -> Snapshot {
    let files = read()
        .into_iter()
        .map(|file| Indexed {
            path: file.path,
            content: file.content,
            parser: "go/2".to_owned(),
            place: String::new(),
            stat: Stat {
                size: 0,
                modified: 0,
                changed: 0,
                inode: 0,
            },
            overlaid: false,
        })
        .collect();
    let generated_files = written()
        .into_iter()
        .map(|mut file| {
            if Some(file.path.as_str()) == changed {
                file.content = Sha256::of(b"written again while the indexer ran");
            }
            file
        })
        .collect();
    Snapshot {
        head: None,
        taken: 0,
        listed: 0,
        files,
        skipped: Vec::new(),
        manifests: Vec::new(),
        unread: None,
        generated: None,
        generated_files,
        aliases: Vec::new(),
    }
}

fn kept_paths(before: &Snapshot, after: &Snapshot) -> Vec<String> {
    niobe_logos_cli::precise::kept(&index(), "scip-go", before, after, 0)
        .files
        .iter()
        .map(|file| file.path.as_str().to_owned())
        .collect()
}

#[test]
fn what_the_compiler_read_of_a_generated_file_is_kept_while_its_bytes_held_still() {
    let before = snapshot(None);

    assert_eq!(
        kept_paths(&before, &snapshot(None)),
        [
            "client/client.go",
            "gen/extra/extra.pb.go",
            "gen/plain/plain.pb.go",
            "gen/shapes/v1/shapes.pb.go",
            "gen/shapes/v1/shapesv1connect/shapes.connect.go",
            "server/server.go",
        ]
    );
    assert!(
        !kept_paths(&before, &snapshot(Some("gen/plain/plain.pb.go")))
            .contains(&"gen/plain/plain.pb.go".to_owned())
    );
}
