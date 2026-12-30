// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos graph`, on small repositories written here: a level drawn in box
//! characters with a part above the parts it uses, a link two others imply
//! left out and one against the order drawn rising, every line leaving the
//! foot of its part and reaching the head of the part it uses, `--json`
//! held to the published schema, a name shown defused, a level of one part
//! drawn alone, parts no line joins in the middle under the drawing, and a level of more parts than a picture holds given as
//! its matrix.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

#[path = "../../niobe-logos-proto/tests/checker/mod.rs"]
mod checker;

use std::process::{Command, Output};

use common::Scratch;
use niobe_logos_proto::ANSWERS_SCHEMA;
use serde_json::Value;

const HEADER: &str =
    "# SPDX-License-Identifier: Apache-2.0\n# Copyright (c) Viacheslav Shynkarenko\n\n";

/// `app` uses `store` and `util`, `store` uses `util`, and `util` reads a
/// name back from `app`: `app` uses `util` through `store` as well, and
/// one of the three going round has to rise.
const FILES: &[(&str, &str)] = &[
    (
        "src/app.py",
        "from store import keep, keep_all\nfrom util import clean\n\nNAME = \"app\"\n\n\ndef run(text):\n    keep(clean(text))\n    keep_all([text])\n",
    ),
    (
        "src/store.py",
        "from util import clean\n\n\ndef keep(text):\n    return clean(text)\n\n\ndef keep_all(texts):\n    return [clean(text) for text in texts]\n",
    ),
    (
        "src/util.py",
        "from app import NAME\n\n\ndef clean(text):\n    return NAME + text.strip()\n",
    ),
];

fn laid_out(files: &[(&str, &str)]) -> Scratch {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    for (path, text) in files {
        scratch.write(path, format!("{HEADER}{text}").as_bytes());
    }
    scratch.commit_all();
    scratch.age();
    scratch
}

fn logos(scratch: &Scratch, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logos"))
        .args(args)
        .current_dir(scratch.repo())
        .env("LOGOS_CACHE_DIR", scratch.cache("cache"))
        .env("LOGOS_DATA_DIR", scratch.cache("data"))
        .env("CLAUDE_CONFIG_DIR", scratch.cache("claude"))
        .output()
        .expect("logos runs")
}

fn printed(scratch: &Scratch, args: &[&str]) -> String {
    let output = logos(scratch, args);
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).expect("UTF-8")
}

fn json(scratch: &Scratch, args: &[&str]) -> Value {
    let value: Value = serde_json::from_str(&printed(scratch, args)).expect("JSON");
    checker::holds(ANSWERS_SCHEMA, &value);
    value
}

#[test]
fn a_level_is_drawn_with_each_part_above_the_parts_it_uses_and_every_link_listed() {
    let scratch = laid_out(FILES);

    let text = printed(&scratch, &["graph", "src"]);

    let picture: Vec<&str> = text
        .lines()
        .skip(2)
        .take_while(|line| !line.is_empty())
        .collect();
    assert_eq!(picture, PICTURE, "{text}");
    for line in [
        "src: 3 parts under it, 4 links between them",
        "links, the most used first:",
        "drawn rising, a part using one drawn above it: src/util.py uses src/app.py",
        "not drawn, since lines through other parts already join them: src/app.py uses src/util.py",
    ] {
        assert!(
            text.lines().any(|printed| printed == line),
            "`{line}` in:\n{text}"
        );
    }
}

/// The picture of `FILES`' `src`, as read by eye: `app` on top, `store`
/// under it and `util` at the foot, the line from `util` back up to `app`
/// rising, and `app`'s own use of `util` left to the path through `store`.
const PICTURE: &[&str] = &[
    "   ╭────────╮",
    "   │ app.py │",
    "   ╰────┬───╯",
    "      ▲ │",
    "╭─────╯ │",
    "│       ▼",
    "│ ╭──────────╮",
    "│ │ store.py │",
    "│ ╰─────┬────╯",
    "│       │",
    "╰─────╮ │",
    "      │ ▼",
    "   ╭──┴──────╮",
    "   │ util.py │",
    "   ╰─────────╯",
];

/// A box as the JSON places it: its column, row, width and height.
type Frame = (u64, u64, u64, u64);

#[test]
fn the_json_places_each_box_and_routes_each_line_from_the_foot_of_one_to_the_head_of_another() {
    let scratch = laid_out(FILES);

    let value = json(&scratch, &["graph", "src", "--json"]);

    let boxes = &value["drawing"]["boxes"];
    let frame = |part: &str| -> Frame {
        let found = boxes["boxes"]
            .as_array()
            .expect("boxes")
            .iter()
            .find(|placed| placed["part"] == part)
            .unwrap_or_else(|| panic!("{part} is drawn: {boxes}"));
        let at = |key: &str| found[key].as_u64().expect("a cell");
        (at("column"), at("row"), at("width"), at("height"))
    };
    let (app, store, util) = (
        frame("src/app.py"),
        frame("src/store.py"),
        frame("src/util.py"),
    );
    assert!(app.1 < store.1 && store.1 < util.1, "{boxes}");
    let lines = boxes["lines"].as_array().expect("lines");
    assert_eq!(lines.len(), 3, "{boxes}");
    for line in lines {
        let route: Vec<(u64, u64)> = line["route"]
            .as_array()
            .expect("a route")
            .iter()
            .map(|cell| {
                (
                    cell[0].as_u64().expect("a column"),
                    cell[1].as_u64().expect("a row"),
                )
            })
            .collect();
        let (from, to) = (
            frame(line["from"].as_str().expect("from")),
            frame(line["to"].as_str().expect("to")),
        );
        let (start, end) = (route[0], route[route.len() - 1]);
        let within =
            |cell: (u64, u64), frame: Frame| cell.0 > frame.0 && cell.0 < frame.0 + frame.2 - 1;
        assert!(within(start, from) && within(end, to), "{line}");
        if line["rises"] == true {
            assert_eq!(
                (line["from"].as_str(), line["to"].as_str()),
                (Some("src/util.py"), Some("src/app.py"))
            );
            assert_eq!(
                start.1 + 1,
                from.1,
                "a rising line leaves the top of its frame: {line}"
            );
            assert_eq!(
                end.1,
                to.1 + to.3,
                "and its head is under the part used: {line}"
            );
        } else {
            assert_eq!(
                start.1,
                from.1 + from.3,
                "a line leaves the foot of its frame: {line}"
            );
            assert_eq!(
                end.1 + 1,
                to.1,
                "and its head is over the part used: {line}"
            );
        }
    }
    assert_eq!(
        boxes["implied"],
        serde_json::json!([{ "from": "src/app.py", "to": "src/util.py" }])
    );
    assert_eq!(value["graph"]["links"].as_array().map(Vec::len), Some(4));
}

#[test]
fn a_name_with_a_direction_mark_is_shown_by_its_escape_in_the_box_and_the_list() {
    let mut files = FILES.to_vec();
    files.push((
        "src/in\u{202e}verse.py",
        "from util import clean\n\nclean(\"x\")\n",
    ));
    let scratch = laid_out(&files);

    let text = printed(&scratch, &["graph", "src"]);

    assert!(!text.contains('\u{202e}'), "{text:?}");
    assert!(text.contains("│ in\\u{202e}verse.py │"), "{text}");
    assert!(
        text.contains("src/in\\u{202e}verse.py uses src/util.py"),
        "{text}"
    );
}

#[test]
fn a_level_of_one_part_and_no_link_is_its_box_alone() {
    let scratch = laid_out(FILES);

    let text = printed(&scratch, &["graph"]);

    assert_eq!(
        text,
        "the repository's root: 1 part under it, 0 links between them\n\n╭─────╮\n│ src │\n╰─────╯\n\n  uses read by the syntax tier's best effort in 3 files\n"
    );
}

#[test]
fn a_level_of_more_parts_than_a_picture_holds_is_given_as_its_matrix() {
    let files: Vec<(String, String)> = (0..41)
        .map(|at| {
            let text = if at == 0 {
                "def step00():\n    return 0\n".to_owned()
            } else {
                let below = at - 1;
                format!(
                    "from m{below:02} import step{below:02}\n\n\ndef step{at:02}():\n    return step{below:02}()\n"
                )
            };
            (format!("many/m{at:02}.py"), text)
        })
        .collect();
    let borrowed: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();
    let scratch = laid_out(&borrowed);

    let text = printed(&scratch, &["graph", "many"]);
    assert!(
        text.contains(
            "not drawn, since it holds more than 40 parts; its uses instead, each row's of each column's:"
        ),
        "{text}"
    );
    assert!(!text.contains('╭'), "{text}");

    let value = json(&scratch, &["graph", "many", "--json"]);
    let matrix = &value["drawing"]["matrix"];
    let parts = matrix["parts"].as_array().expect("parts");
    assert_eq!(parts.len(), 41);
    assert_eq!(parts[0], "many/m40.py", "the part nothing uses first");
    let uses: Vec<Vec<u64>> = serde_json::from_value(matrix["uses"].clone()).expect("rows");
    let in_matrix: u64 = uses.iter().flatten().sum();
    let in_links: u64 = value["graph"]["links"]
        .as_array()
        .expect("links")
        .iter()
        .map(|link| link["uses"].as_u64().expect("uses"))
        .sum();
    assert_eq!(in_matrix, in_links);
    for (row, used) in uses.iter().enumerate() {
        for (column, &count) in used.iter().enumerate() {
            assert!(
                count == 0 || column == row + 1,
                "each uses the next one down alone"
            );
        }
    }
}

/// The first cell `spans` cover and the one past their last.
fn around(spans: impl Iterator<Item = (i64, i64)>) -> (i64, i64) {
    let (left, right) = spans.fold((i64::MAX, 0), |(left, right), (from, to)| {
        (left.min(from), right.max(to))
    });
    (left, right)
}

#[test]
fn parts_no_line_joins_stand_in_rows_in_the_middle_under_the_drawing() {
    let alone: Vec<(String, String)> = (0..12)
        .map(|at| {
            (
                format!("src/standing_alone_{at}.py"),
                format!("LONE_{at} = {at}\n"),
            )
        })
        .collect();
    let mut files = FILES.to_vec();
    files.extend(
        alone
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str())),
    );
    let scratch = laid_out(&files);

    let drawing = json(&scratch, &["graph", "--json", "src"])["drawing"]["boxes"].clone();

    let number = |value: &Value| value.as_i64().expect("a number");
    let columns = number(&drawing["columns"]);
    let boxes = drawing["boxes"].as_array().expect("boxes");
    let lone = |part: &Value| part["part"].as_str().expect("a name").contains("alone");
    let span = |part: &Value| {
        let left = number(&part["column"]);
        (left, left + number(&part["width"]))
    };
    let mut rows: Vec<i64> = boxes
        .iter()
        .filter(|part| lone(part))
        .map(|part| number(&part["row"]))
        .collect();
    rows.sort_unstable();
    rows.dedup();
    assert!(rows.len() > 1, "the parts wrap into rows: {drawing}");
    let mut spans: Vec<(i64, i64)> = rows
        .iter()
        .map(|row| {
            around(
                boxes
                    .iter()
                    .filter(|part| lone(part) && number(&part["row"]) == *row)
                    .map(span),
            )
        })
        .collect();
    let cells = drawing["lines"]
        .as_array()
        .expect("lines")
        .iter()
        .flat_map(|line| line["route"].as_array().expect("a route"))
        .map(|cell| (number(&cell[0]), number(&cell[0]) + 1));
    spans.push(around(
        boxes
            .iter()
            .filter(|part| !lone(part))
            .map(span)
            .chain(cells),
    ));
    for (left, right) in spans {
        assert!(
            (left - (columns - right)).abs() <= 1,
            "{left} free before {left}..{right} of {columns}: {drawing}"
        );
    }
}
