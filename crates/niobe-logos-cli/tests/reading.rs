// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos card`, `logos find` and `logos refs`, on the compiler tier's
//! `calls` fixture read by a stand-in `rust-analyzer` that writes the
//! fixture's index, and on Python files no compiler read.
//!
//! The uses of `Square` are counted by hand from the fixture's source, by
//! file and line: `src/facade.rs:7` imports it; `src/geometry/square.rs`
//! names it on line 14 (`impl Square`), 17 (`Self`), 21 (`impl Shape for
//! Square`) and twice on 23 (`self.side`, a field of it);
//! `src/report.rs` imports it on line 6 and names it on 9, 10, 14 and 21;
//! `src/stats.rs` imports it on line 6 and names it on 10. That is 13 uses,
//! 3 of them imports, from 10 parts.

#![allow(
    clippy::expect_used,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

#[path = "../../niobe-logos-proto/tests/checker/mod.rs"]
mod checker;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::{Scratch, write_executable};
use niobe_logos_proto::ANSWERS_SCHEMA;

const SOURCES: [&str; 7] = [
    "Cargo.toml",
    "src/lib.rs",
    "src/facade.rs",
    "src/geometry.rs",
    "src/geometry/square.rs",
    "src/report.rs",
    "src/stats.rs",
];

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../niobe-logos-scip/tests/fixtures/calls")
}

/// The `calls` fixture committed, with a stand-in `rust-analyzer` that
/// writes the fixture's index, indexed with `--precise`; the stand-in's
/// directory.
fn compiled(scratch: &Scratch) -> PathBuf {
    for path in SOURCES {
        scratch.write(
            path,
            &fs::read(fixture().join(path)).expect("the fixture is there"),
        );
    }
    scratch.git(&["init", "-q"]);
    scratch.commit_all();
    let bin = scratch.cache("bin");
    fs::create_dir_all(&bin).expect("a directory is made");
    write_executable(
        &bin.join("rust-analyzer"),
        &format!(
            "#!/bin/sh\ncp '{}' \"$4\"\n",
            fixture().join("index.scip").display()
        ),
    );
    let indexed = logos(scratch, &bin, &["index", "--precise"]);
    assert!(indexed.status.success(), "{indexed:?}");
    bin
}

fn logos(scratch: &Scratch, bin: &Path, args: &[&str]) -> Output {
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").expect("PATH is set")
    );
    Command::new(env!("CARGO_BIN_EXE_logos"))
        .args(args)
        .current_dir(scratch.repo())
        .env("LOGOS_CACHE_DIR", scratch.cache("cache"))
        .env("LOGOS_DATA_DIR", scratch.cache("data"))
        .env("CLAUDE_CONFIG_DIR", scratch.cache("claude"))
        .env("PATH", path)
        .output()
        .expect("logos runs")
}

fn printed(scratch: &Scratch, bin: &Path, args: &[&str]) -> String {
    let output = logos(scratch, bin, args);
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).expect("UTF-8")
}

/// `text`'s lines, each with the provenance mark every line ends in taken
/// off; the test fails on a line that carries none.
fn facts(text: &str) -> Vec<&str> {
    text.lines()
        .map(|line| {
            line.strip_suffix("  · derived")
                .unwrap_or_else(|| panic!("`{line}` says nothing of where it came from:\n{text}"))
        })
        .collect()
}

fn json(text: &str) -> serde_json::Value {
    let value: serde_json::Value = serde_json::from_str(text).expect("JSON");
    checker::holds(ANSWERS_SCHEMA, &value);
    value
}

#[test]
fn a_card_says_what_a_type_is_who_uses_it_the_most_first_and_that_a_compiler_read_it_all() {
    let scratch = Scratch::new();
    let bin = compiled(&scratch);

    let text = printed(&scratch, &bin, &["card", "Square"]);

    assert_eq!(
        facts(&text),
        [
            "type cargo repo . geometry/square/Square#, in src/geometry/square.rs",
            "  at src/geometry/square.rs:8-12",
            "  pub struct Square",
            "used by 10 parts, 13 uses: 10 namings, 3 imports; 13 read by a compiler",
            "  src/geometry/square.rs, a file: 2 uses, exact",
            "  cargo repo . geometry/square/impl#[Square][Shape]area()., a function: 2 uses, exact",
            "  cargo repo . report/build()., a function: 2 uses, exact",
            "  src/facade.rs, a file: 1 use, exact",
            "  src/report.rs, a file: 1 use, exact",
            "  and 5 more parts",
            "exact: a compiler read every file as it is now",
        ]
    );
}

#[test]
fn a_signature_written_over_several_lines_is_shown_as_written() {
    let scratch = Scratch::new();
    let bin = compiled(&scratch);

    let text = printed(&scratch, &bin, &["card", "src/geometry.rs:16"]);

    assert_eq!(
        facts(&text)[..5],
        [
            "function cargo repo . geometry/Shape#sides()., in cargo repo . geometry/Shape#",
            "  at src/geometry.rs:13-16",
            "  fn sides() -> u32",
            "      where",
            "          Self: Sized;",
        ]
    );
    assert!(
        text.contains("used by 1 part, 1 use: 1 call; 1 read by a compiler"),
        "`T::sides()` in `total` is its one use:\n{text}"
    );
}

#[test]
fn a_file_changed_since_the_compiler_read_it_makes_the_answer_a_best_effort_and_says_why() {
    let scratch = Scratch::new();
    let bin = compiled(&scratch);
    let square = fs::read_to_string(fixture().join("src/geometry/square.rs")).expect("read");
    scratch.write(
        "src/geometry/square.rs",
        format!("{square}\n// edited\n").as_bytes(),
    );

    for command in ["card", "refs"] {
        let text = printed(&scratch, &bin, &[command, "Square"]);
        let facts = facts(&text);
        let graded: Vec<&str> = facts
            .iter()
            .copied()
            .skip_while(|line| *line != "best effort:")
            .take(4)
            .collect();
        assert_eq!(
            graded,
            [
                "best effort:",
                "  src/geometry/square.rs has changed since a compiler read it, so what it holds is read from the text alone",
                "  2 of its 10 uses are read from the text alone",
                "  1 file's uses are read from the text alone, so a use written there may be missing",
            ],
            "{text}"
        );
    }
    let card = json(&printed(&scratch, &bin, &["card", "Square", "--json"]));
    assert_eq!(card["known"], "best_effort");
    assert_eq!(
        card["best_effort_because"].as_array().map(Vec::len),
        Some(3)
    );
}

#[test]
fn refs_lists_every_use_where_it_is_written_and_how() {
    let scratch = Scratch::new();
    let bin = compiled(&scratch);

    let text = printed(&scratch, &bin, &["refs", "Square"]);

    assert_eq!(
        facts(&text),
        [
            "13 uses of type cargo repo . geometry/square/Square#, 13 read by a compiler",
            "  src/facade.rs:7  src/facade.rs imports it, exact",
            "  src/geometry/square.rs:14  src/geometry/square.rs names it, exact",
            "  src/geometry/square.rs:17  cargo repo . geometry/square/impl#[Square]new(). names it, exact",
            "  src/geometry/square.rs:21  src/geometry/square.rs names it, exact",
            "  src/geometry/square.rs:23  cargo repo . geometry/square/impl#[Square][Shape]area(). names it, exact",
            "  src/geometry/square.rs:23  cargo repo . geometry/square/impl#[Square][Shape]area(). names it, exact",
            "  src/report.rs:6  src/report.rs imports it, through src/facade.rs, exact",
            "  src/report.rs:9  cargo repo . report/build(). names it, through src/facade.rs, exact",
            "  src/report.rs:10  cargo repo . report/build(). names it, through src/facade.rs, exact",
            "  src/report.rs:14  cargo repo . report/describe(). names it, through src/facade.rs, exact",
            "  src/report.rs:21  cargo repo . report/named/built(). names it, exact",
            "  src/stats.rs:6  src/stats.rs imports it, exact",
            "  src/stats.rs:10  cargo repo . stats/of_squares(). names it, exact",
            "exact: a compiler read every file as it is now",
        ]
    );
}

#[test]
fn a_functions_card_lists_its_parameters_as_written_and_says_nothing_of_them_unread() {
    let scratch = Scratch::new();
    let bin = compiled(&scratch);

    let text = printed(&scratch, &bin, &["card", "total"]);

    assert_eq!(
        facts(&text),
        [
            "function cargo repo . geometry/total()., in src/geometry.rs",
            "  at src/geometry.rs:19-23",
            "  pub fn total<T: Shape>(all: &[T]) -> u32",
            "1 parameter",
            "  all: &[T], at src/geometry.rs:20",
            "used by 2 parts, 2 uses: 1 call, 1 import; 2 read by a compiler",
            "  src/stats.rs, a file: 1 use, exact",
            "  cargo repo . stats/of_squares()., a function: 1 use, exact",
            "exact: a compiler read every file as it is now",
        ],
        "the value `of_squares` passes rides on its call, counted once"
    );
    let card = json(&printed(&scratch, &bin, &["card", "total", "--json"]));
    assert_eq!(
        card["parameters"][0]["part"],
        "cargo repo . geometry/total().(all)"
    );
    assert_eq!(card["parameters"][0]["written"], "all: &[T]");
    assert!(card.get("unread").is_none(), "{card}");
}

#[test]
fn refs_of_a_parameter_lists_its_functions_uses_of_it_and_each_call_passing_it_a_value() {
    let scratch = Scratch::new();
    let bin = compiled(&scratch);
    let all = "cargo repo . geometry/total().(all)";

    let text = printed(&scratch, &bin, &["refs", all]);

    assert_eq!(
        facts(&text),
        [
            "2 uses of parameter cargo repo . geometry/total().(all), 2 read by a compiler",
            "  src/geometry.rs:21  cargo repo . geometry/total(). names it, exact",
            "  src/stats.rs:11  cargo repo . stats/of_squares(). passes a value to it, exact",
            "exact: a compiler read every file as it is now",
        ]
    );
    let card = json(&printed(&scratch, &bin, &["card", all, "--json"]));
    assert_eq!(card["kind"], "parameter");
    assert_eq!(card["signature"], "all: &[T]");
    assert_eq!(card["used_by"]["passes"], 1);
    assert!(card.get("unread").is_none(), "{card}");
}

#[test]
fn a_name_two_parts_carry_lists_both_rather_than_pick_one() {
    let scratch = Scratch::new();
    let bin = compiled(&scratch);

    for args in [
        ["card", "area", ""],
        ["refs", "area", "--json"],
        ["card", "area", "--json"],
    ] {
        let args: Vec<&str> = args.into_iter().filter(|arg| !arg.is_empty()).collect();
        let refused = logos(&scratch, &bin, &args);
        assert!(!refused.status.success(), "{refused:?}");
        assert!(refused.stdout.is_empty(), "{refused:?}");
        assert_eq!(
            String::from_utf8(refused.stderr).expect("UTF-8"),
            "logos: `area` names 2 parts; name one by its symbol or its path:
  cargo repo . geometry/square/impl#[Square][Shape]area()., in src/geometry/square.rs
  cargo repo . geometry/Shape#area()., in cargo repo . geometry/Shape#
"
        );
    }
}

#[test]
fn find_ranks_a_name_that_is_the_text_first_then_one_opening_with_it() {
    let scratch = Scratch::new();
    let bin = compiled(&scratch);

    let text = printed(&scratch, &bin, &["find", "SQUARE"]);

    assert_eq!(
        facts(&text),
        [
            "4 parts named with `SQUARE`",
            "  type cargo repo . geometry/square/Square#, at src/geometry/square.rs:8-12",
            "  parameter cargo repo . report/describe().(square), at src/report.rs:14",
            "  file src/geometry/square.rs",
            "  function cargo repo . stats/of_squares()., at src/stats.rs:9-12",
            "0 decisions in force hold `SQUARE`",
        ]
    );
}

#[test]
fn every_answer_as_json_holds_to_the_published_schema() {
    let scratch = Scratch::new();
    let bin = compiled(&scratch);

    let card = json(&printed(&scratch, &bin, &["card", "Square", "--json"]));
    assert_eq!(card["part"], "cargo repo . geometry/square/Square#");
    assert_eq!(card["known"], "exact");
    assert_eq!(card["used_by"]["uses"], 13);
    assert_eq!(card["used_by"]["imports"], 3);
    assert_eq!(card["used_by"]["left_out"], 5);
    assert_eq!(card["used_by"]["users"].as_array().map(Vec::len), Some(5));

    let folder = json(&printed(&scratch, &bin, &["card", "src", "--json"]));
    assert_eq!(folder["kind"], "folder");
    assert!(folder.get("signature").is_none(), "{folder}");
    assert!(folder.get("unread").is_none(), "{folder}");

    let refs = json(&printed(&scratch, &bin, &["refs", "Square", "--json"]));
    assert_eq!(refs["total"], 13);
    assert_eq!(refs["exact"], 13);
    assert_eq!(refs["refs"][0]["path"], "src/facade.rs");
    assert_eq!(refs["refs"][0]["line"], 7);
    assert_eq!(refs["refs"][0]["how"], "imports");
    assert_eq!(refs["refs"][6]["through"], "src/facade.rs");

    let found = json(&printed(&scratch, &bin, &["find", "s", "--json"]));
    assert_eq!(
        found["total"], 18,
        "self twice, side and square are parameters"
    );
    assert_eq!(found["left_out"], 0);
}

#[test]
fn a_reading_command_given_nothing_to_read_is_a_usage_error() {
    let scratch = Scratch::new();
    let bin = scratch.cache("bin");
    for (command, said) in [
        ("card", "logos: card needs the part it is of\n"),
        ("find", "logos: find needs the text a name holds\n"),
        ("refs", "logos: refs needs the part whose uses it lists\n"),
    ] {
        let output = logos(&scratch, &bin, &[command]);
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        let stderr = String::from_utf8(output.stderr).expect("UTF-8");
        assert!(stderr.starts_with(said), "{stderr}");
    }
}

/// A Python file of sixty functions, one of whose defaults holds a
/// right-to-left override, committed with no compiler run.
fn uncompiled(scratch: &Scratch) -> PathBuf {
    let mut text = String::from(
        "# SPDX-License-Identifier: Apache-2.0\n# Copyright (c) Viacheslav Shynkarenko\n\n",
    );
    for at in 0..60 {
        text.push_str(&format!("def f_{at}(x):\n    return x\n\n\n"));
    }
    text.push_str("def mark(x=\"\u{202e}txt.exe\"):\n    return f_1(x)\n");
    scratch.write("many.py", text.as_bytes());
    scratch.git(&["init", "-q"]);
    scratch.commit_all();
    let bin = scratch.cache("bin");
    let indexed = logos(scratch, &bin, &["index"]);
    assert!(indexed.status.success(), "{indexed:?}");
    bin
}

#[test]
fn a_long_list_says_how_many_it_left_out() {
    let scratch = Scratch::new();
    let bin = uncompiled(&scratch);

    let text = printed(&scratch, &bin, &["find", "f_"]);
    let facts = facts(&text);

    assert_eq!(facts[0], "60 parts named with `f_`");
    assert_eq!(facts.len(), 1 + 50 + 1 + 1, "{text}");
    assert_eq!(facts[51], "  and 10 more");
    let found = json(&printed(&scratch, &bin, &["find", "f_", "--json"]));
    assert_eq!(found["found"].as_array().map(Vec::len), Some(50));
    assert_eq!(found["left_out"], 10);
}

#[test]
fn a_part_no_compiler_read_is_a_best_effort_and_its_signature_is_shown_defused() {
    let scratch = Scratch::new();
    let bin = uncompiled(&scratch);

    let card = printed(&scratch, &bin, &["card", "mark"]);
    assert!(!card.contains('\u{202e}'), "{card:?}");
    assert!(
        card.contains("  def mark(x=\"\\u{202e}txt.exe\"):  · derived"),
        "{card}"
    );
    assert!(
        card.contains(
            "  no compiler has read many.py, so what it holds is read from the text alone  · derived"
        ),
        "{card}"
    );

    let refs = printed(&scratch, &bin, &["refs", "f_1"]);
    let facts = facts(&refs);
    assert_eq!(
        facts[0],
        "1 use of function python repo . many/f_1()., 0 read by a compiler"
    );
    assert!(
        facts[1].starts_with("  many.py:"),
        "a use the text alone read still says where it is: {refs}"
    );
    assert!(facts[1].contains("calls it, best effort by "), "{refs}");
}

/// A repository of schemas alone, indexed on the syntax tier.
fn schemas(scratch: &Scratch) -> PathBuf {
    scratch.write(
        "schema.graphql",
        b"type Query {\n  shape(id: ID!, first: Int = 10): Shape\n}\n\ntype Shape { name: String }\n",
    );
    scratch.write(
        "schema.prisma",
        b"model Shape {\n  id   Int    @id\n  name String\n}\n",
    );
    scratch.write(
        "area.sql",
        b"CREATE FUNCTION area(side integer) RETURNS integer AS $$ SELECT side * side $$ LANGUAGE sql;\n",
    );
    scratch.git(&["init", "-q"]);
    scratch.commit_all();
    let bin = scratch.cache("bin");
    fs::create_dir_all(&bin).expect("a directory is made");
    let indexed = logos(scratch, &bin, &["index"]);
    assert!(indexed.status.success(), "{indexed:?}");
    bin
}

#[test]
fn a_schema_parts_card_lists_the_parameters_its_language_reads_and_calls_none_unread() {
    let scratch = Scratch::new();
    let bin = schemas(&scratch);
    let card = |part: &str| json(&printed(&scratch, &bin, &["card", part, "--json"]));

    let field = card("graphql . . Query#shape().");
    let routine = card("sql . . area().");
    let column = card("prisma . . Shape#name.");

    let written = |card: &serde_json::Value| -> Vec<String> {
        card["parameters"]
            .as_array()
            .map(|all| {
                all.iter()
                    .map(|one| one["written"].as_str().unwrap_or_default().to_owned())
                    .collect()
            })
            .unwrap_or_default()
    };
    assert_eq!(written(&field), ["id: ID!", "first: Int = 10"], "{field}");
    assert_eq!(written(&routine), ["side integer"], "{routine}");
    for card in [&field, &routine, &column] {
        assert!(card.get("unread").is_none(), "{card}");
    }
}
