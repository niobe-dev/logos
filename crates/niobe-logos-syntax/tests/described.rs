// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A language Logos was not built with, read from a description and the
//! WebAssembly build of its grammar: tree-sitter-lua's, as its project
//! publishes it, in `tests/fixtures/lua`.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

use niobe_logos_core::{RepoPath, Symbol};
use niobe_logos_syntax::{
    Described, Description, Directory, FileItems, Invocation, Joins, Language, Languages, Reading,
    Surroundings, SyntaxError,
};

const DESCRIPTION: &str = include_str!("fixtures/lua/lua.toml");
const GRAMMAR: &[u8] = include_bytes!("fixtures/lua/tree-sitter-lua.wasm");
const SHAPES: &str = include_str!("fixtures/lua/shapes.lua");

fn lua() -> Described {
    Described::new(
        Description::parse(DESCRIPTION).expect("the fixture's description reads"),
        GRAMMAR.to_vec(),
    )
}

fn path(written: &str) -> RepoPath {
    RepoPath::new(written).expect("the test writes a plain path")
}

fn read(language: &Described, written: &str, source: &str) -> FileItems {
    let place = language.place(&path(written), &Surroundings::new("repo"));
    language
        .read(source, &place, Reading::Whole)
        .expect("a small Lua file reads")
}

/// Each part as `name lines first–last, parent`.
fn parts(file: &FileItems) -> Vec<String> {
    file.items()
        .iter()
        .map(|item| {
            format!(
                "{} {}–{} in {}",
                item.symbol(),
                item.span().first_line(),
                item.span().last_line(),
                item.parent()
                    .map_or("the file".to_owned(), ToString::to_string),
            )
        })
        .collect()
}

#[test]
fn each_part_the_description_names_is_read_under_its_file_and_what_holds_it() {
    let file = read(&lua(), "geo/shapes.lua", SHAPES);
    assert_eq!(
        parts(&file),
        [
            ". repo . `geo/shapes`/`M.area`(). 7–11 in the file",
            ". repo . `geo/shapes`/`M:scale`(). 13–18 in the file",
            ". repo . `geo/shapes`/`M:scale`().clamp(). 14–16 in . repo . `geo/shapes`/`M:scale`().",
            ". repo . `geo/shapes`/helper(). 20–22 in the file",
        ]
    );
    assert_eq!(
        file.duplicates()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        [". repo . `geo/shapes`/`M.area`()."],
        "the second `M.area` is a duplicate of the first",
    );
    let area = file.items().first().expect("`M.area` is read");
    assert_eq!(area.signature(), "function M.area(side)");
}

#[test]
fn comments_and_spacing_change_no_hash_and_a_body_changes_only_its_own() {
    let language = lua();
    let before = read(&language, "shapes.lua", SHAPES);
    let spaced = SHAPES
        .replace("return side * side", "return side*side -- squared")
        .replace(
            "function M.area(side)\n  return side",
            "function M.area( side )\n\n  return side",
        );
    let after = read(&language, "shapes.lua", &spaced);
    let hashes = |file: &FileItems| {
        file.items()
            .iter()
            .map(|item| (*item.signature_hash(), item.body_hash().copied()))
            .collect::<Vec<_>>()
    };
    assert_eq!(hashes(&before), hashes(&after));
    assert_eq!(before.surface(), after.surface());
    let changed = read(
        &language,
        "shapes.lua",
        &SHAPES.replace("return 1", "return 2"),
    );
    let (before, changed) = (hashes(&before), hashes(&changed));
    assert_eq!(before.get(..3), changed.get(..3));
    let (helper, helper_changed) = (before.get(3), changed.get(3));
    assert_eq!(helper.map(|h| &h.0), helper_changed.map(|h| &h.0));
    assert_ne!(helper.map(|h| &h.1), helper_changed.map(|h| &h.1));
}

#[test]
fn only_a_file_ending_in_one_of_its_extensions_is_claimed_case_ignored() {
    let language = lua();
    assert!(language.claims(&path("init.lua")));
    assert!(language.claims(&path("lib/Init.LUA")));
    assert!(!language.claims(&path(".lua")));
    assert!(!language.claims(&path("lua")));
    assert!(!language.claims(&path("init.lua.orig")));
}

#[test]
fn a_module_of_none_names_every_files_parts_alike() {
    let none = DESCRIPTION.replace("[parts]", "module = \"none\"\n\n[parts]");
    let language = Described::new(
        Description::parse(&none).expect("the description reads"),
        GRAMMAR.to_vec(),
    );
    let file = read(&language, "geo/shapes.lua", SHAPES);
    assert_eq!(
        file.items().last().map(|item| item.symbol().to_string()),
        Some(". repo . helper().".to_owned())
    );
}

#[test]
fn its_parser_names_the_description_and_grammar_so_a_change_to_either_reads_files_again() {
    let first = lua();
    let renamed = Described::new(
        Description::parse(&DESCRIPTION.replace("name = \"Lua\"", "name = \"Lua 5.4\""))
            .expect("the description reads"),
        GRAMMAR.to_vec(),
    );
    let mut grammar = GRAMMAR.to_vec();
    grammar.push(0);
    let regrown = Described::new(
        Description::parse(DESCRIPTION).expect("the description reads"),
        grammar,
    );
    assert!(first.parser().starts_with("wasm/1/"));
    assert_ne!(first.parser(), renamed.parser());
    assert_ne!(first.parser(), regrown.parser());
    assert_eq!(first.parser(), lua().parser());
}

#[test]
fn what_is_not_a_grammar_is_said_on_loading_and_reads_no_file() {
    let language = Described::new(
        Description::parse(DESCRIPTION).expect("the description reads"),
        b"\0asm but no module".to_vec(),
    );
    assert!(language.load().is_err());
    let place = language.place(&path("a.lua"), &Surroundings::new("repo"));
    assert_eq!(
        language
            .read("return 1\n", &place, Reading::Whole)
            .map(|_| ()),
        Err(SyntaxError::Grammar)
    );
    let misnamed = Described::new(
        Description::parse(&DESCRIPTION.replace(
            "grammar = \"tree-sitter-lua.wasm\"",
            "grammar = \"tree-sitter-lua.wasm\"\ngrammar_name = \"luau\"",
        ))
        .expect("the description reads"),
        GRAMMAR.to_vec(),
    );
    assert!(misnamed.load().is_err(), "the grammar exports no `luau`");
}

#[test]
fn threads_reading_at_once_each_read_what_one_reads_alone() {
    let language = lua();
    let alone = parts(&read(&language, "shapes.lua", SHAPES));
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| parts(&read(&language, "shapes.lua", SHAPES))))
            .collect();
        for handle in handles {
            assert_eq!(handle.join().expect("no reader panics"), alone);
        }
    });
}

#[test]
fn a_description_is_refused_at_the_key_and_line_that_cannot_be_read() {
    let refused = |text: &str| {
        Description::parse(text)
            .map(|_| ())
            .expect_err("the description is refused")
            .to_string()
    };
    let base = "name = \"Lua\"\nextensions = [\"lua\"]\ngrammar = \"tree-sitter-lua.wasm\"\n";
    assert_eq!(
        refused(&format!(
            "{base}colour = \"red\"\n[parts]\nf = \"function\"\n"
        )),
        "line 4: `colour` is no key of a description"
    );
    assert_eq!(refused(base), "`parts` is missing: it is a table");
    assert_eq!(
        refused(&(base.replace("[\"lua\"]", "[\".lua\"]") + "[parts]\nf = \"function\"\n")),
        "line 2: `extensions` `.lua` is written without its dot"
    );
    assert_eq!(
        refused(
            &(base.replace("tree-sitter-lua.wasm", "../lua.wasm") + "[parts]\nf = \"function\"\n")
        ),
        "line 3: `grammar` is the name of a `.wasm` file in the description's directory"
    );
    assert_eq!(
        refused(&format!("{base}[parts]\nf = \"method\"\n")),
        "line 5: `parts.f` is `namespace`, `type` or `function`"
    );
    assert_eq!(
        refused(&format!(
            "{base}module = \"folders\"\n[parts]\nf = \"function\"\n"
        )),
        "line 4: `module` is `path` or `none`"
    );
    assert_eq!(
        refused(&format!(
            "{base}[parts]\nf = \"function\"\n[syntax]\ncomment = [\"c\"]\n"
        )),
        "line 7: `syntax.comment` is no key of a description"
    );
    assert!(refused("name = ").starts_with("line 1: "));
}

#[test]
fn a_described_language_claiming_a_built_in_ones_files_is_refused_beside_the_rest() {
    let rusty = Described::new(
        Description::parse(&DESCRIPTION.replace("[\"lua\"]", "[\"lua\", \"rs\"]"))
            .expect("the description reads"),
        GRAMMAR.to_vec(),
    );
    let (languages, refused) = Languages::built_in_and(vec![rusty, lua()]);
    assert_eq!(
        refused
            .iter()
            .map(|refusal| refusal.to_string())
            .collect::<Vec<_>>(),
        ["Lua claims `.rs`, which Rust reads"]
    );
    assert_eq!(
        languages.of(&path("init.lua")).map(Language::name),
        Some("Lua")
    );
    let (_, twice) = Languages::built_in_and(vec![lua(), lua()]);
    assert_eq!(
        twice
            .iter()
            .map(|refusal| refusal.to_string())
            .collect::<Vec<_>>(),
        ["Lua claims `.lua`, which Lua reads"]
    );
}

fn with_indexer(table: &str) -> Description {
    Description::parse(&format!("{DESCRIPTION}\n[indexer]\n{table}"))
        .expect("the description reads")
}

fn invocation_of<'a>(around: &'a Surroundings) -> Invocation<'a> {
    Invocation {
        root: std::path::Path::new("/repo"),
        written: std::path::Path::new("/work/index.scip"),
        work: std::path::Path::new("/work"),
        around,
        sources: &[],
    }
}

#[test]
fn an_indexer_the_description_names_is_run_as_written_with_its_places_filled_in() {
    let lua = Described::new(
        with_indexer(
            "program = \"/opt/scip-lua/bin/scip-lua\"\narguments = [\"index\", \"--output={output}\", \"{root}\"]\ndirectory = \"work\"\n",
        ),
        GRAMMAR.to_vec(),
    );
    let indexer = lua.indexer().expect("the description names one");
    assert_eq!(indexer.name, "/opt/scip-lua/bin/scip-lua for Lua");
    assert_eq!(indexer.program, "/opt/scip-lua/bin/scip-lua");
    assert_eq!(indexer.directory, Directory::Work);
    assert!(indexer.before.is_none());
    let around = Surroundings::new("repo");
    let invocation = invocation_of(&around);
    assert_eq!(
        indexer.arguments_for(&invocation),
        ["index", "--output=/work/index.scip", "/repo"]
    );
    assert!((indexer.environment)(&invocation).is_empty());
    assert!((indexer.files)(&invocation).is_empty());
    assert!(!lua.joins_by_place(), "a use joins by name unless it says");

    let plain = with_indexer("program = \"scip-lua\"\n");
    let indexing = plain.indexer().expect("the description names one");
    assert_eq!(indexing.directory(), Directory::Root);
    assert_eq!(indexing.joins(), Joins::Name);
    assert!(indexing.arguments().is_empty());
    assert!(lua_described(DESCRIPTION).indexer().is_none());
}

fn lua_described(text: &str) -> Described {
    Described::new(
        Description::parse(text).expect("the description reads"),
        GRAMMAR.to_vec(),
    )
}

#[test]
fn an_indexer_that_joins_by_place_names_each_type_and_function_by_its_name() {
    let lua = Described::new(
        with_indexer("program = \"scip-lua\"\njoins = \"place\"\n"),
        GRAMMAR.to_vec(),
    );
    assert!(lua.joins_by_place());
    let symbol = |written: &str| Symbol::parse(written).expect("the symbol is written whole");
    assert_eq!(
        lua.defined_as(&symbol("lua shapes . area().")),
        Some("area".to_owned())
    );
    assert_eq!(
        lua.defined_as(&symbol("lua shapes . Shape#")),
        Some("Shape".to_owned())
    );
    assert_eq!(lua.defined_as(&symbol("lua shapes . side.")), None);
}

#[test]
fn a_package_the_description_names_is_the_one_its_parts_carry() {
    let named = lua_described(&DESCRIPTION.replace(
        "grammar = \"tree-sitter-lua.wasm\"",
        "grammar = \"tree-sitter-lua.wasm\"\nmanager = \"luarocks\"\npackage = \"shapes\"",
    ));
    let file = read(&named, "geo/shapes.lua", SHAPES);
    assert_eq!(
        file.items().first().map(|item| item.symbol().to_string()),
        Some("luarocks shapes . `geo/shapes`/`M.area`().".to_owned())
    );
    let unnamed = read(&lua(), "geo/shapes.lua", SHAPES);
    assert_eq!(
        unnamed
            .items()
            .first()
            .map(|item| item.symbol().package().to_owned()),
        Some("repo".to_owned()),
        "with none named, the root directory's name is the package"
    );
}

#[test]
fn an_indexer_named_by_a_relative_path_or_with_a_bad_value_is_refused_at_its_line() {
    let refused = |table: &str| {
        Description::parse(&format!("{DESCRIPTION}\n[indexer]\n{table}"))
            .map(|_| ())
            .expect_err("the description is refused")
            .to_string()
    };
    let line = DESCRIPTION.lines().count() + 3;
    let relative = "is a program's name, found on the absolute entries of PATH, or an absolute path: never a relative one, which would be found from wherever Logos runs";
    for program in [
        "bin/scip-lua",
        "./scip-lua",
        "../scip-lua",
        "/opt/../scip-lua",
        "/opt//x",
        ".",
        "/",
    ] {
        assert_eq!(
            refused(&format!("program = \"{program}\"\n")),
            format!("line {line}: `indexer.program` {relative}"),
            "{program}"
        );
    }
    assert_eq!(
        refused("arguments = [\"x\"]\n"),
        "`indexer.program` is missing: it is a string"
    );
    assert_eq!(
        refused("program = \"scip-lua\"\narguments = [\"--out={out}\"]\n"),
        format!(
            "line {}: `indexer.arguments` `{{out}}` is no placeholder: an argument names `{{root}}`, `{{output}}` or `{{work}}`, and writes a brace as `{{{{` or `}}}}`",
            line + 1
        )
    );
    assert_eq!(
        refused("program = \"scip-lua\"\ndirectory = \"cache\"\n"),
        format!("line {}: `indexer.directory` is `root` or `work`", line + 1)
    );
    assert_eq!(
        refused("program = \"scip-lua\"\njoins = \"type\"\n"),
        format!("line {}: `indexer.joins` is `name` or `place`", line + 1)
    );
    assert_eq!(
        refused("program = \"scip-lua\"\nenv = []\n"),
        format!(
            "line {}: `indexer.env` is no key of a description",
            line + 1
        )
    );
    assert_eq!(
        Description::parse(&DESCRIPTION.replace(
            "grammar = \"tree-sitter-lua.wasm\"",
            "grammar = \"tree-sitter-lua.wasm\"\npackage = \"a b\""
        ))
        .map(|_| ())
        .expect_err("a package with a space is refused")
        .to_string(),
        "line 8: `package` holds a space or a control character"
    );
}

/// Each parameter as `function.name @place written`.
fn parameters_of(file: &FileItems) -> Option<Vec<String>> {
    file.parameters().map(|parameters| {
        parameters
            .iter()
            .map(|one| {
                let function = one.function().to_string();
                let function = function.rsplit(' ').next().unwrap_or_default().to_owned();
                format!(
                    "{function}{} @{}{} `{}`",
                    one.symbol().name(),
                    one.position(),
                    if one.rest() { " rest" } else { "" },
                    one.written()
                )
            })
            .collect()
    })
}

#[test]
fn a_description_that_says_where_parameters_are_written_has_each_read_as_a_part() {
    let language = lua_described(&format!(
        "{DESCRIPTION}\n[parameters]\nkinds = [\"identifier\", \"vararg_expression\"]\nrest = [\"vararg_expression\"]\n"
    ));
    let source = "function M.area(side, ...)\n  return side\nend\n\nlocal function none() end\n";

    let file = read(&language, "geo/shapes.lua", source);

    assert_eq!(
        parameters_of(&file),
        Some(vec![
            "`geo/shapes`/`M.area`().side @0 `side`".to_owned(),
            "`geo/shapes`/`M.area`().`...` @1 rest `...`".to_owned(),
        ]),
        "a node with no name field is its own name, `...` as Lua's body calls it, and a \
         function that takes nothing has nothing read"
    );
}

#[test]
fn a_description_that_says_nothing_of_parameters_leaves_them_unread() {
    let file = read(&lua(), "geo/shapes.lua", SHAPES);

    assert_eq!(parameters_of(&file), None);
}

#[test]
fn a_parameters_table_is_refused_at_the_key_that_cannot_be_read() {
    let refused = |table: &str| {
        Description::parse(&format!("{DESCRIPTION}\n[parameters]\n{table}"))
            .map(|_| ())
            .expect_err("the description is refused")
            .to_string()
    };
    assert!(
        refused("field = \"parameters\"\n")
            .ends_with("`parameters.kinds` is missing: it is a list of strings"),
        "{}",
        refused("field = \"parameters\"\n")
    );
    assert!(
        refused("kinds = []\n").ends_with("`parameters.kinds` names none"),
        "{}",
        refused("kinds = []\n")
    );
    assert!(
        refused("kinds = [\"identifier\"]\nrest = [\"spread\"]\n").ends_with(
            "`parameters.rest` `spread` is not one of `kinds`, which a rest parameter is"
        ),
        "{}",
        refused("kinds = [\"identifier\"]\nrest = [\"spread\"]\n")
    );
    assert!(
        refused("kinds = [\"identifier\"]\nnames = \"n\"\n")
            .ends_with("`parameters.names` is no key of a description"),
        "{}",
        refused("kinds = [\"identifier\"]\nnames = \"n\"\n")
    );
}
