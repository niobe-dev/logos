// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! C# on the syntax tier: the `csshapes` fixture against the tables its
//! README holds, written by hand; what a part's name and hashes take in, on
//! small sources written for each case; and seeded random sources, read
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
use niobe_logos_syntax::{CSHARP_PARSER, CSharp, FileItems, Item, Language, Reading, Surroundings};

const FIXTURE: &str = "tests/fixtures/csshapes";

fn path(file: &str) -> RepoPath {
    RepoPath::new(file).expect("the test names a path inside the repository")
}

fn read_at(file: &str, source: &str, reading: Reading) -> FileItems {
    let place = CSharp.place(&path(file), &Surroundings::new("csshapes"));
    CSharp
        .read(source, &place, reading)
        .expect("a small source within the limit reads")
}

fn read_fixture(file: &str) -> FileItems {
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    read_at(file, &source, Reading::Whole)
}

/// `source` read as `Probe.cs`.
fn read(source: &str) -> FileItems {
    read_at("Probe.cs", source, Reading::Whole)
}

fn symbol(cell: &str) -> Symbol {
    Symbol::parse(cell).unwrap_or_else(|error| panic!("`{cell}` is a symbol: {error}"))
}

fn item<'a>(items: &'a FileItems, descriptors: &str) -> &'a Item {
    let wanted = symbol(&format!("nuget . . {descriptors}"));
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
                .strip_prefix("nuget . . ")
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
fn the_types_in_no_namespace_beside_statements_at_the_top_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("src/App/Program.cs");
}

#[test]
fn every_kind_of_type_and_member_in_a_block_namespace_is_that_written_by_hand() {
    the_nodes_are_those_written_by_hand("src/Geo/Shape.cs");
}

#[test]
fn a_file_scoped_namespaces_partial_and_file_classes_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("src/Geo/Square.Part.cs");
}

#[test]
fn constructors_operators_an_explicit_implementation_and_an_extension_block_are_written_by_hand() {
    the_nodes_are_those_written_by_hand("src/Odd.cs");
}

#[test]
fn each_line_range_maps_to_the_node_written_by_hand_and_the_second_part_of_twice_is_a_duplicate() {
    for file in ["src/Geo/Shape.cs", "src/Odd.cs"] {
        let read = read_fixture(file);
        for row in readme::table(FIXTURE, &format!("Lines of `{file}`")) {
            let (first, last) = readme::lines(&row[0]);
            let found = read
                .narrowest(first, last)
                .map(|item| item.symbol().to_string());
            let expected = (row[1] != "file").then(|| row[1].clone());
            assert_eq!(found, expected, "{file} lines {first}-{last}: {}", row[2]);
        }
        assert_eq!(read.unnamed(), 0, "{file}");
    }
    assert!(read_fixture("src/Geo/Shape.cs").duplicates().is_empty());
    assert_eq!(
        read_fixture("src/Odd.cs").duplicates(),
        [symbol("nuget . . Odd/Twice#")]
    );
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
fn a_cs_file_is_claimed_and_nothing_else() {
    assert!(CSharp.claims(&path("a.cs")));
    assert!(CSharp.claims(&path("src/A.Designer.cs")));
    for unclaimed in [
        "a.csx", "a.cshtml", "a.razor", "a.csproj", "a.fs", "a.vb", "a.cs.txt", "a.c",
    ] {
        assert!(!CSharp.claims(&path(unclaimed)), "{unclaimed}");
    }
}

/// The SHA-256 of the fixture's files stored one after another, in the
/// order the README lists them, under the parser version that stores them so.
const STORED: (&str, &str) = (
    "csharp/3",
    "sha256:46328f0c907a9e7db718d27d7bb30acbe174ed076c8583c313009fb3810fa5d4",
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
        (CSHARP_PARSER, hash.as_str()),
        STORED,
        "what a C# file is read into, or how it is stored, changed: raise CSHARP_PARSER, so that \
         an index stored by the old reader is read again, and write the new pair here"
    );
}

#[test]
fn a_reading_for_parts_alone_reads_the_same_parts_and_no_uses() {
    let file = "src/Geo/Shape.cs";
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
using System;

namespace Probe
{
    public struct Point
    {
        public int X, Y;
    }

    public class Shape
    {
        public int Moved(int by)
        {
            if (by > 0)
            {
                x += by;
            }
            return x;
        }

        public virtual int Area(int scale) => scale;
        public int Size { get; set; } = 1;

        private int Bump(int value) { return value + 1; }
        private int x = 0;
        int[] table = { 1, 2 };
    }

    public static class Squares
    {
        public static int Square(int side)
        {
            return side * side;
        }
    }

    public enum Kind { Small, Large }

    class Hidden { public int Tucked(int value) => value; }
}
";

const REFORMATTED: &str = "\
// A comment the original does not have.
using System;
namespace Probe {
    public struct Point {
        public int X,
            Y; // nor this
    }
    public class Shape {
        public int Moved(int by) {
            if (by > 0) { x += by; }


            return x;
        }
        public virtual int Area(
            int scale
        ) => scale;
        public int Size {
            get;
            set;
        } = 1;
        private int Bump(int value) {
            return value +
                1;
        }
        private int x = 0;
        int[] table = {
            1, 2,
        };
    }
    public static class Squares { public static int Square(int side) { return side*side; } }

    public enum Kind { Small, Large, }
    class Hidden {
        public int Tucked(int value) => value;
    }
}
";

#[test]
fn a_reformat_inside_lines_and_brackets_and_new_comments_change_no_hash() {
    let before = read(ORIGINAL);
    let after = read(REFORMATTED);
    assert_eq!(names(&before), names(&after));
    assert_eq!(before.items().len(), 11, "{:?}", names(&before));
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
        "                x += by;\n            }\n",
        "            }\n            x += by;\n",
    ));
    assert_ne!(
        item(&before, "Probe/Shape#Moved().").body_hash(),
        item(&after, "Probe/Shape#Moved().").body_hash()
    );
    assert_eq!(
        item(&before, "Probe/Squares#Square().").body_hash(),
        item(&after, "Probe/Squares#Square().").body_hash()
    );
}

#[test]
fn a_renamed_method_hashes_as_it_did_and_a_parameter_added_changes_its_signature() {
    let before = read(ORIGINAL);
    let renamed = read(&ORIGINAL.replace("int Square(", "int AreaOf("));
    let (old, new) = (
        item(&before, "Probe/Squares#Square()."),
        item(&renamed, "Probe/Squares#AreaOf()."),
    );
    assert_eq!(old.signature_hash(), new.signature_hash());
    assert_eq!(old.body_hash(), new.body_hash());
    assert_ne!(before.surface(), renamed.surface());
    let wider = read(&ORIGINAL.replace("Square(int side)", "Square(int side, int by)"));
    assert_ne!(
        old.signature_hash(),
        item(&wider, "Probe/Squares#Square().").signature_hash()
    );
    let point = read(&ORIGINAL.replace("struct Point", "struct Place"));
    assert_eq!(
        item(&before, "Probe/Point#").signature_hash(),
        item(&point, "Probe/Place#").signature_hash()
    );
}

#[test]
fn what_another_file_can_use_changed_changes_the_surface_and_what_it_cannot_does_not() {
    let before = read(ORIGINAL);
    let changed = [
        ORIGINAL.replace("Square(int side)", "Square(long side)"),
        ORIGINAL.replace("public int X, Y;", "public long X, Y;"),
        ORIGINAL.replace("Area(int scale)", "Area(long scale)"),
        ORIGINAL.replace("Small, Large", "Small, Medium, Large"),
        ORIGINAL.replace("public int Size", "public long Size"),
        ORIGINAL.replace(
            "public int Tucked(int value)",
            "public int Tucked(long value)",
        ),
        ORIGINAL.replace("namespace Probe", "namespace Probe.Inner"),
        ORIGINAL.replace("using System;", "global using System;"),
    ];
    let unchanged = [
        ORIGINAL.replace("side * side", "side * 2"),
        ORIGINAL.replace("return value + 1;", "return value + 2;"),
        ORIGINAL.replace("int Bump(int value)", "int Bump(long value)"),
        ORIGINAL.replace("private int x = 0;", "private long x = 0;"),
        ORIGINAL.replace("int[] table = { 1, 2 };", "long[] table = { 1, 2, 3 };"),
        ORIGINAL.replace("{ get; set; } = 1;", "{ get; set; } = 2;"),
        ORIGINAL.replace("using System;", "using System.IO;"),
        ORIGINAL.replace("class Hidden", "file class Hidden"),
    ];
    for source in &changed {
        assert_ne!(before.surface(), read(source).surface(), "{source}");
    }
    for source in &unchanged[..unchanged.len() - 1] {
        assert_eq!(before.surface(), read(source).surface(), "{source}");
    }
    let hidden = read(&unchanged[unchanged.len() - 1]);
    let tucked = read(&unchanged[unchanged.len() - 1].replace(
        "public int Tucked(int value)",
        "public int Tucked(long value)",
    ));
    assert_eq!(
        hidden.surface(),
        tucked.surface(),
        "a `file` class is seen by no other file"
    );
}

#[test]
fn a_member_with_no_modifier_is_seen_in_an_interface_and_not_in_a_class() {
    let class = "class C { int M(int a) => a; }\n";
    let interface = "interface I { int M(int a); }\n";
    assert_eq!(
        read(class).surface(),
        read(&class.replace("int a", "long a")).surface()
    );
    assert_ne!(
        read(interface).surface(),
        read(&interface.replace("int a", "long a")).surface()
    );
    let nested = "class C { class N { public void M() {} } }\n";
    assert_eq!(
        read(nested).surface(),
        read(&nested.replace("void M()", "int M()")).surface(),
        "a nested class with no modifier is private"
    );
}

#[test]
fn overloads_are_numbered_in_the_order_written_within_their_type() {
    let read = read(
        "namespace N {\nclass A {\n  void F() {}\n  A() {}\n  void F(int x) {}\n  A(int x) {}\n  \
         class B { void F() {} }\n  void F(long x) {}\n  int G() => 0;\n}\n}\n",
    );
    assert_eq!(
        names(&read),
        [
            "N/A#",
            "N/A#F().",
            "N/A#`.ctor`().",
            "N/A#F(+1).",
            "N/A#`.ctor`(+1).",
            "N/A#B#",
            "N/A#B#F().",
            "N/A#F(+2).",
            "N/A#G().",
        ]
    );
}

#[test]
fn a_generic_type_is_named_with_its_type_parameters_apart_from_a_type_of_its_name() {
    let read = read(
        "class Pair<T> { void Go() {} }\nclass Pair { void Go() {} }\n\
         class Map<K, V> { class Entry<E> {} }\ninterface IBox<out T> {}\n",
    );
    assert_eq!(
        names(&read),
        [
            "`Pair<T>`#",
            "`Pair<T>`#Go().",
            "Pair#",
            "Pair#Go().",
            "`Map<K,V>`#",
            "`Map<K,V>`#`Entry<E>`#",
            "`IBox<T>`#",
        ]
    );
    assert!(read.duplicates().is_empty());
}

#[test]
fn indexers_of_one_type_are_numbered_as_overloads_are() {
    let read = read(
        "class C {\n  int this[int i] => i;\n  int this[string s] => 0;\n  int this[int i, int j] => i;\n}\n",
    );
    assert_eq!(
        names(&read),
        ["C#", "C#`this[]`().", "C#`this[]`(+1).", "C#`this[]`(+2)."]
    );
}

#[test]
fn namespaces_nest_by_every_name_whether_blocks_or_the_rest_of_the_file() {
    let blocks = read("namespace A.B { namespace C { class D {} } class E {} }\nclass F {}\n");
    assert_eq!(names(&blocks), ["A/B/C/D#", "A/B/E#", "F#"]);
    let scoped = read("using X;\nnamespace A.B;\nclass D { void M() {} }\nclass E {}\n");
    assert_eq!(names(&scoped), ["A/B/D#", "A/B/D#M().", "A/B/E#"]);
}

#[test]
fn operators_conversions_finalizers_and_static_constructors_are_named_as_dotnet_names_them() {
    let read = read(
        "struct S {\n  static S() {}\n  ~S() {}\n  public static S operator +(S a) => a;\n  \
         public static S operator +(S a, S b) => a;\n  public static S operator checked +(S a, S b) => a;\n  \
         public static bool operator true(S a) => true;\n  public static S operator >>>(S a, int b) => a;\n  \
         public void operator +=(S b) {}\n  public static implicit operator int(S s) => 0;\n  \
         public static explicit operator checked long(S s) => 0;\n}\n",
    );
    assert_eq!(
        names(&read),
        [
            "S#",
            "S#`.cctor`().",
            "S#Finalize().",
            "S#op_UnaryPlus().",
            "S#op_Addition().",
            "S#op_CheckedAddition().",
            "S#op_True().",
            "S#op_UnsignedRightShift().",
            "S#op_AdditionAssignment().",
            "S#op_Implicit().",
            "S#op_CheckedExplicit().",
        ]
    );
}

#[test]
fn properties_events_with_accessors_and_indexers_are_functions_and_fields_and_field_events_are_not()
{
    let read = read(
        "class C {\n  int f = 1;\n  const int K = 2;\n  event System.Action E1;\n  \
         event System.Action E2 { add {} remove {} }\n  int P { get; set; }\n  int Q => f;\n  \
         int this[int i] => i;\n}\n",
    );
    assert_eq!(
        names(&read),
        ["C#", "C#E2.", "C#P.", "C#Q.", "C#`this[]`()."]
    );
    assert!(
        read.items()
            .iter()
            .skip(1)
            .all(|item| item.kind() == NodeKind::Function)
    );
}

#[test]
fn an_explicit_implementation_is_named_by_its_interface_as_written() {
    let read = read(
        "class C : System.IDisposable, I<int> {\n  void System.IDisposable.Dispose() {}\n  \
         int I<int>.Value => 1;\n  void Dispose() {}\n}\n",
    );
    assert_eq!(
        names(&read),
        [
            "C#",
            "C#`System.IDisposable.Dispose`().",
            "C#`I<int>.Value`.",
            "C#Dispose().",
        ]
    );
}

#[test]
fn an_extension_blocks_members_are_its_classes_numbered_among_them() {
    let read = read(
        "static class E {\n  static int Len(string s) => s.Length;\n  extension(string s) {\n    \
         public int Len() => s.Length;\n    public bool Blank => s.Length == 0;\n  }\n  \
         extension<T>(T[] xs) { public int Len() => xs.Length; }\n}\n",
    );
    assert_eq!(
        names(&read),
        ["E#", "E#Len().", "E#Len(+1).", "E#Blank.", "E#Len(+2)."]
    );
}

#[test]
fn a_partial_class_in_two_files_is_a_part_of_each() {
    let first = read_at(
        "A.cs",
        "namespace N;\npartial class C { void A() {} }\n",
        Reading::Whole,
    );
    let second = read_at(
        "B.cs",
        "namespace N;\npartial class C { void B() {} }\n",
        Reading::Whole,
    );
    assert_eq!(names(&first), ["N/C#", "N/C#A()."]);
    assert_eq!(names(&second), ["N/C#", "N/C#B()."]);
}

#[test]
fn a_comment_directly_above_and_a_doc_comment_are_in_the_span_and_one_a_blank_line_away_is_not() {
    let read = read(
        "// far\n\n/// <summary>\n/// Near.\n/// </summary>\n[Obsolete]\nclass C {\n  // close\n  \
         void M() {}\n\n  // away\n\n  void N() {}\n}\n",
    );
    assert_eq!(item(&read, "C#").span().first_line(), 3);
    assert_eq!(item(&read, "C#M().").span().first_line(), 8);
    assert_eq!(item(&read, "C#N().").span().first_line(), 13);
}

#[test]
fn a_file_that_does_not_parse_still_names_what_it_can() {
    let read = read("class Whole {\n  int A() { return 1; }\n}\n\nclass Broken {\n  void B( {\n");
    assert!(
        names(&read).iter().any(|name| name == "Whole#A()."),
        "{:?}",
        names(&read)
    );
}

#[test]
fn a_namespace_nested_deeper_than_a_symbol_holds_names_nothing_and_says_so() {
    let deep = format!(
        "namespace {} {{ class C {{}} }}\n",
        vec!["N"; 200].join(".")
    );
    let read = read(&deep);
    assert!(read.items().is_empty());
    assert_eq!(read.unnamed(), 1);
}

/// What the random sources are written from: C#'s keywords, the brackets,
/// quotes and separators it reads declarations by, the preprocessor's
/// lines, and characters of every width.
const PIECES: &[&str] = &[
    "class ",
    "struct ",
    "interface ",
    "enum ",
    "record ",
    "delegate ",
    "namespace ",
    "partial ",
    "static ",
    "public ",
    "private ",
    "file ",
    "operator ",
    "implicit ",
    "explicit ",
    "extension",
    "this",
    "get",
    "set",
    "event ",
    "int ",
    "void ",
    "return ",
    "if ",
    "=>",
    "#if X\n",
    "#else\n",
    "#endif\n",
    "#region R\n",
    "#endregion\n",
    "a",
    "B",
    "_",
    "@",
    "$\"",
    "\"\"\"",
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
    "?",
    ";",
    "\"",
    "'",
    "//",
    "///",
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
    "1.5f",
    "0x1F",
];

/// Whole declarations, so the random sources hold parts to check and not
/// only text no part parses out of.
const FRAGMENTS: &[&str] = &[
    "namespace N {\n",
    "}\n",
    "namespace M;\n",
    "class A { public void F() {} int G() => 1; }\n",
    "struct B { B(int x) {} ~B() {} int this[int i] => i; }\n",
    "interface I { void F(); int P { get; } }\n",
    "record R(int X) { public int Y => X; }\n",
    "enum E { G, H, }\n",
    "delegate void D(int x);\n",
    "static class S { extension(string s) { public int L() => 1; } }\n",
    "class O { public static O operator +(O a, O b) => a; }\n",
    "/// <summary>Doc.</summary>\n",
    "[Attr]\n",
    "var x = 1;\n",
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
using System;

namespace Shapes
{
    public struct Point
    {
        public int X;
        public int Y;
    }

    public class Square : Shape
    {
        public Square(double side) : base(side) { this.side = side; }
        public override double Area(int scale)
        {
            if (scale > 1)
            {
                for (int i = 0; i < scale; i++)
                {
                    side += i;
                }
            }
            else if (side > 0)
            {
                return side;
            }
            switch (scale)
            {
                case 1: return side;
                default: break;
            }
            Func<int, int> each = x => x + 1;
            return side * scale;
        }
        public double Side { get => side; set { side = value; } }
        private double side;
    }

    public enum Kind { Small, Large }

    public record Size(int Width, int Height);
}
";

/// `source` spaced otherwise, at random: blank lines between lines, a
/// comment at a line's end, spaces after a comma, and a line broken after
/// an opening bracket or a comma — none of which a C# reader may read as a
/// change.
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
