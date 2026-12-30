// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos node`, on the `attention` fixture with a second commit and a
//! decision laid over it: each part's figures as the fixture's README works
//! them out by hand, a part named by a path, a symbol, a `path:line` or a
//! name, a name two parts carry refused with both listed, and `--json` held
//! to the schema the answers are published in.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a failed expectation is the test failing"
)]

mod common;

#[path = "../../niobe-logos-proto/tests/checker/mod.rs"]
mod checker;

use std::path::Path;
use std::process::{Command, Output};

use common::{Scratch, lay_out_attention};
use niobe_logos_proto::ANSWERS_SCHEMA;

/// The second commit: a file of its own whose function shares a name with
/// `src/report.py`'s.
const MORE: &str = "# SPDX-License-Identifier: Apache-2.0
# Copyright (c) Viacheslav Shynkarenko

from shapes import area


def report(width, height):
    return 2 * area(width, height)
";

fn logos(scratch: &Scratch, config: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_logos"))
        .args(args)
        .current_dir(scratch.repo())
        .env("LOGOS_CACHE_DIR", scratch.cache("cache"))
        .env("LOGOS_DATA_DIR", scratch.cache("data"))
        .env("CLAUDE_CONFIG_DIR", config)
        .output()
        .expect("logos runs")
}

/// The fixture laid out with Niobe's store, `src/more.py` committed after
/// it as a feature, and a decision recorded on `area()`; the CLI's config
/// directory.
fn laid_out(scratch: &Scratch) -> std::path::PathBuf {
    let config = lay_out_attention(scratch, true);
    scratch.write("src/more.py", MORE.as_bytes());
    scratch.git(&["add", "src/more.py"]);
    scratch.git(&[
        "-c",
        "user.name=A",
        "-c",
        "user.email=a@example.com",
        "commit",
        "-qm",
        "feat: report the area twice",
    ]);
    scratch.age();
    let decided = logos(
        scratch,
        &config,
        &[
            "decide",
            "Area is width times height.",
            "--about",
            "src/shapes.py:5",
            "--why",
            "It was the sum.",
        ],
    );
    assert!(decided.status.success(), "{decided:?}");
    config
}

fn printed(scratch: &Scratch, config: &Path, args: &[&str]) -> String {
    let output = logos(scratch, config, args);
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).expect("UTF-8")
}

fn holds_lines(text: &str, lines: &[&str]) {
    for line in lines {
        assert!(
            text.lines().any(|printed| printed == *line),
            "`{line}` is not a line of:\n{text}"
        );
    }
}

#[test]
fn logos_node_prints_each_facet_of_a_file_as_the_readme_works_it_out() {
    let scratch = Scratch::new();
    let config = laid_out(&scratch);

    let text = printed(&scratch, &config, &["node", "src/shapes.py"]);

    holds_lines(
        &text,
        &[
            "file src/shapes.py, in src",
            "code: 2 parts under it",
            "  function area, 2 under it",
            "  function perimeter, 2 under it",
            "links with the parts beside it: 2",
            "  src/more.py uses src/shapes.py: 3 uses, 0 read by a compiler",
            "  src/report.py uses src/shapes.py: 3 uses, 0 read by a compiler",
            "decisions: 1, the newest first",
            "    why: It was the sum.",
            "code changes in git: 2 of 2 commits read, back to 2026-12-24"
                .replace("2026-12-24", &today(&text))
                .as_str(),
            "  with the parts under it: unknown 1 commit +9 −0",
            "  itself: unknown 1 commit +5 −0",
            "  with the parts under it: 1 edit +1 −1",
            "  its own file: 1 edit +1 −1",
            "  to files no part holds, in the whole record: —",
            "tokens, shared out as an estimate (turn-places): 2 turns read, 1 on a place in the repository",
            "    claude-haiku-5-5                                  6            6             8             8",
            "    claude-opus-5-5                                  61           64           524         2,284",
            "    claude-haiku-5-5                                  3            3             4             4",
            "    claude-opus-5-5                                  31           32           262         1,142",
            "    claude-opus-5-5                                 130          139         1,050         4,870",
            "    claude-opus-5-5                                   7            9             0           300",
            "code-proof reports: 0",
        ],
    );
    assert!(
        text.lines()
            .any(|line| line.ends_with(" by a person, fresh: Area is width times height.")),
        "{text}"
    );
}

/// The day the decision was recorded, as the printout gives it.
fn today(text: &str) -> String {
    text.lines()
        .find_map(|line| {
            line.strip_prefix("  ")?
                .split_once(" by a person")?
                .0
                .get(..10)
        })
        .expect("the decision is listed")
        .to_owned()
}

#[test]
fn the_root_a_folder_a_function_and_a_file_hold_the_figures_the_readme_works_out() {
    let scratch = Scratch::new();
    let config = laid_out(&scratch);

    let root = printed(&scratch, &config, &["node"]);
    holds_lines(
        &root,
        &[
            "folder the repository's root",
            "code: 1 part under it",
            "  folder src, 3 under it",
            "  with the parts under it: feature 1 commit +8 −0; unknown 1 commit +23 −0",
            "  itself: unknown 1 commit +6 −0",
            "  with the parts under it: 1 edit +1 −1",
            "  its own file: —",
        ],
    );
    let src = printed(&scratch, &config, &["node", "src"]);
    holds_lines(
        &src,
        &[
            "folder src, in the repository's root",
            "code: 3 parts under it",
            "  with the parts under it: feature 1 commit +8 −0; unknown 1 commit +17 −0",
            "  itself: —",
        ],
    );
    let more = printed(&scratch, &config, &["node", "src/more.py"]);
    holds_lines(
        &more,
        &[
            "file src/more.py, in src",
            "decisions: 0",
            "  with the parts under it: feature 1 commit +8 −0",
            "  itself: feature 1 commit +6 −0",
            "  with the parts under it: —",
        ],
    );
    let tokens: Vec<&str> = more
        .lines()
        .skip_while(|line| !line.starts_with("tokens,"))
        .take(6)
        .collect();
    assert_eq!(
        tokens[2..],
        ["  with the parts under it", "    —", "  itself", "    —"],
        "no turn worked on it: an em dash, never a zero"
    );
}

#[test]
fn a_part_is_named_by_its_path_its_symbol_a_line_or_a_name_and_a_name_two_carry_lists_both() {
    let scratch = Scratch::new();
    let config = laid_out(&scratch);
    let area = "function python repo . `src.shapes`/area()., in src/shapes.py";

    for named in [
        "src/shapes.py:5",
        "area",
        "python repo . `src.shapes`/area().",
    ] {
        let text = printed(&scratch, &config, &["node", named]);
        holds_lines(
            &text,
            &[area, "  with the parts under it: unknown 1 commit +2 −0"],
        );
    }
    let header = printed(&scratch, &config, &["node", "src/report.py:2"]);
    holds_lines(&header, &["file src/report.py, in src"]);

    let both = logos(&scratch, &config, &["node", "report"]);
    assert!(!both.status.success());
    assert_eq!(
        String::from_utf8(both.stderr).expect("UTF-8"),
        "logos: `report` names 2 parts; name one by its symbol or its path:
  python repo . `src.more`/report()., in src/more.py
  python repo . `src.report`/report()., in src/report.py
"
    );
    let none = logos(&scratch, &config, &["node", "nowhere"]);
    assert!(!none.status.success());
    assert!(
        String::from_utf8_lossy(&none.stderr).contains("`nowhere` is no part the index holds"),
        "{none:?}"
    );
}

#[test]
fn the_json_is_the_node_answer_and_holds_to_its_published_schema() {
    let scratch = Scratch::new();
    let config = laid_out(&scratch);

    for named in ["src/shapes.py", "area", "src"] {
        let text = printed(&scratch, &config, &["node", named, "--json"]);
        let value: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        checker::holds(ANSWERS_SCHEMA, &value);
        if named == "area" {
            assert_eq!(value["part"], "python repo . `src.shapes`/area().");
            assert_eq!(value["work"]["own"][0]["added"], 2);
            assert_eq!(value["decisions"]["total"], 1);
        }
    }
}

#[test]
fn text_from_a_record_is_printed_defused() {
    let scratch = Scratch::new();
    let config = laid_out(&scratch);
    let decided = logos(
        &scratch,
        &config,
        &[
            "decide",
            "Keep \u{202e}txt.exe as it reads.",
            "--about",
            "src/more.py",
        ],
    );
    assert!(decided.status.success(), "{decided:?}");

    let text = printed(&scratch, &config, &["node", "src/more.py"]);

    assert!(!text.contains('\u{202e}'), "{text:?}");
    assert!(
        text.contains("Keep \\u{202e}txt.exe as it reads."),
        "{text}"
    );
}

#[test]
fn without_niobes_store_the_tokens_come_from_the_transcripts_and_without_either_an_em_dash() {
    let scratch = Scratch::new();
    let config = lay_out_attention(&scratch, false);
    let text = printed(&scratch, &config, &["node", "src/shapes.py"]);
    holds_lines(
        &text,
        &[
            "    claude-opus-5-5                                  61           64           524         2,284",
            "  its own file: 1 edit +1 −1",
        ],
    );

    let bare = Scratch::new();
    let empty = lay_out_attention(&bare, false);
    std::fs::remove_dir_all(&empty).expect("the transcripts go");
    let text = printed(&bare, &empty, &["node", "src/shapes.py"]);
    holds_lines(
        &text,
        &[
            "tokens, shared out as an estimate (turn-places): 0 turns read, 0 on a place in the repository",
            "  its own file: —",
        ],
    );
    let after_tokens: Vec<&str> = text
        .lines()
        .skip_while(|line| !line.starts_with("tokens,"))
        .collect();
    assert_eq!(
        after_tokens.iter().filter(|line| **line == "    —").count(),
        4,
        "every token row is an em dash, never a zero:\n{text}"
    );
}

/// The figure `facet`'s rows give under `with_parts_under`, summed by
/// `each`.
fn summed(rows: &serde_json::Value, each: impl Fn(&serde_json::Value) -> u64) -> u64 {
    rows.as_array()
        .expect("a facet's rows are a list")
        .iter()
        .map(each)
        .sum()
}

fn count(row: &serde_json::Value, key: &str) -> u64 {
    row[key].as_u64().expect("a count")
}

#[test]
fn each_part_of_a_level_carries_the_totals_its_own_answer_gives() {
    let scratch = Scratch::new();
    let config = laid_out(&scratch);
    scratch.write("src/more.py", MORE.replace("2 *", "3 *").as_bytes());
    scratch.git(&[
        "-c",
        "user.name=A",
        "-c",
        "user.email=a@example.com",
        "commit",
        "-qam",
        "fix: report the area three times",
    ]);
    scratch.age();

    let level = printed(&scratch, &config, &["graph", "src", "--json"]);
    let level: serde_json::Value = serde_json::from_str(&level).expect("JSON");
    checker::holds(ANSWERS_SCHEMA, &level);
    let parts = level["graph"]["parts"].as_array().expect("parts");
    assert_eq!(parts.len(), 3, "{level}");
    let mut fixes_seen = 0;
    for part in parts {
        let named = part["part"].as_str().expect("a part's name");
        let node = printed(&scratch, &config, &["node", named, "--json"]);
        let node: serde_json::Value = serde_json::from_str(&node).expect("JSON");
        let tokens = &node["attention"]["with_parts_under"];
        let work = &node["work"]["with_parts_under"];
        let expected = serde_json::json!({
            "tokens": summed(tokens, |row| count(row, "input") + count(row, "output") + count(row, "cache_write")),
            "cache_read": summed(tokens, |row| count(row, "cache_read")),
            "lines": summed(work, |row| count(row, "added") + count(row, "removed")),
            "fixes": summed(work, |row| match row["work"].as_str() {
                Some("bug fix") => count(row, "commits"),
                _ => 0,
            }),
            "decisions": node["decisions"]["total"],
        });
        assert_eq!(part["totals"], expected, "{named}");
        fixes_seen += count(&part["totals"], "fixes");
    }
    let by_name = |name: &str| {
        parts
            .iter()
            .find(|part| part["part"] == name)
            .unwrap_or_else(|| panic!("{name} is listed"))["totals"]
            .clone()
    };
    assert_eq!(fixes_seen, 1, "the one fix commit changed one part");
    assert_eq!(by_name("src/more.py")["fixes"], 1);
    assert_eq!(
        by_name("src/more.py")["lines"],
        8 + 2,
        "+8 from the feature, +1 −1 from the fix"
    );
    assert_eq!(by_name("src/shapes.py")["decisions"], 1);
    assert_eq!(
        by_name("src/shapes.py")["tokens"],
        61 + 64 + 524 + 6 + 6 + 8,
        "the README's figures for it with area() under it, cache reads apart"
    );
    assert_eq!(by_name("src/shapes.py")["cache_read"], 2_284 + 8);
}

/// `src` as two components: `shapes` its first file, and `reports` the
/// folder with everything else in it.
const STRUCTURE: &str = r#"[[component]]
name = "reports"
purpose = "What is said of a shape: its area, once and twice."
holds = ["src"]

[[component]]
name = "shapes"
purpose = "What a shape is."
holds = ["src/shapes.py"]
"#;

#[test]
fn a_component_has_the_figures_of_what_it_holds_less_what_another_holds_inside_it() {
    let scratch = Scratch::new();
    let config = laid_out(&scratch);
    scratch.write(".logos/structure.toml", STRUCTURE.as_bytes());

    let text = printed(&scratch, &config, &["structure", "--json"]);

    let level: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    checker::holds(ANSWERS_SCHEMA, &level);
    let figures: Vec<_> = level["structure"]["components"]
        .as_array()
        .expect("components")
        .iter()
        .map(|one| {
            let figure = |key: &str| one[key].as_u64().expect("a figure");
            (
                one["name"].as_str().expect("a name"),
                figure("tokens"),
                figure("cache_read"),
                figure("lines"),
            )
        })
        .collect();
    // The README's: `src` holds the turn's whole spend, 1,303 of opus and 42
    // of haiku with 4,588 read from the cache, and 25 lines.
    assert_eq!(
        figures,
        [("reports", 676, 2_296, 16), ("shapes", 669, 2_292, 9)]
    );
    let components = &level["structure"]["components"];
    assert_eq!(
        components[0].get("part"),
        None,
        "`src` is more than its component: `shapes` is in it"
    );
    assert_eq!(components[1]["part"], "src/shapes.py");
}
