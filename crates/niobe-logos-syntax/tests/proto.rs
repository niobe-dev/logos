// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Protocol Buffers on the syntax tier: the `protoshapes` fixture against
//! the tables its README holds, written by hand; what a part's hashes take
//! in, on small schemas written for each case; and seeded random sources,
//! read without a panic and hashed the same however they are spaced.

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
    FileItems, Item, Language, Languages, PROTO_PARSER, Protobuf, Reading, Surroundings,
};

const FIXTURE: &str = "tests/fixtures/protoshapes";

fn path(file: &str) -> RepoPath {
    RepoPath::new(file).expect("the test names a path inside the repository")
}

fn read_fixture(file: &str) -> FileItems {
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = Protobuf.place(&path(file), &Surroundings::new("protoshapes"));
    Protobuf
        .read(&source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

/// `source` read as `probe.proto`, after a `syntax` statement.
fn read(source: &str) -> FileItems {
    let place = Protobuf.place(&path("probe.proto"), &Surroundings::new("probe"));
    Protobuf
        .read(
            &format!("syntax = \"proto3\";\n{source}"),
            &place,
            Reading::Whole,
        )
        .expect("a small source within the limit reads")
}

fn symbol(cell: &str) -> Symbol {
    Symbol::parse(cell).unwrap_or_else(|error| panic!("`{cell}` is a symbol: {error}"))
}

fn item<'a>(items: &'a FileItems, descriptors: &str) -> &'a Item {
    let wanted = symbol(&format!("protobuf . . {descriptors}"));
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

/// The names read from `source`, each without the `protobuf . . ` every
/// one of them opens with.
fn short_names(source: &str) -> Vec<String> {
    names(&read(source))
        .into_iter()
        .map(|name| name.trim_start_matches("protobuf . . ").to_owned())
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
    assert_eq!((read.unnamed(), read.duplicates().len()), (0, 0), "{file}");
}

#[test]
fn each_schema_is_in_the_package_dot_with_no_module() {
    for row in readme::table(FIXTURE, "Files") {
        let read = read_fixture(&row[0]);
        assert_eq!(read.package(), ".", "{}", row[0]);
        assert!(read.module().is_empty(), "{}", row[0]);
    }
}

#[test]
fn messages_nested_ones_an_enum_a_service_and_its_rpcs_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("acme/shapes/v1/shapes.proto");
}

#[test]
fn an_enum_and_a_message_nested_in_another_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("acme/common/units.proto");
}

#[test]
fn a_proto2_schema_with_no_package_a_group_and_extends_is_that_written_by_hand() {
    the_nodes_are_those_written_by_hand("legacy/old.proto");
}

#[test]
fn each_line_range_maps_to_the_node_written_by_hand() {
    for file in ["acme/shapes/v1/shapes.proto", "legacy/old.proto"] {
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
}

#[test]
fn a_dot_proto_file_is_claimed_by_protobuf() {
    assert!(Protobuf.claims(&path("api/shapes.proto")));
    assert!(!Protobuf.claims(&path("api/shapes.protobuf")));
    assert_eq!(
        Languages::built_in()
            .of(&path("api/shapes.proto"))
            .map(Language::name),
        Some("Protobuf")
    );
}

/// The SHA-256 of the fixture's files stored one after another, in the
/// order the README lists them, under the parser version that stores them so.
const STORED: (&str, &str) = (
    "proto/1",
    "sha256:a03bcfeb2a11ae67f3213ac13082de6e96d05c37f75f64f9a93e4c4964a08b75",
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
        (PROTO_PARSER, hash.as_str()),
        STORED,
        "what a schema is read into, or how it is stored, changed: raise PROTO_PARSER, so that an \
         index stored by the old reader is read again, and write the new pair here"
    );
}

#[test]
fn the_package_names_every_declaration_wherever_it_is_written() {
    assert_eq!(
        short_names("message A {}\npackage x.y;\nservice S { rpc R(A) returns (A); }\n"),
        ["x/y/A#", "x/y/S#", "x/y/S#R()."]
    );
    assert_eq!(short_names("message A {}\n"), ["A#"]);
}

#[test]
fn a_message_nested_past_the_deepest_symbol_is_unnamed_and_read_without_using_up_the_stack() {
    let nested = |depth: usize| {
        format!(
            "{}{}",
            (0..depth)
                .map(|at| format!("message M{at} {{ "))
                .collect::<String>(),
            " }".repeat(depth)
        )
    };
    let shallow = read(&nested(10));
    assert_eq!(shallow.items().len(), 10);
    let deep = read(&nested(5_000));
    assert!(
        deep.unnamed() > 0,
        "past the deepest symbol a part is unnamed"
    );
}

#[test]
fn two_messages_of_one_name_are_one_part_and_a_duplicate() {
    let read = read("message A {}\nmessage A { int32 x = 1; }\n");
    assert_eq!(names(&read), ["protobuf . . A#"]);
    assert_eq!(read.duplicates(), [symbol("protobuf . . A#")]);
}

const ORIGINAL: &str = "\
package acme;

import \"other.proto\";

message Shape {
  string name = 1;
  message Corner { int32 x = 1; }
  repeated Corner corners = 2;
}

enum Unit {
  UNIT_UNSPECIFIED = 0;
  CM = 1;
}

service Shapes {
  rpc Area(Shape) returns (Shape);
  rpc Watch(stream Shape) returns (stream Shape) {
    option deprecated = true;
  }
}
";

const REFORMATTED: &str = "\
// A comment the original does not have.
package acme;
import \"other.proto\";
message Shape
{
  string name = 1; // nor this
  message Corner {
    int32 x = 1;
  }


  repeated Corner corners = 2;
}
enum Unit { UNIT_UNSPECIFIED = 0; CM = 1; }
service Shapes {
  rpc Area ( Shape ) returns ( Shape );
  rpc Watch(stream Shape)
      returns (stream Shape) { option deprecated = true; }
}
";

#[test]
fn a_reformat_inside_lines_and_brackets_and_new_comments_change_no_hash() {
    let before = read(ORIGINAL);
    let after = read(REFORMATTED);
    assert_eq!(names(&before), names(&after));
    assert_eq!(before.items().len(), 6, "{:?}", names(&before));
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
fn a_field_changed_changes_its_messages_body_and_the_surface_and_no_other_part() {
    let before = read(ORIGINAL);
    let after = read(&ORIGINAL.replace("string name = 1;", "string label = 1;"));
    assert_ne!(
        item(&before, "acme/Shape#").body_hash(),
        item(&after, "acme/Shape#").body_hash()
    );
    assert_eq!(
        item(&before, "acme/Shape#").signature_hash(),
        item(&after, "acme/Shape#").signature_hash()
    );
    assert_eq!(
        item(&before, "acme/Shape#Corner#").body_hash(),
        item(&after, "acme/Shape#Corner#").body_hash()
    );
    assert_eq!(
        item(&before, "acme/Unit#").body_hash(),
        item(&after, "acme/Unit#").body_hash()
    );
    assert_ne!(before.surface(), after.surface());
}

#[test]
fn an_rpcs_types_are_its_signature_and_its_options_its_body() {
    let before = read(ORIGINAL);
    let streamed = read(&ORIGINAL.replace("rpc Area(Shape)", "rpc Area(stream Shape)"));
    let option = read(&ORIGINAL.replace("deprecated = true", "deprecated = false"));
    let area = |items: &FileItems| *item(items, "acme/Shapes#Area().").signature_hash();
    assert_ne!(area(&before), area(&streamed));
    assert_eq!(item(&before, "acme/Shapes#Area().").body_hash(), None);
    let watch = |items: &FileItems| {
        let watch = item(items, "acme/Shapes#Watch().");
        (*watch.signature_hash(), watch.body_hash().copied())
    };
    assert_eq!(watch(&before).0, watch(&option).0);
    assert_ne!(watch(&before).1, watch(&option).1);
    assert_ne!(
        item(&before, "acme/Shapes#").body_hash(),
        item(&option, "acme/Shapes#").body_hash(),
        "a service's body is its rpcs"
    );
    assert_eq!(
        item(&before, "acme/Shapes#Watch().").signature(),
        "rpc Watch(stream Shape) returns (stream Shape)"
    );
}

#[test]
fn a_renamed_message_hashes_as_it_did_and_changes_the_surface() {
    let before = read(ORIGINAL);
    let renamed = read(&ORIGINAL.replace("enum Unit", "enum Measure"));
    let (old, new) = (item(&before, "acme/Unit#"), item(&renamed, "acme/Measure#"));
    assert_eq!(old.signature_hash(), new.signature_hash());
    assert_eq!(old.body_hash(), new.body_hash());
    assert_ne!(before.surface(), renamed.surface());
}

#[test]
fn an_import_or_a_comment_changes_no_surface_and_an_option_or_the_package_does() {
    let before = read(ORIGINAL);
    let import = read(&ORIGINAL.replace("other.proto", "another.proto"));
    let comment = read(&format!("// Said.\n{ORIGINAL}"));
    let option = read(&format!("{ORIGINAL}option go_package = \"x\";\n"));
    let package = read(&ORIGINAL.replace("package acme;", "package acme.v2;"));
    let extend = read(&format!(
        "{ORIGINAL}extend Shape {{ int32 extra = 100; }}\n"
    ));
    for unchanged in [&import, &comment] {
        assert_eq!(before.surface(), unchanged.surface());
    }
    for changed in [&option, &package, &extend] {
        assert_ne!(before.surface(), changed.surface());
    }
}

#[test]
fn fields_oneofs_values_options_groups_and_extends_are_no_parts() {
    assert_eq!(
        short_names(
            "option java_package = \"x\";\nmessage A {\n  oneof k { int32 b = 1; }\n  \
             map<string, int32> m = 2;\n  reserved 3;\n  optional group G = 4 { int32 g = 1; }\n}\n\
             extend A { int32 e = 100; }\nenum E { E0 = 0; option allow_alias = true; }\n"
        ),
        ["A#", "E#"]
    );
}

#[test]
fn a_comment_directly_above_is_in_the_span() {
    let close = read("// Said.\nmessage A {}\n");
    let apart = read("// Said.\n\nmessage A {}\n");
    assert_eq!(item(&close, "A#").span().first_line(), 2);
    assert_eq!(item(&apart, "A#").span().first_line(), 4);
    let rpc = read("service S {\n  /* Why. */\n  rpc R(A) returns (A);\n}\n");
    assert_eq!(item(&rpc, "S#R().").span().first_line(), 3);
}

#[test]
fn declarations_the_grammar_wraps_in_an_error_are_still_read() {
    assert_eq!(
        short_names("message A { message B {} e\n"),
        ["B#"],
        "a whole message in a message left open, which the grammar wraps in an error"
    );
    let read =
        read("message { {\n\nmessage A { int32 x = 1; }\n\nservice S { rpc R(A) returns (A); }\n");
    assert!(
        names(&read).iter().any(|name| name.ends_with(" S#R().")),
        "{:?}",
        names(&read)
    );
}

/// What the random sources are written from: the schema language's
/// keywords and the brackets, quotes and separators it reads declarations
/// by, and characters of every width.
const PIECES: &[&str] = &[
    "syntax ",
    "edition ",
    "package ",
    "import ",
    "option ",
    "message ",
    "enum ",
    "service ",
    "rpc ",
    "returns ",
    "stream ",
    "oneof ",
    "map",
    "repeated ",
    "optional ",
    "group ",
    "extend ",
    "extensions ",
    "reserved ",
    "to ",
    "max",
    "int32 ",
    "string ",
    "a",
    "B",
    "_",
    ".",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    "<",
    ">",
    ",",
    ";",
    "=",
    "\"",
    "'",
    "//",
    "/*",
    "*/",
    "\n",
    "\n\n",
    "\t",
    " ",
    "é",
    "字",
    "☕",
    "\u{301}",
    "\u{0}",
    "\r",
    "0",
    "1",
    "0x1F",
    "1.5",
];

/// Whole declarations, so the random sources hold parts to check and not
/// only text no part parses out of.
const FRAGMENTS: &[&str] = &[
    "package a.b;\n",
    "message A { int32 x = 1; }\n",
    "message B {\n  message C { string s = 1; }\n  enum D { D0 = 0; }\n  repeated C c = 2;\n}\n",
    "enum E { E0 = 0; E1 = 1; }\n",
    "service F {\n  rpc G(A) returns (B);\n  rpc H(stream A) returns (stream B) { option deprecated = true; }\n}\n",
    "extend A { int32 e = 100; }\n",
    "import \"x.proto\";\n",
    "// A comment.\n",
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
        assert_well_formed(&format!("syntax = \"proto3\";\n{source}"), &items, &origin);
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

/// A schema with every kind of part and statement, and no string a line
/// break or a comment could land in.
const SPACED: &str = "\
package acme.shapes;

message Shape {
  string name = 1;
  oneof kind {
    double side = 2;
    double radius = 3;
  }
  message Corner {
    int32 x = 1;
    int32 y = 2;
  }
  repeated Corner corners = 4;
  map<string, int32> tags = 5;
}

enum Unit {
  UNIT_UNSPECIFIED = 0;
  CM = 1;
}

service Shapes {
  rpc Area(Shape) returns (Shape);
  rpc Watch(stream Shape) returns (stream Shape) {
    option deprecated = true;
  }
}
";

/// `source` spaced otherwise, at random: blank lines between lines, a
/// comment at a line's end, spaces after a comma, and a line broken after
/// an opening bracket or a comma — none of which a schema reader may read
/// as a change.
fn respaced(source: &str, seed: u64) -> String {
    let mut random = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut out = String::new();
    for line in source.lines() {
        let mut written = String::new();
        for character in line.chars() {
            written.push(character);
            if matches!(character, ',' | '(' | '{' | '<') && random.below(3) == 0 {
                written.push_str(if random.below(2) == 0 {
                    "   "
                } else {
                    "\n\t\t"
                });
            }
        }
        out.push_str(&written);
        if !line.trim().is_empty() && random.below(4) == 0 {
            out.push_str(if random.below(2) == 0 {
                "  // a note"
            } else {
                "  /* a note */"
            });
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
    assert_eq!(original.items().len(), 6, "{:?}", names(&original));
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
fn a_reading_for_parts_alone_reads_the_same_parts() {
    let file = "acme/shapes/v1/shapes.proto";
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = Protobuf.place(&path(file), &Surroundings::new("protoshapes"));
    let parts = Protobuf
        .read(&source, &place, Reading::Parts)
        .expect("a small source within the limit reads");
    assert_eq!(parts, read_fixture(file));
}

#[test]
fn protobuf_has_no_compiler_grade_indexer() {
    assert!(Protobuf.indexer().is_none());
}
