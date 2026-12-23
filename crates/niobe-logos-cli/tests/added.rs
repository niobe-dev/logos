// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A language added by placing its description and grammar in the user's
//! config directory, read by the same binary that read none of its files
//! before: tree-sitter-lua's published WebAssembly, from the syntax
//! crate's fixture; and its compiler-grade indexer, which its description
//! names, run as a stand-in writing the SCIP crate's `luacalls` fixture.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use common::{Scratch, write_executable};

const DESCRIPTION: &[u8] = include_bytes!("../../niobe-logos-syntax/tests/fixtures/lua/lua.toml");
const GRAMMAR: &[u8] =
    include_bytes!("../../niobe-logos-syntax/tests/fixtures/lua/tree-sitter-lua.wasm");
const SHAPES: &[u8] = include_bytes!("../../niobe-logos-syntax/tests/fixtures/lua/shapes.lua");

fn repository() -> Scratch {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    scratch.write("geo/shapes.lua", SHAPES);
    scratch.write("src/lib.rs", b"pub fn area() {}\n");
    scratch.commit_all();
    scratch.age();
    scratch
}

fn logos(scratch: &Scratch, config: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logos"))
        .args(args)
        .current_dir(scratch.repo())
        .env("LOGOS_CACHE_DIR", scratch.cache("cache"))
        .env("CLAUDE_CONFIG_DIR", scratch.cache("claude"))
        .env("LOGOS_DATA_DIR", scratch.cache("data"))
        .env("LOGOS_CONFIG_DIR", config)
        .output()
        .expect("logos runs")
}

fn answer(scratch: &Scratch, config: &Path, args: &[&str]) -> String {
    let output = logos(scratch, config, args);
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(
        output.status.success(),
        "logos {args:?} succeeds: {text}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    text
}

fn lay_out(config: &Path, files: &[(&str, &[u8])]) {
    let languages = config.join("languages");
    fs::create_dir_all(&languages).expect("the languages directory is made");
    for (name, bytes) in files {
        fs::write(languages.join(name), bytes).expect("a language file is written");
    }
}

#[test]
fn a_language_added_in_the_users_config_directory_is_read_with_no_rebuild() {
    let scratch = repository();
    let config = scratch.cache("config");

    let before = answer(&scratch, &config, &["index"]);
    assert!(before.contains("  1 Rust files of 2 listed"), "{before}");
    assert!(before.contains("\n  unread: 1 Lua files\n"), "{before}");

    lay_out(
        &config,
        &[("lua.toml", DESCRIPTION), ("tree-sitter-lua.wasm", GRAMMAR)],
    );
    let after = answer(&scratch, &config, &["index"]);
    assert!(
        after.contains("  1 Rust files, 1 Lua files of 2 listed"),
        "{after}"
    );
    assert!(!after.contains("unread"), "{after}");
    assert!(!after.contains("not read: `logos languages`"), "{after}");

    let decided = answer(
        &scratch,
        &config,
        &[
            "decide",
            "Areas are whole numbers.",
            "--about",
            "geo/shapes.lua:10",
        ],
    );
    assert!(
        decided.contains(". repo . `geo/shapes`/`M.area`(). (its signature and body)"),
        "{decided}"
    );

    let listed = answer(&scratch, &config, &["languages"]);
    assert!(
        listed.contains("\n  Lua  .lua  lua.toml, grammar tree-sitter-lua.wasm, compiled in "),
        "{listed}"
    );
}

#[test]
fn a_file_that_is_no_language_is_said_and_the_rest_are_read() {
    let scratch = repository();
    let config = scratch.cache("config");
    lay_out(
        &config,
        &[
            ("lua.toml", DESCRIPTION),
            ("tree-sitter-lua.wasm", GRAMMAR),
            ("broken.toml", b"name = \"Broken\"\nextensions = [\"brk\"]\ngrammar = \"broken.wasm\"\ncolour = 1\n[parts]\nf = \"function\"\n"),
            ("nogrammar.toml", b"name = \"Missing\"\nextensions = [\"mis\"]\ngrammar = \"missing.wasm\"\n[parts]\nf = \"function\"\n"),
            ("garbled.toml", b"name = \"Garbled\"\nextensions = [\"grb\"]\ngrammar = \"garbled.wasm\"\n[parts]\nf = \"function\"\n"),
            ("garbled.wasm", b"\0asm, but nothing after it"),
            ("rusty.toml", b"name = \"Rusty\"\nextensions = [\"rs\"]\ngrammar = \"tree-sitter-lua.wasm\"\n[parts]\nf = \"function\"\n"),
        ],
    );

    let indexed = answer(&scratch, &config, &["index"]);
    assert!(indexed.contains("1 Lua files"), "{indexed}");
    assert!(
        indexed.contains("\n  3 of the languages added not read: `logos languages` says why\n"),
        "{indexed}"
    );

    let listed = answer(&scratch, &config, &["languages"]);
    let not_read: Vec<&str> = listed
        .lines()
        .filter(|line| line.starts_with("  not read: "))
        .collect();
    assert_eq!(
        not_read,
        [
            "  not read: broken.toml: line 4: `colour` is no key of a description",
            "  not read: nogrammar.toml: the grammar missing.wasm: nothing is there",
            "  not read: garbled.toml: its grammar garbled.wasm cannot be compiled: \
             Failed to parse Wasm: failed to parse dylink section of Wasm module",
            "  not read: rusty.toml: Rusty claims `.rs`, which Rust reads",
        ],
        "{listed}"
    );
}

#[test]
fn a_description_reached_through_a_link_is_not_read() {
    let scratch = repository();
    let config = scratch.cache("config");
    lay_out(&config, &[("tree-sitter-lua.wasm", GRAMMAR)]);
    let elsewhere = scratch.cache("elsewhere.toml");
    fs::write(&elsewhere, DESCRIPTION).expect("the description is written elsewhere");
    std::os::unix::fs::symlink(&elsewhere, config.join("languages/lua.toml"))
        .expect("a link is made");

    let listed = answer(&scratch, &config, &["languages"]);
    assert!(listed.contains("  not read: lua.toml: "), "{listed}");
    assert!(!listed.contains("  Lua  .lua"), "{listed}");
}

const LUACALLS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../niobe-logos-scip/tests/fixtures/luacalls"
);

/// A repository holding the `luacalls` fixture's Lua, committed.
fn luacalls() -> Scratch {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    for path in ["geo/shapes.lua", "report.lua"] {
        let bytes = fs::read(Path::new(LUACALLS).join(path)).expect("the fixture is there");
        scratch.write(path, &bytes);
    }
    scratch.commit_all();
    scratch.age();
    scratch
}

/// A stand-in indexer at an absolute path outside every `PATH` entry,
/// which appends where it ran and its arguments to `mark`, then copies
/// `index` to the file its second argument names.
fn indexer_stand_in(scratch: &Scratch, index: &str) -> std::path::PathBuf {
    let bin = scratch.cache("tools");
    fs::create_dir_all(&bin).expect("a directory is made");
    let program = bin.join("scip-lua");
    write_executable(
        &program,
        &format!(
            "#!/bin/sh\necho \"$PWD|$*\" >> '{}'\ncp '{LUACALLS}/{index}' \"$2\"\n",
            scratch.cache("mark").display()
        ),
    );
    program
}

/// The fixture's description with `[indexer]` naming `program` and
/// `joins`, laid out with its grammar.
fn lay_out_with_indexer(config: &Path, program: &Path, joins: &str) {
    let description = format!(
        "{}\n[indexer]\nprogram = \"{}\"\narguments = [\"index\", \"{{output}}\", \"--root={{root}}\"]\ndirectory = \"work\"\njoins = \"{joins}\"\n",
        String::from_utf8_lossy(DESCRIPTION),
        program.display()
    );
    lay_out(
        config,
        &[
            ("lua.toml", description.as_bytes()),
            ("tree-sitter-lua.wasm", GRAMMAR),
        ],
    );
}

/// The links `logos links` lists at the root and in `report.lua`, each
/// all of exact uses where it says no best effort.
fn linked(scratch: &Scratch, config: &Path) -> Vec<String> {
    let mut links = Vec::new();
    for level in [&[][..], &["report.lua"][..]] {
        let listed = answer(scratch, config, &[&["links"][..], level].concat());
        links.extend(
            listed
                .lines()
                .filter(|line| line.contains(" -> "))
                .map(|line| line.trim().to_owned()),
        );
    }
    links
}

/// Each use of the fixture's, joined: `summary` calling `area` and
/// `perimeter` in `geo`, and `twice` calling `summary`.
const JOINED: [&str; 2] = ["report.lua -> geo  2 uses", "twice -> summary  1 uses"];

#[test]
fn an_added_languages_indexer_runs_in_its_work_directory_and_its_uses_join_its_parts() {
    let scratch = luacalls();
    let config = scratch.cache("config");
    let program = indexer_stand_in(&scratch, "index.scip");
    lay_out_with_indexer(&config, &program, "name");

    let listed = answer(&scratch, &config, &["languages"]);
    let indexer = format!(", indexer {} joining by name\n", program.display());
    assert!(listed.contains(&indexer), "{listed}");
    answer(&scratch, &config, &["index"]);
    let compiled = answer(&scratch, &config, &["index", "--precise"]);
    assert!(
        compiled.contains("compiled by scip-lua 0.0.0-fixture"),
        "{compiled}"
    );
    assert!(compiled.contains("2 of 2 Lua files kept"), "{compiled}");

    let marks = fs::read_to_string(scratch.cache("mark")).expect("the indexer ran");
    let [mark] = marks.lines().collect::<Vec<_>>()[..] else {
        panic!("one run: {marks}");
    };
    let (ran_in, arguments) = mark
        .split_once('|')
        .expect("where it ran, then its arguments");
    let cache = fs::canonicalize(scratch.cache("cache")).expect("the cache is there");
    let ran_in = Path::new(ran_in);
    assert!(
        ran_in.starts_with(&cache) && ran_in != cache,
        "it ran in its work directory: {mark}"
    );
    let root = fs::canonicalize(scratch.repo()).expect("the repository is there");
    assert_eq!(
        arguments,
        format!(
            "index {} --root={}",
            ran_in.join("index.scip").display(),
            root.display()
        ),
        "{mark}"
    );

    assert_eq!(linked(&scratch, &config), JOINED);
}

#[test]
fn an_added_languages_indexer_that_names_parts_its_own_way_joins_them_by_place() {
    let scratch = luacalls();
    let config = scratch.cache("config");
    let program = indexer_stand_in(&scratch, "index-by-place.scip");
    lay_out_with_indexer(&config, &program, "name");
    answer(&scratch, &config, &["index"]);
    answer(&scratch, &config, &["index", "--precise"]);
    assert!(
        linked(&scratch, &config).is_empty(),
        "by name, no part of the repository's is named as it names them"
    );

    lay_out_with_indexer(&config, &program, "place");
    answer(&scratch, &config, &["index"]);
    answer(&scratch, &config, &["index", "--precise"]);
    assert_eq!(linked(&scratch, &config), JOINED);
}

#[test]
fn an_added_languages_indexer_named_by_a_relative_path_is_refused_and_never_run() {
    let scratch = luacalls();
    let config = scratch.cache("config");
    lay_out_with_indexer(&config, Path::new("tools/scip-lua"), "name");
    let tools = scratch.repo().join("tools");
    fs::create_dir_all(&tools).expect("a directory is made");
    write_executable(
        &tools.join("scip-lua"),
        &format!(
            "#!/bin/sh\necho ran >> '{}'\n",
            scratch.cache("mark").display()
        ),
    );

    let listed = answer(&scratch, &config, &["languages"]);
    assert!(
        listed.contains("  not read: lua.toml: line 13: `indexer.program` is a program's name"),
        "{listed}"
    );
    let output = logos(&scratch, &config, &["index", "--precise"]);
    assert!(!output.status.success());
    assert!(
        !scratch.cache("mark").exists(),
        "the program the clone holds never ran"
    );
}
