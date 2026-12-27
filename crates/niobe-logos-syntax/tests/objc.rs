// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Objective-C on the syntax tier: the `objcshapes` fixture against the
//! tables its README holds, written by hand; a `.m` file of MATLAB refused
//! as such; what a part's hashes take in, on small sources written for each
//! case; and seeded random sources, read without a panic and hashed the same
//! however they are spaced.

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
    FileItems, Item, Language, Languages, MATLAB, OBJC_PARSER, ObjectiveC, Reading, Surroundings,
    SyntaxError, objective_c,
};

const FIXTURE: &str = "tests/fixtures/objcshapes";

fn path(file: &str) -> RepoPath {
    RepoPath::new(file).expect("the test names a path inside the repository")
}

fn read_fixture(file: &str) -> FileItems {
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = ObjectiveC.place(&path(file), &Surroundings::new("objcshapes"));
    ObjectiveC
        .read(&source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

/// `source` read as `Probe.m`, after an `#import` that says it is
/// Objective-C.
fn read(source: &str) -> FileItems {
    let place = ObjectiveC.place(&path("Probe.m"), &Surroundings::new("probe"));
    ObjectiveC
        .read(
            &format!("#import <Foundation/Foundation.h>\n{source}"),
            &place,
            Reading::Whole,
        )
        .expect("a small source within the limit reads")
}

fn symbol(cell: &str) -> Symbol {
    Symbol::parse(cell).unwrap_or_else(|error| panic!("`{cell}` is a symbol: {error}"))
}

fn item<'a>(items: &'a FileItems, descriptors: &str) -> &'a Item {
    let wanted = symbol(&format!("objc . . {descriptors}"));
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

/// The names read from `source`, each without the `objc . . ` every one of
/// them opens with.
fn short_names(source: &str) -> Vec<String> {
    names(&read(source))
        .into_iter()
        .map(|name| name.trim_start_matches("objc . . ").to_owned())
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
fn each_file_is_in_the_package_dot_and_its_module_is_its_path() {
    for row in readme::table(FIXTURE, "Files") {
        let read = read_fixture(&row[0]);
        assert_eq!(read.package(), ".", "{}", row[0]);
        assert_eq!(read.module(), [row[0].clone()], "{}", row[0]);
    }
}

#[test]
fn a_main_function_and_a_static_one_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("App/main.m");
}

#[test]
fn protocols_their_optional_methods_and_a_function_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("Shapes/Shape.m");
}

#[test]
fn a_classs_implementation_its_methods_a_category_and_functions_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("Shapes/Square.m");
}

#[test]
fn each_line_range_maps_to_the_node_written_by_hand() {
    let file = "Shapes/Square.m";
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
fn a_dot_m_file_is_claimed_by_objective_c_and_nothing_else_claims_a_header_or_objective_cpp() {
    assert!(ObjectiveC.claims(&path("a/B.m")));
    assert!(!ObjectiveC.claims(&path("a/B.mm")));
    assert!(!ObjectiveC.claims(&path("a/B.h")));
    let languages = Languages::built_in();
    assert_eq!(
        languages.of(&path("a/B.m")).map(Language::name),
        Some("Objective-C")
    );
    assert_eq!(
        languages.of(&path("a/B.h")).map(Language::name),
        Some("C and C++")
    );
    assert!(languages.of(&path("a/B.mm")).is_none());
}

const MATLAB_FILES: &[&str] = &[
    "function y = square(x)\n% Squares x.\n    y = x .^ 2;\nend\n",
    "% A script.\nx = linspace(0, 1, 10);\nplot(x, x.^2)\n",
    "classdef Point\n    properties\n        X\n    end\nend\n",
    "s = '#import is not code here';\n disp(s) % @interface neither\n",
    "",
];

const OBJECTIVE_C_FILES: &[&str] = &[
    "#import <Foundation/Foundation.h>\n",
    "  #include \"a.h\"\nint f(void) { return 1; }\n",
    "// A comment first.\n@implementation A\n@end\n",
    "@import UIKit;\n",
    "#if TARGET_OS_IOS\n#endif\n",
    "@protocol P\n@end\n",
];

#[test]
fn a_dot_m_file_of_matlab_is_refused_as_matlab_and_one_of_objective_c_is_read() {
    let place = ObjectiveC.place(&path("analysis/fit.m"), &Surroundings::new("repo"));
    for source in MATLAB_FILES {
        assert!(!objective_c(source), "{source:?}");
        assert_eq!(
            ObjectiveC.read(source, &place, Reading::Whole),
            Err(SyntaxError::Holds(MATLAB)),
            "{source:?}"
        );
    }
    for source in OBJECTIVE_C_FILES {
        assert!(objective_c(source), "{source:?}");
        assert!(
            ObjectiveC.read(source, &place, Reading::Whole).is_ok(),
            "{source:?}"
        );
    }
    assert!(
        !objective_c("#important = 1\n@endless\n"),
        "a word only opening with one"
    );
}

/// The SHA-256 of the fixture's files stored one after another, in the
/// order the README lists them, under the parser version that stores them so.
const STORED: (&str, &str) = (
    "objc/4",
    "sha256:070268b642a3e39b4b87a232af6873c440930dae4e8636a1e4cdc706e3e43cea",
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
        (OBJC_PARSER, hash.as_str()),
        STORED,
        "what an Objective-C file is read into, or how it is stored, changed: raise OBJC_PARSER, \
         so that an index stored by the old reader is read again, and write the new pair here"
    );
}

const ORIGINAL: &str = "\
@interface Point ()
- (void)hidden;
@end

@implementation Point {
    int _x;
}

- (instancetype)initWithX:(int)x y:(int)y {
    self = [super init];
    return self;
}

- (Point *)movedBy:(int)step {
    if (step > 0) {
        _x += step;
    }
    int z = _x;
    return self;
}

- (int)area:(int)side { return side * side; }

+ (Point *)origin {
    return [[Point alloc] initWithX:0 y:0];
}

@end

static int bump(int value) {
    return value + 1;
}

int near(Point *other) { return 1; }

@protocol Namer
- (NSString *)name;
@end
";

const REFORMATTED: &str = "\
// A comment the original does not have.
@interface Point ()
- (void) hidden ;
@end
@implementation Point
{
    int _x; // nor this
}
- (instancetype)initWithX:(int)x
                        y:(int)y
{
    self = [super init];
    return self;
}
- (Point *) movedBy: (int) step {
    if (step > 0) { _x += step; }


    int z = _x;
    return self;
}
- (int)area:(int)side {
    return side*side;
}

+ (Point *)origin
{
    return [[Point alloc] initWithX:0
                                  y:0];
}
@end
static int bump(
    int value
) {
    return value +
        1;
}

int near(Point *other) { return 1; }

@protocol Namer - (NSString *)name; @end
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
fn a_statement_moved_out_of_a_block_changes_the_body_hash_and_one_elsewhere_does_not() {
    let before = read(ORIGINAL);
    let moved = read(&ORIGINAL.replace("        _x += step;\n    }\n", "    }\n    _x += step;\n"));
    let moved_hash = item(&before, "Point#`movedBy:`().").body_hash();
    assert_ne!(moved_hash, item(&moved, "Point#`movedBy:`().").body_hash());
    assert_ne!(
        item(&before, "Point#").body_hash(),
        item(&moved, "Point#").body_hash(),
        "a class's body is its members"
    );
    assert_eq!(
        item(&before, "Point#`area:`().").body_hash(),
        item(&moved, "Point#`area:`().").body_hash()
    );
    assert_eq!(
        item(&before, "Point#").signature_hash(),
        item(&moved, "Point#").signature_hash()
    );
}

#[test]
fn a_renamed_method_hashes_as_it_did_and_an_argument_added_changes_its_signature() {
    let before = read(ORIGINAL);
    let renamed = read(&ORIGINAL.replace("- (int)area:(int)side", "- (int)square:(int)side"));
    let (old, new) = (
        item(&before, "Point#`area:`()."),
        item(&renamed, "Point#`square:`()."),
    );
    assert_eq!(old.signature_hash(), new.signature_hash());
    assert_eq!(old.body_hash(), new.body_hash());
    assert_ne!(before.surface(), renamed.surface());
    let wider = read(&ORIGINAL.replace("area:(int)side {", "area:(int)side by:(int)by {"));
    assert_ne!(
        old.signature_hash(),
        item(&wider, "Point#`area:by:`().").signature_hash()
    );
}

#[test]
fn a_signature_seen_outside_changes_the_surface_and_a_static_one_or_a_body_does_not() {
    let before = read(ORIGINAL);
    let method = read(&ORIGINAL.replace("area:(int)side", "area:(double)side"));
    let returned = read(&ORIGINAL.replace("- (Point *)movedBy:", "- (id)movedBy:"));
    let protocol = read(&ORIGINAL.replace("- (NSString *)name;", "- (id)name;"));
    let interface = read(&ORIGINAL.replace("- (void)hidden;", "- (int)hidden;"));
    let ivar = read(&ORIGINAL.replace("int _x;", "long _x;"));
    let function = read(&ORIGINAL.replace("int near(Point *other)", "int near(id other)"));
    let private = read(&ORIGINAL.replace("bump(int value)", "bump(long value)"));
    let body = read(&ORIGINAL.replace("side * side", "side * 2"));
    let local = read(&ORIGINAL.replace("int z = _x;", "int w = _x;"));
    for changed in [&method, &returned, &protocol, &interface, &ivar, &function] {
        assert_ne!(before.surface(), changed.surface());
    }
    for unchanged in [&private, &body, &local] {
        assert_eq!(before.surface(), unchanged.surface());
    }
}

#[test]
fn a_selector_is_written_with_a_colon_for_each_argument_keyword_or_not() {
    assert_eq!(
        short_names(
            "@implementation A\n- (void)a {}\n- (void)b:(int)x {}\n- (void)c:(int)x d:(int)y {}\n\
             - (void)e:(int)x :(int)y {}\n+ (void)a {}\n- (void)log:(NSString *)format, ... {}\n@end\n"
        ),
        [
            "A#",
            "A#a().",
            "A#`b:`().",
            "A#`c:d:`().",
            "A#`e::`().",
            "A#`log:`().",
        ]
    );
    assert_eq!(
        read("@implementation A\n- (void)a {}\n+ (void)a {}\n@end\n").duplicates(),
        [symbol("objc . . A#a().")],
        "a class method and an instance method of one selector"
    );
}

#[test]
fn an_interface_is_no_part_and_a_category_adds_to_its_class_from_the_file() {
    let read = read(
        "@interface A : NSObject\n- (void)declared;\n@end\n\n@interface A (Extra)\n- (void)more;\n@end\n\n\
         @implementation A (Extra)\n- (void)more {}\n@end\n\n@implementation B : NSObject\n- (void)b {}\n@end\n",
    );
    assert_eq!(
        names(&read)
            .iter()
            .map(|name| name.trim_start_matches("objc . . "))
            .collect::<Vec<_>>(),
        ["A#more().", "B#", "B#b()."]
    );
    assert_eq!(item(&read, "A#more().").parent(), None);
}

#[test]
fn a_function_in_a_body_a_block_a_c_type_and_a_variable_are_no_parts() {
    assert_eq!(
        short_names(
            "typedef struct { int x; } Pair;\nstruct Box { int w; };\nenum Kind { Small, Large };\n\
             static NSString *const key = @\"k\";\n\
             @implementation A\n- (void)m {\n    void (^block)(void) = ^{ int inner = 1; };\n}\n@end\n\
             int f(void) {\n    int local = 1;\n    return local;\n}\n"
        ),
        ["A#", "A#m().", "f()."]
    );
}

#[test]
fn a_comment_directly_above_is_in_the_span() {
    let close = read("/// Squares.\n@implementation A\n@end\n");
    let apart = read("/// Squares.\n\n@implementation A\n@end\n");
    assert_eq!(item(&close, "A#").span().first_line(), 2);
    assert_eq!(item(&apart, "A#").span().first_line(), 4);
    let method = read("@implementation A\n// Why.\n- (int)run:(int)x {\n    return x;\n}\n@end\n");
    let run = item(&method, "A#`run:`().");
    assert_eq!(run.span().first_line(), 3);
    assert_eq!(run.signature(), "- (int)run:(int)x");
}

#[test]
fn declarations_the_grammar_wraps_in_an_error_are_still_read() {
    assert_eq!(
        short_names("{ {\n@implementation A\n- (void)a {}\n@end\n"),
        ["A#", "A#a()."],
        "an implementation after stray braces, which the grammar wraps in an error"
    );
    let read = read(
        "int broken( {\n\n@implementation A\n- (void)a {}\n@end\n\nint f(void) { return 1; }\n",
    );
    assert!(
        names(&read).iter().any(|name| name.ends_with("f().")),
        "{:?}",
        names(&read)
    );
}

/// What the random sources are written from: Objective-C's keywords and
/// the brackets, quotes and separators it reads declarations by, and
/// characters of every width.
const PIECES: &[&str] = &[
    "@interface ",
    "@implementation ",
    "@protocol ",
    "@end",
    "@property ",
    "@optional",
    "@class ",
    "#import ",
    "#include ",
    "#define ",
    "static ",
    "typedef ",
    "struct ",
    "enum ",
    "int ",
    "void ",
    "id ",
    "return ",
    "if ",
    "else ",
    "- ",
    "+ ",
    "^",
    "a",
    "B",
    "_",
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
    "*",
    "=",
    "@",
    "#",
    ";",
    "\"",
    "@\"",
    "'",
    "//",
    "/*",
    "*/",
    "///",
    "\\\n",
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
    "#import <Foundation/Foundation.h>\n",
    "@implementation A\n- (void)f {}\n@end\n",
    "@implementation B : NSObject {\n    int _b;\n}\n- (id)g:(int)x by:(int)y { return self; }\n+ (B *)h { return nil; }\n@end\n",
    "@protocol C <NSObject>\n- (int)i;\n@optional\n- (void)j:(int)k;\n@end\n",
    "@interface D ()\n@property int d;\n- (void)e;\n@end\n",
    "@implementation A (Cat)\n- (void)l {}\n@end\n",
    "int m(int a) { return a; }\n",
    "static void n(void) { void (^b)(void) = ^{ }; }\n",
    "typedef struct { int x; } P;\n",
    "/// A comment.\n",
    "NSArray *r = @[@1, @2];\n",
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
        assert_well_formed(
            &format!("#import <Foundation/Foundation.h>\n{source}"),
            &items,
            &origin,
        );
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
#import <Foundation/Foundation.h>

@implementation Square {
    double _side;
}

- (instancetype)initWithSide:(double)side name:(NSString *)name {
    self = [super init];
    _side = side;
    return self;
}

- (double)area:(int)scale {
    double total = _side;
    if (scale > 1) {
        for (int i = 0; i < scale; i++) {
            total += i;
        }
    } else if (_side > 0) {
        return _side;
    }
    switch (scale) {
        case 1: return _side;
        default: break;
    }
    return total * scale;
}

+ (Square *)unit {
    return [[Square alloc] initWithSide:1 name:nil];
}

@end

static int helper(int a, int b) {
    int each = a + b;
    return each;
}
";

/// `source` spaced otherwise, at random: blank lines between lines, a
/// comment at a line's end, spaces after a comma, and a line broken after
/// an opening bracket or a comma — none of which an Objective-C reader may read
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
    }
}

#[test]
fn a_reading_for_parts_alone_reads_the_same_parts_and_no_uses() {
    let file = "Shapes/Square.m";
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = ObjectiveC.place(&path(file), &Surroundings::new("objcshapes"));
    let parts = ObjectiveC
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
fn objective_c_has_no_compiler_grade_indexer() {
    assert!(ObjectiveC.indexer().is_none());
}
