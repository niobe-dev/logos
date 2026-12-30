// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos structure [<component>...] [--json]`: one level of what the
//! repository is made of, above its files and folders — its components and
//! the uses between the code they hold — drawn in box characters as
//! `logos graph` draws a level, each box holding what its component is for,
//! then each component and each link in words, and where what
//! `.logos/structure.toml` says no longer fits the code. `--json` gives the
//! level with its drawing beside it.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt::Write as _;

use niobe_logos_proto::answer::{Drawing, DrawnStructure, StructureRead};
use niobe_logos_proto::ask;
use niobe_logos_proto::budget::{Json, MOST};

use crate::drawing::order::Weighed;
use crate::drawing::{self, Drawn};
use crate::graph_command::matrix_written;
use crate::node_command::{left_out, link_line, shown, tier_lines};
use crate::{Failure, answering, failed};

/// The narrowest what a component is for is wrapped at, in characters: a
/// longer name lets it run as wide as the name.
const PURPOSE_WIDE: usize = 26;

/// The most rows of what a component is for in its box.
const PURPOSE_ROWS: usize = 3;

/// The level inside the component `at` names, drawn, as JSON where `json`
/// says, else as text.
pub(crate) fn run_structure(at: &[OsString], json: bool) -> Result<String, Failure> {
    let at = at
        .iter()
        .map(|name| {
            name.to_str()
                .map(str::to_owned)
                .ok_or_else(|| failed("a component is named in UTF-8"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let asked = ask::Structure {
        at,
        budget: Some(MOST),
    };
    let mut serving = answering::Serving::default();
    if json {
        let mut text =
            serde_json::to_string_pretty(&drawn(&mut serving, &asked)?).map_err(failed)?;
        text.push('\n');
        return Ok(text);
    }
    let read = answering::structure::<Json>(&mut serving, &asked)?;
    Ok(written(&read, &laid_out(&read)))
}

/// The level `asked` names, read and drawn: the answer `logos serve` gives
/// a program that paints the level itself.
pub(crate) fn drawn(
    serving: &mut answering::Serving,
    asked: &ask::Structure,
) -> Result<DrawnStructure, Failure> {
    let structure = answering::structure::<Json>(serving, asked)?;
    let drawing = laid_out(&structure).drawing;
    Ok(DrawnStructure { structure, drawing })
}

fn laid_out(read: &StructureRead) -> Drawn {
    let names: Vec<&str> = read
        .components
        .iter()
        .map(|one| one.name.as_str())
        .collect();
    let labels: Vec<Vec<String>> = read
        .components
        .iter()
        .map(|one| one.label.clone())
        .collect();
    let place: HashMap<&str, usize> = names
        .iter()
        .enumerate()
        .map(|(at, name)| (*name, at))
        .collect();
    let links: Vec<Weighed> = read
        .links
        .iter()
        .filter_map(|link| {
            Some(Weighed {
                from: *place.get(link.from.as_str())?,
                to: *place.get(link.to.as_str())?,
                uses: link.uses,
            })
        })
        .collect();
    drawing::laid_out(&names, &labels, &links)
}

/// The rows a component's box holds: its name, then the first sentence of
/// what it is for, wrapped between words and cut past the last row.
pub(crate) fn label(name: &str, purpose: Option<&str>) -> Vec<String> {
    let name = drawing::label(name);
    let wide = name.chars().count().max(PURPOSE_WIDE);
    let mut rows = vec![name];
    let Some(purpose) = purpose else {
        return rows;
    };
    let sentence = purpose
        .split_once(". ")
        .map_or(purpose, |(first, _)| first)
        .trim_end_matches('.');
    let mut wrapped: Vec<String> = Vec::new();
    for word in one_cell(sentence).split_whitespace() {
        let word: String = word.chars().take(wide).collect();
        match wrapped.last_mut() {
            Some(row) if row.chars().count() + 1 + word.chars().count() <= wide => {
                row.push(' ');
                row.push_str(&word);
            }
            _ => wrapped.push(word),
        }
    }
    if wrapped.len() > PURPOSE_ROWS {
        wrapped.truncate(PURPOSE_ROWS);
        if let Some(last) = wrapped.last_mut() {
            while last.chars().count() + 3 > wide {
                last.pop();
            }
            last.push_str("...");
        }
    }
    rows.extend(wrapped);
    rows
}

/// `text` with each character one cell wide: a dash or a quote as ASCII
/// writes it, a Latin letter as it is, a backtick left out, and anything
/// else as its escape.
fn one_cell(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '`' => {}
            '\u{2010}'..='\u{2015}' => out.push('-'),
            '\u{2018}' | '\u{2019}' => out.push('\''),
            '\u{201c}' | '\u{201d}' => out.push('"'),
            '\u{2026}' => out.push_str("..."),
            ' '..='~' | '\u{c0}'..='\u{24f}' => out.push(character),
            _ => out.extend(character.escape_unicode()),
        }
    }
    out
}

fn written(read: &StructureRead, drawn: &Drawn) -> String {
    let mut out = String::new();
    let count =
        |many: usize, one: &str| format!("{many} {one}{}", if many == 1 { "" } else { "s" });
    let at = match read.at.is_empty() {
        true => "the repository".to_owned(),
        false => shown(&read.at.join(" > ")),
    };
    let _ = writeln!(
        out,
        "{at}: {} in it{}, {} between them{}\n{}",
        count(read.components.len() + read.left_out.parts, "component"),
        left_out(read.left_out.parts),
        count(read.links.len() + read.left_out.links, "link"),
        left_out(read.left_out.links),
        read.said,
    );
    match &drawn.drawing {
        Drawing::Boxes(_) => {
            out.push('\n');
            for row in &drawn.picture {
                let _ = writeln!(out, "{row}");
            }
            out.push('\n');
        }
        Drawing::Matrix(matrix) => matrix_written(&mut out, matrix),
    }
    for one in &read.components {
        let purpose = one
            .purpose
            .as_deref()
            .map_or_else(String::new, |purpose| format!(": {}", shown(purpose)));
        let opens = if one.opens { ", opens" } else { "" };
        let _ = writeln!(
            out,
            "  {}{purpose} ({}{opens})",
            shown(&one.name),
            count(one.files, "file"),
        );
    }
    if !read.links.is_empty() {
        let _ = writeln!(out, "links, the most used first:");
    }
    for link in &read.links {
        let _ = writeln!(out, "  {}", link_line(link));
    }
    if read.tests > 0 {
        let _ = writeln!(
            out,
            "{} of tests, benchmarks, examples and fixtures left out",
            count(read.tests, "file"),
        );
    }
    for unfit in &read.unfit {
        let _ = writeln!(out, "no longer fits the code: {}", shown(unfit));
    }
    tier_lines(&mut out, &read.tier);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_holds_the_name_and_the_first_sentence_of_what_it_is_for() {
        assert_eq!(
            label(
                "store",
                Some("The session store: every event of every session, append-only. And more.")
            ),
            [
                "store",
                "The session store: every",
                "event of every session,",
                "append-only",
            ]
        );
        assert_eq!(label("store", None), ["store"]);
    }

    #[test]
    fn a_long_purpose_is_cut_on_its_last_row_and_each_character_is_one_cell() {
        let rows = label("a", Some(&"wordy ".repeat(60)));
        assert_eq!(rows.len(), 1 + PURPOSE_ROWS);
        assert!(rows[3].ends_with("..."), "{rows:?}");
        assert!(rows.iter().all(|row| row.chars().count() <= PURPOSE_WIDE));
        assert_eq!(
            label("a", Some("Drives `claude` \u{2014} f\u{fc}r \u{65e5}"))[1..],
            ["Drives claude - f\u{fc}r", "\\u{65e5}"]
        );
    }
}
