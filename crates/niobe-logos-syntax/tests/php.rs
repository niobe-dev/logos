// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! PHP on the syntax tier: the `phpshapes` fixture against the tables its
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
use niobe_logos_core::{LinkKind, RepoPath, Symbol};
use niobe_logos_syntax::{
    FileItems, Item, Language, Languages, PHP_PARSER, Php, Reading, Surroundings,
};

const FIXTURE: &str = "tests/fixtures/phpshapes";

fn path(file: &str) -> RepoPath {
    RepoPath::new(file).expect("the test names a path inside the repository")
}

/// The fixture's surroundings: every `composer.json` its README lists,
/// with the name each holds, read as the index reads them.
fn surroundings() -> Surroundings {
    let listed: Vec<RepoPath> = readme::table(FIXTURE, "Manifests")
        .iter()
        .map(|row| path(&row[0]))
        .collect();
    let read = |file: &RepoPath| fs::read_to_string(Path::new(FIXTURE).join(file.as_str())).ok();
    let mut around = Surroundings::new("phpshapes");
    for (file, package) in Languages::built_in().read_manifests(&listed, read) {
        around.add(&file, package);
    }
    around
}

fn read_fixture(file: &str) -> FileItems {
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = Php.place(&path(file), &surroundings());
    Php.read(&source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

/// `source` read as `Probe.php`, after the opening tag, in no package.
fn read(source: &str) -> FileItems {
    let place = Php.place(&path("Probe.php"), &Surroundings::new("probe"));
    Php.read(&format!("<?php\n{source}"), &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

fn symbol(cell: &str) -> Symbol {
    Symbol::parse(cell).unwrap_or_else(|error| panic!("`{cell}` is a symbol: {error}"))
}

fn item<'a>(items: &'a FileItems, descriptors: &str) -> &'a Item {
    let wanted = symbol(&format!("composer . . {descriptors}"));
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

/// The names read from `source`, each without the `composer . . ` every
/// one of them opens with.
fn short_names(source: &str) -> Vec<String> {
    names(&read(source))
        .into_iter()
        .map(|name| name.trim_start_matches("composer . . ").to_owned())
        .collect()
}

/// A node as the tables write it: its symbol, kind, parent and lines.
type Row = (
    Symbol,
    niobe_logos_core::NodeKind,
    Option<Symbol>,
    (usize, usize),
);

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
fn each_composer_json_names_its_package_as_written_by_hand() {
    let around = surroundings();
    for row in readme::table(FIXTURE, "Manifests") {
        let folder = row[0]
            .rsplit_once('/')
            .map_or("", |(folder, _)| folder)
            .to_owned();
        assert_eq!(
            around.at(&folder, "composer.json"),
            Some(Some(row[1].as_str())),
            "{}",
            row[0]
        );
    }
}

#[test]
fn each_file_is_in_the_package_of_the_nearest_composer_json_with_no_module() {
    for row in readme::table(FIXTURE, "Files") {
        let read = read_fixture(&row[0]);
        assert_eq!(read.package(), row[1], "{}", row[0]);
        assert!(read.module().is_empty(), "{}", row[0]);
    }
}

#[test]
fn an_interface_a_trait_an_enum_and_their_methods_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("src/Shapes/Shape.php");
}

#[test]
fn classes_their_methods_and_an_abstract_one_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("src/Shapes/Square.php");
}

#[test]
fn a_guarded_function_and_one_with_a_function_in_its_body_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("src/helpers.php");
}

#[test]
fn braced_namespaces_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("packages/util/src/Legacy.php");
}

#[test]
fn functions_between_html_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("templates/page.php");
}

#[test]
fn each_line_range_maps_to_the_node_written_by_hand() {
    for file in ["src/Shapes/Square.php", "src/helpers.php"] {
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
}

#[test]
fn a_dot_php_file_is_claimed_by_php_and_a_blade_template_is_not() {
    assert!(Php.claims(&path("src/A.php")));
    assert!(Php.claims(&path("src/blade.php")));
    assert!(!Php.claims(&path("src/A.phtml")));
    assert!(!Php.claims(&path("views/welcome.blade.php")));
    assert!(!Php.claims(&path("views/welcome.Blade.php")));
    assert_eq!(
        Languages::built_in()
            .of(&path("src/A.php"))
            .map(Language::name),
        Some("PHP")
    );
}

#[test]
fn a_composer_json_names_a_package_only_where_its_name_is_a_string_a_symbol_holds() {
    let package = Php.manifests()[0].package;
    assert_eq!(
        package("{\"name\": \"acme/shapes\"}"),
        Some("acme/shapes".to_owned())
    );
    for text in [
        "{}",
        "{\"name\": 1}",
        "{\"name\": \"\"}",
        "{\"name\": \"a b\"}",
        "{\"name\": \"a\\nb\"}",
        "not json",
    ] {
        assert_eq!(package(text), None, "{text}");
    }
    let place = Php.place(&path("src/A.php"), &Surroundings::new("repo"));
    assert_eq!(place.package(), ".", "no composer.json names one");
}

/// The SHA-256 of the fixture's files stored one after another, in the
/// order the README lists them, under the parser version that stores them so.
const STORED: (&str, &str) = (
    "php/4",
    "sha256:49ec85211d0076c0b097cc8394945503259ab432b53b9c181a9f778875713b91",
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
        (PHP_PARSER, hash.as_str()),
        STORED,
        "what a PHP file is read into, or how it is stored, changed: raise PHP_PARSER, so that an \
         index stored by the old reader is read again, and write the new pair here"
    );
}

const ORIGINAL: &str = "\
namespace App;

class Point
{
    private int $x = 0;

    public function __construct(int $x, int $y)
    {
        $this->x = $x;
    }

    public function movedBy(int $step): self
    {
        if ($step > 0) {
            $this->x += $step;
        }
        $z = $this->x;
        return $this;
    }

    public function area(int $side): int { return $side * $side; }

    public static function origin(): self
    {
        return new self(0, 0);
    }

    private function hidden(): void {}
}

function bump(int $value): int
{
    return $value + 1;
}

interface Namer
{
    public function name(): string;
}
";

const REFORMATTED: &str = "\
// A comment the original does not have.
namespace App;
class Point {
    private int $x = 0; // nor this
    public function __construct(
        int $x,
        int $y,
    ) {
        $this->x = $x;
    }
    public function movedBy(int $step): self {
        if ($step > 0) { $this->x += $step; }


        $z = $this->x;
        return $this;
    }
    public function area(int $side): int
    {
        return $side*$side;
    }

    public static function origin(): self
    {
        return new self(0,
                        0,);
    }
    private function hidden(): void
    {
    }
}
function bump(
    int $value
): int {
    return $value +
        1;
}

interface Namer { public function name(): string; }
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
    let moved = read(&ORIGINAL.replace(
        "            $this->x += $step;\n        }\n",
        "        }\n        $this->x += $step;\n",
    ));
    assert_ne!(
        item(&before, "App/Point#movedBy().").body_hash(),
        item(&moved, "App/Point#movedBy().").body_hash()
    );
    assert_ne!(
        item(&before, "App/Point#").body_hash(),
        item(&moved, "App/Point#").body_hash(),
        "a class's body is its members"
    );
    assert_eq!(
        item(&before, "App/Point#area().").body_hash(),
        item(&moved, "App/Point#area().").body_hash()
    );
    assert_eq!(
        item(&before, "App/Point#").signature_hash(),
        item(&moved, "App/Point#").signature_hash()
    );
}

#[test]
fn a_renamed_method_hashes_as_it_did_and_a_parameter_added_changes_its_signature() {
    let before = read(ORIGINAL);
    let renamed = read(&ORIGINAL.replace("function area(", "function square("));
    let (old, new) = (
        item(&before, "App/Point#area()."),
        item(&renamed, "App/Point#square()."),
    );
    assert_eq!(old.signature_hash(), new.signature_hash());
    assert_eq!(old.body_hash(), new.body_hash());
    assert_ne!(before.surface(), renamed.surface());
    let wider = read(&ORIGINAL.replace("area(int $side)", "area(int $side, int $by)"));
    assert_ne!(
        old.signature_hash(),
        item(&wider, "App/Point#area().").signature_hash()
    );
}

#[test]
fn a_signature_seen_outside_changes_the_surface_and_a_private_one_or_a_body_does_not() {
    let before = read(ORIGINAL);
    let method = read(&ORIGINAL.replace("area(int $side)", "area(float $side)"));
    let returned =
        read(&ORIGINAL.replace("movedBy(int $step): self", "movedBy(int $step): static"));
    let interface = read(&ORIGINAL.replace("name(): string;", "name(): ?string;"));
    let function = read(&ORIGINAL.replace("bump(int $value)", "bump(float $value)"));
    let namespace = read(&ORIGINAL.replace("namespace App;", "namespace App\\Geometry;"));
    let property_type = read(&ORIGINAL.replace("private int $x = 0;", "public int $x = 0;"));
    let private = read(&ORIGINAL.replace("hidden(): void", "hidden(): int"));
    let property = read(&ORIGINAL.replace("private int $x = 0;", "private float $x = 0;"));
    let default = read(&ORIGINAL.replace("$x = 0;", "$x = 1;"));
    let body = read(&ORIGINAL.replace("$side * $side", "$side * 2"));
    let local = read(&ORIGINAL.replace("$z = $this->x;", "$w = $this->x;"));
    for changed in [
        &method,
        &returned,
        &interface,
        &function,
        &namespace,
        &property_type,
    ] {
        assert_ne!(before.surface(), changed.surface());
    }
    for unchanged in [&private, &property, &default, &body, &local] {
        assert_eq!(before.surface(), unchanged.surface());
    }
}

#[test]
fn a_constant_a_case_a_trait_used_and_a_public_property_are_on_the_surface() {
    let source = "class A\n{\n    use T;\n    public const N = 1;\n    public $p = 1;\n}\n\
                  enum E { case X; }\n";
    let before = read(source);
    for (old, new) in [
        ("use T;", "use U;"),
        ("const N = 1;", "const N = 2;"),
        ("public $p", "public $q"),
        ("case X;", "case Y;"),
    ] {
        assert_ne!(
            before.surface(),
            read(&source.replace(old, new)).surface(),
            "{old}"
        );
    }
    assert_eq!(
        before.surface(),
        read(&source.replace("$p = 1", "$p = 2")).surface(),
        "a property's default value"
    );
}

#[test]
fn each_namespace_statement_names_what_follows_it_and_a_braced_one_what_it_holds() {
    assert_eq!(
        short_names(
            "function a() {}\nnamespace B;\nfunction b() {}\nclass C { function c() {} }\n\
             namespace D\\E;\nfunction d() {}\n"
        ),
        ["a().", "B/b().", "B/C#", "B/C#c().", "D/E/d()."]
    );
    assert_eq!(
        short_names("namespace A { function a() {} }\nnamespace { function g() {} }\n"),
        ["A/a().", "g()."]
    );
}

#[test]
fn a_declaration_in_an_if_at_the_top_is_read_and_one_in_a_function_or_a_closure_is_not() {
    assert_eq!(
        short_names(
            "if (a()) {\n    function f() {}\n} elseif (b()) {\n    class K {}\n} else {\n    \
             if (c()) { function g() {} }\n}\nif (d()):\n    function h() {}\nendif;\n\
             function outer() {\n    function inner() {}\n    $c = function () {};\n    \
             $o = new class { function m() {} };\n}\n"
        ),
        ["f().", "K#", "g().", "h().", "outer()."]
    );
    assert_eq!(
        read("if (a()) { function f() {} } else { function f() {} }\n").duplicates(),
        [symbol("composer . . f().")],
        "one function declared in two branches"
    );
}

#[test]
fn a_declaration_in_ifs_nested_past_the_deepest_block_is_no_part() {
    let nested = |depth: usize| {
        format!(
            "{}function deep() {{}}{}\n",
            "if (1) { ".repeat(depth),
            " }".repeat(depth)
        )
    };
    assert_eq!(
        short_names(&nested(16)),
        ["deep()."],
        "an `if` and its block are two deep"
    );
    assert!(short_names(&nested(17)).is_empty());
    assert!(
        read(&nested(5_000)).items().is_empty(),
        "and blocks nested without end are read without using up the stack"
    );
}

#[test]
fn properties_constants_and_cases_are_no_parts_and_a_trait_and_an_enum_are_types() {
    assert_eq!(
        short_names(
            "class A {\n    const C = 1;\n    public int $p = 1;\n    \
             public function __construct(private int $q) {}\n}\n\
             trait T { abstract public function t(): void; }\n\
             enum E: int { case X = 1; public function e(): int { return 1; } }\n"
        ),
        ["A#", "A#__construct().", "T#", "T#t().", "E#", "E#e()."]
    );
}

#[test]
fn a_comment_directly_above_is_in_the_span_and_an_attribute_is_in_it() {
    let close = read("/** Squares. */\nclass A {}\n");
    let apart = read("/** Squares. */\n\nclass A {}\n");
    assert_eq!(item(&close, "A#").span().first_line(), 2);
    assert_eq!(item(&apart, "A#").span().first_line(), 4);
    let attributed = read("#[Pure]\nfunction f(): int { return 1; }\n");
    assert_eq!(item(&attributed, "f().").span().first_line(), 2);
    let method = read(
        "class A {\n    // Why.\n    public function run(int $x): int\n    {\n        return $x;\n    }\n}\n",
    );
    let run = item(&method, "A#run().");
    assert_eq!(run.span().first_line(), 3);
    assert_eq!(run.signature(), "public function run(int $x): int");
}

#[test]
fn the_text_around_php_tags_is_read_as_the_files_own() {
    let before = read("function f() {}\n?>\n<p>a</p>\n<?php function g() {} ?>\n");
    assert_eq!(names(&before), ["composer . . f().", "composer . . g()."]);
    let text = read("function f() {}\n?>\n<p>b</p>\n<?php function g() {} ?>\n");
    assert_eq!(
        before.surface(),
        text.surface(),
        "the page's text is no declaration"
    );
}

#[test]
fn declarations_the_grammar_wraps_in_an_error_are_still_read() {
    assert_eq!(
        short_names("{ {\nfunction g() {}\nclass A { function a() {} }\n"),
        ["g().", "A#", "A#a()."],
        "declarations after unclosed braces, which the grammar wraps in an error"
    );
    let read =
        read("function broken( {\n\nclass A { function a() {} }\n\nfunction f() { return 1; }\n");
    assert!(
        names(&read).iter().any(|name| name.ends_with(" f().")),
        "{:?}",
        names(&read)
    );
}

/// What the random sources are written from: PHP's keywords and the
/// brackets, quotes and separators it reads declarations by, and
/// characters of every width.
const PIECES: &[&str] = &[
    "<?php ",
    "?>",
    "<?= ",
    "namespace ",
    "class ",
    "interface ",
    "trait ",
    "enum ",
    "function ",
    "fn ",
    "public ",
    "private ",
    "protected ",
    "static ",
    "abstract ",
    "final ",
    "const ",
    "case ",
    "use ",
    "new ",
    "return ",
    "if ",
    "else ",
    "elseif ",
    "endif",
    "$",
    "a",
    "B",
    "_",
    "\\",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    "#[",
    ":",
    ",",
    ".",
    "->",
    "=>",
    "=",
    "?",
    ";",
    "\"",
    "'",
    "<<<EOT\n",
    "\nEOT",
    "//",
    "#",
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
    "1.5",
    "0x1F",
];

/// Whole declarations, so the random sources hold parts to check and not
/// only text no part parses out of.
const FRAGMENTS: &[&str] = &[
    "namespace App\\Shapes;\n",
    "class A { public function f() {} }\n",
    "final class B extends A implements C {\n    private int $b = 1;\n    public function g(int $x, $y = []): self { return $this; }\n    public static function h(): ?B { return null; }\n}\n",
    "interface C { public function i(): int; }\n",
    "trait D { use E; abstract protected function j(): void; }\n",
    "enum F: string { case K = 'k'; public function l(): string { return $this->value; } }\n",
    "if (!function_exists('m')) { function m() {} }\n",
    "function n(int ...$a): int { return array_sum($a); }\n",
    "namespace G { class H {} }\n",
    "$o = new class { public function p() {} };\n",
    "/** A comment. */\n",
    "?>\n<p><?= $q ?></p>\n<?php\n",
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
        assert_well_formed(&format!("<?php\n{source}"), &items, &origin);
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
namespace App\\Shapes;

final class Square extends Shape implements Named
{
    use Labelled;

    private float $side = 1.0;

    public function __construct(float $side, string $name)
    {
        $this->side = $side;
    }

    public function area(int $scale): float
    {
        $total = $this->side;
        if ($scale > 1) {
            for ($i = 0; $i < $scale; $i++) {
                $total += $i;
            }
        } elseif ($this->side > 0) {
            return $this->side;
        }
        switch ($scale) {
            case 1: return $this->side;
            default: break;
        }
        return $total * $scale;
    }

    public static function unit(): self
    {
        return new self(1, 'unit');
    }
}

function helper(int $a, int $b): int
{
    $each = $a + $b;
    return $each;
}
";

/// `source` spaced otherwise, at random: blank lines between lines, a
/// comment at a line's end, spaces after a comma, and a line broken after
/// an opening bracket or a comma — none of which a PHP reader may read as a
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
            out.push_str(if random.below(2) == 0 {
                "  // a note"
            } else {
                "  # a note"
            });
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
    let file = "src/Shapes/Square.php";
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let place = Php.place(&path(file), &surroundings());
    let parts = Php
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
fn php_has_no_compiler_grade_indexer() {
    assert!(Php.indexer().is_none());
}
