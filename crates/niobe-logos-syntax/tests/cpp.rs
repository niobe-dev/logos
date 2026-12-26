// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! C and C++ on the syntax tier: the `cppshapes` fixture against the tables
//! its README holds, written by hand; what a part's name and hashes take
//! in, on small sources written for each case; and seeded random sources,
//! read without a panic and hashed the same however they are spaced.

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
    CPP_PARSER, Cpp, FileItems, Invocation, Item, Language, Reading, Surroundings,
};

const FIXTURE: &str = "tests/fixtures/cppshapes";

fn path(file: &str) -> RepoPath {
    RepoPath::new(file).expect("the test names a path inside the repository")
}

fn read_at(file: &str, source: &str, reading: Reading) -> FileItems {
    let place = Cpp.place(&path(file), &Surroundings::new("cppshapes"));
    Cpp.read(source, &place, reading)
        .expect("a small source within the limit reads")
}

fn read_fixture(file: &str) -> FileItems {
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    read_at(file, &source, Reading::Whole)
}

/// `source` read as `probe.cpp`.
fn read(source: &str) -> FileItems {
    read_at("probe.cpp", source, Reading::Whole)
}

fn symbol(cell: &str) -> Symbol {
    Symbol::parse(cell).unwrap_or_else(|error| panic!("`{cell}` is a symbol: {error}"))
}

fn item<'a>(items: &'a FileItems, descriptors: &str) -> &'a Item {
    let wanted = symbol(&format!(". . . {descriptors}"));
    items
        .items()
        .iter()
        .find(|item| item.symbol() == &wanted)
        .unwrap_or_else(|| panic!("`{descriptors}` is read: {:?}", names(items)))
}

/// Each part's descriptors, as a symbol writes them after its package.
fn names(items: &FileItems) -> Vec<String> {
    items
        .items()
        .iter()
        .map(|item| {
            let written = item.symbol().to_string();
            written
                .strip_prefix(". . . ")
                .map_or(written.clone(), str::to_owned)
        })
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
fn a_c_files_functions_and_a_static_one_under_its_files_anonymous_namespace_are_those_written_by_hand()
 {
    the_nodes_are_those_written_by_hand("c/counter.c");
}

#[test]
fn a_c_headers_structs_typedefs_and_enum_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("c/counter.h");
}

#[test]
fn a_cpp_headers_classes_members_templates_and_aliases_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("include/shapes/shape.hpp");
}

#[test]
fn a_cpp_sources_definitions_in_and_outside_their_classes_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("src/shape.cpp");
}

#[test]
fn each_line_range_maps_to_the_node_written_by_hand_and_the_specialization_is_a_duplicate() {
    let file = "src/shape.cpp";
    let read = read_fixture(file);
    for row in readme::table(FIXTURE, &format!("Lines of `{file}`")) {
        let (first, last) = readme::lines(&row[0]);
        let found = read
            .narrowest(first, last)
            .map(|item| item.symbol().to_string());
        let expected = (row[1] != "file").then(|| row[1].clone());
        assert_eq!(found, expected, "{file} lines {first}-{last}: {}", row[2]);
    }
    assert_eq!(read.unnamed(), 0);
    assert_eq!(read.duplicates(), [symbol(". . . shapes/Box#")]);
}

#[test]
fn each_file_is_in_the_package_dot_with_its_path_as_its_module() {
    for row in readme::table(FIXTURE, "Files") {
        let read = read_fixture(&row[0]);
        assert_eq!(read.package(), ".", "{}", row[0]);
        assert_eq!(read.module(), [row[0].clone()], "{}", row[0]);
    }
}

#[test]
fn a_c_file_is_read_with_cs_grammar_where_cpp_keywords_are_names() {
    let source = "int class(int new) { return new; }\nstruct template { int this; };\n";
    let as_c = read_at("a.c", source, Reading::Whole);
    let as_cpp = read_at("a.cpp", source, Reading::Whole);
    assert_eq!(names(&as_c), ["class().", "template#"]);
    assert!(!names(&as_cpp).contains(&"template#".to_owned()));
    let as_upper = read_at("a.C", source, Reading::Whole);
    assert_eq!(names(&as_upper), names(&as_cpp), "`.C` is C++'s");
}

#[test]
fn c_and_cpp_sources_headers_and_template_files_are_claimed_in_any_case_and_nothing_else() {
    for claimed in [
        "a.c", "a.h", "a.cc", "a.cpp", "a.cxx", "a.c++", "a.hh", "a.hpp", "a.hxx", "a.h++",
        "a.ipp", "a.inl", "a.tcc", "a.tpp", "a.C", "a.H", "a.CPP",
    ] {
        assert!(Cpp.claims(&path(claimed)), "{claimed}");
    }
    for unclaimed in [
        "a.m",
        "a.mm",
        "a.cs",
        "a.cu",
        "a.hs",
        "Makefile",
        ".h",
        "a.cpp.txt",
    ] {
        assert!(!Cpp.claims(&path(unclaimed)), "{unclaimed}");
    }
}

/// The SHA-256 of the fixture's files stored one after another, in the
/// order the README lists them, under the parser version that stores them so.
const STORED: (&str, &str) = (
    "cpp/3",
    "sha256:46f77e2663bd714172495969f7d6c8a5c5443cf56912d31a83111cee6f5972c5",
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
        (CPP_PARSER, hash.as_str()),
        STORED,
        "what a C or C++ file is read into, or how it is stored, changed: raise CPP_PARSER, so \
         that an index stored by the old reader is read again, and write the new pair here"
    );
}

#[test]
fn a_reading_for_parts_alone_reads_the_same_parts_and_no_uses() {
    let file = "src/shape.cpp";
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let parts = read_at(file, &source, Reading::Parts);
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
    assert!(parts.calls().is_empty());
}

const ORIGINAL: &str = "\
#include <vector>

namespace probe {

#define LIMIT 3

struct Point {
    int x, y;
};

class Shape {
public:
    virtual ~Shape() = default;
    virtual int area(int scale) const = 0;
    int moved(int by) {
        if (by > 0) {
            x_ += by;
        }
        return x_;
    }

private:
    int bump(int value) { return value + 1; }
    int x_ = 0;
};

int square(int side) {
    return side * side;
}

static int hidden(int value) { return value; }

namespace {
int tucked(int value) { return value; }
}

int table[] = {1, 2};

enum Kind { SMALL, LARGE };

}  // namespace probe
";

const REFORMATTED: &str = "\
// A comment the original does not have.
#include <vector>
namespace probe
{
#define LIMIT 3
struct Point
{
    int x,
        y; // nor this
};
class Shape {
  public:
    virtual ~Shape() = default;
    virtual int area(
        int scale
    ) const = 0;
    int moved(int by)
    {
        if (by > 0) { x_ += by; }


        return x_;
    }
  private:
    int bump(int value) {
        return value +
            1;
    }
    int x_ = 0;
};
int square(int side) { return side*side; }

static int hidden(int value) { return value; }
namespace { int tucked(int value) { return value; } }

int table[] = {
    1, 2,
};

enum Kind { SMALL, LARGE, };
}
";

#[test]
fn a_reformat_inside_lines_and_brackets_and_new_comments_change_no_hash() {
    let before = read(ORIGINAL);
    let after = read(REFORMATTED);
    assert_eq!(names(&before), names(&after));
    assert_eq!(before.items().len(), 10, "{:?}", names(&before));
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
        "            x_ += by;\n        }\n",
        "        }\n        x_ += by;\n",
    ));
    assert_ne!(
        item(&before, "probe/Shape#moved().").body_hash(),
        item(&after, "probe/Shape#moved().").body_hash()
    );
    assert_eq!(
        item(&before, "probe/square().").body_hash(),
        item(&after, "probe/square().").body_hash()
    );
}

#[test]
fn a_renamed_function_hashes_as_it_did_and_a_parameter_added_changes_its_signature() {
    let before = read(ORIGINAL);
    let renamed = read(&ORIGINAL.replace("int square(", "int area_of("));
    let (old, new) = (
        item(&before, "probe/square()."),
        item(&renamed, "probe/area_of()."),
    );
    assert_eq!(old.signature_hash(), new.signature_hash());
    assert_eq!(old.body_hash(), new.body_hash());
    assert_ne!(before.surface(), renamed.surface());
    let wider = read(&ORIGINAL.replace("square(int side)", "square(int side, int by)"));
    assert_ne!(
        old.signature_hash(),
        item(&wider, "probe/square().").signature_hash()
    );
    let point = read(&ORIGINAL.replace("struct Point", "struct Place"));
    assert_eq!(
        item(&before, "probe/Point#").signature_hash(),
        item(&point, "probe/Place#").signature_hash()
    );
}

#[test]
fn what_another_file_can_use_changed_changes_the_surface_and_what_it_cannot_does_not() {
    let before = read(ORIGINAL);
    let changed = [
        ORIGINAL.replace("square(int side)", "square(long side)"),
        ORIGINAL.replace("int x, y;", "long x, y;"),
        ORIGINAL.replace("area(int scale)", "area(long scale)"),
        ORIGINAL.replace("int bump(int value)", "int bump(long value)"),
        ORIGINAL.replace("SMALL, LARGE", "SMALL, MEDIUM, LARGE"),
        ORIGINAL.replace("#define LIMIT 3", "#define LIMIT 4"),
        ORIGINAL.replace("int table[] = {1, 2};", "int table[] = {1, 2, 3};"),
    ];
    let unchanged = [
        ORIGINAL.replace("side * side", "side * 2"),
        ORIGINAL.replace("return value + 1;", "return value + 2;"),
        ORIGINAL.replace(
            "static int hidden(int value)",
            "static int hidden(long value)",
        ),
        ORIGINAL.replace("int tucked(int value)", "int tucked(long value)"),
        ORIGINAL.replace("#include <vector>", "#include <map>"),
    ];
    for source in &changed {
        assert_ne!(before.surface(), read(source).surface(), "{source}");
    }
    for source in &unchanged {
        assert_eq!(before.surface(), read(source).surface(), "{source}");
    }
}

#[test]
fn overloads_are_numbered_in_the_order_written_within_their_scope() {
    let read = read(
        "namespace n {\nvoid f() {}\nstruct A {\n  void f() {}\n  void f(int) {}\n};\n\
         void f(int) {}\nvoid A::f(long) {}\nint g() { return 0; }\nvoid f(long) {}\n}\n",
    );
    assert_eq!(
        names(&read),
        [
            "n/f().",
            "n/A#",
            "n/A#f().",
            "n/A#f(+1).",
            "n/f(+1).",
            "n/A#f(+2).",
            "n/g().",
            "n/f(+2).",
        ]
    );
}

#[test]
fn a_static_function_and_an_anonymous_namespaces_are_under_the_files_anonymous_namespace() {
    let read = read_at(
        "lib/a.cc",
        "static int f() { return 0; }\nnamespace {\nstatic int g() { return 0; }\nstruct S { \
         static int h() { return 0; } };\n}\nstruct T { static int k() { return 0; } };\n",
        Reading::Whole,
    );
    assert_eq!(
        names(&read),
        [
            "`$anonymous_namespace_lib/a.cc`/f().",
            "`$anonymous_namespace_lib/a.cc`/g().",
            "`$anonymous_namespace_lib/a.cc`/S#",
            "`$anonymous_namespace_lib/a.cc`/S#h().",
            "T#",
            "T#k().",
        ]
    );
}

#[test]
fn a_name_a_definition_is_qualified_with_is_a_namespace_where_the_file_opens_one() {
    let read = read(
        "namespace a { namespace b { int unused(); } }\nint a::b::f() { return 0; }\n\
         int C::g() { return 0; }\nint a::D::h() { return 0; }\n\
         template <typename T> int E<T>::Inner::i() { return 0; }\n",
    );
    assert_eq!(
        names(&read),
        ["a/b/f().", "C#g().", "a/D#h().", "E#Inner#i()."]
    );
    assert!(read.items().iter().all(|item| item.parent().is_none()));
}

#[test]
fn a_method_declared_pure_defaulted_or_deleted_is_a_part_and_a_prototype_is_not() {
    let read = read(
        "struct S {\n  S();\n  S(const S&) = delete;\n  ~S() = default;\n  virtual void f() = 0;\n  \
         void g();\n  int h = 0;\n  operator bool() const;\n};\nint free(int);\n",
    );
    assert_eq!(names(&read), ["S#", "S#S().", "S#`~S`().", "S#f()."]);
}

#[test]
fn operators_constructors_destructors_and_conversions_are_named_as_scip_clang_names_them() {
    let read = read(
        "struct S {\n  S() {}\n  ~S() {}\n  bool operator == (const S&) const { return true; }\n  \
         int operator()(int x) { return x; }\n  explicit operator bool() const { return true; }\n  \
         void* operator new(unsigned long n) { return nullptr; }\n};\n",
    );
    assert_eq!(
        names(&read),
        [
            "S#",
            "S#S().",
            "S#`~S`().",
            "S#`operator==`().",
            "S#`operator()`().",
            "S#`operator bool`().",
            "S#`operator new`().",
        ]
    );
}

#[test]
fn a_function_returning_a_function_pointer_is_named_by_its_own_name() {
    let read = read_at(
        "a.c",
        "void (*on(int signal))(int) { return 0; }\nint *(*table(void))[3] { return 0; }\n",
        Reading::Whole,
    );
    assert_eq!(names(&read), ["on().", "table()."]);
}

#[test]
fn preprocessor_conditions_and_extern_c_blocks_are_read_through() {
    let read = read_at(
        "a.h",
        "#ifndef A_H\n#define A_H\n#ifdef __cplusplus\nextern \"C\" {\n#endif\n\
         #if X\nint f(void) { return 1; }\n#elif Y\nint g(void) { return 2; }\n#else\n\
         int h(void) { return 3; }\n#endif\nextern \"C\" int k(void) { return 4; }\n\
         #ifdef __cplusplus\n}\n#endif\n#endif\n",
        Reading::Whole,
    );
    assert_eq!(names(&read), ["f().", "g().", "h().", "k()."]);
}

#[test]
fn a_typedef_names_its_type_and_a_tagged_struct_both_names() {
    let read = read_at(
        "a.h",
        "typedef struct node { int value; } node_t, *node_p;\ntypedef int (*callback)(int);\n\
         typedef struct node node;\n",
        Reading::Whole,
    );
    assert_eq!(names(&read), ["node#", "node_t#", "node_p#", "callback#"]);
    assert_eq!(read.duplicates(), [symbol(". . . node#")]);
}

#[test]
fn a_comment_directly_above_is_in_the_span_and_one_a_blank_line_away_is_not() {
    let close = read("/** Squares. */\nstruct A {\n    int f;\n};\n");
    let apart = read("/** Squares. */\n\nstruct A {\n    int f;\n};\n");
    assert_eq!(item(&close, "A#").span().first_line(), 1);
    assert_eq!(item(&apart, "A#").span().first_line(), 3);
    let templated = read("// Why.\ntemplate <typename T>\nT twice(T v) { return v + v; }\n");
    let twice = item(&templated, "twice().");
    assert_eq!(twice.span().first_line(), 1);
    assert_eq!(twice.signature(), "template <typename T>\nT twice(T v)");
}

#[test]
fn a_file_that_does_not_parse_still_names_what_it_can() {
    let read =
        read("struct Whole {\n  int a() { return 1; }\n};\n\nstruct Broken {\n  void b( {\n");
    assert!(
        names(&read).iter().any(|name| name == "Whole#a()."),
        "{:?}",
        names(&read)
    );
}

/// What the random sources are written from: C's and C++'s keywords, the
/// brackets, quotes and separators they read declarations by, the
/// preprocessor's lines, and characters of every width.
const PIECES: &[&str] = &[
    "class ",
    "struct ",
    "union ",
    "enum ",
    "namespace ",
    "template ",
    "typename ",
    "typedef ",
    "using ",
    "static ",
    "virtual ",
    "extern \"C\" ",
    "operator",
    "public:",
    "int ",
    "void ",
    "return ",
    "if ",
    "= 0",
    "= default",
    "= delete",
    "#if X\n",
    "#ifdef Y\n",
    "#else\n",
    "#endif\n",
    "#define Z(a) a\n",
    "::",
    "~",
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
    "=",
    "*",
    "&",
    "|",
    "?",
    ";",
    "\"",
    "'",
    "//",
    "/*",
    "*/",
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
    "1.5f",
    "0x1F",
    "...",
];

/// Whole declarations, so the random sources hold parts to check and not
/// only text no part parses out of.
const FRAGMENTS: &[&str] = &[
    "namespace n {\n",
    "}\n",
    "class A { public: void f() {} int g(); };\n",
    "struct B : A { B() = default; virtual ~B() = 0; };\n",
    "template <typename T> struct C { T t; T get() const { return t; } };\n",
    "int A::g() { return 1; }\n",
    "static int h(int x) { return x; }\n",
    "namespace { int i() { return 0; } }\n",
    "typedef struct { int a; } D;\n",
    "using E = int;\n",
    "enum F { G, H, };\n",
    "/** A comment. */\n",
    "#ifdef __cplusplus\nextern \"C\" {\n#endif\n",
    "bool operator==(const A&, const A&) { return true; }\n",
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
    for seed in 0..1_500 {
        let source = random_source(seed);
        for file in ["probe.c", "probe.cpp"] {
            let origin = format!("seed {seed} as {file}");
            let items = read_at(file, &source, Reading::Whole);
            assert_well_formed(&source, &items, &origin);
            parts += items.items().len();
            nested += items
                .items()
                .iter()
                .filter(|item| item.parent().is_some())
                .count();
        }
    }
    assert!(parts > 1_000, "the sources hold parts to check: {parts}");
    assert!(nested > 100, "and parts held by parts: {nested}");
}

/// A source with every kind of part and statement, and no string a line
/// break or a comment could land in.
const SPACED: &str = "\
#include <vector>

namespace shapes {

struct Point {
    int x;
    int y;
};

class Square : public Shape {
public:
    explicit Square(double side) : side_(side) {}
    double area(int scale) const override {
        if (scale > 1) {
            for (int i = 0; i < scale; i++) {
                side_ += i;
            }
        } else if (side_ > 0) {
            return side_;
        }
        switch (scale) {
            case 1: return side_;
            default: break;
        }
        return side_ * scale;
    }

private:
    double side_;
};

template <typename T, typename U>
std::vector<U> map(const std::vector<T>& xs, U (*f)(T)) {
    auto each = [&](T x) { return f(x); };
    return std::vector<U>{};
}

typedef struct {
    int low;
    int high;
} range_t;

enum Kind { SMALL, LARGE };

int Square::sides() const { return 4; }

}
";

/// `source` spaced otherwise, at random: blank lines between lines, a
/// comment at a line's end, spaces after a comma, and a line broken after
/// an opening bracket or a comma — none of which a C++ reader may read as a
/// change.
fn respaced(source: &str, seed: u64) -> String {
    let mut random = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut out = String::new();
    for line in source.lines() {
        let mut written = String::new();
        let directive = line.starts_with('#');
        for character in line.chars() {
            written.push(character);
            if !directive && matches!(character, ',' | '(' | '{') && random.below(3) == 0 {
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
fn scip_clang_is_handed_a_compile_database_of_the_sources_indexed_written_by_logos() {
    let indexer = Cpp
        .indexer()
        .expect("C and C++ have a compiler-grade indexer");
    let around = Surroundings::new("probe");
    let sources = [
        path("c/util.c"),
        path("c/util.h"),
        path("include/geo/shape.hpp"),
        path("src/Main.C"),
        path("src/quote\"d.cpp"),
        path("src/tmpl.tpp"),
    ];
    let invocation = Invocation {
        root: Path::new("/repo"),
        written: Path::new("/work/index.scip"),
        work: Path::new("/work"),
        around: &around,
        sources: &sources,
    };

    let files = (indexer.files)(&invocation);
    let arguments: Vec<String> = indexer
        .arguments_for(&invocation)
        .into_iter()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();

    let [(name, text)] = files.as_slice() else {
        panic!("one database: {files:?}");
    };
    assert_eq!(*name, "compile_commands.json");
    let flags = concat!(
        r#""-I","include","-iquote",".","-iquote","c","-iquote","include","#,
        r#""-iquote","src","-iquote","include/geo""#
    );
    assert_eq!(
        *text,
        format!(
            "[\n{}\n{}\n{}\n]\n",
            format_args!(
                r#"{{"directory":"/repo","file":"c/util.c","arguments":["clang",{flags},"-c","c/util.c"]}},"#
            ),
            format_args!(
                r#"{{"directory":"/repo","file":"src/Main.C","arguments":["clang++",{flags},"-c","src/Main.C"]}},"#
            ),
            format_args!(
                r#"{{"directory":"/repo","file":"src/quote\"d.cpp","arguments":["clang++",{flags},"-c","src/quote\"d.cpp"]}}"#
            ),
        )
    );
    let parsed: serde_json::Value = serde_json::from_str(text).expect("the database is JSON");
    assert_eq!(
        parsed.as_array().map(Vec::len),
        Some(3),
        "a header is compiled by none"
    );
    assert_eq!(
        arguments,
        [
            "--compdb-path",
            "/work/compile_commands.json",
            "--index-output-path",
            "/work/index.scip",
            "--no-progress-report",
        ]
    );
}

#[test]
fn a_function_or_type_of_scip_clangs_is_the_part_of_its_name_without_template_arguments() {
    let cases = [
        (". . . geo/total(f05e811774c51e79).", Some("total")),
        (". . . geo/Square#", Some("Square")),
        (". . . shapes/Box#`Box<T>`(9b289cee16747614).", Some("Box")),
        (
            ". . . shapes/Box#`~Box<T>`(ced63f7c635d850d).",
            Some("~Box"),
        ),
        (
            ". . . shapes/Square#`operator<`(f465ee3e9ba2c015).",
            Some("operator<"),
        ),
        (". . . geo/Square#side_.", None),
        (". . . geo/", None),
    ];

    for (written, part) in cases {
        assert_eq!(
            Cpp.defined_as(&symbol(written)).as_deref(),
            part,
            "{written}"
        );
    }
}

#[test]
fn an_include_and_a_macro_name_the_file_by_its_path_and_nothing_else_does() {
    let cases = [
        (
            ". . . `<file>/include/geo/shape.hpp`/",
            Some(("include/geo/shape.hpp", LinkKind::Imports)),
        ),
        (
            ". . . `c/util.h:7:9`!",
            Some(("c/util.h", LinkKind::References)),
        ),
        (
            ". . . `odd:name.h:7:9`!",
            Some(("odd:name.h", LinkKind::References)),
        ),
        (". . . `<file>/../outside.h`/", None),
        (". . . `/usr/include/stdio.h:12:9`!", None),
        (". . . geo/", None),
        (". . . std/__1/vector#", None),
    ];

    for (written, named) in cases {
        let found = Cpp.file_named(&symbol(written));
        assert_eq!(
            found.as_ref().map(|(path, kind)| (path.as_str(), *kind)),
            named,
            "{written}"
        );
    }
}

#[test]
fn a_function_named_outside_every_body_is_declared_there_and_a_type_is_used() {
    assert!(Cpp.declared_outside_functions(&symbol(". . . geo/total(f05e811774c51e79).")));
    assert!(!Cpp.declared_outside_functions(&symbol(". . . geo/Shape#")));
    assert!(!Cpp.declared_outside_functions(&symbol(". . . geo/Square#side_.")));
}

#[test]
fn a_name_no_file_defines_is_none_of_the_repositorys_but_a_member_its_type_has_unwritten() {
    let defined = |one: &Symbol| one.to_string() == ". . . geo/Square#";

    assert!(Cpp.guessed(&symbol(". . . std/__1/vector#"), &defined));
    assert!(Cpp.guessed(
        &symbol(". . . std/__1/vector#push_back(fe7a8a4d1eddb70)."),
        &defined
    ));
    assert!(!Cpp.guessed(&symbol(". . . geo/Square#"), &defined));
    assert!(!Cpp.guessed(
        &symbol(". . . geo/Square#`operator=`(10ef810a9c87e533)."),
        &defined
    ));
}

#[test]
fn a_root_json_cannot_name_is_handed_an_empty_database() {
    use std::os::unix::ffi::OsStrExt;

    let indexer = Cpp
        .indexer()
        .expect("C and C++ have a compiler-grade indexer");
    let around = Surroundings::new("probe");
    let sources = [path("src/main.cpp")];
    let invocation = Invocation {
        root: Path::new(std::ffi::OsStr::from_bytes(b"/repo/\xff")),
        written: Path::new("/work/index.scip"),
        work: Path::new("/work"),
        around: &around,
        sources: &sources,
    };

    let files = (indexer.files)(&invocation);

    assert_eq!(files, [("compile_commands.json", String::from("[]\n"))]);
}
