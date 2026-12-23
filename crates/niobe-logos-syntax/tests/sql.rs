// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! SQL on the syntax tier: the `sqlshapes` fixture against the tables its
//! README holds, written by hand; how statements are split and what a
//! part's hashes take in, on small sources written for each case; and
//! seeded random sources, read without a panic and hashed the same however
//! they are spaced.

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
    FileItems, Item, Language, Languages, Reading, SQL_PARSER, Sql, Surroundings,
};

const FIXTURE: &str = "tests/fixtures/sqlshapes";

fn path(file: &str) -> RepoPath {
    RepoPath::new(file).expect("the test names a path inside the repository")
}

fn read_fixture(file: &str) -> FileItems {
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = Sql.place(&path(file), &Surroundings::new("sqlshapes"));
    Sql.read(&source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

/// `source` read as `probe.sql`.
fn read(source: &str) -> FileItems {
    let place = Sql.place(&path("probe.sql"), &Surroundings::new("probe"));
    Sql.read(source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

fn symbol(cell: &str) -> Symbol {
    Symbol::parse(cell).unwrap_or_else(|error| panic!("`{cell}` is a symbol: {error}"))
}

fn item<'a>(items: &'a FileItems, descriptors: &str) -> &'a Item {
    let wanted = symbol(&format!("sql . . {descriptors}"));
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

/// The names read from `source`, each without the `sql . . ` every one of
/// them opens with.
fn short_names(source: &str) -> Vec<String> {
    names(&read(source))
        .into_iter()
        .map(|name| name.trim_start_matches("sql . . ").to_owned())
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
fn each_file_is_in_the_package_dot_with_no_module() {
    for row in readme::table(FIXTURE, "Files") {
        let read = read_fixture(&row[0]);
        assert_eq!(read.package(), ".", "{}", row[0]);
        assert!(read.module().is_empty(), "{}", row[0]);
    }
}

#[test]
fn a_postgresql_schemas_tables_columns_views_routines_index_and_trigger_are_those_written_by_hand()
{
    the_nodes_are_those_written_by_hand("schema.sql");
}

#[test]
fn mysql_procedures_between_delimiter_lines_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("mysql/procedures.sql");
}

#[test]
fn t_sql_objects_in_batches_ended_by_go_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("tsql/objects.sql");
}

#[test]
fn a_migration_creating_a_table_and_one_altering_it_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("migrations/001_init.sql");
    the_nodes_are_those_written_by_hand("migrations/002_add_email.sql");
}

#[test]
fn a_dot_sql_file_is_claimed_by_sql() {
    assert!(Sql.claims(&path("db/schema.sql")));
    assert!(!Sql.claims(&path("db/data.sqlite")));
    assert_eq!(
        Languages::built_in()
            .of(&path("db/schema.sql"))
            .map(Language::name),
        Some("SQL")
    );
}

/// The SHA-256 of the fixture's files stored one after another, in the
/// order the README lists them, under the parser version that stores them so.
const STORED: (&str, &str) = (
    "sql/1",
    "sha256:4fe981d526585867ba0cdff8bc5a8706f649d611091a391b8a8feff020ae420a",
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
        (SQL_PARSER, hash.as_str()),
        STORED,
        "what SQL is read into, or how it is stored, changed: raise SQL_PARSER, so that an index \
         stored by the old reader is read again, and write the new pair here"
    );
}

#[test]
fn a_name_not_quoted_is_read_in_lower_case_and_a_quoted_one_as_written() {
    assert_eq!(
        short_names(
            "create table Public.Users (Id int);\ncreate table \"Public\".\"Users\" (\"Id\" int);\n"
        ),
        [
            "public/users#",
            "public/users#id.",
            "Public/Users#",
            "Public/Users#Id."
        ]
    );
    assert_eq!(
        short_names("CREATE TABLE `my table` (`a``b` int);\n"),
        ["`my table`#", "`my table`#`a``b`."]
    );
}

#[test]
fn two_tables_of_one_name_are_one_part_and_a_duplicate() {
    let read = read("CREATE TABLE a (x int);\nCREATE TABLE A (y int);\n");
    assert_eq!(names(&read), ["sql . . a#", "sql . . a#x."]);
    assert_eq!(read.duplicates(), [symbol("sql . . a#")]);
}

#[test]
fn statements_that_create_nothing_read_are_no_parts() {
    assert_eq!(
        short_names(
            "CREATE SCHEMA s;\nCREATE EXTENSION IF NOT EXISTS \"uuid-ossp\";\n\
             CREATE SEQUENCE s.n;\nCREATE POLICY p ON t FOR SELECT USING (true);\n\
             ALTER TABLE t ADD COLUMN c int;\nDROP TABLE t;\nINSERT INTO t VALUES (1);\n\
             GRANT SELECT ON t TO r;\nSELECT 1;\n"
        ),
        Vec::<String>::new()
    );
}

#[test]
fn a_semicolon_inside_a_routines_begin_and_end_ends_no_statement() {
    assert_eq!(
        short_names(
            "CREATE TRIGGER t AFTER INSERT ON a BEGIN\n  UPDATE b SET n = n + 1;\n  \
             SELECT CASE WHEN 1 THEN 2 END;\nEND;\nCREATE TABLE c (x int);\n"
        ),
        ["a#t.", "c#", "c#x."],
        "a SQLite trigger's statements, then a table"
    );
    assert_eq!(
        short_names(
            "CREATE PROCEDURE p() IS BEGIN\n  IF 1 THEN NULL; END IF;\n  \
             LOOP EXIT; END LOOP;\nEND;\nCREATE VIEW v AS SELECT 1;\n"
        ),
        ["p().", "v#"],
        "an `END IF` and an `END LOOP` close no `BEGIN`"
    );
    let routine = read(
        "CREATE PROCEDURE p() IS BEGIN\n  IF 1 THEN NULL; END IF;\n  LOOP EXIT; END LOOP;\nEND;\n",
    );
    let p = item(&routine, "p().");
    assert_eq!((p.span().first_line(), p.span().last_line()), (1, 4));
    assert_eq!(
        p.signature(),
        "CREATE PROCEDURE p()",
        "its body opens at `IS`"
    );
}

#[test]
fn a_go_line_or_a_delimiter_ends_a_batch_whatever_begin_was_left_open() {
    assert_eq!(
        short_names("CREATE PROCEDURE p AS BEGIN SELECT CASE 1\nGO\nCREATE TABLE t (x int)\nGO\n"),
        ["p().", "t#", "t#x."]
    );
    assert_eq!(
        short_names(
            "DELIMITER //\nCREATE PROCEDURE p() BEGIN SELECT 1; //\nDELIMITER ;\nCREATE TABLE t (x int);\n"
        ),
        ["p().", "t#", "t#x."]
    );
}

#[test]
fn a_word_a_routine_opens_with_counts_only_in_a_statement_creating_one() {
    assert_eq!(
        short_names(
            "UPDATE t SET procedure = 1 WHERE begin = 1;\nCREATE TABLE a (x int);\n\
             SELECT trigger, CASE WHEN 1 THEN 2 END FROM b;\nCREATE TABLE c (y int);\n"
        ),
        ["a#", "a#x.", "c#", "c#y."]
    );
}

#[test]
fn a_column_named_as_a_word_that_can_open_an_index_is_told_from_the_index_by_what_follows() {
    assert_eq!(
        short_names(
            "CREATE TABLE a (\n  fulltext tsvector NOT NULL,\n  key text,\n  index int,\n  \
             period varchar(10),\n  spatial geometry,\n  FULLTEXT KEY f (b),\n  KEY k (c),\n  \
             INDEX i (d),\n  KEY (e),\n  UNIQUE KEY u (f),\n  SPATIAL INDEX s (g),\n  \
             PERIOD FOR SYSTEM_TIME (s, e),\n  CHECK (x > 0),\n  LIKE b\n);\n"
        ),
        [
            "a#",
            "a#fulltext.",
            "a#key.",
            "a#index.",
            "a#period.",
            "a#spatial."
        ]
    );
}

#[test]
fn a_comment_between_a_name_and_what_follows_it_is_read_past() {
    assert_eq!(
        short_names("CREATE TABLE a /* the a */ (x int, -- the x\n y int);\n"),
        ["a#", "a#x.", "a#y."]
    );
}

#[test]
fn a_semicolon_in_a_string_a_quoted_name_a_comment_or_a_dollar_body_ends_no_statement() {
    assert_eq!(
        short_names(
            "CREATE TABLE a (x text DEFAULT ';', \"y;\" int, -- ;\n z int /* ; */);\n\
             CREATE FUNCTION f() RETURNS int AS $f$ SELECT 1; $f$ LANGUAGE sql;\n\
             CREATE TABLE b (s text DEFAULT 'it''s; \\'here;');\n"
        ),
        ["a#", "a#x.", "a#`y;`.", "a#z.", "f().", "b#", "b#s."]
    );
}

#[test]
fn what_is_read_before_an_unclosed_string_comment_or_body_is_kept() {
    for unclosed in ["'open", "/* open", "$x$ open", "\"open", "`open"] {
        assert_eq!(
            short_names(&format!("CREATE TABLE a (x int);\nSELECT {unclosed};\n")),
            ["a#", "a#x."],
            "{unclosed}"
        );
    }
}

#[test]
fn an_object_with_no_name_or_an_index_with_no_table_is_unnamed() {
    let read =
        read("CREATE INDEX ON t (x);\nCREATE INDEX i;\nCREATE TABLE;\nCREATE VIEW AS SELECT 1;\n");
    assert!(read.items().is_empty(), "{:?}", names(&read));
    assert_eq!(read.unnamed(), 4);
}

#[test]
fn an_index_or_a_trigger_is_named_under_its_table_and_held_by_the_file() {
    let read =
        read("CREATE INDEX i ON s.t (x);\nCREATE TRIGGER g BEFORE DELETE ON t EXECUTE f();\n");
    assert_eq!(names(&read), ["sql . . s/t#i.", "sql . . t#g."]);
    assert!(read.items().iter().all(|item| item.parent().is_none()));
}

#[test]
fn modifiers_and_options_before_the_kind_are_read_past() {
    assert_eq!(
        short_names(
            "CREATE OR REPLACE TEMPORARY TABLE a (x int);\n\
             CREATE UNLOGGED TABLE IF NOT EXISTS b (x int);\n\
             CREATE ALGORITHM=MERGE DEFINER=`u`@`h` SQL SECURITY INVOKER VIEW c AS SELECT 1;\n\
             CREATE UNIQUE INDEX CONCURRENTLY IF NOT EXISTS d ON a (x);\n\
             CREATE CONSTRAINT TRIGGER e AFTER INSERT ON a EXECUTE f();\n"
        ),
        ["a#", "a#x.", "b#", "b#x.", "c#", "a#d.", "a#e."]
    );
}

const ORIGINAL: &str = "\
CREATE TABLE shapes (
    id integer PRIMARY KEY,
    label text NOT NULL
);

CREATE VIEW labels AS SELECT label FROM shapes;

CREATE FUNCTION area(side integer) RETURNS integer AS $$
    SELECT side * side;
$$ LANGUAGE sql;
";

const REFORMATTED: &str = "\
-- A comment the original does not have.
create table shapes
(
  id   INTEGER primary key, -- nor this
  label TEXT not null
)
;
create view LABELS as
  select LABEL from SHAPES;
create function AREA( side INTEGER )
  returns INTEGER
  as $$
    SELECT side * side;
$$ language SQL;
";

#[test]
fn a_reformat_a_keywords_case_and_new_comments_change_no_hash() {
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
fn a_column_changed_changes_it_its_tables_body_and_the_surface_and_no_other_part() {
    let before = read(ORIGINAL);
    let after = read(&ORIGINAL.replace("label text NOT NULL", "label varchar(80) NOT NULL"));
    assert_ne!(
        item(&before, "shapes#label.").signature_hash(),
        item(&after, "shapes#label.").signature_hash()
    );
    assert_ne!(
        item(&before, "shapes#").body_hash(),
        item(&after, "shapes#").body_hash()
    );
    assert_eq!(
        item(&before, "shapes#").signature_hash(),
        item(&after, "shapes#").signature_hash()
    );
    for unchanged in ["shapes#id.", "labels#", "area()."] {
        assert_eq!(
            (
                item(&before, unchanged).signature_hash(),
                item(&before, unchanged).body_hash()
            ),
            (
                item(&after, unchanged).signature_hash(),
                item(&after, unchanged).body_hash()
            ),
            "{unchanged}"
        );
    }
    assert_ne!(before.surface(), after.surface());
}

#[test]
fn a_routines_parameters_and_result_are_its_signature_and_what_follows_its_body() {
    let before = read(ORIGINAL);
    let parameters = read(&ORIGINAL.replace("area(side integer)", "area(side bigint)"));
    let body = read(&ORIGINAL.replace("side * side;", "side * side * 1;"));
    assert_ne!(
        item(&before, "area().").signature_hash(),
        item(&parameters, "area().").signature_hash()
    );
    assert_eq!(
        item(&before, "area().").body_hash(),
        item(&parameters, "area().").body_hash()
    );
    assert_eq!(
        item(&before, "area().").signature_hash(),
        item(&body, "area().").signature_hash()
    );
    assert_ne!(
        item(&before, "area().").body_hash(),
        item(&body, "area().").body_hash()
    );
    assert_eq!(
        item(&before, "area().").signature(),
        "CREATE FUNCTION area(side integer) RETURNS integer"
    );
}

#[test]
fn a_renamed_table_hashes_as_it_did_and_changes_the_surface() {
    let before = read(ORIGINAL);
    let after = read(&ORIGINAL.replacen("TABLE shapes", "TABLE figures", 1));
    let (old, new) = (item(&before, "shapes#"), item(&after, "figures#"));
    assert_eq!(
        (old.signature_hash(), old.body_hash()),
        (new.signature_hash(), new.body_hash())
    );
    assert_ne!(before.surface(), after.surface());
}

#[test]
fn a_comment_directly_above_is_in_the_span_and_one_a_blank_line_above_is_not() {
    let read = read(
        "-- Shapes.\n-- All of them.\nCREATE TABLE a (x int);\n\n-- Apart.\n\nCREATE TABLE b (x int);\n",
    );
    assert_eq!(
        (
            item(&read, "a#").span().first_line(),
            item(&read, "a#").span().last_line()
        ),
        (1, 3)
    );
    assert_eq!(
        (
            item(&read, "b#").span().first_line(),
            item(&read, "b#").span().last_line()
        ),
        (7, 7)
    );
}

/// What the random sources are written from: the keywords statements are
/// split and read by, the brackets, quotes and separators, and characters
/// of every width.
const PIECES: &[&str] = &[
    "CREATE ",
    "create ",
    "OR REPLACE ",
    "TABLE ",
    "VIEW ",
    "MATERIALIZED ",
    "FUNCTION ",
    "PROCEDURE ",
    "TRIGGER ",
    "INDEX ",
    "TYPE ",
    "ON ",
    "AS ",
    "IS ",
    "BEGIN ",
    "CASE ",
    "END ",
    "IF ",
    "NOT ",
    "EXISTS ",
    "CONSTRAINT ",
    "PRIMARY KEY ",
    "EXECUTE ",
    "RETURN ",
    "DEFINER",
    "a",
    "B",
    "_",
    ".",
    "(",
    ")",
    "[",
    "]",
    ",",
    ";",
    "=",
    "@",
    "\"",
    "'",
    "`",
    "\\",
    "$",
    "$$",
    "$t$",
    "--",
    "/*",
    "*/",
    "\n",
    "\nGO\n",
    "\nDELIMITER //\n",
    "\nDELIMITER ;\n",
    "//",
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

/// Whole statements, so the random sources hold parts to check and not
/// only text no part is read out of.
const FRAGMENTS: &[&str] = &[
    "CREATE TABLE s.t (id int PRIMARY KEY, name text, CONSTRAINT c UNIQUE (name));\n",
    "CREATE VIEW v AS SELECT 1;\n",
    "CREATE INDEX i ON s.t (name);\n",
    "CREATE FUNCTION f(x int) RETURNS int AS $$ SELECT x; $$ LANGUAGE sql;\n",
    "CREATE TRIGGER g AFTER INSERT ON s.t BEGIN UPDATE u SET n = 1; END;\n",
    "CREATE TYPE e AS ENUM ('a', 'b');\n",
    "INSERT INTO t VALUES ('x;y');\n",
    "-- A comment.\n",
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
        let lines = source
            .get(..bytes.start)
            .map_or(0, |before| before.matches('\n').count());
        assert!(
            span.first_line() == lines + 1,
            "{origin}: {} starts on the line its bytes do",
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

/// A file with every kind of part, and no string a line break or a comment
/// could land in.
const SPACED: &str = "\
CREATE TABLE drawing.shapes (
    id bigserial PRIMARY KEY,
    label text NOT NULL DEFAULT 'none',
    sides integer CHECK (sides >= 0),
    CONSTRAINT shapes_label UNIQUE (label)
);
CREATE INDEX shapes_by_label ON drawing.shapes (label);
CREATE VIEW drawing.polygons AS SELECT id, sides FROM drawing.shapes WHERE sides > 2;
CREATE TYPE drawing.fill AS ENUM ('none', 'solid');
CREATE FUNCTION drawing.area(sides integer, side numeric) RETURNS numeric AS $$
SELECT sides * side;
$$ LANGUAGE sql;
CREATE TRIGGER shapes_touch AFTER INSERT ON drawing.shapes BEGIN
UPDATE counts SET n = n + 1;
END;
";

/// `source` spaced otherwise, at random: blank lines between lines, a
/// comment at a line's end, spaces after a comma or a bracket, and a line
/// broken after an opening bracket or a comma — none of which a reader may
/// read as a change.
fn respaced(source: &str, seed: u64) -> String {
    let mut random = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut out = String::new();
    let mut in_body = false;
    for line in source.lines() {
        if line.contains("$$") {
            in_body = !in_body || line.starts_with("$$");
        }
        let mut written = String::new();
        for character in line.chars() {
            written.push(character);
            if !in_body && matches!(character, ',' | '(') && random.below(3) == 0 {
                written.push_str(if random.below(2) == 0 {
                    "   "
                } else {
                    "\n\t\t"
                });
            }
        }
        out.push_str(&written);
        if !in_body && !line.trim().is_empty() && random.below(4) == 0 {
            out.push_str(if random.below(2) == 0 {
                "  -- a note"
            } else {
                "  /* a note */"
            });
        }
        out.push('\n');
        if !in_body && random.below(4) == 0 {
            out.push_str(if random.below(2) == 0 { "\n" } else { "\t\n" });
        }
        if line.starts_with("$$") {
            in_body = false;
        }
    }
    out
}

#[test]
fn hundreds_of_random_respacings_hash_as_the_source_did() {
    let original = read(SPACED);
    assert_eq!(original.items().len(), 9, "{:?}", names(&original));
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
    let file = "schema.sql";
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = Sql.place(&path(file), &Surroundings::new("sqlshapes"));
    let parts = Sql
        .read(&source, &place, Reading::Parts)
        .expect("a small source within the limit reads");
    assert_eq!(parts, read_fixture(file));
}

#[test]
fn sql_has_no_compiler_grade_indexer() {
    assert!(Sql.indexer().is_none());
}
