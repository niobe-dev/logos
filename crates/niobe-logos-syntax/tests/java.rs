// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Java on the syntax tier: the `javashapes` fixture against the tables its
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
    FileItems, Go, Invocation, Item, JAVA_PARSER, Java, Language, Reading, Rule, Surroundings,
};

const FIXTURE: &str = "tests/fixtures/javashapes";

fn path(file: &str) -> RepoPath {
    RepoPath::new(file).expect("the test names a path inside the repository")
}

fn read_fixture(file: &str) -> FileItems {
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = Java.place(&path(file), &Surroundings::new("javashapes"));
    Java.read(&source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

/// `source` read as `Probe.java`.
fn read(source: &str) -> FileItems {
    let place = Java.place(&path("Probe.java"), &Surroundings::new("probe"));
    Java.read(source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

fn symbol(cell: &str) -> Symbol {
    Symbol::parse(cell).unwrap_or_else(|error| panic!("`{cell}` is a symbol: {error}"))
}

fn item<'a>(items: &'a FileItems, descriptors: &str) -> &'a Item {
    let wanted = symbol(&format!("maven . . probe/{descriptors}"));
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
fn each_file_is_in_the_namespaces_its_package_declaration_names() {
    for row in readme::table(FIXTURE, "Files") {
        let read = read_fixture(&row[0]);
        let namespaces: Vec<String> = match row[1].as_str() {
            "none" => Vec::new(),
            declared => declared.split('.').map(str::to_owned).collect(),
        };
        assert_eq!(read.package(), ".", "{}", row[0]);
        assert_eq!(read.module(), namespaces, "{}", row[0]);
    }
}

#[test]
fn an_interfaces_methods_are_methods_under_it() {
    the_nodes_are_those_written_by_hand("src/main/java/com/example/shapes/Shape.java");
}

#[test]
fn a_files_types_methods_constructors_and_local_classes_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("src/main/java/com/example/shapes/Square.java");
}

#[test]
fn a_test_and_a_file_of_the_unnamed_package_name_their_parts() {
    the_nodes_are_those_written_by_hand("src/test/java/com/example/shapes/SquareTest.java");
    the_nodes_are_those_written_by_hand("scripts/Plain.java");
}

#[test]
fn each_line_range_maps_to_the_node_written_by_hand() {
    let file = "src/main/java/com/example/shapes/Square.java";
    let read = read_fixture(file);
    for row in readme::table(FIXTURE, &format!("Lines of `{file}`")) {
        let (first, last) = readme::lines(&row[0]);
        let found = read
            .narrowest(first, last)
            .map(|item| item.symbol().to_string());
        let expected = (row[1] != "file").then(|| row[1].clone());
        assert_eq!(found, expected, "{file} lines {first}-{last}: {}", row[2]);
    }
    assert_eq!((read.unnamed(), read.duplicates().len()), (0, 0));
}

#[test]
fn a_java_file_is_placed_alike_wherever_it_lies() {
    let around = Surroundings::new("repo");
    for file in ["a/b/C.java", "Top.java"] {
        let place = Java.place(&path(file), &around);
        assert_eq!((place.package(), place.module()), (".", &[][..]));
    }
    assert!(Java.claims(&path("a/B.java")));
    assert!(!Java.claims(&path("a/B.javax")));
}

/// The SHA-256 of the fixture's files stored one after another, in the
/// order the README lists them, under the parser version that stores them so.
const STORED: (&str, &str) = (
    "java/4",
    "sha256:797339d1a6032c09f15d34cce5237b0be7b544c979310445afe65e01acaf4ed4",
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
        (JAVA_PARSER, hash.as_str()),
        STORED,
        "what a Java file is read into, or how it is stored, changed: raise JAVA_PARSER, so that \
         an index stored by the old reader is read again, and write the new pair here"
    );
}

const ORIGINAL: &str = "\
package probe;

import java.util.List;

public class Point {
    public int x, y;
    private String name = \"p\";

    public Point moved(int by) {
        if (by > 0) {
            x += by;
        }
        return this;
    }

    public static int area(int side) {
        return side * side;
    }

    private int bump(int value) {
        return value + 1;
    }

    public static final int LIMIT = 3;

    static int[] table = {1, 2};

    public interface Namer {
        String name();
    }

    public enum Kind { SMALL, LARGE }
}
";

const REFORMATTED: &str = "\
// A comment the original does not have.
package probe;
import java.util.List;
public class Point
{
    public int x, y; // nor this
    private String name = \"p\";
    public Point moved(
        int by
    ) {
        if (by > 0) { x += by; }


        return this;
    }
    public static int area(int side) { return side*side; }

    private int bump(
        int value
    ) {
        return value +
            1;
    }

    public static final int LIMIT = 3;

    static int[] table = {
        1, 2,
    };

    public interface Namer { String name(); }

    public enum Kind { SMALL, LARGE, }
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
    let after = read(&ORIGINAL.replace(
        "            x += by;\n        }\n",
        "        }\n        x += by;\n",
    ));
    assert_ne!(
        item(&before, "Point#moved().").body_hash(),
        item(&after, "Point#moved().").body_hash()
    );
    assert_eq!(
        item(&before, "Point#area().").body_hash(),
        item(&after, "Point#area().").body_hash()
    );
}

#[test]
fn a_renamed_method_hashes_as_it_did_and_a_parameter_added_changes_its_signature() {
    let before = read(ORIGINAL);
    let renamed = read(&ORIGINAL.replace("int area(", "int square("));
    let (old, new) = (
        item(&before, "Point#area()."),
        item(&renamed, "Point#square()."),
    );
    assert_eq!(old.signature_hash(), new.signature_hash());
    assert_eq!(old.body_hash(), new.body_hash());
    assert_ne!(before.surface(), renamed.surface());
    let wider = read(&ORIGINAL.replace("area(int side)", "area(int side, int by)"));
    assert_ne!(
        old.signature_hash(),
        item(&wider, "Point#area().").signature_hash()
    );
}

#[test]
fn a_public_signature_changed_changes_the_surface_and_a_private_one_does_not() {
    let before = read(ORIGINAL);
    let method = read(&ORIGINAL.replace("area(int side)", "area(long side)"));
    let returned = read(&ORIGINAL.replace("public Point moved", "public Object moved"));
    let interface = read(&ORIGINAL.replace("String name();", "Object name();"));
    let field = read(&ORIGINAL.replace("public int x, y;", "public long x, y;"));
    let constant = read(&ORIGINAL.replace("LIMIT = 3", "BOUND = 3"));
    let constants = read(&ORIGINAL.replace("SMALL, LARGE", "SMALL, MEDIUM, LARGE"));
    let private = read(&ORIGINAL.replace("bump(int value)", "bump(long value)"));
    let hidden = read(&ORIGINAL.replace("private String name", "private Object name"));
    let value = read(&ORIGINAL.replace("LIMIT = 3", "LIMIT = 4"));
    let body = read(&ORIGINAL.replace("side * side", "side * 2"));
    let package = read(&ORIGINAL.replace("static int[] table", "static long[] table"));
    for changed in [
        &method, &returned, &interface, &field, &constant, &constants,
    ] {
        assert_ne!(before.surface(), changed.surface());
    }
    for unchanged in [&private, &hidden, &value, &body, &package] {
        assert_eq!(before.surface(), unchanged.surface());
    }
}

#[test]
fn overloads_are_numbered_in_the_order_written_and_constructors_among_themselves() {
    let read = read(
        "package probe;\n\nclass A {\n    A() {}\n    void f() {}\n    int g() { return 0; }\n    \
         void f(int a) {}\n    A(int a) {}\n    <T> void f(T t, String... rest) {}\n}\n",
    );
    assert_eq!(
        names(&read),
        [
            "maven . . probe/A#",
            "maven . . probe/A#`<init>`().",
            "maven . . probe/A#f().",
            "maven . . probe/A#g().",
            "maven . . probe/A#f(+1).",
            "maven . . probe/A#`<init>`(+1).",
            "maven . . probe/A#f(+2).",
        ]
    );
}

#[test]
fn a_class_in_an_anonymous_class_an_initializer_or_a_field_is_no_part() {
    let read = read(
        "package probe;\n\nclass A {\n    static { class InInit {} }\n    { class InBlock {} }\n    \
         Runnable r = () -> { class InField {} };\n    void m() {\n        \
         Object o = new Object() { class InAnon {} };\n        class Kept { void k() {} }\n    }\n}\n",
    );
    assert_eq!(
        names(&read),
        [
            "maven . . probe/A#",
            "maven . . probe/A#m().",
            "maven . . probe/A#m().Kept#",
            "maven . . probe/A#m().Kept#k().",
        ]
    );
}

#[test]
fn an_enums_methods_follow_its_constants_and_a_constants_body_holds_no_part() {
    let read = read(
        "package probe;\n\nenum E {\n    A { void f() {} },\n    B;\n    E() {}\n    void f() {}\n    \
         static E pick(int i) { return A; }\n}\n",
    );
    assert_eq!(
        names(&read),
        [
            "maven . . probe/E#",
            "maven . . probe/E#`<init>`().",
            "maven . . probe/E#f().",
            "maven . . probe/E#pick().",
        ]
    );
}

#[test]
fn a_comment_directly_above_is_in_the_span_and_one_a_blank_line_away_is_not() {
    let close = read("package probe;\n\n/** Squares. */\nclass A {\n    int f;\n}\n");
    let apart = read("package probe;\n\n/** Squares. */\n\nclass A {\n    int f;\n}\n");
    assert_eq!(item(&close, "A#").span().first_line(), 3);
    assert_eq!(item(&apart, "A#").span().first_line(), 5);
    let annotated = read(
        "package probe;\n\nclass A {\n    // Why.\n    @Override\n    public String toString() { return \"\"; }\n}\n",
    );
    let method = item(&annotated, "A#toString().");
    assert_eq!(method.span().first_line(), 4);
    assert_eq!(
        method.signature(),
        "@Override\n    public String toString()"
    );
}

#[test]
fn two_local_classes_of_one_name_are_a_part_once_and_counted_as_a_duplicate() {
    let read = read(
        "package probe;\n\nclass A {\n    void m() {\n        { class D {} }\n        { class D {} }\n    }\n}\n",
    );
    assert_eq!(read.items().len(), 3, "{:?}", names(&read));
    assert_eq!(read.duplicates().len(), 1);
}

#[test]
fn a_file_that_does_not_parse_still_names_what_it_can() {
    let read = read(
        "package probe;\n\nclass Whole {\n    int a() { return 1; }\n}\n\nclass Broken {\n    void b( {\n",
    );
    assert!(
        names(&read).iter().any(|name| name.ends_with("Whole#a().")),
        "{:?}",
        names(&read)
    );
}

/// What the random sources are written from: Java's keywords and the
/// brackets, quotes and separators it reads declarations by, and characters
/// of every width.
const PIECES: &[&str] = &[
    "class ",
    "interface ",
    "enum ",
    "record ",
    "@interface ",
    "package ",
    "import ",
    "public ",
    "private ",
    "static ",
    "void ",
    "int ",
    "new ",
    "return ",
    "if ",
    "else ",
    "for ",
    "switch ",
    "case ",
    "default",
    "->",
    "a",
    "B",
    "_",
    "$",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    "<",
    ">",
    ":",
    ",",
    ".",
    "=",
    "@",
    "*",
    "&",
    "|",
    "?",
    ";",
    "\"",
    "\"\"\"",
    "'",
    "//",
    "/*",
    "*/",
    "/**",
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
    "1.5f",
    "0x1F",
    "...",
];

/// Whole declarations, so the random sources hold parts to check and not
/// only text no part parses out of.
const FRAGMENTS: &[&str] = &[
    "package probe;\n",
    "class A { void f() {} }\n",
    "public class B<T> extends A implements C {\n    B() {}\n    int g(int x) { return x; }\n}\n",
    "interface C {\n    int h();\n    default void i() {}\n}\n",
    "enum D { X, Y { void j() {} }; void j() {} }\n",
    "record E(int a) { E { } }\n",
    "@interface F { String value() default \"\"; }\n",
    "void k() { class L { } Runnable r = () -> { class M {} }; }\n",
    "Object o = new Object() { class N {} };\n",
    "/** A comment. */\n",
    "@Deprecated\n",
    "static { }\n",
    "int[] p = {1, 2,};\n",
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
package probe;

import java.util.List;
import java.util.Map;

public class Square implements Shape {
    private final double side;
    static final int[] TABLE = {1, 2, 3};

    public Square(double side) {
        this.side = side;
    }

    @Override
    public double area(int scale) {
        if (scale > 1) {
            for (int i = 0; i < scale; i++) {
                side += i;
            }
        } else if (side > 0) {
            return side;
        }
        switch (scale) {
            case 1, 2 -> { return side; }
            default -> { }
        }
        return side * scale;
    }

    static <T, U> List<U> map(List<T> xs, Map<T, U> f) {
        class Step {
            int at;
        }
        Runnable each = () -> { };
        return null;
    }

    enum Kind {
        SMALL,
        LARGE;
        int weight() { return 1; }
    }

    record Pair(int a, int b) { }
}
";

/// `source` spaced otherwise, at random: blank lines between lines, a
/// comment at a line's end, spaces after a comma, and a line broken after
/// an opening bracket or a comma — none of which a Java reader may read as
/// a change.
fn respaced(source: &str, seed: u64) -> String {
    let mut random = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut out = String::new();
    for line in source.lines() {
        let mut written = String::new();
        for character in line.chars() {
            written.push(character);
            if matches!(character, ',' | '(' | '{') && random.below(3) == 0 {
                written.push_str(if random.below(2) == 0 {
                    "   "
                } else {
                    "\n\t\t"
                });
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
    assert_eq!(original.items().len(), 8, "{:?}", names(&original));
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
    let file = "src/main/java/com/example/shapes/Square.java";
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = Java.place(&path(file), &Surroundings::new("javashapes"));
    let parts = Java
        .read(&source, &place, Reading::Parts)
        .expect("a small source within the limit reads");
    let whole = read_fixture(file);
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

#[test]
fn a_name_scip_java_defines_nowhere_is_a_guess_but_a_member_a_defined_type_has_unwritten() {
    let defined: Vec<Symbol> = [
        "maven . . a/Unit#",
        "maven . . a/Unit#CM.",
        "maven . . a/T#",
    ]
    .iter()
    .map(|written| symbol(written))
    .collect();
    let is_defined = |one: &Symbol| defined.contains(one);
    let guessed = |written: &str| Java.guessed(&symbol(written), &is_defined);
    assert!(!guessed("maven . . a/Unit#"), "defined");
    assert!(!guessed("maven . . a/Unit#CM."), "defined");
    assert!(!guessed("maven . . a/Unit#values()."), "an enum's own");
    assert!(
        !guessed("maven . . a/Unit#`<init>`(+1)."),
        "a member of a defined type"
    );
    assert!(!guessed("maven jdk . java/util/List#"), "the JDK's");
    assert!(guessed("maven . . org/junit/Test#"), "a type of a library");
    assert!(guessed("maven . . a/T#assertEquals#"), "a static import");
    assert!(
        guessed("maven . . org/junit/Assert#assertEquals()."),
        "a library's method"
    );
    assert!(guessed("maven . . Array#length."), "an array's length");
    assert!(
        !Go.guessed(&symbol("gomod x . `x`/Nowhere#"), &is_defined),
        "no other language guesses"
    );
}

#[test]
fn a_guess_at_a_kotlin_function_stands_for_the_function_known_under_its_class_companion_or_file() {
    let known: Vec<Symbol> = [
        "maven . . k/Box#open().",
        "maven . . k/Box#`<init>`().",
        "maven . . k/Box#Companion#make().",
        "maven . . k/Box#Factory#build().",
        "maven . . k/top().",
        "maven . . solo().",
    ]
    .iter()
    .map(|written| symbol(written))
    .collect();
    let is_known = |one: &Symbol| known.contains(one);
    let meant = |written: &str| {
        Java.meant(&symbol(written), &is_known)
            .map(|(meant, rule)| {
                assert_eq!(rule, Rule::JvmName);
                meant.to_string()
            })
    };
    assert_eq!(
        meant("maven . . k/Box#open#").as_deref(),
        Some("maven . . k/Box#open().")
    );
    assert_eq!(
        meant("maven . . k/Box#`<init>`#").as_deref(),
        Some("maven . . k/Box#`<init>`()."),
        "a constructor"
    );
    assert_eq!(
        meant("maven . . k/Box#make#").as_deref(),
        Some("maven . . k/Box#Companion#make()."),
        "a companion's, called as the class's"
    );
    assert_eq!(
        meant("maven . . k/Box#Factory#build#").as_deref(),
        Some("maven . . k/Box#Factory#build()."),
        "a named companion's, called through it"
    );
    assert_eq!(
        meant("maven . . k/BoxKt#top#").as_deref(),
        Some("maven . . k/top()."),
        "a top-level function, under its file's class"
    );
    assert_eq!(
        meant("maven . . Kt#solo#"),
        None,
        "`Kt` alone names no file"
    );
    assert_eq!(
        meant("maven . . k/Box#shut#"),
        None,
        "nothing known by that name"
    );
    assert_eq!(
        meant("maven . . k/BoxKt#"),
        None,
        "the file's class is no function"
    );
    assert_eq!(
        meant("maven . . k/Box#open()."),
        None,
        "not written as a type"
    );
    assert_eq!(
        Go.meant(&symbol("maven . . k/Box#open#"), &is_known),
        None,
        "no other language reads a guess"
    );
}

#[test]
fn scip_java_is_handed_the_java_files_indexed_as_its_sources_written_as_json() {
    let indexer = Java.indexer().expect("Java has a compiler-grade indexer");
    let around = Surroundings::new("probe");
    let sources = [
        path("src/A.java"),
        path("odd/quote\"d.java"),
        path("odd/back\\slash.java"),
        path("odd/ünï.java"),
    ];
    let invocation = Invocation {
        root: Path::new("/repo"),
        written: Path::new("/work/index.scip"),
        work: Path::new("/work"),
        around: &around,
        sources: &sources,
    };

    let files = (indexer.files)(&invocation);

    let [(name, text)] = files.as_slice() else {
        panic!("one configuration: {files:?}");
    };
    assert_eq!(*name, "scip-java.json");
    assert_eq!(
        text,
        "{\"sourceFiles\":[\"src/A.java\",\"odd/quote\\\"d.java\",\"odd/back\\\\slash.java\",\"odd/ünï.java\"]}\n"
    );
    let arguments: Vec<String> = indexer
        .arguments_for(&invocation)
        .into_iter()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        arguments.get(3).map(String::as_str),
        Some("/work/scip-java.json")
    );
}
