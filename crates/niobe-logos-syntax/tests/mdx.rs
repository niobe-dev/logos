// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! MDX on the syntax tier: the `mdxshapes` fixture against the tables its
//! README holds, written by hand; how headings nest and are named, what a
//! section's hashes take in and which components are uses, on small pages
//! written for each case; and seeded random pages, read without a panic and
//! hashed the same however they are spaced.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod readme;

use std::fs;
use std::path::Path;

use niobe_logos_core::link::LinkKind;
use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::{NodeKind, RepoPath, Symbol};
use niobe_logos_syntax::{
    FileItems, Item, Language, Languages, MDX_PARSER, Mdx, Reading, Root, Rule, Surroundings,
};

const FIXTURE: &str = "tests/fixtures/mdxshapes";

fn path(file: &str) -> RepoPath {
    RepoPath::new(file).expect("the test names a path inside the repository")
}

fn read_fixture(file: &str) -> FileItems {
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = Mdx.place(&path(file), &Surroundings::new("mdxshapes"));
    Mdx.read(&source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

/// `source` read as `page.mdx`.
fn read(source: &str) -> FileItems {
    let place = Mdx.place(&path("page.mdx"), &Surroundings::new("probe"));
    Mdx.read(source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

fn symbol(cell: &str) -> Symbol {
    Symbol::parse(cell).unwrap_or_else(|error| panic!("`{cell}` is a symbol: {error}"))
}

fn item<'a>(items: &'a FileItems, descriptors: &str) -> &'a Item {
    let wanted = symbol(&format!("npm . . `page.mdx`/{descriptors}"));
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

/// The names read from `source`, each without the ``npm . . `page.mdx`/``
/// every one of them opens with.
fn short_names(source: &str) -> Vec<String> {
    names(&read(source))
        .into_iter()
        .map(|name| name.trim_start_matches("npm . . `page.mdx`/").to_owned())
        .collect()
}

/// Each use read from `source`: its line, the part it is from without the
/// opening every name shares, and the path its candidate writes.
fn uses(source: &str) -> Vec<(usize, Option<String>, LinkKind, String)> {
    read(source)
        .references()
        .iter()
        .map(|reference| {
            (
                reference.line(),
                reference.from().map(|from| {
                    from.to_string()
                        .trim_start_matches("npm . . `page.mdx`/")
                        .to_owned()
                }),
                reference.kind(),
                reference
                    .candidates()
                    .iter()
                    .map(|candidate| candidate.path().segments().join("/"))
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        })
        .collect()
}

/// A node as the tables write it: its symbol, kind, parent and lines.
type Row = (Symbol, NodeKind, Option<Symbol>, (usize, usize));

fn the_nodes_are_those_written_by_hand(file: &str) -> FileItems {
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
    read
}

#[test]
fn each_page_is_named_under_its_folders_and_its_own_name() {
    for row in readme::table(FIXTURE, "Files") {
        let read = read_fixture(&row[0]);
        assert_eq!(read.package(), ".", "{}", row[0]);
        let module: Vec<&str> = row[0].split('/').collect();
        assert_eq!(read.module(), module.as_slice(), "{}", row[0]);
    }
}

#[test]
fn headings_of_both_forms_and_an_export_are_the_parts_written_by_hand() {
    let read = the_nodes_are_those_written_by_hand("docs/intro.mdx");
    assert_eq!((read.unnamed(), read.duplicates().len()), (0, 0));
}

#[test]
fn a_heading_repeated_in_one_section_is_a_duplicate_and_what_is_under_it_no_part() {
    let read = the_nodes_are_those_written_by_hand("docs/guide.mdx");
    assert_eq!(read.unnamed(), 0);
    assert_eq!(
        read.duplicates(),
        [symbol("npm . . docs/`guide.mdx`/Guide/Use/Example/")]
    );
}

#[test]
fn the_imports_and_the_components_used_are_the_uses_written_by_hand() {
    let file = "docs/intro.mdx";
    let read = read_fixture(file);
    let expected: Vec<(usize, Option<Symbol>, LinkKind, String)> =
        readme::table(FIXTURE, &format!("Uses of `{file}`"))
            .iter()
            .map(|row| {
                let kind = match row[2].as_str() {
                    "imports" => LinkKind::Imports,
                    "references" => LinkKind::References,
                    other => panic!("no use is written `{other}`"),
                };
                (
                    row[0].parse().expect("a line number"),
                    (row[1] != "file").then(|| symbol(&row[1])),
                    kind,
                    row[3].clone(),
                )
            })
            .collect();
    let found: Vec<(usize, Option<Symbol>, LinkKind, String)> = read
        .references()
        .iter()
        .map(|reference| {
            let [candidate] = reference.candidates() else {
                panic!("line {}: one path is written", reference.line());
            };
            assert_eq!(candidate.rule(), Rule::ImportPath);
            assert_eq!(candidate.path().root(), &Root::Folder);
            (
                reference.line(),
                reference.from().cloned(),
                reference.kind(),
                candidate.path().segments().join("/"),
            )
        })
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn a_dot_mdx_file_is_claimed_by_mdx() {
    assert!(Mdx.claims(&path("docs/intro.mdx")));
    assert!(!Mdx.claims(&path("docs/intro.md")));
    assert_eq!(
        Languages::built_in()
            .of(&path("docs/intro.mdx"))
            .map(Language::name),
        Some("MDX")
    );
}

/// The SHA-256 of the fixture's files stored one after another, in the
/// order the README lists them, under the parser version that stores them so.
const STORED: (&str, &str) = (
    "mdx/6",
    "sha256:e6c1e1115306213a99ce0b2a2bcfbe76c3e22e10a37f980e0bdc8725149d6f6c",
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
        (MDX_PARSER, hash.as_str()),
        STORED,
        "what a page is read into, or how it is stored, changed: raise MDX_PARSER, so that \
         an index stored by the old reader is read again, and write the new pair here"
    );
}

#[test]
fn a_heading_nests_under_the_nearest_heading_of_a_higher_level_whatever_it_skips() {
    assert_eq!(
        short_names("# A\n\n### B\n\n## C\n\n#### D\n\n# E\n\n## F\n"),
        ["A/", "A/B/", "A/C/", "A/C/D/", "E/", "E/F/"]
    );
}

#[test]
fn only_one_to_six_marks_and_a_space_make_a_heading_and_closing_marks_are_left_out() {
    assert_eq!(
        short_names(
            "#no\n\n####### Seven\n\n    # Indented code\n\n   # Three in ##\n\n## Hash#tag #\n\n## C#\n"
        ),
        ["`Three in`/", "`Three in`/`Hash#tag`/", "`Three in`/`C#`/"]
    );
}

#[test]
fn a_headings_name_leaves_out_the_marks_that_only_style_it() {
    assert_eq!(
        short_names(
            "# The `fill` of a **shape**\n\n# [Links](https://example.com/a_(b)) and [refs][r] {#id}\n\n# 1\\. Escaped\n"
        ),
        [
            "`The fill of a shape`/",
            "`Links and refs`/",
            "`1. Escaped`/"
        ]
    );
}

#[test]
fn a_setext_underline_makes_a_heading_of_the_paragraph_above_and_nothing_else() {
    let read = read("Two\\\nlines\n===\n\nAfter\n\n---\n\n- item\n---\n\n<Box />\n---\n");
    assert_eq!(
        names(&read)
            .iter()
            .map(|name| name.trim_start_matches("npm . . `page.mdx`/"))
            .collect::<Vec<_>>(),
        ["`Two lines`/"]
    );
    assert_eq!(item(&read, "`Two lines`/").span().first_line(), 1);
    assert_eq!(item(&read, "`Two lines`/").span().last_line(), 13);
}

#[test]
fn a_heading_in_frontmatter_code_or_an_expression_is_no_part() {
    assert_eq!(
        short_names(
            "---\n# title: x\n---\n\n````md\n# Fenced\n```\n# Still fenced\n````\n\n~~~\n# Tilde\n~~~\n\n\
             {\n  # Expression\n}\n\n# Real\n"
        ),
        ["Real/"]
    );
}

#[test]
fn an_empty_heading_is_unnamed_and_the_headings_under_it_no_parts() {
    let read = read("# A\n\n## \n\n### B\n\n## C\n");
    assert_eq!(read.unnamed(), 1);
    assert_eq!(
        names(&read)
            .iter()
            .map(|name| name.trim_start_matches("npm . . `page.mdx`/"))
            .collect::<Vec<_>>(),
        ["A/", "A/C/"]
    );
}

const ORIGINAL: &str = "\
import { Chart } from './Chart'

# Shapes

Every shape has an area and a fill.

## Squares

A square has four equal sides.

<Chart kind=\"square\" />

## Circles

A circle has none.
";

const REFORMATTED: &str = "\
import { Chart } from './Chart'

Shapes
======

Every shape has an area
and a fill.

##   Squares   ##
A square has four
equal sides.



<Chart kind=\"square\" />
## Circles
A circle   has none.
";

#[test]
fn a_reflowed_paragraph_and_either_form_of_heading_change_no_hash() {
    let before = read(ORIGINAL);
    let after = read(REFORMATTED);
    assert_eq!(names(&before), names(&after));
    assert_eq!(before.items().len(), 3, "{:?}", names(&before));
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
fn a_word_changed_changes_its_section_and_those_above_and_no_other() {
    let before = read(ORIGINAL);
    let after = read(&ORIGINAL.replace("four equal", "four"));
    assert_ne!(
        item(&before, "Shapes/Squares/").body_hash(),
        item(&after, "Shapes/Squares/").body_hash()
    );
    assert_ne!(
        item(&before, "Shapes/").body_hash(),
        item(&after, "Shapes/").body_hash()
    );
    assert_eq!(
        item(&before, "Shapes/Circles/").body_hash(),
        item(&after, "Shapes/Circles/").body_hash()
    );
    assert_eq!(
        item(&before, "Shapes/Squares/").signature_hash(),
        item(&after, "Shapes/Squares/").signature_hash()
    );
    assert_ne!(before.surface(), after.surface());
}

#[test]
fn a_renamed_section_hashes_as_it_did_and_a_level_changed_does_not() {
    let before = read(ORIGINAL);
    let renamed = read(&ORIGINAL.replace("## Squares", "## Quadrilaterals"));
    let (old, new) = (
        item(&before, "Shapes/Squares/"),
        item(&renamed, "Shapes/Quadrilaterals/"),
    );
    assert_eq!(
        (old.signature_hash(), old.body_hash()),
        (new.signature_hash(), new.body_hash())
    );
    let deeper = read(&ORIGINAL.replace("## Circles", "### Circles"));
    assert_ne!(
        item(&before, "Shapes/Circles/").signature_hash(),
        item(&deeper, "Shapes/Squares/Circles/").signature_hash()
    );
    assert_eq!(old.signature(), "## Squares");
}

#[test]
fn every_kind_of_import_binds_a_component_and_only_a_component_is_a_use() {
    let page = "import One, { Two, three as Three, type Four } from './a'\n\
                import * as All from \"../b\"\n\
                import type { Five } from './c'\n\
                import Six from 'package'\n\
                import box from './box'\n\
                \n\
                # Page\n\
                \n\
                <One /> <Two> <Three/> <Four /> <All.Thing /> <Five /> <Six /> <box /> <Seven />\n\
                <One />, <One /> again\n";
    assert_eq!(
        uses(page)
            .into_iter()
            .filter(|(_, _, kind, _)| *kind == LinkKind::References)
            .map(|(line, from, _, path)| (line, from.unwrap_or_default(), path))
            .collect::<Vec<_>>(),
        [
            (9, "Page/".to_owned(), "a".to_owned()),
            (9, "Page/".to_owned(), "a".to_owned()),
            (9, "Page/".to_owned(), "a".to_owned()),
            (9, "Page/".to_owned(), "a".to_owned()),
            (9, "Page/".to_owned(), "../b".to_owned()),
            (9, "Page/".to_owned(), "c".to_owned()),
            (9, "Page/".to_owned(), "package".to_owned()),
            (10, "Page/".to_owned(), "a".to_owned()),
        ]
    );
}

#[test]
fn an_aliased_name_binds_only_its_alias_and_a_binding_may_be_named_type() {
    let page = "import { Chart as Graph, Shape, type as Kind } from './k'\n\n\
                <Chart /> <Graph /> <Shape /> <Kind />\n";
    assert_eq!(
        uses(page)
            .into_iter()
            .filter(|(_, _, kind, _)| *kind == LinkKind::References)
            .count(),
        3,
        "Graph, Shape and Kind, and not Chart, which only names what Graph is"
    );
}

#[test]
fn an_import_ends_at_a_blank_line_and_one_in_code_or_text_is_none() {
    let page = "Some text then\nimport Fake from './fake'\n\n```js\nimport Code from './code'\n```\n\n\
                export const x = 1\nexport { y } from './y'\n\n<Fake /> <Code />\n";
    assert_eq!(
        uses(page),
        [(9, None, LinkKind::Imports, "y".to_owned())],
        "only the export block's re-export is an import"
    );
}

#[test]
fn an_export_is_read_as_a_script_file_reads_it_where_it_lies() {
    let read = read(
        "# Title\n\nexport function Card({ title }) {\n  return <h2>{title}</h2>\n}\n\nexport const Box = () => <div />\n",
    );
    assert_eq!(item(&read, "Card().").span().first_line(), 3);
    assert_eq!(item(&read, "Card().").span().last_line(), 5);
    assert_eq!(item(&read, "Box.").span().first_line(), 7);
    assert_eq!(item(&read, "Title/").span().last_line(), 7);
}

/// What the random pages are written from: what opens a heading, a fence,
/// an expression, an import or an element, and characters of every width.
const PIECES: &[&str] = &[
    "# ", "## ", "### ", "#", "=", "-", "---", "```", "~~~", "{", "}", "<", ">", "/>", "`", "*",
    "[", "](", ")", "\\", "{#", "import ", "export ", " from ", "'./a'", "Chart", "a", "B", "\n",
    "\n\n", "\t", " ", "   ", "é", "字", "☕", "\u{301}", "\u{0}", "\r", "0",
];

/// Whole blocks, so the random pages hold parts to check and not only text
/// no part reads out of.
const FRAGMENTS: &[&str] = &[
    "# Title\n\n",
    "## Section\n\nSome text.\n\n",
    "### Deeper `code`\n\n",
    "Setext\n------\n\n",
    "import { Chart } from './Chart'\n\n",
    "export function Card() {\n  return <div />\n}\n\n",
    "<Chart data={x} />\n\n",
    "```js\n# no\n```\n\n",
    "{\n  # no\n}\n\n",
    "---\ntitle: x\n---\n\n",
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
    let lines = source.lines().count().max(1);
    for reference in items.references() {
        assert!(
            (1..=lines).contains(&reference.line()),
            "{origin}: a use on a line of the file"
        );
        if let Some(from) = reference.from() {
            let part = items
                .items()
                .iter()
                .find(|item| item.symbol() == from)
                .unwrap_or_else(|| panic!("{origin}: {from} is read"));
            assert!(
                part.span().holds(reference.line(), reference.line()),
                "{origin}: {from} holds its use on line {}",
                reference.line()
            );
        }
    }
}

#[test]
fn thousands_of_random_pages_read_without_a_panic_into_well_formed_parts() {
    let (mut parts, mut nested, mut used) = (0, 0, 0);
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
        used += items
            .references()
            .iter()
            .filter(|reference| reference.from().is_some())
            .count();
    }
    assert!(parts > 1_000, "the pages hold parts to check: {parts}");
    assert!(nested > 100, "and parts held by parts: {nested}");
    assert!(used > 100, "and components used from them: {used}");
}

/// A page with every kind of part and use, and no code block a line break
/// could land in.
const SPACED: &str = "\
import { Chart } from './Chart'
import Note from './Note'

export function Card() {
  return <div />
}

# Shapes

Every shape on a drawing has an area. <Note>In units.</Note>

## Squares

A square has four sides.

<Chart kind=\"square\" />

### Sides

Each the same.

## Circles

A circle has none.
";

/// `source` spaced otherwise, at random: blank lines added between
/// paragraphs, a paragraph's spaces doubled or broken into lines, and a
/// heading's text spaced out — none of which an MDX reader may read as a
/// change.
fn respaced(source: &str, seed: u64) -> String {
    let mut random = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut out = String::new();
    let mut esm = false;
    for line in source.lines() {
        esm = (esm && !line.is_empty()) || line.starts_with("import") || line.starts_with("export");
        if esm || line.is_empty() {
            out.push_str(line);
            if line.is_empty() && random.below(3) == 0 {
                out.push('\n');
            }
            out.push('\n');
            continue;
        }
        if let Some(text) = line
            .strip_prefix("# ")
            .or_else(|| line.strip_prefix("## "))
            .or_else(|| line.strip_prefix("### "))
        {
            let marks = line.len() - text.len() - 1;
            out.push_str(&"#".repeat(marks));
            out.push_str(if random.below(2) == 0 { "   " } else { " " });
            out.push_str(text);
            if random.below(2) == 0 {
                out.push(' ');
                out.push_str(&"#".repeat(1 + random.below(3)));
            }
            out.push('\n');
            continue;
        }
        let mut written = String::new();
        for character in line.chars() {
            written.push(character);
            if character == ' ' && !written.contains('<') {
                match random.below(4) {
                    0 => written.push(' '),
                    1 => {
                        written.pop();
                        written.push('\n');
                    }
                    _ => {}
                }
            }
        }
        out.push_str(&written);
        out.push('\n');
    }
    out
}

#[test]
fn hundreds_of_random_respacings_hash_as_the_source_did() {
    let original = read(SPACED);
    assert_eq!(original.items().len(), 5, "{:?}", names(&original));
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
        assert_eq!(
            respaced
                .references()
                .iter()
                .map(|reference| reference.from().map(ToString::to_string))
                .collect::<Vec<_>>(),
            original
                .references()
                .iter()
                .map(|reference| reference.from().map(ToString::to_string))
                .collect::<Vec<_>>(),
            "seed {seed}"
        );
    }
}

#[test]
fn a_reading_for_parts_alone_reads_the_same_parts_and_no_use() {
    let file = "docs/intro.mdx";
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = Mdx.place(&path(file), &Surroundings::new("mdxshapes"));
    let parts = Mdx
        .read(&source, &place, Reading::Parts)
        .expect("a small source within the limit reads");
    assert_eq!(parts.items(), read_fixture(file).items());
    assert!(parts.references().is_empty());
}

#[test]
fn mdx_has_no_compiler_grade_indexer() {
    assert!(Mdx.indexer().is_none());
}

#[test]
fn an_exported_functions_parameters_and_calls_are_read_from_the_esm_as_javascripts() {
    let items = read(
        "export function scale(by, ...rest) {\n  return by * area(rest);\n}\n\n# Shapes\n\n<Box size={scale(2)} />\n",
    );
    let parameters: Vec<(String, usize, Vec<usize>)> = items
        .parameters()
        .expect("the ESM's parameters are read")
        .iter()
        .map(|one| {
            (
                one.symbol().to_string(),
                one.position(),
                one.uses().to_vec(),
            )
        })
        .collect();
    assert_eq!(
        parameters,
        [
            ("npm . . `page.mdx`/scale().(by)".to_owned(), 0, vec![2]),
            ("npm . . `page.mdx`/scale().(rest)".to_owned(), 1, vec![2]),
        ],
        "on the lines the page writes them on"
    );
    let calls: Vec<(usize, &str)> = items
        .calls()
        .iter()
        .map(|call| (call.line(), call.name()))
        .collect();
    assert_eq!(
        calls,
        [(2, "area")],
        "the ESM's calls alone, the markup's being no JavaScript the reader reads"
    );
}
