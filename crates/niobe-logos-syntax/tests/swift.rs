// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Swift on the syntax tier: the `swiftshapes` fixture against the tables
//! its README holds, written by hand; what a part's hashes take in, on small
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
use niobe_logos_syntax::{
    FileItems, Item, Language, Languages, Reading, SWIFT_PARSER, Surroundings, Swift,
};

const FIXTURE: &str = "tests/fixtures/swiftshapes";

fn path(file: &str) -> RepoPath {
    RepoPath::new(file).expect("the test names a path inside the repository")
}

fn read_fixture(file: &str) -> FileItems {
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = Swift.place(&path(file), &Surroundings::new("swiftshapes"));
    Swift
        .read(&source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

/// `source` read as `Sources/Probe/Probe.swift`, in the target `Probe`.
fn read(source: &str) -> FileItems {
    let place = Swift.place(
        &path("Sources/Probe/Probe.swift"),
        &Surroundings::new("probe"),
    );
    Swift
        .read(source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

fn symbol(cell: &str) -> Symbol {
    Symbol::parse(cell).unwrap_or_else(|error| panic!("`{cell}` is a symbol: {error}"))
}

fn item<'a>(items: &'a FileItems, descriptors: &str) -> &'a Item {
    let wanted = symbol(&format!("swift . . Probe/{descriptors}"));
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

/// The names read from `source`, each without the `swift . . Probe/` every
/// one of them opens with.
fn short_names(source: &str) -> Vec<String> {
    names(&read(source))
        .into_iter()
        .map(|name| name.trim_start_matches("swift . . Probe/").to_owned())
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
fn each_file_is_in_the_target_its_folder_under_sources_or_tests_names() {
    for row in readme::table(FIXTURE, "Files") {
        let read = read_fixture(&row[0]);
        let namespaces: Vec<String> = match row[1].as_str() {
            "none" => Vec::new(),
            target => vec![target.to_owned()],
        };
        assert_eq!(read.package(), ".", "{}", row[0]);
        assert_eq!(read.module(), namespaces, "{}", row[0]);
    }
}

#[test]
fn a_protocol_a_type_alias_an_enum_functions_and_an_extension_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("Sources/Shapes/Shape.swift");
}

#[test]
fn a_classs_initializers_subscript_members_and_nested_types_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("Sources/Shapes/Square.swift");
}

#[test]
fn a_test_target_and_a_file_of_no_target_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("Tests/ShapesTests/SquareTests.swift");
    the_nodes_are_those_written_by_hand("Scripts/plain.swift");
}

#[test]
fn each_line_range_maps_to_the_node_written_by_hand() {
    let file = "Sources/Shapes/Square.swift";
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
fn a_target_is_the_folder_under_sources_or_tests_and_nothing_else_claims_a_swift_file() {
    let around = Surroundings::new("repo");
    for (file, module) in [
        ("Sources/App/main.swift", &["App"][..]),
        ("Sources/App/Views/Row.swift", &["App"][..]),
        ("Packages/Kit/Tests/KitTests/A.swift", &["KitTests"][..]),
        ("Sources/loose.swift", &[][..]),
        ("App/AppDelegate.swift", &[][..]),
        ("Top.swift", &[][..]),
        ("Sources/My Target/A.swift", &["My Target"][..]),
    ] {
        let place = Swift.place(&path(file), &around);
        assert_eq!(place.package(), ".", "{file}");
        assert_eq!(place.module(), module, "{file}");
    }
    assert!(Swift.claims(&path("a/B.swift")));
    assert!(!Swift.claims(&path("a/B.swiftinterface")));
    let languages = Languages::built_in();
    assert_eq!(
        languages.of(&path("a/B.swift")).map(Language::name),
        Some("Swift")
    );
}

/// The SHA-256 of the fixture's files stored one after another, in the
/// order the README lists them, under the parser version that stores them so.
const STORED: (&str, &str) = (
    "swift/4",
    "sha256:46bc8f96913fdfbabeed97f0638ffcf02abdc34fcf6af90e56f6ff469f61cf9b",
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
        (SWIFT_PARSER, hash.as_str()),
        STORED,
        "what a Swift file is read into, or how it is stored, changed: raise SWIFT_PARSER, so \
         that an index stored by the old reader is read again, and write the new pair here"
    );
}

const ORIGINAL: &str = "\
import Foundation

public class Point {
    private let name = \"p\"
    public var x: Int
    public var y: Int

    public init(x: Int, y: Int) {
        self.x = x
        self.y = y
    }

    public func moved(by step: Int) -> Point {
        if step > 0 {
            x += step
        }
        let z = x
        -2
        return self
    }

    public func area(_ side: Int) -> Int { side * side }

    private func bump(_ value: Int) -> Int {
        return value + 1
    }

    public let limit: Int = 3

    func near(_ other: Point) -> Int { max(x, other.x) }

    public enum Kind { case small, large }
}

public protocol Namer {
    func name() -> String
}
";

const REFORMATTED: &str = "\
// A comment the original does not have.
import Foundation
public class Point
{
    private let name = \"p\" // nor this
    public var x: Int
    public var y: Int
    public init(
        x: Int,
        y: Int
    ) {
        self.x = x; self.y = y
    }
    public func moved(
        by step: Int
    ) -> Point {
        if step > 0 { x += step }


        let z = x
        -2
        return self
    }
    public func area(_ side: Int) -> Int {
        side * side
    }

    private func bump(
        _ value: Int
    ) -> Int {
        return value +
            1
    }

    public let limit: Int = 3

    func near(_ other: Point) -> Int { max(x, other.x,) }

    public enum Kind {
        case small, large
    }
}

public protocol Namer { func name() -> String }
";

#[test]
fn a_reformat_inside_lines_and_brackets_and_new_comments_change_no_hash() {
    let before = read(ORIGINAL);
    let after = read(REFORMATTED);
    assert_eq!(names(&before), names(&after));
    assert_eq!(before.items().len(), 9, "{:?}", names(&before));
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
    let joined = read(&ORIGINAL.replace("let z = x\n        -2", "let z = x - 2"));
    let moved = read(&ORIGINAL.replace(
        "            x += step\n        }\n",
        "        }\n        x += step\n",
    ));
    let separated = read(&ORIGINAL.replace("let z = x\n        -2", "let z = x; -2"));
    let moved_hash = item(&before, "Point#moved(by).").body_hash();
    assert_ne!(moved_hash, item(&joined, "Point#moved(by).").body_hash());
    assert_ne!(moved_hash, item(&moved, "Point#moved(by).").body_hash());
    assert_eq!(moved_hash, item(&separated, "Point#moved(by).").body_hash());
    assert_eq!(
        item(&before, "Point#area(_).").body_hash(),
        item(&moved, "Point#area(_).").body_hash()
    );
}

#[test]
fn a_renamed_function_hashes_as_it_did_and_a_parameter_added_changes_its_signature() {
    let before = read(ORIGINAL);
    let renamed = read(&ORIGINAL.replace("func area(", "func square("));
    let (old, new) = (
        item(&before, "Point#area(_)."),
        item(&renamed, "Point#square(_)."),
    );
    assert_eq!(old.signature_hash(), new.signature_hash());
    assert_eq!(old.body_hash(), new.body_hash());
    assert_ne!(before.surface(), renamed.surface());
    let wider = read(&ORIGINAL.replace("area(_ side: Int)", "area(_ side: Int, by: Int)"));
    assert_ne!(
        old.signature_hash(),
        item(&wider, "Point#area(_-by).").signature_hash()
    );
}

#[test]
fn a_signature_seen_outside_changes_the_surface_and_a_private_one_or_a_value_does_not() {
    let before = read(ORIGINAL);
    let function = read(&ORIGINAL.replace("area(_ side: Int)", "area(_ side: Double)"));
    let returned = read(&ORIGINAL.replace("by step: Int) -> Point", "by step: Int) -> Any"));
    let protocol = read(&ORIGINAL.replace("func name() -> String", "func name() -> Any"));
    let initializer = read(&ORIGINAL.replace("y: Int) {", "y: Double) {"));
    let property = read(&ORIGINAL.replace("public let limit: Int", "public let bound: Int"));
    let cases = read(&ORIGINAL.replace("case small, large", "case small, medium, large"));
    let internal = read(&ORIGINAL.replace("near(_ other: Point)", "near(_ other: Any)"));
    let private = read(&ORIGINAL.replace("bump(_ value: Int)", "bump(_ value: Double)"));
    let hidden = read(&ORIGINAL.replace("private let name = \"p\"", "private let name = 1"));
    let value = read(&ORIGINAL.replace("limit: Int = 3", "limit: Int = 4"));
    let body = read(&ORIGINAL.replace("side * side", "side * 2"));
    for changed in [
        &function,
        &returned,
        &protocol,
        &initializer,
        &property,
        &cases,
        &internal,
    ] {
        assert_ne!(before.surface(), changed.surface());
    }
    for unchanged in [&private, &hidden, &value, &body] {
        assert_eq!(before.surface(), unchanged.surface());
    }
}

#[test]
fn functions_of_one_name_are_told_apart_by_their_labels_and_alike_ones_are_a_duplicate() {
    let read = read(
        "func f() {}\nfunc f(_ a: Int) {}\nfunc f(_ a: Int, _ b: Int) {}\nfunc f(x: Int) {}\n\
         func f(with x: Int, _ y: Int) {}\nfunc f(_ a: String) {}\n",
    );
    assert_eq!(
        names(&read)
            .iter()
            .map(|name| name.trim_start_matches("swift . . Probe/"))
            .collect::<Vec<_>>(),
        ["f().", "f(_).", "f(_-_).", "f(x).", "f(with-_)."]
    );
    assert_eq!(
        read.duplicates(),
        [symbol("swift . . Probe/f(_).")],
        "two overloads that differ in their types alone"
    );
}

#[test]
fn initializers_a_deinitializer_and_subscripts_are_named_by_their_keyword_and_labels() {
    assert_eq!(
        short_names(
            "class A {\n    init() {}\n    init(x: Int) {}\n    convenience init?(_ s: String) { nil }\n    \
             required init(from decoder: Int) {}\n    deinit {}\n    subscript(i: Int) -> Int { i }\n    \
             subscript(row r: Int, column c: Int) -> Int { get { r } set {} }\n}\n"
        ),
        [
            "A#",
            "A#init().",
            "A#init(x).",
            "A#init(_).",
            "A#init(from).",
            "A#deinit().",
            "A#subscript(_).",
            "A#subscript(row-column).",
        ]
    );
}

#[test]
fn structs_enums_actors_protocols_and_aliases_are_types_under_what_holds_them() {
    assert_eq!(
        short_names(
            "struct S {\n    func s() {}\n    struct Inner { func i() {} }\n}\n\nenum E: Int {\n    case a = 1\n    \
             indirect case b\n    func e() {}\n}\n\nactor Act { func run() async {} }\n\n\
             protocol P: AnyObject {\n    associatedtype Item\n    var count: Int { get }\n    \
             init(seed: Int)\n    func p(_ x: Item) -> Bool\n    subscript(key: String) -> Item { get }\n}\n\n\
             typealias Pairs<T> = [(T, T)]\n\nfinal class C<T: Equatable>: S2 where T: Hashable {}\n"
        ),
        [
            "S#",
            "S#s().",
            "S#Inner#",
            "S#Inner#i().",
            "E#",
            "E#e().",
            "Act#",
            "Act#run().",
            "P#",
            "P#init(seed).",
            "P#p(_).",
            "P#subscript(_).",
            "Pairs#",
            "C#",
        ]
    );
}

#[test]
fn what_an_extension_declares_is_named_under_the_type_it_extends_and_held_by_the_file() {
    let read = read(
        "struct Outer { struct Inner {} }\n\nextension Outer.Inner {\n    func a() {}\n    \
         struct Deeper { func d() {} }\n}\n\nextension Array where Element == Int {\n    \
         func total() -> Int { 0 }\n}\n\nextension Outer: Equatable {\n    init(copy: Outer) {}\n}\n",
    );
    assert_eq!(
        names(&read)
            .iter()
            .map(|name| name.trim_start_matches("swift . . Probe/"))
            .collect::<Vec<_>>(),
        [
            "Outer#",
            "Outer#Inner#",
            "Outer#Inner#a().",
            "Outer#Inner#Deeper#",
            "Outer#Inner#Deeper#d().",
            "Array#total().",
            "Outer#init(copy).",
        ]
    );
    let parent = |descriptors: &str| item(&read, descriptors).parent().cloned();
    assert_eq!(parent("Outer#Inner#a()."), None);
    assert_eq!(
        parent("Outer#Inner#Deeper#d()."),
        Some(symbol("swift . . Probe/Outer#Inner#Deeper#"))
    );
}

#[test]
fn a_declaration_in_a_function_a_closure_a_property_or_a_case_is_no_part() {
    assert_eq!(
        short_names(
            "class A {\n    let r: () -> Void = { struct InClosure {} }\n    \
             var v: Int {\n        get { 1 }\n        set { }\n    }\n    lazy var w = { func f() {} }()\n    \
             func m() {\n        func local() -> Int { 1 }\n        class Local { func k() {} }\n    }\n}\n\n\
             enum E {\n    case x(Int), y\n}\n"
        ),
        ["A#", "A#m().", "E#"]
    );
}

#[test]
fn a_comment_directly_above_is_in_the_span_and_an_attribute_in_the_signature() {
    let close = read("/// Squares.\nclass A {\n    let f = 1\n}\n");
    let apart = read("/// Squares.\n\nclass A {\n    let f = 1\n}\n");
    assert_eq!(item(&close, "A#").span().first_line(), 1);
    assert_eq!(item(&apart, "A#").span().first_line(), 3);
    let attributed = read(
        "class A {\n    // Why.\n    @discardableResult\n    override public func run(_ x: Int) -> Int {\n        return x\n    }\n}\n",
    );
    let function = item(&attributed, "A#run(_).");
    assert_eq!(function.span().first_line(), 2);
    assert_eq!(
        function.signature(),
        "@discardableResult\n    override public func run(_ x: Int) -> Int"
    );
}

#[test]
fn a_name_in_backticks_is_named_without_them() {
    assert_eq!(
        short_names("class `Type` {\n    func `default`(`in` x: Int) {}\n}\n"),
        ["Type#", "Type#default(in)."]
    );
}

#[test]
fn members_parted_by_a_semicolon_are_each_read() {
    assert_eq!(
        short_names(
            "class A {\n    func a() {}; func b() {}; var c = 1; func d() {}\n    \
             func e() {} ; func f() {}\n    ;\n    func g() {};; func h() {}\n}\n"
        ),
        [
            "A#", "A#a().", "A#b().", "A#d().", "A#e().", "A#f().", "A#g().", "A#h()."
        ]
    );
}

#[test]
fn a_private_setter_leaves_its_property_on_the_surface() {
    let source = "public class A {\n    public private(set) var x: Int = 0\n}\n";
    let before = read(source);
    let renamed = read(&source.replace("var x", "var y"));
    assert_ne!(before.surface(), renamed.surface());
    let hidden = "public class A {\n    private var x: Int = 0\n}\n";
    assert_eq!(
        read(hidden).surface(),
        read(&hidden.replace("var x", "var y")).surface()
    );
}

/// The grammar reads an operator written with no space on either side into
/// the identifier around it, `side*side` as one name, so such a respacing
/// changes the body's hash where a spaced one does not.
#[test]
fn an_operator_unspaced_on_both_sides_is_read_as_part_of_a_name() {
    let spaced = read("func f(_ a: Int) -> Int { a * a }\n");
    let unspaced = read("func f(_ a: Int) -> Int { a*a }\n");
    let wide = read("func f(_ a: Int) -> Int {   a   *   a   }\n");
    let body = |items: &FileItems| item(items, "f(_).").body_hash().cloned();
    assert_eq!(body(&spaced), body(&wide));
    assert_ne!(body(&spaced), body(&unspaced));
}

#[test]
fn declarations_the_grammar_wraps_in_an_error_after_a_broken_line_are_still_read() {
    assert_eq!(
        short_names("let import class F { subscript(i: Int) -> Int { i }; deinit {} }\n/*"),
        ["F#", "F#subscript(_).", "F#deinit()."],
        "a source the random ones below found"
    );
}

#[test]
fn a_file_that_does_not_parse_still_names_what_it_can() {
    let read = read("class Whole {\n    func a() {}\n}\n\nclass Broken {\n    func b( {\n");
    assert!(
        names(&read).iter().any(|name| name.ends_with("Whole#a().")),
        "{:?}",
        names(&read)
    );
}

/// What the random sources are written from: Swift's keywords and the
/// brackets, quotes and separators it reads declarations by, and characters
/// of every width.
const PIECES: &[&str] = &[
    "class ",
    "struct ",
    "enum ",
    "actor ",
    "protocol ",
    "extension ",
    "typealias ",
    "init",
    "deinit ",
    "subscript",
    "case ",
    "import ",
    "private ",
    "fileprivate ",
    "public ",
    "func ",
    "let ",
    "var ",
    "get ",
    "return ",
    "if ",
    "else ",
    "switch ",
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
    "#",
    "*",
    "?",
    "!",
    ";",
    "\"",
    "\"\"\"",
    "\\(",
    "//",
    "/*",
    "*/",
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
    "1.5",
    "0x1F",
];

/// Whole declarations, so the random sources hold parts to check and not
/// only text no part parses out of.
const FRAGMENTS: &[&str] = &[
    "import Foundation\n",
    "class A { func f() {} }\n",
    "struct B<T>: Equatable {\n    init(t: T) {}\n    func g(_ x: Int) -> Int { x }\n}\n",
    "protocol C {\n    func h() -> Int\n    var i: Int { get }\n}\n",
    "enum D { case x, y; func j() -> Int { 1 } }\n",
    "actor E { func k() async {} }\n",
    "extension A { func l(to x: Int) {} }\n",
    "func m(_ a: Int, by b: Int) -> Int { a }\n",
    "func n() { func o() {}; class P {} }\n",
    "typealias Q = [String: Int]\n",
    "/// A comment.\n",
    "@available(*, deprecated)\n",
    "let r = [1, 2,]\n",
    "class F { subscript(i: Int) -> Int { i }; deinit {} }\n",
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
    assert_eq!(
        items.references().len(),
        items.calls().len(),
        "{origin}: each call read is one use"
    );
    let lines = source.lines().count().max(1);
    for (reference, call) in items.references().iter().zip(items.calls()) {
        assert_eq!(
            reference.kind(),
            LinkKind::Calls,
            "{origin}: a use is a call"
        );
        assert_eq!(
            reference.line(),
            call.line(),
            "{origin}: on its call's line"
        );
        assert!(
            (1..=lines).contains(&reference.line()),
            "{origin}: a call on line {} of {lines}",
            reference.line()
        );
        assert!(
            reference
                .from()
                .is_none_or(|from| items.items().iter().any(|item| item.symbol() == from)),
            "{origin}: a call is made from a part the file holds"
        );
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

/// A source with every kind of part and statement, and no string a line
/// break or a comment could land in.
const SPACED: &str = "\
import Foundation

public final class Square: Shape {
    private let side: Double
    let name: String

    init(side: Double, name: String) {
        self.side = side
        self.name = name
    }

    let table = [1, 2, 3]

    func area(scale: Int) -> Double {
        var total = side
        if scale > 1 {
            for i in 0 ..< scale {
                total += Double(i)
            }
        } else if side > 0 {
            return side
        }
        switch scale {
        case 1, 2: return side
        default: break
        }
        return total * Double(scale)
    }

    func map<T, U>(_ xs: [T], _ f: [T: U]) -> [U] {
        struct Step { let at: Int }
        let each = { (x: Int) in max(x, min(x, 1)) }
        return []
    }

    enum Kind: Int {
        case small = 1
        case large = 2
        func heavier() -> Int { rawValue + 1 }
    }

    static func unit() -> Square { Square(side: 1, name: \"u\") }
}
";

/// `source` spaced otherwise, at random: blank lines between lines, a
/// comment at a line's end, spaces after a comma, and a line broken after
/// an opening bracket or a comma — none of which a Swift reader may read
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
    let file = "Sources/Shapes/Square.swift";
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = Swift.place(&path(file), &Surroundings::new("swiftshapes"));
    let parts = Swift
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
    assert!(
        uses(&whole).iter().any(|(_, count)| *count > 0),
        "where a reading of the whole does"
    );
}

#[test]
fn swift_has_no_compiler_grade_indexer() {
    assert!(Swift.indexer().is_none());
}
