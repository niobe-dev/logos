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
use niobe_logos_core::{LinkKind, NodeKind, RepoPath, Symbol};
use niobe_logos_syntax::{FileItems, Item, Language, PYTHON_PARSER, Python, Reading, module_name};

const FIXTURE: &str = "tests/fixtures/pyshapes";

fn path(file: &str) -> RepoPath {
    RepoPath::new(file).expect("the test names a path inside the repository")
}

fn read_as(source: &str, file: &str) -> FileItems {
    let place = Python.place(&path(file), "shapes");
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
    "python/2",
    "sha256:65601720ae6bd94ad84198c2a30225b6b7b9282564399dbcce966372be320683",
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
    assert!(items.references().is_empty(), "{origin}: no uses are read");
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

#[test]
fn every_line_of_an_import_statement_is_kept_as_an_import_naming_no_path() {
    let items = read(
        "from __future__ import annotations\nimport os\nfrom .shape import (\n    Shape,\n    area,\n)\n\n\ndef total(shapes):\n    import math\n    return math.fsum(area(shape) for shape in shapes)\n",
    );
    let lines: Vec<(usize, Option<String>)> = items
        .references()
        .iter()
        .map(|reference| {
            assert_eq!(reference.kind(), LinkKind::Imports);
            assert!(reference.candidates().is_empty());
            (reference.line(), reference.from().map(ToString::to_string))
        })
        .collect();
    let total = Some("python shapes . probe/total().".to_owned());
    assert_eq!(
        lines,
        vec![
            (1, None),
            (2, None),
            (3, None),
            (4, None),
            (5, None),
            (6, None),
            (10, total),
        ]
    );
}
