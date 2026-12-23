// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! GraphQL on the syntax tier: the `graphqlshapes` fixture against the
//! tables its README holds, written by hand; what a part's hashes take in,
//! on small schemas written for each case; and seeded random sources, read
//! without a panic and hashed the same however they are spaced.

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
    FileItems, GRAPHQL_PARSER, GraphQl, Item, Language, Languages, Reading, Surroundings,
};

const FIXTURE: &str = "tests/fixtures/graphqlshapes";

fn path(file: &str) -> RepoPath {
    RepoPath::new(file).expect("the test names a path inside the repository")
}

fn read_fixture(file: &str) -> FileItems {
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = GraphQl.place(&path(file), &Surroundings::new("graphqlshapes"));
    GraphQl
        .read(&source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

/// `source` read as `probe.graphql`.
fn read(source: &str) -> FileItems {
    let place = GraphQl.place(&path("probe.graphql"), &Surroundings::new("probe"));
    GraphQl
        .read(source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

fn symbol(cell: &str) -> Symbol {
    Symbol::parse(cell).unwrap_or_else(|error| panic!("`{cell}` is a symbol: {error}"))
}

fn item<'a>(items: &'a FileItems, descriptors: &str) -> &'a Item {
    let wanted = symbol(&format!("graphql . . {descriptors}"));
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

/// The names read from `source`, each without the `graphql . . ` every one
/// of them opens with.
fn short_names(source: &str) -> Vec<String> {
    names(&read(source))
        .into_iter()
        .map(|name| name.trim_start_matches("graphql . . ").to_owned())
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
fn types_of_every_kind_and_their_fields_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("schema.graphql");
}

#[test]
fn the_fields_an_extension_adds_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("extend.graphql");
}

#[test]
fn a_clients_operations_and_fragments_are_no_parts() {
    let read = read_fixture("client/operations.gql");
    assert!(read.items().is_empty(), "{:?}", names(&read));
    assert_eq!((read.unnamed(), read.duplicates().len()), (0, 0));
}

#[test]
fn each_line_range_maps_to_the_node_written_by_hand() {
    let file = "schema.graphql";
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
fn a_dot_graphql_or_dot_gql_file_is_claimed_by_graphql() {
    assert!(GraphQl.claims(&path("api/schema.graphql")));
    assert!(GraphQl.claims(&path("web/queries.gql")));
    assert!(!GraphQl.claims(&path("api/schema.graphqls")));
    assert_eq!(
        Languages::built_in()
            .of(&path("api/schema.graphql"))
            .map(Language::name),
        Some("GraphQL")
    );
}

/// The SHA-256 of the fixture's files stored one after another, in the
/// order the README lists them, under the parser version that stores them so.
const STORED: (&str, &str) = (
    "graphql/1",
    "sha256:55d5ea52ded8838640a012b070d23cfbb95ba32ab83a413cf76331f833e6285b",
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
        (GRAPHQL_PARSER, hash.as_str()),
        STORED,
        "what a schema is read into, or how it is stored, changed: raise GRAPHQL_PARSER, so that \
         an index stored by the old reader is read again, and write the new pair here"
    );
}

#[test]
fn two_types_of_one_name_are_one_part_and_a_duplicate() {
    let read = read("type A { a: Int }\ntype A { b: Int }\n");
    assert_eq!(names(&read), ["graphql . . A#", "graphql . . A#a()."]);
    assert_eq!(read.duplicates(), [symbol("graphql . . A#")]);
}

const ORIGINAL: &str = "\
type Query {
  shape(id: ID!, unit: Unit = CM): Shape
  shapes(first: Int): [Shape!]!
}

\"\"\"
A shape.
\"\"\"
type Shape implements Node {
  \"Its id.\"
  id: ID!
  area: Float
}

enum Unit {
  CM
  MM
}

input ShapeInput {
  name: String!
}
";

const REFORMATTED: &str = "\
# A comment the original does not have.
type Query
{
  shape(
    id: ID!
    unit: Unit = CM
  ): Shape # nor this
  shapes(first: Int,): [Shape!]!,
}
\"A shape, said otherwise.\"
type Shape implements Node { id: ID!, area: Float }


enum Unit { CM, MM }
input ShapeInput { name: String! }
";

#[test]
fn a_reformat_commas_new_comments_and_descriptions_change_no_hash() {
    let before = read(ORIGINAL);
    let after = read(REFORMATTED);
    assert_eq!(names(&before), names(&after));
    assert_eq!(before.items().len(), 8, "{:?}", names(&before));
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
fn a_fields_type_is_its_signature_and_its_types_body() {
    let before = read(ORIGINAL);
    let after = read(&ORIGINAL.replace("area: Float", "area: Int"));
    assert_ne!(
        item(&before, "Shape#area().").signature_hash(),
        item(&after, "Shape#area().").signature_hash()
    );
    assert_eq!(item(&before, "Shape#area().").body_hash(), None);
    assert_ne!(
        item(&before, "Shape#").body_hash(),
        item(&after, "Shape#").body_hash()
    );
    assert_eq!(
        item(&before, "Shape#").signature_hash(),
        item(&after, "Shape#").signature_hash()
    );
    assert_eq!(
        item(&before, "Query#").body_hash(),
        item(&after, "Query#").body_hash()
    );
    assert_ne!(before.surface(), after.surface());
}

#[test]
fn an_argument_added_changes_a_fields_signature_and_a_renamed_field_hashes_as_it_did() {
    let before = read(ORIGINAL);
    let wider = read(&ORIGINAL.replace("shapes(first: Int)", "shapes(first: Int, after: ID)"));
    assert_ne!(
        item(&before, "Query#shapes().").signature_hash(),
        item(&wider, "Query#shapes().").signature_hash()
    );
    let renamed = read(&ORIGINAL.replace("shapes(first", "all(first"));
    assert_eq!(
        item(&before, "Query#shapes().").signature_hash(),
        item(&renamed, "Query#all().").signature_hash()
    );
    assert_ne!(before.surface(), renamed.surface());
}

#[test]
fn an_interface_implemented_is_a_types_signature_and_its_description_is_not() {
    let before = read(ORIGINAL);
    let implements = read(&ORIGINAL.replace("implements Node", "implements Node & Named"));
    assert_ne!(
        item(&before, "Shape#").signature_hash(),
        item(&implements, "Shape#").signature_hash()
    );
    assert_eq!(
        item(&before, "Shape#").signature(),
        "type Shape implements Node"
    );
    assert_eq!(item(&before, "Shape#id().").signature(), "id: ID!");
}

#[test]
fn every_kind_of_type_is_a_part_and_only_object_and_interface_fields_are() {
    assert_eq!(
        short_names(
            "scalar Date\nunion U = A | B\nenum E { X Y }\ninput I { i: Int }\n\
             interface N { n: ID }\ntype A implements N { n: ID a(x: Int): Int }\n\
             schema { query: A }\ndirective @d on FIELD\nextend enum E { Z }\n\
             extend input I { j: Int }\nextend union U = C\nextend scalar Date @d\n"
        ),
        [
            "Date#", "U#", "E#", "I#", "N#", "N#n().", "A#", "A#n().", "A#a()."
        ]
    );
}

#[test]
fn an_extension_adds_fields_to_the_type_it_extends_from_the_file() {
    let read = read("type A { a: Int }\nextend type A { b: Int }\nextend interface N { n: ID }\n");
    assert_eq!(
        names(&read)
            .iter()
            .map(|name| name.trim_start_matches("graphql . . "))
            .collect::<Vec<_>>(),
        ["A#", "A#a().", "A#b().", "N#n()."]
    );
    assert_eq!(item(&read, "A#b().").parent(), None);
}

#[test]
fn a_comment_directly_above_is_in_the_span_and_so_is_a_description() {
    let first = read("# Said.\ntype A { a: Int }\n");
    let apart = read("# Said.\n\ntype A { a: Int }\n");
    assert_eq!(item(&first, "A#").span().first_line(), 1);
    assert_eq!(item(&apart, "A#").span().first_line(), 3);
    let later = read("type Z { z: Int }\n# Said.\n\"Doc.\"\ntype A {\n  # Why.\n  a: Int\n}\n");
    assert_eq!(item(&later, "A#").span().first_line(), 2);
    assert_eq!(item(&later, "A#a().").span().first_line(), 5);
}

#[test]
fn definitions_after_a_line_the_grammar_cannot_read_are_still_read() {
    assert_eq!(
        short_names(
            "eenumE\nenum\"\"\"ctiy Q($v: ID!) { a(x: $v) { ...F } }\n\
             directive (fragment F on A { a }\n\"\"\"Doc.\"\""
        ),
        ["E#"],
        "a definition the grammar wraps in an error, as random sources found it"
    );
    for source in [
        "= = =\ntype B { b: Int }\n",
        "type A { a: Int } }\ntype B { b: Int }\n",
        "type A { a(: Int }\ntype B { b: Int }\n",
    ] {
        let read = read(source);
        assert!(
            names(&read).iter().any(|name| name.ends_with(" B#b().")),
            "{source:?}: {:?}",
            names(&read)
        );
    }
}

/// What the random sources are written from: GraphQL's keywords and the
/// brackets, quotes and separators it reads definitions by, and characters
/// of every width.
const PIECES: &[&str] = &[
    "type ",
    "interface ",
    "union ",
    "enum ",
    "input ",
    "scalar ",
    "schema ",
    "extend ",
    "directive ",
    "implements ",
    "query ",
    "mutation ",
    "fragment ",
    "on ",
    "repeatable ",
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
    "!",
    "=",
    "|",
    "&",
    "@",
    "$",
    "...",
    ",",
    "\"",
    "\"\"\"",
    "#",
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
    "1.5",
];

/// Whole definitions, so the random sources hold parts to check and not
/// only text no part parses out of.
const FRAGMENTS: &[&str] = &[
    "type A { a: Int }\n",
    "\"\"\"Doc.\"\"\"\ntype B implements N @k(f: \"x\") {\n  b(x: Int = 1, y: [ID!]!): B\n  \"Doc.\" c: String\n}\n",
    "interface N { n: ID! }\n",
    "enum E { X Y }\n",
    "input I { i: Int = 1 }\n",
    "union U = A | B\n",
    "scalar S\n",
    "extend type A { e: Int }\n",
    "query Q($v: ID!) { a(x: $v) { ...F } }\n",
    "fragment F on A { a }\n",
    "# A comment.\n",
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

/// A schema with every kind of part and definition, and no string a line
/// break or a comment could land in.
const SPACED: &str = "\
type Query {
  shape(id: ID!, unit: Unit = CM): Shape
  shapes(first: Int, after: String): [Shape!]!
}

type Shape implements Node @key(fields: [id, area]) {
  id: ID!
  area(unit: Unit = CM): Float
}

interface Node {
  id: ID!
}

enum Unit {
  CM
  MM
}

input ShapeInput {
  name: String!
  tags: [String!] = [one, two]
}
";

/// `source` spaced otherwise, at random: blank lines between lines, a
/// comment at a line's end, spaces after a comma, a comma added or taken
/// away, and a line broken after an opening bracket or a comma — none of
/// which a GraphQL reader may read as a change.
fn respaced(source: &str, seed: u64) -> String {
    let mut random = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut out = String::new();
    for line in source.lines() {
        let mut written = String::new();
        for character in line.chars() {
            if character == ',' && random.below(4) == 0 {
                written.push(' ');
                continue;
            }
            written.push(character);
            if matches!(character, ',' | '(' | '{' | '[') && random.below(3) == 0 {
                written.push_str(if random.below(2) == 0 {
                    "   "
                } else {
                    "\n\t\t"
                });
            }
        }
        if written.trim_end().ends_with(['!', ']']) && random.below(3) == 0 {
            written.push(',');
        }
        out.push_str(&written);
        if !line.trim().is_empty() && random.below(4) == 0 {
            out.push_str("  # a note");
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
    assert_eq!(original.items().len(), 10, "{:?}", names(&original));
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
    let file = "schema.graphql";
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = GraphQl.place(&path(file), &Surroundings::new("graphqlshapes"));
    let parts = GraphQl
        .read(&source, &place, Reading::Parts)
        .expect("a small source within the limit reads");
    assert_eq!(parts, read_fixture(file));
}

#[test]
fn graphql_has_no_compiler_grade_indexer() {
    assert!(GraphQl.indexer().is_none());
}
