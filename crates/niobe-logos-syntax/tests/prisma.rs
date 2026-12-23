// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Prisma on the syntax tier: the `prismashapes` fixture against the tables
//! its README holds, written by hand; what a part's hashes take in, on small
//! schemas written for each case; and seeded random sources, read without a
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
    FileItems, Item, Language, Languages, PRISMA_PARSER, Prisma, Reading, Surroundings,
};

const FIXTURE: &str = "tests/fixtures/prismashapes";

fn path(file: &str) -> RepoPath {
    RepoPath::new(file).expect("the test names a path inside the repository")
}

fn read_fixture(file: &str) -> FileItems {
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = Prisma.place(&path(file), &Surroundings::new("prismashapes"));
    Prisma
        .read(&source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

/// `source` read as `probe.prisma`.
fn read(source: &str) -> FileItems {
    let place = Prisma.place(&path("probe.prisma"), &Surroundings::new("probe"));
    Prisma
        .read(source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

fn symbol(cell: &str) -> Symbol {
    Symbol::parse(cell).unwrap_or_else(|error| panic!("`{cell}` is a symbol: {error}"))
}

fn item<'a>(items: &'a FileItems, descriptors: &str) -> &'a Item {
    let wanted = symbol(&format!("prisma . . {descriptors}"));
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

/// The names read from `source`, each without the `prisma . . ` every one
/// of them opens with.
fn short_names(source: &str) -> Vec<String> {
    names(&read(source))
        .into_iter()
        .map(|name| name.trim_start_matches("prisma . . ").to_owned())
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
fn models_an_enum_and_a_view_and_their_fields_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("schema.prisma");
}

#[test]
fn a_composite_type_in_a_file_of_a_multi_file_schema_is_written_by_hand() {
    the_nodes_are_those_written_by_hand("multi/corner.prisma");
}

#[test]
fn a_dot_prisma_file_is_claimed_by_prisma() {
    assert!(Prisma.claims(&path("prisma/schema.prisma")));
    assert!(Prisma.claims(&path("prisma/models/user.prisma")));
    assert!(!Prisma.claims(&path("prisma/schema.prisma.bak")));
    assert_eq!(
        Languages::built_in()
            .of(&path("prisma/schema.prisma"))
            .map(Language::name),
        Some("Prisma")
    );
}

/// The SHA-256 of the fixture's files stored one after another, in the
/// order the README lists them, under the parser version that stores them so.
const STORED: (&str, &str) = (
    "prisma/1",
    "sha256:f706eb4b06a45981e1a712e30e42ae9e6a3c326c39d7a09865fe607e6cec5d36",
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
        (PRISMA_PARSER, hash.as_str()),
        STORED,
        "what a schema is read into, or how it is stored, changed: raise PRISMA_PARSER, so that \
         an index stored by the old reader is read again, and write the new pair here"
    );
}

#[test]
fn two_models_of_one_name_are_one_part_and_a_duplicate_and_case_tells_names_apart() {
    let read = read("model A {\n  a Int\n}\nmodel A {\n  b Int\n}\nmodel a {\n  a Int\n}\n");
    assert_eq!(
        names(&read),
        [
            "prisma . . A#",
            "prisma . . A#a.",
            "prisma . . a#",
            "prisma . . a#a."
        ]
    );
    assert_eq!(read.duplicates(), [symbol("prisma . . A#")]);
}

#[test]
fn the_datasource_the_generator_block_attributes_and_enum_values_are_no_parts() {
    assert_eq!(
        short_names(
            "datasource db {\n  provider = \"sqlite\"\n}\ngenerator client {\n  provider = \"x\"\n}\n\
             enum Role {\n  USER\n  ADMIN @map(\"admin\")\n}\n\
             model M {\n  id Int @id\n  @@unique([id])\n  @@map(\"ms\")\n}\n"
        ),
        ["Role#", "M#", "M#id."]
    );
}

#[test]
fn a_brace_in_a_string_an_escaped_quote_or_a_bracket_in_arguments_ends_no_block_or_field() {
    let read = read(
        "model A {\n  a String @default(\"\\\"}{\")\n  b Int[] @default([1,\n    2])\n  c Int\n}\n\
         model B {\n  d Int\n}\n",
    );
    assert_eq!(
        names(&read)
            .iter()
            .map(|name| name.trim_start_matches("prisma . . "))
            .collect::<Vec<_>>(),
        ["A#", "A#a.", "A#b.", "A#c.", "B#", "B#d."]
    );
    assert_eq!(
        (
            item(&read, "A#b.").span().first_line(),
            item(&read, "A#b.").span().last_line()
        ),
        (3, 4)
    );
    assert_eq!(item(&read, "A#").span().last_line(), 6);
}

#[test]
fn a_comment_directly_above_is_in_the_span_and_one_after_code_is_not() {
    let first = read("/// Said.\nmodel A {\n  a Int\n}\n");
    let apart = read("// Said.\n\nmodel A {\n  a Int\n}\n");
    assert_eq!(item(&first, "A#").span().first_line(), 1);
    assert_eq!(item(&apart, "A#").span().first_line(), 3);
    let fields =
        read("model A {\n  a Int // of a\n  /// Why.\n  b Int\n  c Int // of c\n  d Int\n}\n");
    assert_eq!(item(&fields, "A#b.").span().first_line(), 3);
    assert_eq!(item(&fields, "A#d.").span().first_line(), 6);
    let after = read("model Z {\n  z Int\n} // end\nmodel A {\n  a Int\n}\n");
    assert_eq!(item(&after, "A#").span().first_line(), 4);
}

const ORIGINAL: &str = "\
/// A shape.
model Shape {
  id    Int    @id @default(autoincrement())
  label String @default(\"none\")
  fill  Fill

  @@index([label])
}

enum Fill {
  NONE
  SOLID
}
";

const REFORMATTED: &str = "\
// A comment the original does not have.
model   Shape   {
  id Int @id @default( autoincrement() )
  // nor this
  label String @default(\"none\") // nor this
  fill Fill


  @@index([ label ])
}
/// Said otherwise.
enum Fill { NONE
  SOLID
}
";

#[test]
fn a_reformat_and_new_comments_change_no_hash() {
    let before = read(ORIGINAL);
    let after = read(REFORMATTED);
    assert_eq!(names(&before), names(&after));
    assert_eq!(before.items().len(), 5, "{:?}", names(&before));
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
fn a_fields_type_is_its_signature_and_its_models_body() {
    let before = read(ORIGINAL);
    let after = read(&ORIGINAL.replace("fill  Fill", "fill  Fill?"));
    assert_ne!(
        item(&before, "Shape#fill.").signature_hash(),
        item(&after, "Shape#fill.").signature_hash()
    );
    assert_eq!(item(&before, "Shape#fill.").body_hash(), None);
    assert_ne!(
        item(&before, "Shape#").body_hash(),
        item(&after, "Shape#").body_hash()
    );
    assert_eq!(
        item(&before, "Shape#").signature_hash(),
        item(&after, "Shape#").signature_hash()
    );
    assert_eq!(
        item(&before, "Fill#").body_hash(),
        item(&after, "Fill#").body_hash()
    );
    assert_ne!(before.surface(), after.surface());
    assert_eq!(item(&before, "Shape#").signature(), "model Shape");
    assert_eq!(
        item(&before, "Shape#label.").signature(),
        "label String @default(\"none\")"
    );
}

#[test]
fn an_attribute_changed_changes_a_fields_signature_and_a_renamed_field_hashes_as_it_did() {
    let before = read(ORIGINAL);
    let unique = read(&ORIGINAL.replace("@default(\"none\")", "@unique"));
    assert_ne!(
        item(&before, "Shape#label.").signature_hash(),
        item(&unique, "Shape#label.").signature_hash()
    );
    let renamed = read(&ORIGINAL.replace("label String", "title String"));
    assert_eq!(
        item(&before, "Shape#label.").signature_hash(),
        item(&renamed, "Shape#title.").signature_hash()
    );
    assert_ne!(before.surface(), renamed.surface());
    let model = read(&ORIGINAL.replace("model Shape", "model Figure"));
    assert_eq!(
        item(&before, "Shape#").signature_hash(),
        item(&model, "Figure#").signature_hash()
    );
}

#[test]
fn a_block_with_no_name_or_no_body_is_unnamed_and_what_follows_is_read() {
    for source in [
        "model {\n  a Int\n}\nmodel B {\n  b Int\n}\n",
        "model A\nmodel B {\n  b Int\n}\n",
        "model \"A\" {\n  a Int\n}\nmodel B {\n  b Int\n}\n",
    ] {
        let read = read(source);
        assert_eq!(read.unnamed(), 1, "{source:?}");
        assert!(
            names(&read).iter().any(|name| name.ends_with(" B#b.")),
            "{source:?}: {:?}",
            names(&read)
        );
    }
}

#[test]
fn a_block_left_open_reads_its_fields_to_the_files_end() {
    assert_eq!(
        short_names("model A {\n  a Int\n  b String @default(\"x"),
        ["A#", "A#a.", "A#b."]
    );
}

/// What the random sources are written from: Prisma's block keywords and
/// the brackets, quotes and marks it reads blocks and fields by, and
/// characters of every width.
const PIECES: &[&str] = &[
    "model ",
    "view ",
    "type ",
    "enum ",
    "datasource ",
    "generator ",
    "a",
    "B",
    "_",
    "Int",
    "?",
    "[]",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    "@",
    "@@",
    "=",
    ",",
    ":",
    ".",
    "\"",
    "\\",
    "//",
    "///",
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
];

/// Whole blocks, so the random sources hold parts to check and not only
/// text no part reads out of.
const FRAGMENTS: &[&str] = &[
    "model A {\n  a Int @id\n}\n",
    "/// Doc.\nmodel B {\n  b String @default(\"}\")\n  c B[] @relation(fields: [b],\n    references: [b])\n  @@map(\"bs\")\n}\n",
    "view V {\n  v Int @unique\n}\n",
    "type T {\n  t Float\n}\n",
    "enum E {\n  X\n  Y\n}\n",
    "datasource db {\n  provider = \"postgresql\"\n}\n",
    "generator client {\n  provider = \"prisma-client-js\"\n}\n",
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
        assert_eq!(
            source
                .get(..bytes.start)
                .map(|before| before.matches('\n').count() + 1),
            Some(span.first_line()),
            "{origin}: {} starts on the line its bytes do",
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

/// A schema with every kind of part and block, and no string a line break
/// or a comment could land in.
const SPACED: &str = "\
datasource db {
  provider = env(DB)
}

model Drawing {
  id     Int     @id @default(autoincrement())
  shapes Shape[]
  @@map(drawings)
}

model Shape {
  id        Int     @id
  drawing   Drawing @relation(fields: [drawingId], references: [id])
  drawingId Int
  @@index([drawingId, id])
}

view Count {
  shapes Int @unique
}

type Corner {
  x Float
}

enum Fill {
  NONE
}
";

/// `source` spaced otherwise, at random: blank lines between lines, a
/// comment at a line's end or on a line of its own, spaces doubled, and a
/// line broken inside brackets — none of which a Prisma reader may read as
/// a change.
fn respaced(source: &str, seed: u64) -> String {
    let mut random = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut out = String::new();
    for line in source.lines() {
        if random.below(5) == 0 {
            out.push_str("  // a note above\n");
        }
        let mut written = String::new();
        let mut depth = 0_usize;
        for character in line.chars() {
            written.push(character);
            match character {
                '(' | '[' => depth += 1,
                ')' | ']' => depth = depth.saturating_sub(1),
                _ => {}
            }
            if character == ' ' && random.below(3) == 0 {
                written.push_str("  ");
            }
            if depth > 0 && matches!(character, ',' | '(' | '[') && random.below(3) == 0 {
                written.push_str("\n\t\t");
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
    assert_eq!(original.items().len(), 12, "{:?}", names(&original));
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
    let file = "schema.prisma";
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = Prisma.place(&path(file), &Surroundings::new("prismashapes"));
    let parts = Prisma
        .read(&source, &place, Reading::Parts)
        .expect("a small source within the limit reads");
    assert_eq!(parts, read_fixture(file));
}

#[test]
fn prisma_has_no_compiler_grade_indexer() {
    assert!(Prisma.indexer().is_none());
}
