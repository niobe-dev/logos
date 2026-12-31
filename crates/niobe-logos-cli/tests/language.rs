// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A language Logos does not ship, defined here and handed to the indexer
//! beside Rust: a toy one read line by line with no grammar, whose files
//! are claimed, parsed, kept in the tree, anchored to and read through
//! their history by the interface alone.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::process::Command;
use std::sync::{Arc, Mutex};

use common::{Scratch, git, listed, now};
use niobe_logos_cli::anchoring::{Asked, OnDisk, Parts};
use niobe_logos_cli::freshness::Now;
use niobe_logos_cli::{graph, history, indexing};
use niobe_logos_core::{CommitId, NodeId, NodeKind, RepoPath, Seen, Sha256, Symbol};
use niobe_logos_index::Index;
use niobe_logos_syntax::{
    FileItems, Item, ItemParts, Language, Languages, Place, ReadFile, Reading, Resolution, Rust,
    Span, Surroundings, SyntaxError,
};

/// A language whose files end `.toy`, each line opening `fn <name>` a part
/// that runs to the line before the next, named as a toy indexer would:
/// `toy <package> . <folders>/<file>/<name>().`.
struct Toy;

impl Language for Toy {
    fn name(&self) -> &str {
        "Toy"
    }

    fn claims(&self, path: &RepoPath) -> bool {
        path.as_str().ends_with(".toy")
    }

    fn parser(&self) -> &str {
        "toy/1"
    }

    fn place(&self, path: &RepoPath, around: &Surroundings) -> Place {
        let module: Vec<&str> = path.as_str().trim_end_matches(".toy").split('/').collect();
        Place::new(around.root_package(), &module)
    }

    fn read(
        &self,
        source: &str,
        place: &Place,
        _reading: Reading,
    ) -> Result<FileItems, SyntaxError> {
        let mut starts: Vec<(usize, usize, &str)> = Vec::new();
        let mut at = 0;
        for (number, line) in source.split_inclusive('\n').enumerate() {
            if let Some(name) = line.trim_end().strip_prefix("fn ") {
                starts.push((number + 1, at, name));
            }
            at += line.len();
        }
        let lines = source.split_inclusive('\n').count();
        let mut items = Vec::new();
        for (index, &(first, start, name)) in starts.iter().enumerate() {
            let (last, end) = starts
                .get(index + 1)
                .map_or((lines, source.len()), |&(next, at, _)| (next - 1, at));
            let text = &source[start..end];
            let body = text.split_once('\n').map_or("", |(_, body)| body);
            let symbol = Symbol::parse(&format!(
                "toy {} . {}/{name}().",
                place.package(),
                place.module().join("/")
            ))
            .map_err(SyntaxError::Name)?;
            items.push(Item::new(ItemParts {
                symbol,
                kind: NodeKind::Function,
                parent: None,
                span: Span::new(first, last, start..end)
                    .ok_or(SyntaxError::Parts("a part runs backwards"))?,
                signature: format!("fn {name}"),
                signature_hash: Sha256::of(b"fn"),
                body_hash: Some(Sha256::of(body.as_bytes())),
                surface_hash: None,
            }));
        }
        FileItems::new(place, items, Sha256::of(source.as_bytes()))
    }
}

fn languages() -> Languages {
    Languages::new(vec![Box::new(Rust), Box::new(Toy)]).expect("two parsers of their own")
}

const GREETING: &str = "fn greet\n  say hello\nfn part\n  say goodbye\n";

/// A repository of a Rust file, a toy file and a file neither reads, in
/// two commits: the second changes the body of `greet`.
fn built() -> Scratch {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.write("src/lib.rs", b"pub fn rusty() -> u32 {\n    1\n}\n");
    scratch.write("notes/greeting.toy", GREETING.as_bytes());
    scratch.write("README.md", b"Two languages.\n");
    commit(&scratch, "Greet and part");
    scratch.write(
        "notes/greeting.toy",
        GREETING.replace("say hello", "say hello twice").as_bytes(),
    );
    commit(&scratch, "Greet twice");
    scratch
}

fn commit(scratch: &Scratch, subject: &str) {
    scratch.git(&["add", "-A"]);
    scratch.git(&[
        "-c",
        "user.name=A",
        "-c",
        "user.email=a@example.com",
        "commit",
        "-qm",
        subject,
    ]);
}

fn head(scratch: &Scratch, at: &str) -> CommitId {
    let output = Command::new("git")
        .args(["rev-parse", at])
        .current_dir(scratch.repo())
        .output()
        .expect("git runs");
    CommitId::new(String::from_utf8_lossy(&output.stdout).trim()).expect("a commit's name")
}

fn greet(scratch: &Scratch) -> Symbol {
    let package = history::root_package(&scratch.repo()).to_owned();
    Symbol::parse(&format!("toy {package} . notes/greeting/greet().")).expect("a toy symbol")
}

#[test]
fn a_language_handed_in_beside_rust_is_counted_and_its_parts_are_in_the_tree() {
    let scratch = built();
    let root = scratch.repo();
    let mut index = Index::open(&scratch.cache("cache")).expect("the index opens");

    let report = indexing::index(&root, &listed(&root), &mut index, now(), &languages())
        .expect("the repository indexes");

    assert_eq!(report.listed, 3, "{report:?}");
    assert_eq!(report.claimed, 2, "the README is no language's: {report:?}");
    assert_eq!(
        report.by_language,
        [("Rust".to_owned(), 1), ("Toy".to_owned(), 1)]
    );
    assert_eq!(report.parsed, 2, "{report:?}");

    let loaded = graph::load(&index, &root)
        .expect("the index reads")
        .expect("the repository is indexed");
    let tree = loaded.graph(&languages()).expect("the graph builds");
    let tree = tree.tree();
    let file = NodeId::Path(RepoPath::new("notes/greeting.toy").expect("a path"));
    let parts: Vec<&str> = tree.children(&file).map(|node| node.name()).collect();
    assert_eq!(parts.len(), 2, "{parts:?}");
    let greet = tree
        .get(&NodeId::from(greet(&scratch)))
        .expect("greet is in the tree");
    assert_eq!(greet.kind(), NodeKind::Function);
    assert_eq!(greet.parent(), Some(&file));
}

#[test]
fn a_decision_on_a_part_of_the_language_reads_it_changed_when_its_body_changes() {
    let scratch = built();
    let root = scratch.repo();
    let mut index = Index::open(&scratch.cache("cache")).expect("the index opens");
    scratch.git(&["checkout", "-q", "HEAD~1"]);
    indexing::index(&root, &listed(&root), &mut index, now(), &languages())
        .expect("the first commit indexes");
    let loaded = graph::load(&index, &root)
        .expect("the index reads")
        .expect("indexed");
    let anchor = Parts::new(loaded.files())
        .named(
            &Asked::Symbol(greet(&scratch)),
            Some(&head(&scratch, "HEAD")),
            |_| OnDisk::Nothing,
        )
        .expect("greet is anchored to");
    assert_eq!(anchor.node(), &NodeId::from(greet(&scratch)));
    assert_eq!(
        Now::new(loaded.files()).seen(&anchor, |_| OnDisk::Nothing),
        Seen::Here(*anchor.part())
    );

    scratch.git(&["checkout", "-q", "-"]);
    indexing::index(&root, &listed(&root), &mut index, now(), &languages())
        .expect("the second commit indexes");
    let loaded = graph::load(&index, &root)
        .expect("the index reads")
        .expect("indexed");
    match Now::new(loaded.files()).seen(&anchor, |_| OnDisk::Nothing) {
        Seen::Here(part) => assert_ne!(&part, anchor.part(), "the body changed"),
        other => panic!("greet is still there: {other:?}"),
    }
}

#[test]
fn the_history_of_a_part_of_the_language_is_read_commit_by_commit() {
    let scratch = built();
    let root = scratch.repo();
    let mut index = Index::open(&scratch.cache("cache")).expect("the index opens");

    let read = history::read(&git(), &mut index, &root, history::MOST, &languages())
        .expect("history reads");

    let greet = greet(&scratch).to_string();
    let touched: Vec<(&str, Vec<(u64, u64)>)> = read
        .commits
        .iter()
        .map(|commit| {
            let lines = commit
                .parts
                .iter()
                .filter(|part| part.node == greet)
                .map(|part| (part.added, part.removed))
                .collect();
            (commit.subject.as_str(), lines)
        })
        .collect();
    assert_eq!(
        touched,
        [
            ("Greet twice", vec![(1, 1)]),
            ("Greet and part", vec![(2, 0)])
        ],
        "{read:#?}"
    );

    let rust_only = history::read(
        &git(),
        &mut index,
        &root,
        history::MOST,
        &Languages::built_in(),
    )
    .expect("history reads");
    let toy_parts: Vec<&str> = rust_only
        .commits
        .iter()
        .flat_map(|commit| &commit.parts)
        .filter(|part| part.file.ends_with(".toy"))
        .map(|part| part.node.as_str())
        .collect();
    assert_eq!(
        toy_parts,
        ["notes/greeting.toy", "notes/greeting.toy"],
        "a set without the toy language keeps its file as a file, as any file no language claims"
    );
}

#[test]
fn a_python_file_is_read_by_the_built_in_set_and_its_parts_are_in_the_tree() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.write("src/lib.rs", b"pub fn rusty() -> u32 {\n    1\n}\n");
    scratch.write(
        "app/shapes.py",
        b"class Square:\n    def area(self):\n        return 4\n\n\ndef make():\n    return Square()\n",
    );
    commit(&scratch, "Shapes");
    let root = scratch.repo();
    let mut index = Index::open(&scratch.cache("cache")).expect("the index opens");

    let report = indexing::index(
        &root,
        &listed(&root),
        &mut index,
        now(),
        &Languages::built_in(),
    )
    .expect("the repository indexes");

    assert_eq!(
        report.by_language,
        [
            ("Rust".to_owned(), 1),
            ("Python".to_owned(), 1),
            ("TypeScript".to_owned(), 0),
            ("JavaScript".to_owned(), 0),
            ("Vue".to_owned(), 0),
            ("Svelte".to_owned(), 0),
            ("Astro".to_owned(), 0),
            ("Go".to_owned(), 0),
            ("Java".to_owned(), 0),
            ("Kotlin".to_owned(), 0),
            ("Swift".to_owned(), 0),
            ("Objective-C".to_owned(), 0),
            ("C and C++".to_owned(), 0),
            ("C#".to_owned(), 0),
            ("PHP".to_owned(), 0),
            ("Protobuf".to_owned(), 0),
            ("GraphQL".to_owned(), 0),
            ("SQL".to_owned(), 0),
            ("Prisma".to_owned(), 0),
            ("MDX".to_owned(), 0)
        ]
    );
    let loaded = graph::load(&index, &root)
        .expect("the index reads")
        .expect("the repository is indexed");
    let tree = loaded
        .graph(&Languages::built_in())
        .expect("the graph builds");
    let tree = tree.tree();
    let package = history::root_package(&root).to_owned();
    let area = Symbol::parse(&format!("python {package} . `app.shapes`/Square#area()."))
        .expect("a Python symbol");
    let area = tree
        .get(&NodeId::from(area))
        .expect("the method is in the tree");
    assert_eq!(area.kind(), NodeKind::Function);
    let file = NodeId::Path(RepoPath::new("app/shapes.py").expect("a path"));
    let parts: Vec<&str> = tree.children(&file).map(|node| node.name()).collect();
    assert_eq!(parts, ["Square", "make"]);
}

const SHAPES_TS: &str = "export class Square {\n  area(): number {\n    return 4;\n  }\n}\n\nexport function make() {\n  return new Square();\n}\n";

#[test]
fn each_package_of_a_typescript_monorepo_is_placed_by_its_package_json_in_the_tree_and_history() {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.write("package.json", b"{ \"private\": true }\n");
    scratch.write(
        "packages/shapes/package.json",
        b"{ \"name\": \"@demo/shapes\" }\n",
    );
    scratch.write("packages/shapes/src/square.ts", SHAPES_TS.as_bytes());
    scratch.write(
        "packages/report/package.json",
        b"{ \"name\": \"report\" }\n",
    );
    scratch.write(
        "packages/report/lib/total.js",
        b"export function total(xs) {\n  return xs.length;\n}\n",
    );
    commit(&scratch, "Shapes and a report");
    scratch.write(
        "packages/shapes/src/square.ts",
        SHAPES_TS.replace("return 4;", "return 16;").as_bytes(),
    );
    commit(&scratch, "A larger square");
    let root = scratch.repo();
    let mut index = Index::open(&scratch.cache("cache")).expect("the index opens");

    let report = indexing::index(
        &root,
        &listed(&root),
        &mut index,
        now(),
        &Languages::built_in(),
    )
    .expect("the repository indexes");

    assert_eq!(
        report.by_language,
        [
            ("Rust".to_owned(), 0),
            ("Python".to_owned(), 0),
            ("TypeScript".to_owned(), 1),
            ("JavaScript".to_owned(), 1),
            ("Vue".to_owned(), 0),
            ("Svelte".to_owned(), 0),
            ("Astro".to_owned(), 0),
            ("Go".to_owned(), 0),
            ("Java".to_owned(), 0),
            ("Kotlin".to_owned(), 0),
            ("Swift".to_owned(), 0),
            ("Objective-C".to_owned(), 0),
            ("C and C++".to_owned(), 0),
            ("C#".to_owned(), 0),
            ("PHP".to_owned(), 0),
            ("Protobuf".to_owned(), 0),
            ("GraphQL".to_owned(), 0),
            ("SQL".to_owned(), 0),
            ("Prisma".to_owned(), 0),
            ("MDX".to_owned(), 0)
        ]
    );
    let loaded = graph::load(&index, &root)
        .expect("the index reads")
        .expect("the repository is indexed");
    let graph = loaded
        .graph(&Languages::built_in())
        .expect("the graph builds");
    let tree = graph.tree();
    let area = Symbol::parse("npm @demo/shapes . src/`square.ts`/Square#area().")
        .expect("a TypeScript symbol");
    let found = tree
        .get(&NodeId::from(area.clone()))
        .expect("the method is in the tree, in the package its package.json names");
    assert_eq!(found.kind(), NodeKind::Function);
    let total = Symbol::parse("npm report . lib/`total.js`/total().").expect("a JavaScript symbol");
    assert!(tree.get(&NodeId::from(total)).is_some());
    let file = NodeId::Path(RepoPath::new("packages/shapes/src/square.ts").expect("a path"));
    let parts: Vec<&str> = tree.children(&file).map(|node| node.name()).collect();
    assert_eq!(parts, ["Square", "make"]);

    let read = history::read(
        &git(),
        &mut index,
        &root,
        history::MOST,
        &Languages::built_in(),
    )
    .expect("history reads");
    let area = area.to_string();
    let touched: Vec<(&str, Vec<(u64, u64)>)> = read
        .commits
        .iter()
        .map(|commit| {
            let lines = commit
                .parts
                .iter()
                .filter(|part| part.node == area)
                .map(|part| (part.added, part.removed))
                .collect();
            (commit.subject.as_str(), lines)
        })
        .collect();
    assert_eq!(
        touched,
        [
            ("A larger square", vec![(1, 1)]),
            ("Shapes and a report", vec![(3, 0)])
        ],
        "{read:#?}"
    );
}

/// The toy language, keeping the paths of each set of files it is handed
/// to resolve.
struct Watched {
    handed: Arc<Mutex<Vec<Vec<String>>>>,
}

impl Language for Watched {
    fn name(&self) -> &str {
        Toy.name()
    }

    fn claims(&self, path: &RepoPath) -> bool {
        Toy.claims(path)
    }

    fn parser(&self) -> &str {
        Toy.parser()
    }

    fn place(&self, path: &RepoPath, around: &Surroundings) -> Place {
        Toy.place(path, around)
    }

    fn read(
        &self,
        source: &str,
        place: &Place,
        reading: Reading,
    ) -> Result<FileItems, SyntaxError> {
        Toy.read(source, place, reading)
    }

    fn resolve(&self, files: &[ReadFile<'_>]) -> Resolution {
        self.handed
            .lock()
            .expect("no test thread panicked holding it")
            .push(
                files
                    .iter()
                    .map(|file| file.path.as_str().to_owned())
                    .collect(),
            );
        Resolution::default()
    }
}

#[test]
fn each_language_resolves_the_uses_of_the_files_it_claims_and_no_others() {
    let handed = Arc::new(Mutex::new(Vec::new()));
    let languages = Languages::new(vec![
        Box::new(Rust),
        Box::new(Watched {
            handed: Arc::clone(&handed),
        }),
    ])
    .expect("two parsers of their own");
    let read = |written: &str, source: &str| {
        let path = RepoPath::new(written).expect("a path the test writes");
        let language = languages.of(&path).expect("a language claims it");
        let items = language
            .read(
                source,
                &language.place(&path, &Surroundings::new("two")),
                Reading::Whole,
            )
            .expect("a small source reads");
        (path, items)
    };
    let files = [
        read(
            "src/lib.rs",
            "pub fn a() -> u32 {\n    b()\n}\n\npub fn b() -> u32 {\n    1\n}\n",
        ),
        read("notes/greeting.toy", GREETING),
        read("notes/b.toy", "fn b\n  say b\n"),
    ];
    let handed_in: Vec<ReadFile<'_>> = files
        .iter()
        .map(|(path, items)| ReadFile { path, items })
        .collect();

    let resolution = languages.resolve(&handed_in);

    assert_eq!(
        *handed.lock().expect("no test thread panicked holding it"),
        [vec![
            "notes/greeting.toy".to_owned(),
            "notes/b.toy".to_owned()
        ]]
    );
    let reached: Vec<String> = resolution
        .resolved()
        .iter()
        .map(|one| format!("{} -> {}", one.used().from, one.used().to))
        .collect();
    assert_eq!(reached, ["cargo two . a(). -> cargo two . b()."]);
}
