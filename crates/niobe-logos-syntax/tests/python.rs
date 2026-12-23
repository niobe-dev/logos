// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Python on the syntax tier: the `pyshapes` fixture against the tables its
//! README holds, written by hand; what a part's hashes take in, on small
//! sources written for each case; and seeded random sources, read without a
//! panic and hashed the same however they are spaced.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod readme;

use std::fs;
use std::path::Path;

use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::{Known, NodeId, NodeKind, RepoPath, Symbol};
use niobe_logos_syntax::{
    FileItems, Item, Language, Languages, PYTHON_PARSER, Python, ReadFile, Reading, Surroundings,
    module_name,
};

const FIXTURE: &str = "tests/fixtures/pyshapes";

fn path(file: &str) -> RepoPath {
    RepoPath::new(file).expect("the test names a path inside the repository")
}

fn read_as(source: &str, file: &str) -> FileItems {
    let place = Python.place(&path(file), &Surroundings::new("shapes"));
    Python
        .read(source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

fn read_fixture(file: &str) -> FileItems {
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    read_as(&source, file)
}

fn read(source: &str) -> FileItems {
    read_as(source, "probe.py")
}

fn symbol(cell: &str) -> Symbol {
    Symbol::parse(cell).unwrap_or_else(|error| panic!("`{cell}` is a symbol: {error}"))
}

fn item<'a>(items: &'a FileItems, descriptors: &str) -> &'a Item {
    let wanted = symbol(&format!("python shapes . probe/{descriptors}"));
    items
        .items()
        .iter()
        .find(|item| item.symbol() == &wanted)
        .unwrap_or_else(|| panic!("`{descriptors}` is read"))
}

/// A node as the tables write it: its symbol, kind, parent and lines.
type Row = (Symbol, NodeKind, Option<Symbol>, (usize, usize));

fn the_nodes_are_those_written_by_hand(file: &str) {
    let read = read_fixture(file);
    let expected: Vec<Row> = readme::table(FIXTURE, &format!("Nodes of `{file}`"))
        .iter()
        .map(|row| {
            let parent = (row[2] != "file").then(|| symbol(&row[2]));
            (
                symbol(&row[0]),
                readme::kind(&row[1]),
                parent,
                readme::lines(&row[3]),
            )
        })
        .collect();
    let found: Vec<Row> = read
        .items()
        .iter()
        .map(|item| {
            let span = item.span();
            (
                item.symbol().clone(),
                item.kind(),
                item.parent().cloned(),
                (span.first_line(), span.last_line()),
            )
        })
        .collect();
    assert_eq!(found, expected, "{file}");
}

fn each_range_maps_to_the_node_written_by_hand(file: &str) {
    let read = read_fixture(file);
    for row in readme::table(FIXTURE, &format!("Lines of `{file}`")) {
        let (first, last) = readme::lines(&row[0]);
        let found = read
            .narrowest(first, last)
            .map(|item| item.symbol().to_string());
        let expected = (row[1] != "file").then(|| row[1].clone());
        assert_eq!(found, expected, "{file} lines {first}-{last}: {}", row[2]);
    }
}

#[test]
fn each_file_is_the_module_written_by_hand() {
    for row in readme::table(FIXTURE, "Files") {
        assert_eq!(module_name(&path(&row[0])), row[1], "{}", row[0]);
        let read = read_fixture(&row[0]);
        assert_eq!(read.package(), "shapes");
        assert_eq!(read.module(), [row[1].clone()]);
    }
}

#[test]
fn a_packages_nodes_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("src/shapes/__init__.py");
    the_nodes_are_those_written_by_hand("src/shapes/read/__init__.py");
}

#[test]
fn a_modules_classes_methods_and_nested_functions_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("src/shapes/read/header.py");
}

#[test]
fn functions_inside_statements_are_named_at_the_modules_top() {
    the_nodes_are_those_written_by_hand("top.py");
}

#[test]
fn a_property_setter_is_counted_as_a_duplicate_of_its_getter() {
    let file = "src/shapes/read/header.py";
    let expected: Vec<Symbol> = readme::table(FIXTURE, &format!("Duplicates of `{file}`"))
        .iter()
        .map(|row| symbol(&row[0]))
        .collect();
    assert_eq!(read_fixture(file).duplicates(), expected.as_slice());
    assert!(read_fixture("top.py").duplicates().is_empty());
}

#[test]
fn each_line_range_maps_to_the_node_written_by_hand() {
    each_range_maps_to_the_node_written_by_hand("src/shapes/read/header.py");
    each_range_maps_to_the_node_written_by_hand("top.py");
}

/// The SHA-256 of the fixture's files stored one after another, in the
/// order the README lists them, under the parser version that stores them so.
const STORED: (&str, &str) = (
    "python/4",
    "sha256:47b888c7d5722c528dc3a6028c977ed5f82d9105de47ae9b4a1deddf242233d8",
);

#[test]
fn the_fixture_is_stored_as_the_parser_version_says() {
    let mut hasher = Hasher::new();
    for row in readme::table(FIXTURE, "Files") {
        let items = read_fixture(&row[0]);
        assert_eq!(FileItems::decode(&items.encode()).as_ref(), Ok(&items));
        hasher.update(&items.encode());
    }
    let hash = hasher.finish().to_string();

    assert_eq!(
        (PYTHON_PARSER, hash.as_str()),
        STORED,
        "what a Python file is read into, or how it is stored, changed: raise PYTHON_PARSER, so \
         that an index stored by the old reader is read again, and write the new pair here"
    );
}

const ORIGINAL: &str = "\
class Point:
    def __init__(self, x):
        self.x = x

    def moved(self, by):
        if by:
            self.x += by
        return self


def area(side):
    return side * side


def _private(value):
    return value + 1
";

const REFORMATTED: &str = "\
# A comment the original does not have.
class Point:

    def __init__( self , x ):
        self.x=x   # nor this


    def moved(self,
              by):
        if by:

            self.x  +=  by
        return self
def area(side): return side*side
def _private(
    value
):
    return value \\
        + 1
";

fn names(items: &FileItems) -> Vec<String> {
    items
        .items()
        .iter()
        .map(|item| item.symbol().to_string())
        .collect()
}

#[test]
fn a_reformat_inside_lines_and_brackets_and_new_comments_change_no_hash() {
    let before = read(ORIGINAL);
    let after = read(REFORMATTED);
    assert_eq!(names(&before), names(&after));
    for (old, new) in before.items().iter().zip(after.items()) {
        assert_eq!(
            old.signature_hash(),
            new.signature_hash(),
            "{}",
            old.symbol()
        );
        assert_eq!(old.body_hash(), new.body_hash(), "{}", old.symbol());
    }
    assert_eq!(before.surface(), after.surface());
}

#[test]
fn a_statement_moved_out_of_its_block_changes_the_body_hash() {
    let before = read(ORIGINAL);
    let after = read(&ORIGINAL.replace(
        "            self.x += by\n        return self",
        "            self.x += by\n            return self",
    ));
    assert_ne!(
        item(&before, "Point#moved().").body_hash(),
        item(&after, "Point#moved().").body_hash()
    );
    assert_eq!(
        item(&before, "area().").body_hash(),
        item(&after, "area().").body_hash()
    );
    let unwrapped = read(&ORIGINAL.replace("        if by:\n            self", "        self"));
    assert_ne!(
        item(&before, "Point#moved().").body_hash(),
        item(&unwrapped, "Point#moved().").body_hash()
    );
}

#[test]
fn a_renamed_function_hashes_as_it_did_and_a_parameter_added_changes_its_signature() {
    let before = read(ORIGINAL);
    let renamed = read(&ORIGINAL.replace("def area", "def square"));
    let (old, new) = (item(&before, "area()."), item(&renamed, "square()."));
    assert_eq!(old.signature_hash(), new.signature_hash());
    assert_eq!(old.body_hash(), new.body_hash());
    assert_ne!(before.surface(), renamed.surface());
    let wider = read(&ORIGINAL.replace("area(side)", "area(side, by)"));
    assert_ne!(
        old.signature_hash(),
        item(&wider, "area().").signature_hash()
    );
}

#[test]
fn a_public_signature_changed_changes_the_surface_and_a_private_one_does_not() {
    let before = read(ORIGINAL);
    let public = read(&ORIGINAL.replace("area(side)", "area(side=1)"));
    let method = read(&ORIGINAL.replace("moved(self, by)", "moved(self, by=0)"));
    let private = read(&ORIGINAL.replace("_private(value)", "_private(value=0)"));
    let body = read(&ORIGINAL.replace("side * side", "side * 2"));
    assert_ne!(before.surface(), public.surface());
    assert_ne!(before.surface(), method.surface());
    assert_eq!(before.surface(), private.surface());
    assert_eq!(before.surface(), body.surface());
    assert_ne!(
        item(&before, "_private().").signature_hash(),
        item(&private, "_private().").signature_hash()
    );
}

#[test]
fn a_public_assignment_is_part_of_the_surface_by_its_name_and_not_its_value() {
    let before = read("LIMIT = 1\n_cache = {}\n");
    assert_eq!(before.surface(), read("LIMIT = 2\n_cache = {}\n").surface());
    assert_ne!(before.surface(), read("BOUND = 1\n_cache = {}\n").surface());
    assert_eq!(before.surface(), read("LIMIT = 1\n_store = {}\n").surface());
    assert!(before.items().is_empty());
}

#[test]
fn a_decorator_is_part_of_the_signature_and_the_span() {
    let plain = read("def cached(key):\n    return key\n");
    let marked = read("@functools.cache\ndef cached(key):\n    return key\n");
    let (plain, marked) = (item(&plain, "cached()."), item(&marked, "cached()."));
    assert_ne!(plain.signature_hash(), marked.signature_hash());
    assert_eq!(plain.body_hash(), marked.body_hash());
    assert_eq!(
        (marked.span().first_line(), marked.span().last_line()),
        (1, 3)
    );
    assert_eq!(marked.signature(), "def cached(key):");
}

#[test]
fn a_comment_directly_above_is_in_the_span_and_one_a_blank_line_away_is_not() {
    let close = read("# Squares.\ndef area(side):\n    return side * side\n");
    let apart = read("# Squares.\n\ndef area(side):\n    return side * side\n");
    assert_eq!(item(&close, "area().").span().first_line(), 1);
    assert_eq!(item(&apart, "area().").span().first_line(), 3);
}

#[test]
fn a_file_that_does_not_parse_still_names_what_it_can() {
    let read = read("def whole(a):\n    return a\n\ndef broken(:\n");
    assert!(
        read.items()
            .iter()
            .any(|item| item.symbol().to_string().ends_with("whole().")),
        "{:?}",
        names(&read)
    );
}

/// What the random sources are written from: Python's keywords and the
/// brackets, quotes and indentation it reads blocks and strings by, and
/// characters of every width.
const PIECES: &[&str] = &[
    "def ", "class ", "async ", "lambda ", "if ", "else", "elif ", "try", "except ", "finally",
    "with ", "for ", "while ", "match ", "case ", "return ", "pass", "@", "a", "B", "_c", "__d__",
    "(", ")", "[", "]", "{", "}", ":", ",", ".", "=", "->", "*", "**", "\\", "#", "\"", "'",
    "\"\"\"", "'''", "f\"", "b'", "r\"", "\n", "\n\n", "    ", "\t", " ", "é", "字", "🐍",
    "\u{301}", "\u{0}", "\r", "0", "1.5", ";",
];

/// Whole definitions and blocks, so the random sources hold parts to check
/// and not only text no part parses out of.
const FRAGMENTS: &[&str] = &[
    "def a():\n    pass\n",
    "def b(x, y=1) -> int:\n    return x\n",
    "class C:\n",
    "class D(Base, metaclass=M):\n",
    "    def m(self):\n        pass\n",
    "    class Inner:\n",
    "        def deep(self): ...\n",
    "@decorator\n",
    "@a.b(c=1)\n",
    "# A comment.\n",
    "if a:\n",
    "try:\n    pass\nexcept E:\n",
    "async def e():\n    await f()\n",
    "X = 1\n",
    "\"\"\"Doc.\"\"\"\n",
];

/// A small deterministic generator, so a failing case can be replayed
/// from its seed.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(bound).expect("a bound fits"))
            .expect("a value below a usize bound fits")
    }
}

fn random_source(seed: u64) -> String {
    let mut random = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let length = random.below(400);
    (0..length)
        .map(|_| {
            if random.below(3) == 0 {
                FRAGMENTS[random.below(FRAGMENTS.len())]
            } else {
                PIECES[random.below(PIECES.len())]
            }
        })
        .collect()
}

/// What holds of every file read, whatever it held.
fn assert_well_formed(source: &str, items: &FileItems, origin: &str) {
    assert_eq!(
        FileItems::decode(&items.encode()).as_ref(),
        Ok(items),
        "{origin}: what it was read into reads back as it was stored"
    );
    let mut last_start = 0;
    for item in items.items() {
        let span = item.span();
        let bytes = span.bytes();
        assert!(bytes.start >= last_start, "{origin}: items in file order");
        last_start = bytes.start;
        assert!(
            source.get(bytes.clone()).is_some(),
            "{origin}: {} spans whole characters",
            item.symbol()
        );
        assert!(
            span.first_line() >= 1 && span.first_line() <= span.last_line(),
            "{origin}: {} ends after it starts",
            item.symbol()
        );
        if let Some(parent) = item.parent() {
            let held = items.items().iter().find(|other| other.symbol() == parent);
            let held = held.unwrap_or_else(|| panic!("{origin}: {parent} is read"));
            assert!(
                held.span().holds(span.first_line(), span.last_line()),
                "{origin}: {parent} holds {}",
                item.symbol()
            );
        }
    }
    let lines = source.lines().count().max(1);
    for reference in items.references() {
        assert!(
            (1..=lines).contains(&reference.line()),
            "{origin}: a use on line {} of {lines}",
            reference.line()
        );
        assert!(
            !reference.candidates().is_empty(),
            "{origin}: a use is kept only with a path it may name"
        );
        if let Some(from) = reference.from() {
            let held = items.items().iter().find(|item| item.symbol() == from);
            let held = held.unwrap_or_else(|| panic!("{origin}: {from} is read"));
            assert!(
                held.span().holds(reference.line(), reference.line()),
                "{origin}: {from} holds line {}",
                reference.line()
            );
        }
    }
}

#[test]
fn thousands_of_random_sources_read_without_a_panic_into_well_formed_parts() {
    let mut parts = 0;
    let mut nested = 0;
    for seed in 0..3_000 {
        let source = random_source(seed);
        let origin = format!("seed {seed}");
        let items = read(&source);
        assert_well_formed(&source, &items, &origin);
        parts += items.items().len();
        nested += items
            .items()
            .iter()
            .filter(|item| item.parent().is_some())
            .count();
    }
    assert!(parts > 1_000, "the sources hold parts to check: {parts}");
    assert!(nested > 100, "and parts held by parts: {nested}");
}

/// A source with every kind of part and block, and no string a line break
/// or a comment could land in.
const SPACED: &str = "\
import os


class Shape(Base):
    sides = 3

    @property
    def edges(self, scale=1):
        if scale > 1:
            for side in range(self.sides):
                yield side * scale
        else:
            yield self.sides

    class Inner:
        def deep(self, a, b):
            return {a: b, b: [a, b]}


def area(side, by=(1, 2)):
    def helper(x):
        return x * side

    try:
        return helper(by[0])
    except IndexError as error:
        raise ValueError(error)
    finally:
        pass


async def fetch(url):
    with open(url) as handle:
        return await handle.read()
";

/// `source` spaced otherwise, at random: blank lines between lines, a
/// comment at a line's end, spaces after a comma, and a line broken after
/// an opening bracket — none of which a Python reader may read as a change.
/// A line continued inside brackets is indented past the line it continues,
/// as a formatter writes it: tree-sitter's Python grammar reads one indented
/// less than its block after a `[` as the block ending.
fn respaced(source: &str, seed: u64) -> String {
    let mut random = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut out = String::new();
    for line in source.lines() {
        let indent = line.len() - line.trim_start().len();
        let continued = format!("\n{}", " ".repeat(indent + 4));
        let mut written = String::new();
        for character in line.chars() {
            written.push(character);
            match character {
                ',' if random.below(3) == 0 => written.push_str("   "),
                '(' | '[' | '{' if random.below(4) == 0 => written.push_str(&continued),
                _ => {}
            }
        }
        out.push_str(&written);
        if !line.trim().is_empty() && random.below(4) == 0 {
            out.push_str("  # a note");
        }
        out.push('\n');
        if random.below(4) == 0 {
            out.push_str(if random.below(2) == 0 { "\n" } else { "    \n" });
        }
    }
    out
}

#[test]
fn hundreds_of_random_respacings_hash_as_the_source_did() {
    let original = read(SPACED);
    assert_eq!(original.items().len(), 7, "{:?}", names(&original));
    for seed in 0..500 {
        let source = respaced(SPACED, seed);
        let respaced = read(&source);
        assert_eq!(names(&respaced), names(&original), "seed {seed}:\n{source}");
        for (old, new) in original.items().iter().zip(respaced.items()) {
            assert_eq!(
                (old.signature_hash(), old.body_hash()),
                (new.signature_hash(), new.body_hash()),
                "seed {seed}: {}\n{source}",
                old.symbol()
            );
        }
        assert_eq!(original.surface(), respaced.surface(), "seed {seed}");
    }
}

/// Each use `files` resolve to, as the README's table of them writes it:
/// its file, its line, where it is, what it reaches and the rule.
fn uses_of(files: &[(RepoPath, FileItems)]) -> (Vec<Vec<String>>, usize) {
    let read: Vec<ReadFile<'_>> = files
        .iter()
        .map(|(path, items)| ReadFile { path, items })
        .collect();
    let resolution = Languages::built_in().resolve(&read);
    let node = |id: &NodeId| match id {
        NodeId::Path(_) => "file".to_owned(),
        NodeId::Symbol(symbol) => symbol.to_string(),
    };
    let mut rows: Vec<Vec<String>> = resolution
        .resolved()
        .iter()
        .map(|one| {
            let used = one.used();
            let to = match &used.to {
                NodeId::Path(path) => path.as_str().to_owned(),
                NodeId::Symbol(symbol) => symbol.to_string(),
            };
            let rule = match &used.known {
                Known::BestEffort(label) => label.as_str().to_owned(),
                Known::Exact => "exact".to_owned(),
            };
            vec![
                one.path().as_str().to_owned(),
                one.line().to_string(),
                node(&used.from),
                to,
                rule,
            ]
        })
        .collect();
    rows.sort();
    (rows, resolution.unresolved())
}

fn fixture_files() -> Vec<(RepoPath, FileItems)> {
    readme::table(FIXTURE, "Files")
        .into_iter()
        .map(|row| (path(&row[0]), read_fixture(&row[0])))
        .collect()
}

#[test]
fn every_use_read_from_the_text_is_the_one_the_readme_works_out() {
    let (rows, _) = uses_of(&fixture_files());
    let mut expected = readme::table(FIXTURE, "Uses read from the text");
    expected.sort();
    assert_eq!(rows, expected);
}

#[test]
fn every_use_read_from_the_text_is_one_the_compiler_finds_and_those_it_misses_are_counted() {
    let (rows, _) = uses_of(&fixture_files());
    let compiler = readme::table(FIXTURE, "The compiler's uses");
    let said = |verdict: &str| {
        compiler
            .iter()
            .filter(|row| row[3].starts_with(verdict))
            .count()
    };
    assert_eq!(said("yes"), 5);
    assert_eq!(said("no:"), 11);
    assert_eq!(said("not joined"), 2);
    for row in &rows {
        let agreed = compiler.iter().any(|named| {
            named[0] == row[0] && named[1] == row[1] && named[2] == row[3] && named[3] == "yes"
        });
        let unjoined = compiler.iter().any(|named| {
            named[0] == row[0] && named[1] == row[1] && named[3] == "not joined by the compiler"
        }) && !row[3].starts_with("python ");
        assert!(agreed || unjoined, "{row:?} is no use the compiler finds");
    }
    assert_eq!(rows.len(), said("yes") + said("not joined"));
}

/// The uses read from small sources, each file by its path.
fn uses_in(sources: &[(&str, &str)]) -> Vec<Vec<String>> {
    let files: Vec<(RepoPath, FileItems)> = sources
        .iter()
        .map(|(file, source)| (path(file), read_as(source, file)))
        .collect();
    uses_of(&files).0
}

fn row(cells: [&str; 5]) -> Vec<String> {
    cells.iter().map(|cell| (*cell).to_owned()).collect()
}

#[test]
fn a_name_is_looked_up_in_its_function_then_those_around_it_then_the_module_never_a_class_body() {
    let uses = uses_in(&[(
        "m.py",
        "def area():\n    return 1\n\n\nclass Shape:\n    def area(self):\n        return area()\n\n    size = area()\n\n\ndef outer():\n    def area():\n        return 2\n\n    def inner():\n        return area()\n\n    return inner\n",
    )]);
    assert_eq!(
        uses,
        vec![
            row([
                "m.py",
                "17",
                "python shapes . m/outer().inner().",
                "python shapes . m/outer().area().",
                "enclosing-scope"
            ]),
            row([
                "m.py",
                "19",
                "python shapes . m/outer().",
                "python shapes . m/outer().inner().",
                "enclosing-scope"
            ]),
            row([
                "m.py",
                "7",
                "python shapes . m/Shape#area().",
                "python shapes . m/area().",
                "same-module"
            ]),
            row([
                "m.py",
                "9",
                "python shapes . m/Shape#",
                "python shapes . m/Shape#area().",
                "enclosing-scope"
            ]),
        ]
    );
}

#[test]
fn a_parameter_or_a_variable_hides_a_module_name_and_is_no_use() {
    let uses = uses_in(&[(
        "m.py",
        "def area():\n    return 1\n\n\ndef first(area):\n    return area()\n\n\ndef second():\n    area = 3\n    return area\n\n\ndef third():\n    global area\n    area = 4\n    return area()\n\n\ndef fourth():\n    return [area for area in range(2)]\n",
    )]);
    assert_eq!(
        uses,
        vec![row([
            "m.py",
            "17",
            "python shapes . m/third().",
            "python shapes . m/area().",
            "same-module"
        ])]
    );
}

#[test]
fn self_names_the_methods_class_and_an_inherited_name_reaches_nothing() {
    let uses = uses_in(&[(
        "m.py",
        "class Shape:\n    def area(self):\n        return self.sides() * self.width\n\n    def sides(this):\n        return this.area()\n\n    @staticmethod\n    def make(self):\n        return self.area()\n",
    )]);
    assert_eq!(
        uses,
        vec![
            row([
                "m.py",
                "3",
                "python shapes . m/Shape#area().",
                "python shapes . m/Shape#sides().",
                "self-attribute"
            ]),
            row([
                "m.py",
                "6",
                "python shapes . m/Shape#sides().",
                "python shapes . m/Shape#area().",
                "self-attribute"
            ]),
        ]
    );
}

#[test]
fn imports_absolute_relative_aliased_and_starred_reach_what_they_name() {
    let uses = uses_in(&[
        ("pkg/__init__.py", "from .shape import Shape\n"),
        (
            "pkg/shape.py",
            "class Shape:\n    pass\n\n\ndef make():\n    pass\n",
        ),
        (
            "app.py",
            "import pkg.shape\nimport pkg.shape as s\nfrom pkg import Shape as S\nfrom pkg.shape import *\n\n\ndef run():\n    pkg.shape.make()\n    s.Shape()\n    S()\n    make()\n",
        ),
    ]);
    let rows: Vec<(String, String, String)> = uses
        .into_iter()
        .map(|cells| {
            (
                format!("{}:{}", cells[0], cells[1]),
                cells[3].clone(),
                cells[4].clone(),
            )
        })
        .collect();
    let shape = "python shapes . `pkg.shape`/Shape#".to_owned();
    let make = "python shapes . `pkg.shape`/make().".to_owned();
    let expected = |at: &str, to: &str, rule: &str| (at.to_owned(), to.to_owned(), rule.to_owned());
    assert_eq!(
        rows,
        vec![
            expected("app.py:1", "pkg/shape.py", "import-statement"),
            expected("app.py:10", &shape, "re-export"),
            expected("app.py:11", &make, "imported-name"),
            expected("app.py:2", "pkg/shape.py", "import-statement"),
            expected("app.py:3", "pkg/__init__.py", "import-statement"),
            expected("app.py:3", &shape, "re-export"),
            expected("app.py:4", "pkg/shape.py", "import-statement"),
            expected("app.py:8", &make, "imported-name"),
            expected("app.py:9", &shape, "imported-name"),
            expected("pkg/__init__.py:1", "pkg/shape.py", "import-statement"),
            expected("pkg/__init__.py:1", &shape, "import-statement"),
        ]
    );
}

#[test]
fn a_module_under_a_folder_that_is_no_package_is_found_by_the_name_it_is_imported_by() {
    let uses = uses_in(&[
        ("src/pkg/__init__.py", ""),
        ("src/pkg/shape.py", "def area():\n    pass\n"),
        (
            "tests/test_shape.py",
            "from pkg.shape import area\n\n\ndef test():\n    area()\n",
        ),
    ]);
    let reached: Vec<(&str, &str)> = uses
        .iter()
        .map(|cells| (cells[1].as_str(), cells[3].as_str()))
        .collect();
    assert_eq!(
        reached,
        [
            ("1", "python shapes . `src.pkg.shape`/area()."),
            ("1", "src/pkg/shape.py"),
            ("5", "python shapes . `src.pkg.shape`/area()."),
        ]
    );
}

#[test]
fn a_reading_for_parts_alone_reads_no_uses() {
    let place = Python.place(&path("m.py"), &Surroundings::new("shapes"));
    let items = Python
        .read(
            "def a():\n    return b()\n\n\ndef b():\n    pass\n",
            &place,
            Reading::Parts,
        )
        .expect("a small source reads");
    assert!(items.references().is_empty());
    assert_eq!(items.items().len(), 2);
}
