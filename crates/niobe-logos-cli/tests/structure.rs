// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos structure`, on small repositories written here: the components
//! `.logos/structure.toml` names drawn with what each is for and the uses
//! between the code they hold, the inside of one, what no longer fits the
//! code said, a file that cannot be read passed over and said, the packages
//! of the manifests where nobody wrote one, many modules put into groups by
//! their uses, tests counted and left out, and `--json` and `logos serve`
//! held to the published schemas.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

#[path = "../../niobe-logos-proto/tests/checker/mod.rs"]
mod checker;

use std::io::Write as _;
use std::process::{Command, Output, Stdio};

use common::Scratch;
use niobe_logos_proto::{ANSWERS_SCHEMA, SERVE_SCHEMA};
use serde_json::{Value, json};

const HEADER: &str =
    "# SPDX-License-Identifier: Apache-2.0\n# Copyright (c) Viacheslav Shynkarenko\n\n";

/// `app` uses `store` twice and `util` once, `store` uses `util` once and
/// `report` uses `store` once; the test uses `app`.
const FILES: &[(&str, &str)] = &[
    (
        "src/app.py",
        "from store import keep, drop\nfrom util import clean\n\n\ndef run(text):\n    keep(clean(text))\n    drop()\n",
    ),
    (
        "src/store.py",
        "from util import clean\n\n\ndef keep(text):\n    return clean(text)\n\n\ndef drop():\n    return None\n",
    ),
    ("src/util.py", "def clean(text):\n    return text.strip()\n"),
    (
        "src/report.py",
        "from store import drop\n\n\ndef report():\n    drop()\n",
    ),
    (
        "tests/test_app.py",
        "from app import run\n\n\ndef test_run():\n    run(\"a\")\n",
    ),
];

const WRITTEN: &str = r#"[[component]]
name = "front"
purpose = "What a person runs."
holds = ["src/app.py", "src/report.py"]

[[component]]
name = "back"
purpose = "What is kept, and how it is cleaned first."
holds = ["src/store.py", "src/util.py"]
"#;

fn laid_out(files: &[(&str, &str)], written: Option<&str>) -> Scratch {
    let scratch = Scratch::new();
    scratch.git(&["init", "-q"]);
    for (path, text) in files {
        scratch.write(path, format!("{HEADER}{text}").as_bytes());
    }
    if let Some(written) = written {
        scratch.write(".logos/structure.toml", written.as_bytes());
    }
    scratch.commit_all();
    scratch.age();
    scratch
}

fn command(scratch: &Scratch, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_logos"));
    command
        .args(args)
        .current_dir(scratch.repo())
        .env("LOGOS_CACHE_DIR", scratch.cache("cache"))
        .env("LOGOS_DATA_DIR", scratch.cache("data"))
        .env("CLAUDE_CONFIG_DIR", scratch.cache("claude"));
    command
}

fn logos(scratch: &Scratch, args: &[&str]) -> Output {
    command(scratch, args).output().expect("logos runs")
}

fn printed(scratch: &Scratch, args: &[&str]) -> String {
    let output = logos(scratch, args);
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).expect("UTF-8")
}

fn read(scratch: &Scratch, at: &[&str]) -> Value {
    let args: Vec<&str> = std::iter::once("structure")
        .chain(at.iter().copied())
        .chain(["--json"])
        .collect();
    let value: Value = serde_json::from_str(&printed(scratch, &args)).expect("JSON");
    checker::holds(ANSWERS_SCHEMA, &value);
    value["structure"].clone()
}

fn names(level: &Value) -> Vec<&str> {
    level["components"]
        .as_array()
        .expect("components")
        .iter()
        .map(|one| one["name"].as_str().expect("a name"))
        .collect()
}

fn links(level: &Value) -> Vec<(&str, &str, u64)> {
    level["links"]
        .as_array()
        .expect("links")
        .iter()
        .map(|link| {
            (
                link["from"].as_str().expect("from"),
                link["to"].as_str().expect("to"),
                link["uses"].as_u64().expect("uses"),
            )
        })
        .collect()
}

#[test]
fn what_is_written_is_drawn_with_what_each_component_is_for_and_the_uses_of_its_code() {
    let scratch = laid_out(FILES, Some(WRITTEN));

    let level = read(&scratch, &[]);

    assert_eq!(level["read_from"], "written");
    assert_eq!(names(&level), ["front", "back"]);
    // An import uses its module and each name it brings, and each call its
    // function: app's two imports are two and three and its calls three, and
    // report's import two and its call one.
    assert_eq!(links(&level), [("front", "back", 11)]);
    assert_eq!(level["tests"], 1);
    assert_eq!(level["components"][0]["files"], 2);
    assert_eq!(level["components"][0]["purpose"], "What a person runs.");
    assert_eq!(level["components"][0]["part"], Value::Null);
    assert_eq!(level.get("unfit"), None);

    let text = printed(&scratch, &["structure"]);
    let picture: Vec<&str> = text
        .lines()
        .skip(3)
        .take_while(|line| !line.is_empty())
        .collect();
    assert_eq!(
        picture,
        [
            "   ╭────────────────────╮",
            "   │ front              │",
            "   │ What a person runs │",
            "   ╰──────────┬─────────╯",
            "              │",
            "              ▼",
            "╭──────────────────────────╮",
            "│ back                     │",
            "│ What is kept, and how it │",
            "│ is cleaned first         │",
            "╰──────────────────────────╯",
        ],
        "{text}"
    );
}

#[test]
fn a_component_opens_into_its_modules_and_a_module_into_none() {
    let scratch = laid_out(FILES, Some(WRITTEN));

    let level = read(&scratch, &["back"]);

    assert_eq!(level["at"], json!(["back"]));
    assert_eq!(level["read_from"], "modules");
    assert_eq!(names(&level), ["store", "util"]);
    assert_eq!(links(&level), [("store", "util", 3)]);
    assert_eq!(level["components"][0]["part"], "src/store.py");
    assert_eq!(level["components"][0]["opens"], false);

    let refused = logos(&scratch, &["structure", "back", "util"]);
    assert!(!refused.status.success());
    let said = String::from_utf8(refused.stderr).expect("UTF-8");
    assert!(said.contains("logos graph src/util.py"), "{said}");
    let refused = logos(&scratch, &["structure", "side"]);
    let said = String::from_utf8(refused.stderr).expect("UTF-8");
    assert!(said.contains("`side` is no component at the top"), "{said}");
}

#[test]
fn what_no_longer_fits_the_code_is_said_and_code_no_component_holds_is_drawn() {
    let gone = WRITTEN.replace("src/util.py", "src/clean.py");
    let scratch = laid_out(FILES, Some(&gone));

    let level = read(&scratch, &[]);

    assert_eq!(names(&level), ["front", "back", "everything else"]);
    assert_eq!(
        level["unfit"],
        json!(["`back` holds `src/clean.py`, and no code is there now"])
    );
}

#[test]
fn a_file_naming_more_that_is_gone_than_is_said_counts_the_rest() {
    let gone: Vec<String> = (0..30).map(|at| format!("\"gone/{at}.py\"")).collect();
    let written = format!(
        "[[component]]\nname = \"front\"\nholds = [\"src/app.py\", {}]\n",
        gone.join(", ")
    );
    let scratch = laid_out(FILES, Some(&written));

    let level = read(&scratch, &[]);

    let unfit = level["unfit"].as_array().expect("said");
    assert_eq!(unfit.len(), 21);
    assert_eq!(unfit[20], "10 more like these");
}

#[test]
fn a_file_that_is_not_one_is_said_and_the_code_drawn_without_it() {
    let scratch = laid_out(FILES, Some("[[component]]\nname = \"front\"\n"));

    let level = read(&scratch, &[]);

    assert_eq!(level["read_from"], "modules");
    assert_eq!(names(&level).len(), 4);
    let said = level["unfit"][0].as_str().expect("said");
    assert!(
        said.starts_with(".logos/structure.toml is not read: "),
        "{said}"
    );
}

#[test]
fn where_nobody_wrote_one_the_packages_are_its_components() {
    let package = |name: &str, about: &str| {
        format!("[project]\nname = \"{name}\"\ndescription = \"{about}\"\n")
    };
    let (front, back) = (package("shop", "Sells."), package("stock", "Counts."));
    let scratch = laid_out(
        &[
            ("shop/pyproject.toml", &front),
            ("shop/sell.py", "def sell():\n    return 1\n"),
            ("stock/pyproject.toml", &back),
            ("stock/count.py", "def count():\n    return 1\n"),
        ],
        None,
    );

    let level = read(&scratch, &[]);

    assert_eq!(level["read_from"], "packages");
    assert_eq!(names(&level), ["shop", "stock"]);
    assert_eq!(level["components"][1]["purpose"], "Counts.");
    assert_eq!(level["components"][1]["part"], "stock");
}

#[test]
fn many_modules_are_put_into_groups_by_the_uses_between_them() {
    // Two rounds of seven, each module using the next of its own round, and
    // one use from the first round to the second.
    let mut files: Vec<(String, String)> = Vec::new();
    for round in ["a", "b"] {
        for at in 0..7 {
            let next = (at + 1) % 7;
            let mut text = format!(
                "from {round}{next} import {round}_{next}\n\n\ndef {round}_{at}():\n    return {round}_{next}()\n"
            );
            if (round, at) == ("a", 0) {
                text = format!("from b0 import b_0\n{text}\n\ndef more():\n    return b_0()\n");
            }
            files.push((format!("src/{round}{at}.py"), text));
        }
    }
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();
    let scratch = laid_out(&files, None);

    let level = read(&scratch, &[]);

    assert_eq!(level["read_from"], "uses");
    let components = level["components"].as_array().expect("components");
    assert!((2..=6).contains(&components.len()), "{level:#}");
    for one in components {
        let holds = one["holds"].as_array().expect("holds");
        let rounds: std::collections::BTreeSet<&str> = holds
            .iter()
            .map(|path| &path.as_str().expect("a path")[4..5])
            .collect();
        assert_eq!(rounds.len(), 1, "{one:#}");
    }
    let group = components
        .iter()
        .find(|one| one["is"] == "group")
        .expect("a group");
    let inside = read(&scratch, &[group["name"].as_str().expect("a name")]);
    assert_eq!(inside["read_from"], "modules");
    assert_eq!(
        Some(names(&inside).len()),
        group["holds"].as_array().map(Vec::len)
    );
}

#[test]
fn logos_serve_answers_the_level_drawn() {
    let scratch = laid_out(FILES, Some(WRITTEN));
    let ask = json!({"jsonrpc": "2.0", "id": 1, "method": "structure", "params": {"at": ["back"]}});
    checker::holds(SERVE_SCHEMA, &ask);
    let mut child = command(&scratch, &["serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("logos serve starts");
    let mut stdin = child.stdin.take().expect("a pipe");
    writeln!(stdin, "{ask}").expect("asked");
    drop(stdin);
    let output = child.wait_with_output().expect("logos serve ends");
    let text = String::from_utf8(output.stdout).expect("UTF-8");
    let answer: Value =
        serde_json::from_str(text.lines().next().expect("an answer")).expect("JSON");
    checker::holds(ANSWERS_SCHEMA, &answer["result"]);
    assert_eq!(names(&answer["result"]["structure"]), ["store", "util"]);
    assert_eq!(
        answer["result"]["drawing"]["boxes"]["boxes"][0]["part"],
        "store"
    );
}
