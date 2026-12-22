// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A language added by placing its description and grammar in the user's
//! config directory, read by the same binary that read none of its files
//! before: tree-sitter-lua's published WebAssembly, from the syntax
//! crate's fixture.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use common::Scratch;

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
