// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! TypeScript and JavaScript on the syntax tier: the `tsshapes` fixture, a
//! repository of two packages, against the tables its README holds, written
//! by hand; what a part's hashes take in, on small sources written for each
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
    FileItems, Item, JAVASCRIPT_PARSER, JavaScript, Language, Languages, Reading, Root, Rule,
    Surroundings, TYPESCRIPT_PARSER, TypeScript,
};

const FIXTURE: &str = "tests/fixtures/tsshapes";

fn path(file: &str) -> RepoPath {
    RepoPath::new(file).expect("the test names a path inside the repository")
}

/// Every file the fixture holds, by its path from the fixture's root, as a
/// repository's listing names them.
fn listing() -> Vec<RepoPath> {
    fn walk(root: &Path, folder: &Path, found: &mut Vec<RepoPath>) {
        let entries = fs::read_dir(folder).expect("the fixture's folders are checked in");
        for entry in entries {
            let entry = entry.expect("a folder's entry reads");
            let at = entry.path();
            if at.is_dir() {
                walk(root, &at, found);
            } else {
                let relative = at.strip_prefix(root).expect("below the root");
                found.push(path(
                    relative.to_str().expect("the fixture's names are UTF-8"),
                ));
            }
        }
    }
    let mut found = Vec::new();
    walk(Path::new(FIXTURE), Path::new(FIXTURE), &mut found);
    found.sort();
    found
}

/// The fixture's surroundings: its root read as `tsshapes`, and every
/// `package.json` it lists with the name each holds.
fn surroundings() -> Surroundings {
    let mut around = Surroundings::new("tsshapes");
    let read = |file: &RepoPath| fs::read_to_string(Path::new(FIXTURE).join(file.as_str())).ok();
    for (file, package) in Languages::built_in().read_manifests(&listing(), read) {
        around.add(&file, package);
    }
    around
}

fn read_fixture(file: &str) -> FileItems {
    let source =
        fs::read_to_string(Path::new(FIXTURE).join(file)).expect("the source is checked in");
    let file = path(file);
    let languages = Languages::built_in();
    let language = languages
        .of(&file)
        .expect("a TypeScript or JavaScript file");
    let place = language.place(&file, &surroundings());
    language
        .read(&source, &place, Reading::Whole)
        .expect("a small source within the limit reads")
}

fn read_as(source: &str, file: &str) -> FileItems {
    let file = path(file);
    let around = Surroundings::new("probe");
    let languages = Languages::built_in();
    let language = languages
        .of(&file)
        .expect("a TypeScript or JavaScript file");
    language
        .read(source, &language.place(&file, &around), Reading::Whole)
        .expect("a small source within the limit reads")
}

fn read(source: &str) -> FileItems {
    read_as(source, "probe.ts")
}

fn symbol(cell: &str) -> Symbol {
    Symbol::parse(cell).unwrap_or_else(|error| panic!("`{cell}` is a symbol: {error}"))
}

fn item<'a>(items: &'a FileItems, descriptors: &str) -> &'a Item {
    let wanted = symbol(&format!("npm . . `probe.ts`/{descriptors}"));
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
fn each_file_is_in_the_package_and_module_written_by_hand() {
    let languages = Languages::built_in();
    for row in readme::table(FIXTURE, "Files") {
        let language = languages.of(&path(&row[0])).expect("a language claims it");
        assert_eq!(language.name(), row[1], "{}", row[0]);
        let read = read_fixture(&row[0]);
        assert_eq!(read.package(), row[2], "{}", row[0]);
        let module: Vec<&str> = row[3].split('/').collect();
        assert_eq!(read.module(), module.as_slice(), "{}", row[0]);
    }
}

#[test]
fn each_package_json_names_the_package_written_by_hand() {
    let read = |file: &RepoPath| fs::read_to_string(Path::new(FIXTURE).join(file.as_str())).ok();
    let found: Vec<(String, Option<String>)> = Languages::built_in()
        .read_manifests(&listing(), read)
        .into_iter()
        .map(|(file, package)| (file.as_str().to_owned(), package))
        .collect();
    let mut expected: Vec<(String, Option<String>)> = readme::table(FIXTURE, "Manifests")
        .into_iter()
        .map(|row| {
            let package = (row[1] != "none").then(|| row[1].clone());
            (row[0].clone(), package)
        })
        .collect();
    expected.sort();
    let mut found = found;
    found.sort();
    assert_eq!(found, expected);
}

#[test]
fn a_typescript_files_types_members_overloads_and_namespaces_are_those_written_by_hand() {
    the_nodes_are_those_written_by_hand("packages/geometry/src/shapes/square.ts");
}

#[test]
fn each_dialects_nodes_are_those_written_by_hand() {
    for file in [
        "packages/geometry/src/index.ts",
        "packages/geometry/src/view.tsx",
        "packages/geometry/src/esm.mts",
        "packages/geometry/src/cjs.cts",
        "packages/report/lib/report.js",
        "packages/report/lib/legacy.cjs",
        "packages/report/lib/mod.mjs",
        "packages/report/lib/card.jsx",
        "packages/nameless/index.ts",
        "tools/build.js",
    ] {
        the_nodes_are_those_written_by_hand(file);
    }
}

#[test]
fn an_interface_declared_twice_is_counted_as_a_duplicate_and_a_method_named_by_a_number_as_unnamed()
{
    let file = "packages/geometry/src/shapes/square.ts";
    let expected: Vec<Symbol> = readme::table(FIXTURE, &format!("Duplicates of `{file}`"))
        .iter()
        .map(|row| symbol(&row[0]))
        .collect();
    let read = read_fixture(file);
    assert_eq!(read.duplicates(), expected.as_slice());
    assert_eq!(read.unnamed(), 1);
    assert!(
        read_fixture("packages/report/lib/report.js")
            .duplicates()
            .is_empty()
    );
}

#[test]
fn each_line_range_maps_to_the_node_written_by_hand() {
    for file in [
        "packages/geometry/src/shapes/square.ts",
        "packages/report/lib/report.js",
        "packages/report/lib/legacy.cjs",
    ] {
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

/// The SHA-256 of the fixture's files of each language stored one after
/// another, in the order the README lists them, under the parser version
/// that stores them so.
const STORED: [(&str, &str); 2] = [
    (
        "typescript/7",
        "sha256:3fe71c8484c86a1f036e8ec4753cda122f83c39ff4e906ed266c1a183c28d341",
    ),
    (
        "javascript/7",
        "sha256:012f7a2c18c69b7560d30de0e195cc419eac78e003ff52d906e0aa0fd3f3d5bd",
    ),
];

#[test]
fn the_fixture_is_stored_as_each_parser_version_says() {
    let languages = Languages::built_in();
    let mut typescript = Hasher::new();
    let mut javascript = Hasher::new();
    for row in readme::table(FIXTURE, "Files") {
        let items = read_fixture(&row[0]);
        assert_eq!(FileItems::decode(&items.encode()).as_ref(), Ok(&items));
        let language = languages.of(&path(&row[0])).expect("a language claims it");
        let hasher = if language.parser() == TYPESCRIPT_PARSER {
            &mut typescript
        } else {
            &mut javascript
        };
        hasher.update(&items.encode());
    }
    let found = [
        (TYPESCRIPT_PARSER, typescript.finish().to_string()),
        (JAVASCRIPT_PARSER, javascript.finish().to_string()),
    ];
    let found: Vec<(&str, &str)> = found
        .iter()
        .map(|(parser, hash)| (*parser, hash.as_str()))
        .collect();
    assert_eq!(
        found, STORED,
        "what a TypeScript or JavaScript file is read into, or how it is stored, changed: raise \
         the parser's version, so that an index stored by the old reader is read again, and \
         write the new pair here"
    );
}

const ORIGINAL: &str = "\
export class Point {
  x = 0;
  constructor(x: number) {
    this.x = x;
  }
  moved(by: number): Point {
    if (by) {
      this.x += by;
    }
    return this;
  }
}

export function area(side: number, by = [1, 2]): number {
  const total = { side, by };
  return side * side;
}

function hidden(value: number) {
  return value + 1;
}
";

const REFORMATTED: &str = "\
// A comment the original does not have.
export class Point {

  x = 0
  constructor( x : number ) {
    this.x=x   // nor this
  }


  /* nor this */ moved(by: number,): Point {
    if (by) {

      this.x  +=  by
    }
    return this
  }
}
export function area(
  side: number,
  by = [
    1,
    2,
  ],
): number {
  const total = {
    side,
    by,
  };
  return side*side;
}
function hidden(value: number) { return value + 1 }
";

#[test]
fn a_reformat_inside_lines_and_brackets_new_comments_trailing_commas_and_semicolons_change_no_hash()
{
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
fn a_semicolon_left_out_hashes_as_one_written_but_not_inside_a_for() {
    let written = read("function f() {\n  let a = 1;\n  return a;\n}\n");
    let left_out = read("function f() {\n  let a = 1\n  return a\n}\n");
    assert_eq!(
        item(&written, "f().").body_hash(),
        item(&left_out, "f().").body_hash()
    );
    let counted = read("function f() {\n  for (a; b;) {}\n}\n");
    let other = read("function f() {\n  for (a; ; b) {}\n}\n");
    assert_ne!(
        item(&counted, "f().").body_hash(),
        item(&other, "f().").body_hash()
    );
}

#[test]
fn a_statement_moved_into_or_out_of_its_block_changes_the_body_hash() {
    let before = read(ORIGINAL);
    let moved_in = read(&ORIGINAL.replace(
        "      this.x += by;\n    }\n    return this;",
        "      this.x += by;\n      return this;\n    }",
    ));
    assert_ne!(
        item(&before, "Point#moved().").body_hash(),
        item(&moved_in, "Point#moved().").body_hash()
    );
    assert_eq!(
        item(&before, "area().").body_hash(),
        item(&moved_in, "area().").body_hash()
    );
    let unwrapped = read(&ORIGINAL.replace(
        "    if (by) {\n      this.x += by;\n    }",
        "    this.x += by;",
    ));
    assert_ne!(
        item(&before, "Point#moved().").body_hash(),
        item(&unwrapped, "Point#moved().").body_hash()
    );
}

#[test]
fn a_renamed_function_hashes_as_it_did_and_a_parameter_added_changes_its_signature() {
    let before = read(ORIGINAL);
    let renamed = read(&ORIGINAL.replace("function area", "function square"));
    let (old, new) = (item(&before, "area()."), item(&renamed, "square()."));
    assert_eq!(old.signature_hash(), new.signature_hash());
    assert_eq!(old.body_hash(), new.body_hash());
    assert_ne!(before.surface(), renamed.surface());
    let wider = read(&ORIGINAL.replace("area(side: number,", "area(side: number, at: number,"));
    assert_ne!(
        old.signature_hash(),
        item(&wider, "area().").signature_hash()
    );
}

#[test]
fn an_overload_added_changes_the_signature_and_not_the_body() {
    let one = "export function scale(by: number): number;\nexport function scale(by: any) {\n  return by;\n}\n";
    let two = format!("export function scale(by: string): string;\n{one}");
    let (one, two) = (read(one), read(&two));
    let (old, new) = (item(&one, "scale()."), item(&two, "scale()."));
    assert_ne!(old.signature_hash(), new.signature_hash());
    assert_eq!(old.body_hash(), new.body_hash());
    assert_eq!((new.span().first_line(), new.span().last_line()), (1, 5));
    assert_eq!(one.items().len(), 1);
    assert_ne!(one.surface(), two.surface());
}

#[test]
fn overloads_with_no_body_after_them_are_one_part_and_no_duplicate() {
    let ambient =
        read("declare function f(a: string): void;\ndeclare function f(a: number): void;\n");
    assert_eq!(names(&ambient), ["npm . . `probe.ts`/f()."]);
    assert!(ambient.duplicates().is_empty());
    let f = item(&ambient, "f().");
    assert_eq!((f.span().first_line(), f.span().last_line()), (1, 2));
    let interface = read("interface I {\n  m(a: string): void;\n  m(a: number): void;\n}\n");
    assert_eq!(
        names(&interface),
        ["npm . . `probe.ts`/I#", "npm . . `probe.ts`/I#m()."]
    );
    assert!(interface.duplicates().is_empty());
}

#[test]
fn an_exported_signature_changed_changes_the_surface_and_one_kept_in_the_module_does_not() {
    let before = read(ORIGINAL);
    let exported = read(&ORIGINAL.replace("side: number, by", "side: number = 1, by"));
    let method = read(&ORIGINAL.replace("moved(by: number)", "moved(by: number = 0)"));
    let kept = read(&ORIGINAL.replace("hidden(value: number)", "hidden(value = 0)"));
    let body = read(&ORIGINAL.replace("side * side", "side * 2"));
    let field = read(&ORIGINAL.replace("x = 0;", "x = 1;"));
    assert_ne!(before.surface(), exported.surface());
    assert_ne!(before.surface(), method.surface());
    assert_eq!(before.surface(), kept.surface());
    assert_eq!(before.surface(), body.surface());
    assert_eq!(before.surface(), field.surface());
    assert_ne!(
        item(&before, "hidden().").signature_hash(),
        item(&kept, "hidden().").signature_hash()
    );
}

#[test]
fn a_private_member_is_no_part_of_the_surface_and_a_public_one_is() {
    let class =
        "export class C {\n  private a(x: number) {}\n  #b(x: number) {}\n  c(x: number) {}\n}\n";
    let before = read(class);
    let private = read(&class.replace("a(x: number)", "a(x: string)"));
    let hash = read(&class.replace("#b(x: number)", "#b(x: string)"));
    let public = read(&class.replace("c(x: number)", "c(x: string)"));
    assert_eq!(before.surface(), private.surface());
    assert_eq!(before.surface(), hash.surface());
    assert_ne!(before.surface(), public.surface());
}

#[test]
fn an_exported_binding_is_part_of_the_surface_by_its_name_and_type_not_its_value() {
    let before = read("export const LIMIT: number = 1;\nconst cache = {};\n");
    assert_eq!(
        before.surface(),
        read("export const LIMIT: number = 2;\nconst cache = {};\n").surface()
    );
    assert_ne!(
        before.surface(),
        read("export const BOUND: number = 1;\nconst cache = {};\n").surface()
    );
    assert_ne!(
        before.surface(),
        read("export const LIMIT: string = 1;\nconst cache = {};\n").surface()
    );
    assert_eq!(
        before.surface(),
        read("export const LIMIT: number = 1;\nconst store = {};\n").surface()
    );
    assert!(before.items().is_empty());
    let function = read("export const f = (a: number) => a;\n");
    assert_eq!(
        function.surface(),
        read("export const f = (a: number) => a + 1;\n").surface()
    );
    assert_ne!(
        function.surface(),
        read("export const f = (a: string) => a;\n").surface()
    );
}

#[test]
fn a_decorator_is_part_of_the_signature_and_the_span() {
    let plain = read("class C {\n  run(key: string) {\n    return key;\n  }\n}\n");
    let marked = read("class C {\n  @cached\n  run(key: string) {\n    return key;\n  }\n}\n");
    let (plain, marked) = (item(&plain, "C#run()."), item(&marked, "C#run()."));
    assert_ne!(plain.signature_hash(), marked.signature_hash());
    assert_eq!(plain.body_hash(), marked.body_hash());
    assert_eq!(
        (marked.span().first_line(), marked.span().last_line()),
        (2, 5)
    );
}

#[test]
fn a_comment_directly_above_is_in_the_span_and_one_a_blank_line_away_is_not() {
    let close = read("// Squares.\nfunction area(side) {\n  return side * side;\n}\n");
    let apart = read("// Squares.\n\nfunction area(side) {\n  return side * side;\n}\n");
    assert_eq!(item(&close, "area().").span().first_line(), 1);
    assert_eq!(item(&apart, "area().").span().first_line(), 3);
}

#[test]
fn line_breaks_inside_jsx_text_change_no_hash() {
    let one = read_as(
        "export const A = () => <p>hello   world</p>;\n",
        "probe.tsx",
    );
    let broken = read_as(
        "export const A = () => <p>\n    hello\n    world\n  </p>;\n",
        "probe.tsx",
    );
    let changed = read_as("export const A = () => <p>hello there</p>;\n", "probe.tsx");
    let at = |items: &FileItems| {
        let wanted = symbol("npm . . `probe.tsx`/A.");
        let found = items.items().iter().find(|item| item.symbol() == &wanted);
        found.expect("A is read").body_hash().cloned()
    };
    assert_eq!(at(&one), at(&broken));
    assert_ne!(at(&one), at(&changed));
}

/// Each import a file holds, as the line it is on, whom it is written in
/// and the path from the file's folder it names, segments joined by `/`,
/// or the specifier it names after `specifier `.
fn imports(items: &FileItems) -> Vec<(usize, Option<String>, Vec<String>)> {
    items
        .references()
        .iter()
        .map(|reference| {
            assert_eq!(reference.kind(), LinkKind::Imports);
            let paths = reference
                .candidates()
                .iter()
                .map(|candidate| {
                    let joined = candidate.path().segments().join("/");
                    match candidate.path().root() {
                        Root::Folder => {
                            assert_eq!(candidate.rule(), Rule::ImportPath);
                            joined
                        }
                        Root::Specifier => {
                            assert_eq!(candidate.rule(), Rule::ImportAlias);
                            format!("specifier {joined}")
                        }
                        other => panic!("an import names no {other:?}"),
                    }
                })
                .collect();
            (
                reference.line(),
                reference.from().map(ToString::to_string),
                paths,
            )
        })
        .collect()
}

#[test]
fn each_line_of_an_import_or_a_re_export_at_the_top_is_read_as_an_import_its_first_naming_what_it_imports()
 {
    let read = read(
        "import a from \"./a\";\nimport {\n  b,\n  c,\n} from \"../up/b.js\";\nexport { d } from \"./d?raw\";\nexport * from \"pkg\";\nexport const f = 1;\nnamespace N {\n  export import g = h.g;\n}\n",
    );
    let found = imports(&read);
    let expected: Vec<(usize, Option<String>, Vec<String>)> = vec![
        (1, None, vec!["a".to_owned()]),
        (2, None, vec!["../up/b.js".to_owned()]),
        (3, None, vec![]),
        (4, None, vec![]),
        (5, None, vec![]),
        (6, None, vec!["d".to_owned()]),
        (7, None, vec!["specifier pkg".to_owned()]),
    ];
    assert_eq!(found, expected);
}

#[test]
fn an_import_or_a_require_called_anywhere_names_what_it_loads_from_the_narrowest_part_holding_it() {
    let read = read(
        "const i = require(\"./i\");\nexport function load() {\n  const run = () => import(\"./lazy/./j\");\n  return require(`./k`), require(\"l\"), run;\n}\n",
    );
    let load = item(&read, "load().").symbol().to_string();
    let found = imports(&read);
    let i = found
        .iter()
        .find(|(line, _, _)| *line == 1)
        .expect("the require on line 1 is read");
    assert_eq!(i.2, ["i"]);
    assert_ne!(i.1.as_deref(), Some(load.as_str()));
    assert!(
        found.contains(&(3, Some(load.clone()), vec!["lazy/j".to_owned()])),
        "{found:?}"
    );
    assert!(
        found.contains(&(4, Some(load), vec!["specifier l".to_owned()])),
        "{found:?}"
    );
    assert_eq!(found.len(), 3, "a template names nothing: {found:?}");
}

#[test]
fn a_file_that_does_not_parse_still_names_what_it_can() {
    let read = read("function whole(a) {\n  return a;\n}\n\nfunction broken( {\n");
    assert!(
        read.items()
            .iter()
            .any(|item| item.symbol().to_string().ends_with("whole().")),
        "{:?}",
        names(&read)
    );
}

#[test]
fn a_reading_for_parts_alone_reads_the_parts_a_whole_reading_does_and_no_uses() {
    let file = path("probe.ts");
    let place = TypeScript.place(&file, &Surroundings::new("probe"));
    let parts = TypeScript
        .read(ORIGINAL, &place, Reading::Parts)
        .expect("a small source reads");
    let whole = read(ORIGINAL);
    assert_eq!(parts.items(), whole.items());
    let named = |items: &FileItems| -> Vec<(String, usize)> {
        items
            .parameters()
            .unwrap_or_default()
            .iter()
            .map(|one| (one.symbol().to_string(), one.uses().len()))
            .collect()
    };
    assert_eq!(
        named(&parts),
        named(&whole)
            .into_iter()
            .map(|(symbol, _)| (symbol, 0))
            .collect::<Vec<_>>(),
        "the same parameters, none with a use"
    );
    assert!(named(&whole).iter().any(|(_, uses)| *uses > 0));
    let file = path("probe.js");
    let place = JavaScript.place(&file, &Surroundings::new("probe"));
    let source = "export function a() {\n  return b();\n}\nfunction b() {}\n";
    let parts = JavaScript
        .read(source, &place, Reading::Parts)
        .expect("a small source reads");
    let whole = read_as(source, "probe.js");
    assert_eq!(parts.items(), whole.items());
    assert!(
        parts.calls().is_empty(),
        "a reading for parts keeps no call"
    );
    assert_eq!(whole.calls().len(), 1);
    let imported = format!("import {{ c }} from \"./c\";\n{source}");
    let parts = JavaScript
        .read(&imported, &place, Reading::Parts)
        .expect("a small source reads");
    assert!(parts.references().is_empty());
    assert_eq!(read_as(&imported, "probe.js").references().len(), 1);
}

/// What the random sources are written from: the keywords, brackets,
/// quotes, template and regular-expression marks the grammars read blocks
/// and strings by, JSX's angle brackets, and characters of every width.
const PIECES: &[&str] = &[
    "function ",
    "class ",
    "interface ",
    "type ",
    "enum ",
    "namespace ",
    "declare ",
    "module ",
    "global ",
    "export ",
    "default ",
    "import ",
    "from ",
    "const ",
    "let ",
    "var ",
    "async ",
    "await ",
    "get ",
    "set ",
    "static ",
    "private ",
    "abstract ",
    "constructor",
    "return ",
    "if ",
    "else ",
    "for ",
    "while ",
    "=>",
    "@",
    "a",
    "B",
    "_c",
    "$d",
    "#e",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    "<",
    ">",
    "</",
    "/>",
    ":",
    ";",
    ",",
    ".",
    "=",
    "?",
    "*",
    "/",
    "//",
    "/*",
    "*/",
    "\"",
    "'",
    "`",
    "${",
    "\\",
    "\n",
    "\n\n",
    "  ",
    "\t",
    " ",
    "é",
    "字",
    "🦀",
    "\u{301}",
    "\u{0}",
    "\r",
    "0",
    "1.5",
    "42",
];

/// Whole definitions and blocks, so the random sources hold parts to check
/// and not only text no part parses out of.
const FRAGMENTS: &[&str] = &[
    "function a() {}\n",
    "export function b(x: number, y = 1): number { return x; }\n",
    "function c(x: string): string;\n",
    "class C {\n",
    "export class D extends Base implements I {\n",
    "  m(): void {}\n",
    "  get n() { return 1; }\n",
    "  constructor(private x: number) {}\n",
    "  f = () => 1;\n",
    "interface I { m(): void; }\n",
    "namespace N {\n",
    "namespace N.M {\n",
    "declare module \"x\" {\n",
    "declare global {\n",
    "@decorator\n",
    "// A comment.\n",
    "/** Doc. */\n",
    "if (a) {\n",
    "}\n",
    "export const e = (a) => a;\n",
    "const g = function () {};\n",
    "type T = { a: number };\n",
    "enum E { A, B }\n",
    "const j = <div>{x}</div>;\n",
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
    let lines = source.lines().count().max(1);
    for reference in items.references() {
        assert_eq!(
            (reference.kind(), reference.from()),
            (LinkKind::Imports, None),
            "{origin}: only an import line is read"
        );
        assert!(
            reference.candidates().iter().all(|candidate| matches!(
                (candidate.path().root(), candidate.rule()),
                (Root::Folder, Rule::ImportPath) | (Root::Specifier, Rule::ImportAlias)
            ) && !candidate
                .path()
                .segments()
                .is_empty()),
            "{origin}: an import names a path or a specifier, and something in it"
        );
        assert!(
            (1..=lines).contains(&reference.line()),
            "{origin}: an import on line {} of {lines}",
            reference.line()
        );
    }
}

#[test]
fn thousands_of_random_sources_read_without_a_panic_into_well_formed_parts() {
    for (file, least_parts, least_nested) in [
        ("probe.ts", 500, 50),
        ("probe.tsx", 500, 50),
        ("probe.js", 250, 25),
    ] {
        let mut parts = 0;
        let mut nested = 0;
        for seed in 0..1_000 {
            let source = random_source(seed);
            let origin = format!("{file} seed {seed}");
            let items = read_as(&source, file);
            assert_well_formed(&source, &items, &origin);
            parts += items.items().len();
            nested += items
                .items()
                .iter()
                .filter(|item| item.parent().is_some())
                .count();
        }
        assert!(
            parts > least_parts,
            "{file}: the sources hold parts: {parts}"
        );
        assert!(
            nested > least_nested,
            "{file}: and parts held by parts: {nested}"
        );
    }
}

/// A source with every kind of part and block, no string, template or JSX
/// a line break or a comment could land in, and no line opening with a
/// bracket, so a `;` left out is never read as joining two statements.
const SPACED: &str = "\
import { readFile } from \"fs\";

export interface Sized {
  size: number;
  measure(by: number): number;
}

export type Pair = [number, number];

export enum Kind {
  A,
  B = 2,
}

@sealed
export class Shape implements Sized {
  size = 3;
  static made = 0;
  constructor(public sides: number) {
    this.size = sides;
  }
  get edges(): number {
    if (this.sides > 1) {
      for (let side = 0; side < this.sides; side++) {
        this.size += side;
      }
    } else {
      this.size = 0;
    }
    return this.size;
  }
  measure(by: number, scale = { a: 1, b: [1, 2] }): number {
    return by * scale.a;
  }
  handler = (event: number) => this.measure(event);
}

export function area(side: number, by: Pair = [1, 2]): number {
  function helper(x: number) {
    return x * side;
  }
  try {
    return helper(by[0]);
  } catch (error) {
    throw new Error(String(error));
  } finally {
    side = 0;
  }
}

export namespace Space {
  export function inside(a: number, b: number) {
    return { a, b };
  }
}

export async function fetchAll(url: string) {
  const text = await readFile(url, { encoding: \"utf8\" });
  return text;
}

export const double = (a: number) => a * 2;
";

/// `source` spaced otherwise, at random: blank lines between lines, a
/// comment at a line's end, spaces after a comma, a line broken after an
/// opening bracket, and a `;` at a line's end left out — none of which a
/// reader may read as a change.
fn respaced(source: &str, seed: u64) -> String {
    let mut random = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut out = String::new();
    for line in source.lines() {
        let indent = line.len() - line.trim_start().len();
        let continued = format!("\n{}", " ".repeat(indent + 4));
        let mut written = String::new();
        for character in line.chars() {
            written.push(character);
            match character {
                ',' if random.below(3) == 0 => written.push_str("   "),
                '(' | '[' | '{' if random.below(4) == 0 => written.push_str(&continued),
                _ => {}
            }
        }
        if written.ends_with(';') && !written.contains("for (") && random.below(3) == 0 {
            written.pop();
        }
        out.push_str(&written);
        if !line.trim().is_empty() && random.below(4) == 0 {
            out.push_str("  // a note");
        }
        out.push('\n');
        if random.below(4) == 0 {
            out.push_str(if random.below(2) == 0 { "\n" } else { "    \n" });
        }
    }
    out
}

#[test]
fn hundreds_of_random_respacings_hash_as_the_source_did() {
    for file in ["probe.ts", "probe.tsx"] {
        let original = read_as(SPACED, file);
        assert_eq!(original.items().len(), 14, "{:?}", names(&original));
        for seed in 0..300 {
            let source = respaced(SPACED, seed);
            let respaced = read_as(&source, file);
            assert_eq!(
                names(&respaced),
                names(&original),
                "{file} seed {seed}:\n{source}"
            );
            for (old, new) in original.items().iter().zip(respaced.items()) {
                assert_eq!(
                    (old.signature_hash(), old.body_hash()),
                    (new.signature_hash(), new.body_hash()),
                    "{file} seed {seed}: {}\n{source}",
                    old.symbol()
                );
            }
            assert_eq!(original.surface(), respaced.surface(), "{file} seed {seed}");
        }
    }
}
