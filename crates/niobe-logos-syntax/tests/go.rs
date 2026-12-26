// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Go on the syntax tier: the `goshapes` fixture against the tables its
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
use niobe_logos_core::{NodeKind, RepoPath, Symbol};
use niobe_logos_syntax::{
    FileItems, GO_PARSER, Go, Item, Language, Languages, Reading, Surroundings,
};

const FIXTURE: &str = "tests/fixtures/goshapes";

fn path(file: &str) -> RepoPath {
    RepoPath::new(file).expect("the test names a path inside the repository")
}

/// Every file the fixture holds, by its path from the fixture's root, as a
/// repository's listing names them.
fn listing() -> Vec<RepoPath> {
    fn walk(root: &Path, folder: &Path, found: &mut Vec<RepoPath>) {
        let entries = fs::read_dir(folder).expect("the fixture's folders are checked in");
        for entry in entries {
            let entry = entry.expect("a folder's entry reads");
            let at = entry.path();
            if at.is_dir() {
                walk(root, &at, found);
            } else {
                let relative = at.strip_prefix(root).expect("below the root");
                found.push(path(
                    relative.to_str().expect("the fixture's names are UTF-8"),
                ));
            }
        }
    }
    let mut found = Vec::new();
    walk(Path::new(FIXTURE), Path::new(FIXTURE), &mut found);
    found.sort();
    found
}

/// The fixture's surroundings: its root read as `goshapes`, and every
/// `go.mod` it lists with the module each names.
fn surroundings() -> Surroundings {
    let mut around = Surroundings::new("goshapes");
    let read = |file: &RepoPath| fs::read_to_string(Path::new(FIXTURE).join(file.as_str())).ok();
    for (file, package) in Languages::built_in().read_manifests(&listing(), read) {
        around.add(&file, package);
    }
    around
}

fn read_fixture(file: &str) -> FileItems {
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = Go.place(&path(file), &surroundings());
    Go.read(&source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

/// `source` read as `probe.go` beside a `go.mod` naming `example.com/probe`.
fn read(source: &str) -> FileItems {
    let mut around = Surroundings::new("probe");
    around.add(&path("go.mod"), Some("example.com/probe".to_owned()));
    let place = Go.place(&path("probe.go"), &around);
    Go.read(source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

fn symbol(cell: &str) -> Symbol {
    Symbol::parse(cell).unwrap_or_else(|error| panic!("`{cell}` is a symbol: {error}"))
}

fn item<'a>(items: &'a FileItems, descriptors: &str) -> &'a Item {
    let wanted = symbol(&format!(
        "gomod example.com/probe . `example.com/probe`/{descriptors}"
    ));
    items
        .items()
        .iter()
        .find(|item| item.symbol() == &wanted)
        .unwrap_or_else(|| panic!("`{descriptors}` is read: {:?}", names(items)))
}

fn names(items: &FileItems) -> Vec<String> {
    items
        .items()
        .iter()
        .map(|item| item.symbol().to_string())
        .collect()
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

#[test]
fn each_file_is_in_the_package_and_namespace_written_by_hand() {
    for row in readme::table(FIXTURE, "Files") {
        let read = read_fixture(&row[0]);
        assert_eq!(read.package(), row[1], "{}", row[0]);
        assert_eq!(read.module(), [row[2].clone()], "{}", row[0]);
    }
}

#[test]
fn a_files_types_functions_methods_and_interface_methods_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("shapes/shape.go");
}

#[test]
fn a_method_is_under_its_type_in_whichever_file_it_is_written() {
    the_nodes_are_those_written_by_hand("shapes/more.go");
}

#[test]
fn a_test_files_package_is_its_folders_and_an_external_tests_has_test_after_it() {
    the_nodes_are_those_written_by_hand("shapes/shape_test.go");
    the_nodes_are_those_written_by_hand("shapes/external_test.go");
}

#[test]
fn a_nested_module_names_its_own_files() {
    the_nodes_are_those_written_by_hand("cmd/demo/main.go");
    the_nodes_are_those_written_by_hand("tools/gen/gen.go");
}

#[test]
fn a_declaration_named_blank_names_nothing_and_is_counted() {
    let read = read_fixture("shapes/shape.go");
    assert_eq!(read.unnamed(), 1);
    assert!(read.duplicates().is_empty());
    assert_eq!(read_fixture("shapes/more.go").unnamed(), 0);
}

#[test]
fn each_line_range_maps_to_the_node_written_by_hand() {
    let file = "shapes/shape.go";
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
fn a_go_mod_names_its_module_quoted_or_not_and_after_a_comment() {
    let languages = Languages::built_in();
    let manifests = |text: &'static str| {
        languages
            .read_manifests(&[path("go.mod")], |_| Some(text.to_owned()))
            .into_iter()
            .map(|(_, package)| package)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        manifests("// A module.\nmodule example.com/a // its path\n\ngo 1.25\n"),
        [Some("example.com/a".to_owned())]
    );
    assert_eq!(
        manifests("module \"example.com/b\"\n"),
        [Some("example.com/b".to_owned())]
    );
    assert_eq!(manifests("modulex example.com/c\n"), [None]);
    assert_eq!(manifests("go 1.25\n"), [None]);
}

#[test]
fn a_file_with_no_go_mod_above_it_is_in_the_root_package_by_its_folder() {
    let around = Surroundings::new("repo");
    let place = Go.place(&path("a/b/c.go"), &around);
    assert_eq!(
        (place.package(), place.module()),
        ("repo", &["a/b".to_owned()][..])
    );
    let place = Go.place(&path("top.go"), &around);
    assert_eq!(
        (place.package(), place.module()),
        ("repo", &["repo".to_owned()][..])
    );
}

/// The SHA-256 of the fixture's files stored one after another, in the
/// order the README lists them, under the parser version that stores them so.
const STORED: (&str, &str) = (
    "go/4",
    "sha256:d69d66b130c4e04f6e543dabfeb2add6563c8615b7549fe5350a934ca0ac9ca9",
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
        (GO_PARSER, hash.as_str()),
        STORED,
        "what a Go file is read into, or how it is stored, changed: raise GO_PARSER, so that an \
         index stored by the old reader is read again, and write the new pair here"
    );
}

const ORIGINAL: &str = "\
package probe

import \"strings\"

type Point struct {
	X, Y int
	name string
}

type Namer interface {
	Name() string
}

func (p *Point) Moved(by int) *Point {
	if by > 0 {
		p.X += by
	}
	return p
}

func Area(side int) int {
	return side * side
}

func private(value int) int {
	return value + 1
}

const Limit = 3

var cache = map[string]int{}

func Upper(s string) string { return strings.ToUpper(s) }
";

const REFORMATTED: &str = "\
// A comment the original does not have.
package probe

import (
	\"strings\"
)

type Point struct {
	X, Y int // nor this
	name string
}
type Namer interface{ Name() string }

func (p *Point) Moved(
	by int,
) *Point {
	if by > 0 { p.X += by };


	return p
}
func Area(side int) int { return side*side }

func private(
	value int,
) int {
	return value +
		1
}

const Limit = 3

var cache = map[string]int{
}

func Upper(s string) string {
	return strings.ToUpper(s);
}
";

#[test]
fn a_reformat_inside_lines_and_brackets_and_new_comments_change_no_hash() {
    let before = read(ORIGINAL);
    let after = read(REFORMATTED);
    assert_eq!(names(&before), names(&after));
    assert_eq!(before.items().len(), 7, "{:?}", names(&before));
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
    let after = read(&ORIGINAL.replace("\t\tp.X += by\n\t}\n", "\t}\n\tp.X += by\n"));
    assert_ne!(
        item(&before, "Point#Moved().").body_hash(),
        item(&after, "Point#Moved().").body_hash()
    );
    assert_eq!(
        item(&before, "Area().").body_hash(),
        item(&after, "Area().").body_hash()
    );
}

#[test]
fn a_semicolon_that_joins_two_statements_hashes_as_the_line_break_between_them() {
    let broken = read("package probe\n\nfunc f() {\n\ta := 1\n\tb := a\n\t_ = b\n}\n");
    let joined = read("package probe\n\nfunc f() { a := 1; b := a; _ = b }\n");
    let one = read("package probe\n\nfunc f() {\n\ta := 1\n\tb := a; _ = b\n}\n");
    let body = |items: &FileItems| item(items, "f().").body_hash().cloned();
    assert_eq!(body(&broken), body(&joined));
    assert_eq!(body(&broken), body(&one));
    let looped = read("package probe\n\nfunc f() {\n\tfor i := 0; i < 3; i++ {\n\t}\n}\n");
    let other = read("package probe\n\nfunc f() {\n\tfor i := 0; i < 3; i++ {\n\t}\n\t;\n}\n");
    assert_eq!(body(&looped), body(&other));
}

#[test]
fn a_renamed_function_hashes_as_it_did_and_a_parameter_added_changes_its_signature() {
    let before = read(ORIGINAL);
    let renamed = read(&ORIGINAL.replace("func Area", "func Square"));
    let (old, new) = (item(&before, "Area()."), item(&renamed, "Square()."));
    assert_eq!(old.signature_hash(), new.signature_hash());
    assert_eq!(old.body_hash(), new.body_hash());
    assert_ne!(before.surface(), renamed.surface());
    let wider = read(&ORIGINAL.replace("Area(side int)", "Area(side, by int)"));
    assert_ne!(
        old.signature_hash(),
        item(&wider, "Area().").signature_hash()
    );
}

#[test]
fn an_exported_signature_changed_changes_the_surface_and_an_unexported_one_does_not() {
    let before = read(ORIGINAL);
    let exported = read(&ORIGINAL.replace("Area(side int) int", "Area(side int) int64"));
    let method = read(&ORIGINAL.replace("Moved(by int)", "Moved(by int64)"));
    let interface = read(&ORIGINAL.replace("Name() string", "Name() []byte"));
    let field = read(&ORIGINAL.replace("X, Y int", "X, Y int64"));
    let constant = read(&ORIGINAL.replace("const Limit", "const Bound"));
    let private = read(&ORIGINAL.replace("private(value int)", "private(value int64)"));
    let hidden = read(&ORIGINAL.replace("\tname string", "\tname []byte"));
    let value = read(&ORIGINAL.replace("Limit = 3", "Limit = 4"));
    let body = read(&ORIGINAL.replace("side * side", "side * 2"));
    let variable = read(&ORIGINAL.replace("var cache", "var store"));
    for changed in [&exported, &method, &interface, &field, &constant] {
        assert_ne!(before.surface(), changed.surface());
    }
    for unchanged in [&private, &hidden, &value, &body, &variable] {
        assert_eq!(before.surface(), unchanged.surface());
    }
}

#[test]
fn a_method_on_a_pointer_or_a_generic_receiver_is_under_the_type() {
    let read = read(
        "package probe\n\ntype Box[T any] struct{ v T }\n\n\
         func (b *Box[T]) Get() T { return b.v }\n\nfunc (Box[T]) Put() {}\n",
    );
    assert_eq!(
        names(&read),
        [
            "gomod example.com/probe . `example.com/probe`/Box#",
            "gomod example.com/probe . `example.com/probe`/Box#Get().",
            "gomod example.com/probe . `example.com/probe`/Box#Put().",
        ]
    );
    assert_eq!(item(&read, "Box#Get().").parent(), None);
}

#[test]
fn a_comment_directly_above_is_in_the_span_and_one_a_blank_line_away_is_not() {
    let close = read("package probe\n\n// Squares.\nfunc Area(side int) int {\n\treturn side\n}\n");
    let apart =
        read("package probe\n\n// Squares.\n\nfunc Area(side int) int {\n\treturn side\n}\n");
    assert_eq!(item(&close, "Area().").span().first_line(), 3);
    assert_eq!(item(&apart, "Area().").span().first_line(), 5);
    assert_eq!(
        item(&close, "Area().").signature(),
        "func Area(side int) int"
    );
}

#[test]
fn a_function_declared_twice_is_a_part_once_and_counted_as_a_duplicate() {
    let read = read("package probe\n\nfunc init() {}\n\nfunc init() {}\n");
    assert_eq!(read.items().len(), 1);
    assert_eq!(read.duplicates().len(), 1);
}

#[test]
fn a_file_that_does_not_parse_still_names_what_it_can() {
    let read = read("package probe\n\nfunc Whole(a int) int {\n\treturn a\n}\n\nfunc broken(\n");
    assert!(
        names(&read).iter().any(|name| name.ends_with("Whole().")),
        "{:?}",
        names(&read)
    );
}

/// What the random sources are written from: Go's keywords and the
/// brackets, quotes and separators it reads declarations by, and characters
/// of every width.
const PIECES: &[&str] = &[
    "func ",
    "type ",
    "struct",
    "interface",
    "package ",
    "import ",
    "var ",
    "const ",
    "map[",
    "chan ",
    "go ",
    "defer ",
    "return ",
    "if ",
    "else ",
    "for ",
    "range ",
    "switch ",
    "case ",
    "default:",
    "select ",
    "a",
    "B",
    "_",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    ":",
    ",",
    ".",
    "=",
    ":=",
    "*",
    "&",
    "<-",
    "~",
    "|",
    ";",
    "\"",
    "'",
    "`",
    "//",
    "/*",
    "*/",
    "\n",
    "\n\n",
    "\t",
    " ",
    "é",
    "字",
    "🐹",
    "\u{301}",
    "\u{0}",
    "\r",
    "0",
    "1.5",
    "0x1F",
    "...",
];

/// Whole declarations, so the random sources hold parts to check and not
/// only text no part parses out of.
const FRAGMENTS: &[&str] = &[
    "package probe\n",
    "func a() {}\n",
    "func B(x, y int) (int, error) {\n\treturn x, nil\n}\n",
    "type C struct {\n\tD int\n}\n",
    "type E interface {\n\tF() int\n\tG(x string)\n}\n",
    "func (c *C) M() {}\n",
    "func (c C[T]) N() T { var t T; return t }\n",
    "type (\n\tH int\n\tI = H\n)\n",
    "// A comment.\n",
    "const J = 1\n",
    "var k = []int{1, 2}\n",
    "func _() {}\n",
    "type L[T any] struct{ v T }\n",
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
    assert!(items.references().is_empty(), "{origin}: no use is read");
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

/// A source with every kind of part and statement, and no string a line
/// break or a comment could land in.
const SPACED: &str = "\
package probe

import (
	fmt
	strings
)

type Shape interface {
	Area(scale int) float64
	fmt.Stringer
}

type Square struct {
	Side, Depth float64
	name        string
}

type (
	Kind  int
	Alias = Square
)

func (s *Square) Area(scale int) float64 {
	if scale > 1 {
		for i := 0; i < scale; i++ {
			s.Side += float64(i)
		}
	} else if x := s.Depth; x > 0 {
		return x
	}
	switch k := Kind(scale); k {
	case 1, 2:
		return s.Side
	default:
	}
	return s.Side * s.Depth
}

func Map[T, U any](xs []T, f func(T) U) []U {
	out := make([]U, 0, len(xs))
	for _, x := range xs {
		out = append(out, f(x))
	}
	defer func() { recover() }()
	return out
}

const Limit = 3

var table = map[string][]int{a: {1, 2}, b: {3}}
";

/// `source` spaced otherwise, at random: blank lines between lines, a
/// comment at a line's end, spaces after a comma, and a line broken after
/// an opening bracket or a comma with a comma added before the closer that
/// ends it — none of which a Go reader may read as a change. A line is
/// broken only where Go inserts no `;`: after `(`, `[`, `{` and `,`.
fn respaced(source: &str, seed: u64) -> String {
    let mut random = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut out = String::new();
    for line in source.lines() {
        let mut written = String::new();
        for character in line.chars() {
            written.push(character);
            if character == ',' && random.below(3) == 0 {
                written.push_str("   ");
            }
        }
        out.push_str(&written);
        if !line.trim().is_empty() && random.below(4) == 0 {
            out.push_str("  // a note");
        }
        out.push('\n');
        if random.below(4) == 0 {
            out.push_str(if random.below(2) == 0 { "\n" } else { "\t\n" });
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
fn a_reading_for_parts_alone_reads_the_same_parts_and_no_uses() {
    let source = fs::read_to_string(Path::new(FIXTURE).join("shapes/shape.go"))
        .expect("the source is checked in");
    let place = Go.place(&path("shapes/shape.go"), &surroundings());
    let parts = Go
        .read(&source, &place, Reading::Parts)
        .expect("a small source within the limit reads");
    let whole = read_fixture("shapes/shape.go");
    assert_eq!(parts.items(), whole.items());
    let uses = |items: &FileItems| -> Vec<(String, usize)> {
        items
            .parameters()
            .unwrap_or_default()
            .iter()
            .map(|one| (one.symbol().to_string(), one.uses().len()))
            .collect()
    };
    assert!(
        uses(&parts).iter().all(|(_, count)| *count == 0),
        "a reading for parts reads no use"
    );
    assert_eq!(
        uses(&parts).len(),
        uses(&whole).len(),
        "and the same parameters"
    );
    assert!(parts.calls().is_empty());
}
