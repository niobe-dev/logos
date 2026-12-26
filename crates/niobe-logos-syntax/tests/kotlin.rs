// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Kotlin on the syntax tier: the `ktshapes` fixture against the tables its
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
    FileItems, Invocation, Item, Java, KOTLIN_PARSER, Kotlin, Language, Reading, Surroundings,
};

const FIXTURE: &str = "tests/fixtures/ktshapes";

fn path(file: &str) -> RepoPath {
    RepoPath::new(file).expect("the test names a path inside the repository")
}

fn read_fixture(file: &str) -> FileItems {
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = Kotlin.place(&path(file), &Surroundings::new("ktshapes"));
    Kotlin
        .read(&source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

/// `source` read as `Probe.kt`.
fn read(source: &str) -> FileItems {
    let place = Kotlin.place(&path("Probe.kt"), &Surroundings::new("probe"));
    Kotlin
        .read(source, &place, Reading::Whole)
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

/// The names read from `source`, each without the `maven . . probe/` every
/// one of them opens with.
fn short_names(source: &str) -> Vec<String> {
    names(&read(source))
        .into_iter()
        .map(|name| name.trim_start_matches("maven . . probe/").to_owned())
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
fn each_file_is_in_the_namespaces_its_package_header_names() {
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
fn an_interface_an_object_a_type_alias_and_functions_at_the_top_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("src/main/kotlin/com/example/shapes/Shape.kt");
}

#[test]
fn a_classs_constructors_members_and_nested_types_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("src/main/kotlin/com/example/shapes/Square.kt");
}

#[test]
fn a_file_of_the_root_package_names_its_functions_at_the_top() {
    the_nodes_are_those_written_by_hand("scripts/Plain.kt");
}

#[test]
fn each_line_range_maps_to_the_node_written_by_hand() {
    let file = "src/main/kotlin/com/example/shapes/Square.kt";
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
fn a_kotlin_file_is_placed_alike_wherever_it_lies_and_a_script_is_not_claimed() {
    let around = Surroundings::new("repo");
    for file in ["a/b/C.kt", "Top.kt"] {
        let place = Kotlin.place(&path(file), &around);
        assert_eq!((place.package(), place.module()), (".", &[][..]));
    }
    assert!(Kotlin.claims(&path("a/B.kt")));
    assert!(!Kotlin.claims(&path("build.gradle.kts")));
    assert!(!Kotlin.claims(&path("a/B.ktx")));
}

/// The SHA-256 of the fixture's files stored one after another, in the
/// order the README lists them, under the parser version that stores them so.
const STORED: (&str, &str) = (
    "kotlin/4",
    "sha256:c35b751a4cc68aa1db8d2a8b793db5b59701d088c57ad85f63348d6825cf0ff1",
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
        (KOTLIN_PARSER, hash.as_str()),
        STORED,
        "what a Kotlin file is read into, or how it is stored, changed: raise KOTLIN_PARSER, so \
         that an index stored by the old reader is read again, and write the new pair here"
    );
}

const ORIGINAL: &str = "\
package probe

import kotlin.math.max

class Point(var x: Int, var y: Int) {
    private val name = \"p\"

    fun moved(by: Int): Point {
        if (by > 0) {
            x += by
        }
        val z = x
        -2
        return this
    }

    fun area(side: Int): Int = side * side

    private fun bump(value: Int): Int {
        return value + 1
    }

    val limit: Int = 3

    internal fun near(other: Point) = max(x, other.x)

    interface Namer {
        fun name(): String
    }

    enum class Kind { SMALL, LARGE }
}
";

const REFORMATTED: &str = "\
// A comment the original does not have.
package probe
import kotlin.math.max
class Point(
    var x: Int,
    var y: Int,
)
{
    private val name = \"p\" // nor this
    fun moved(
        by: Int
    ): Point {
        if (by > 0) { x += by }


        val z = x
        -2
        return this
    }
    fun area(side: Int): Int =
        side*side

    private fun bump(
        value: Int,
    ): Int {
        return value +
            1
    }

    val limit: Int = 3

    internal fun near(other: Point) = max(x, other.x,)

    interface Namer { fun name(): String }

    enum class Kind { SMALL, LARGE, }
}
";

#[test]
fn a_reformat_inside_lines_and_brackets_and_new_comments_change_no_hash() {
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
fn two_statements_joined_into_one_expression_or_moved_out_of_a_block_change_the_body_hash() {
    let before = read(ORIGINAL);
    let joined = read(&ORIGINAL.replace("val z = x\n        -2", "val z = x - 2"));
    let moved = read(&ORIGINAL.replace(
        "            x += by\n        }\n",
        "        }\n        x += by\n",
    ));
    let separated = read(&ORIGINAL.replace("val z = x\n        -2", "val z = x; -2"));
    let moved_hash = item(&before, "Point#moved().").body_hash();
    assert_ne!(moved_hash, item(&joined, "Point#moved().").body_hash());
    assert_ne!(moved_hash, item(&moved, "Point#moved().").body_hash());
    assert_eq!(moved_hash, item(&separated, "Point#moved().").body_hash());
    assert_eq!(
        item(&before, "Point#area().").body_hash(),
        item(&moved, "Point#area().").body_hash()
    );
}

#[test]
fn a_renamed_function_hashes_as_it_did_and_a_parameter_added_changes_its_signature() {
    let before = read(ORIGINAL);
    let renamed = read(&ORIGINAL.replace("fun area(", "fun square("));
    let (old, new) = (
        item(&before, "Point#area()."),
        item(&renamed, "Point#square()."),
    );
    assert_eq!(old.signature_hash(), new.signature_hash());
    assert_eq!(old.body_hash(), new.body_hash());
    assert_ne!(before.surface(), renamed.surface());
    let wider = read(&ORIGINAL.replace("area(side: Int)", "area(side: Int, by: Int)"));
    assert_ne!(
        old.signature_hash(),
        item(&wider, "Point#area().").signature_hash()
    );
}

#[test]
fn a_signature_seen_outside_changes_the_surface_and_a_private_one_or_a_value_does_not() {
    let before = read(ORIGINAL);
    let function = read(&ORIGINAL.replace("area(side: Int)", "area(side: Long)"));
    let returned = read(&ORIGINAL.replace("fun moved(by: Int): Point", "fun moved(by: Int): Any"));
    let interface = read(&ORIGINAL.replace("fun name(): String", "fun name(): Any"));
    let constructor = read(&ORIGINAL.replace("var y: Int", "var y: Long"));
    let property = read(&ORIGINAL.replace("val limit: Int", "val bound: Int"));
    let entries = read(&ORIGINAL.replace("SMALL, LARGE", "SMALL, MEDIUM, LARGE"));
    let internal = read(&ORIGINAL.replace("near(other: Point)", "near(other: Any)"));
    let private = read(&ORIGINAL.replace("bump(value: Int)", "bump(value: Long)"));
    let hidden = read(&ORIGINAL.replace("private val name = \"p\"", "private val name = 1"));
    let value = read(&ORIGINAL.replace("limit: Int = 3", "limit: Int = 4"));
    let body = read(&ORIGINAL.replace("side * side", "side * 2"));
    for changed in [
        &function,
        &returned,
        &interface,
        &constructor,
        &property,
        &entries,
        &internal,
    ] {
        assert_ne!(before.surface(), changed.surface());
    }
    for unchanged in [&private, &hidden, &value, &body] {
        assert_eq!(before.surface(), unchanged.surface());
    }
}

#[test]
fn functions_of_one_name_are_numbered_in_the_order_written_an_extension_among_them() {
    assert_eq!(
        short_names(
            "package probe\n\nfun f() = 1\nfun String.f() = 2\nfun List<Int>?.f() = 3\n\
             fun f(x: Int) = x\nfun g() = 0\n\nclass A {\n    fun f() {}\n    fun Int.f() {}\n    \
             fun f(a: Int) {}\n}\n"
        ),
        [
            "f().",
            "String#f().",
            "List#f().",
            "f(+3).",
            "g().",
            "A#",
            "A#f().",
            "A#f(+1).",
            "A#f(+2).",
        ]
    );
}

#[test]
fn secondary_constructors_follow_a_primary_one_written_or_open_the_count() {
    assert_eq!(
        short_names(
            "package probe\n\nclass A(val a: Int) {\n    constructor(s: String) : this(1)\n    \
             constructor() : this(2)\n}\n\nclass B {\n    constructor(a: Int)\n    \
             constructor(s: String)\n}\n\nclass C private constructor(val c: Int)\n"
        ),
        [
            "A#",
            "A#`<init>`(+1).",
            "A#`<init>`(+2).",
            "B#",
            "B#`<init>`().",
            "B#`<init>`(+1).",
            "C#",
        ]
    );
}

#[test]
fn objects_companions_and_nested_types_are_types_under_what_holds_them() {
    assert_eq!(
        short_names(
            "package probe\n\nobject O {\n    fun g() {}\n}\n\nclass A {\n    companion object {\n        \
             fun make() = A()\n    }\n    class N { fun n() {} }\n    inner class I\n    \
             sealed interface S { fun s() }\n    annotation class Note\n}\n\nclass B {\n    \
             companion object Named { fun b() {} }\n}\n\ntypealias Ints = List<Int>\n"
        ),
        [
            "O#",
            "O#g().",
            "A#",
            "A#Companion#",
            "A#Companion#make().",
            "A#N#",
            "A#N#n().",
            "A#I#",
            "A#S#",
            "A#S#s().",
            "A#Note#",
            "B#",
            "B#Named#",
            "B#Named#b().",
            "Ints#",
        ]
    );
}

#[test]
fn a_declaration_in_a_function_a_lambda_an_object_expression_or_an_entry_is_no_part() {
    assert_eq!(
        short_names(
            "package probe\n\nclass A {\n    val r = Runnable { class InLambda }\n    \
             val o = object : Runnable { override fun run() {} }\n    init { class InInit }\n    \
             fun m() {\n        fun local() = 1\n        class Local { fun k() {} }\n    }\n}\n\n\
             enum class E {\n    X { override fun f() = 2 },\n    Y;\n    open fun f() = 1\n}\n"
        ),
        ["A#", "A#m().", "E#", "E#f()."]
    );
}

#[test]
fn a_comment_directly_above_is_in_the_span_and_an_annotation_in_the_signature() {
    let close = read("package probe\n\n/** Squares. */\nclass A {\n    val f = 1\n}\n");
    let apart = read("package probe\n\n/** Squares. */\n\nclass A {\n    val f = 1\n}\n");
    assert_eq!(item(&close, "A#").span().first_line(), 3);
    assert_eq!(item(&apart, "A#").span().first_line(), 5);
    let annotated = read(
        "package probe\n\nclass A {\n    // Why.\n    @Suppress(\"x\")\n    override fun toString(): String {\n        return \"\"\n    }\n}\n",
    );
    let function = item(&annotated, "A#toString().");
    assert_eq!(function.span().first_line(), 4);
    assert_eq!(
        function.signature(),
        "@Suppress(\"x\")\n    override fun toString(): String"
    );
    let constructed = read(
        "package probe\n\nclass B(val b: Int) {\n    constructor(s: String) : this(1) {\n        println(s)\n    }\n}\n",
    );
    assert_eq!(
        item(&constructed, "B#`<init>`(+1).").signature(),
        "constructor(s: String) : this(1)"
    );
}

#[test]
fn two_extensions_of_one_type_and_name_at_the_top_are_a_part_once_and_a_duplicate() {
    let read = read("package probe\n\nfun String.x() = 1\nfun String.x(a: Int) = a\n");
    assert_eq!(names(&read), ["maven . . probe/String#x()."]);
    assert_eq!(read.duplicates().len(), 1);
}

#[test]
fn a_name_in_backticks_is_named_without_them() {
    assert_eq!(
        short_names("package probe\n\nclass `My Box` {\n    fun `is it`() = true\n}\n"),
        ["`My Box`#", "`My Box`#`is it`()."]
    );
}

#[test]
fn a_file_that_does_not_parse_still_names_what_it_can() {
    let read = read(
        "package probe\n\nclass Whole {\n    fun a() = 1\n}\n\nclass Broken {\n    fun b( {\n",
    );
    assert!(
        names(&read).iter().any(|name| name.ends_with("Whole#a().")),
        "{:?}",
        names(&read)
    );
}

/// What the random sources are written from: Kotlin's keywords and the
/// brackets, quotes and separators it reads declarations by, and characters
/// of every width.
const PIECES: &[&str] = &[
    "class ",
    "interface ",
    "object ",
    "companion ",
    "enum ",
    "data ",
    "typealias ",
    "constructor",
    "init ",
    "package ",
    "import ",
    "private ",
    "internal ",
    "fun ",
    "val ",
    "var ",
    "get() ",
    "return ",
    "if ",
    "else ",
    "when ",
    "->",
    "a",
    "B",
    "_",
    "`",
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
    "?.",
    "=",
    "@",
    "*",
    "?",
    ";",
    "\"",
    "\"\"\"",
    "${",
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
];

/// Whole declarations, so the random sources hold parts to check and not
/// only text no part parses out of.
const FRAGMENTS: &[&str] = &[
    "package probe\n",
    "class A { fun f() {} }\n",
    "data class B<T>(val t: T) : A(), C {\n    constructor() : this(null)\n    fun g(x: Int) = x\n}\n",
    "interface C {\n    fun h(): Int\n    fun i() {}\n}\n",
    "enum class D { X, Y { override fun j() = 1 }; open fun j() = 0 }\n",
    "object E { fun k() {} }\n",
    "class F { companion object { fun l() {} } }\n",
    "fun String.m() = length\n",
    "fun n() { fun o() {}; class P }\n",
    "typealias Q = Map<String, Int>\n",
    "/** A comment. */\n",
    "@Deprecated(\"x\")\n",
    "val r = listOf(1, 2,)\n",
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

import kotlin.math.max
import kotlin.math.min

class Square(private val side: Double, val name: String) : Shape {
    constructor(side: Int) : this(side.toDouble(), \"n\")

    val table = listOf(1, 2, 3)

    override fun area(scale: Int): Double {
        var total = side
        if (scale > 1) {
            for (i in 0 until scale) {
                total += i
            }
        } else if (side > 0) {
            return side
        }
        when (scale) {
            1, 2 -> { return side }
            else -> { }
        }
        return total * scale
    }

    fun <T, U> map(xs: List<T>, f: Map<T, U>): List<U> {
        class Step(val at: Int)
        val each = { x: Int -> max(x, min(x, 1)) }
        return emptyList()
    }

    enum class Kind(val weight: Int) {
        SMALL(1),
        LARGE(2);
        fun heavier() = weight + 1
    }

    companion object {
        fun unit() = Square(1, \"u\")
    }
}
";

/// `source` spaced otherwise, at random: blank lines between lines, a
/// comment at a line's end, spaces after a comma, and a line broken after
/// an opening bracket or a comma — none of which a Kotlin reader may read
/// as a change.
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
    let file = "src/main/kotlin/com/example/shapes/Square.kt";
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = Kotlin.place(&path(file), &Surroundings::new("ktshapes"));
    let parts = Kotlin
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
fn kotlin_is_indexed_by_scip_java_in_a_run_of_its_own_after_javac_builds_the_java() {
    let kotlin = Kotlin
        .indexer()
        .expect("Kotlin has a compiler-grade indexer");
    let java = Java.indexer().expect("Java has a compiler-grade indexer");
    assert_eq!(kotlin.program, java.program);
    assert_ne!(kotlin.name, java.name, "each run is kept apart");
    assert!(java.before.is_none());
    let javac = kotlin.before.expect("javac builds the Java first");
    assert_eq!(javac.program, "javac");
    assert!((javac.claims)(&path("src/A.java")));
    assert!(!(javac.claims)(&path("src/A.kt")));

    let around = Surroundings::new("probe");
    let sources = [path("src/Shape.kt"), path("odd/quote\"d.kt")];
    let invocation = Invocation {
        root: Path::new("/repo"),
        written: Path::new("/work/index.scip"),
        work: Path::new("/work"),
        around: &around,
        sources: &sources,
    };
    let files = (kotlin.files)(&invocation);
    let [(name, text)] = files.as_slice() else {
        panic!("one configuration: {files:?}");
    };
    assert_eq!(*name, "scip-java-kotlin.json");
    assert_eq!(
        text,
        "{\"sourceFiles\":[\"src/Shape.kt\",\"odd/quote\\\"d.kt\"],\"classpath\":[\"/work/java-classes\"]}\n",
        "the Kotlin alone, with the classes javac built"
    );

    let compiling = [
        path("src/A.java"),
        path("odd/sp ace \"q\" back\\slash.java"),
    ];
    let listed = (javac.files)(&invocation, &compiling);
    assert_eq!(
        listed,
        vec![(
            "java-sources",
            "\"src/A.java\"\n\"odd/sp ace \\\"q\\\" back\\\\slash.java\"\n".to_owned()
        )]
    );
    let arguments: Vec<String> = (javac.arguments)(&invocation, &compiling)
        .into_iter()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    for (flag, value) in [
        ("-d", "/work/java-classes"),
        ("-classpath", "/work/java-classes"),
        ("-sourcepath", "/work/java-classes"),
        ("-Xstdout", "/work/java-said"),
    ] {
        let at = arguments
            .iter()
            .position(|one| one == flag)
            .unwrap_or_else(|| panic!("{flag} is handed: {arguments:?}"));
        assert_eq!(arguments.get(at + 1).map(String::as_str), Some(value));
    }
    for flag in ["-proc:none", "-implicit:none"] {
        assert!(
            arguments.iter().any(|one| one == flag),
            "{flag}: nothing run"
        );
    }
    assert_eq!(
        arguments.last().map(String::as_str),
        Some("@/work/java-sources")
    );
}

#[test]
fn a_file_javac_refuses_is_one_an_error_line_names_by_its_path_as_handed() {
    let javac = Kotlin
        .indexer()
        .and_then(|indexer| indexer.before)
        .expect("javac builds the Java first");
    let compiling = [
        path("src/App.java"),
        path("src/Units.java"),
        path("src/a: error: b.java"),
        path("lib/Other.java"),
    ];
    let said = "src/App.java:6: error: package com.example.shapes does not exist\n\
                import com.example.shapes.Shape;\n\
                \x20                        ^\n\
                src/a: error: b.java:2: error: cannot find symbol\n\
                App.java:9: error: written without its folders\n\
                src/Units.java:3: warning: [deprecation] not an error\n\
                lib/Other.java:x: error: no line number\n\
                2 errors\n";
    assert_eq!(
        (javac.refused)(said, &compiling),
        vec![path("src/App.java"), path("src/a: error: b.java")]
    );
}

#[test]
fn a_name_javac_guessed_for_a_kotlin_declaration_it_could_not_see_is_a_guess() {
    let defined: Vec<Symbol> = ["maven . . a/Square#", "maven . . a/largest()."]
        .iter()
        .map(|written| symbol(written))
        .collect();
    let is_defined = |one: &Symbol| defined.contains(one);
    let guessed = |written: &str| Kotlin.guessed(&symbol(written), &is_defined);
    assert!(!guessed("maven . . a/Square#"), "defined");
    assert!(
        !guessed("maven . . a/Square#getSide()."),
        "a member of a defined type"
    );
    assert!(guessed("maven . . a/ShapeKt#largest#"), "javac's guess");
    assert!(!guessed("maven jdk . java/util/List#"), "the JDK's");
}
