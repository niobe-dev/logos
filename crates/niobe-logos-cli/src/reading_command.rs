// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos card <part>`, `logos find <text>` and `logos refs <part>`, each
//! `[--json]`: the reading answers written for a person, every line ending
//! in where its fact came from, or as the answers' JSON.
//!
//! Text from the repository — a name, a path, a signature — is shown
//! defused, a control or an escape as a mark where it was.

use std::ffi::OsStr;
use std::fmt::Write as _;

use niobe_logos_core::printable::{Shape, defuse};
use niobe_logos_proto::answer::{
    CardRead, FindRead, How, Known, Lines, Provenance, RefsRead, UsedBy,
};
use serde::Serialize;

use niobe_logos_cli::graph::{self, Graph, Warm};
use niobe_logos_cli::reading;
use niobe_logos_core::NodeId;

use crate::answering;
use crate::attention_command::grouped;
use crate::{Failure, PATH_SHOWN, Place, failed, naming};

/// The most characters of a signature shown.
const SIGNATURE_SHOWN: usize = 2_000;

/// `logos card <part>`, as JSON where `json` says, else as text.
pub(crate) fn run_card(asked: &OsStr, json: bool) -> Result<String, Failure> {
    let asked = utf8(asked)?;
    let here = answering::refreshed()?;
    let (files, graph) = warm(&here)?;
    let id = named(&files, &graph, asked)?;
    let card = reading::card(&files, &graph, &id).ok_or_else(left)?;
    match json {
        true => as_json(&card),
        false => Ok(card_written(&card)),
    }
}

/// `logos find <text>`, as JSON where `json` says, else as text.
pub(crate) fn run_find(asked: &OsStr, json: bool) -> Result<String, Failure> {
    let asked = utf8(asked)?;
    let here = answering::refreshed()?;
    let (files, graph) = warm(&here)?;
    let found = reading::find(&files, &graph, asked);
    match json {
        true => as_json(&found),
        false => Ok(find_written(&found)),
    }
}

/// `logos refs <part>`, as JSON where `json` says, else as text.
pub(crate) fn run_refs(asked: &OsStr, json: bool) -> Result<String, Failure> {
    let asked = utf8(asked)?;
    let here = answering::refreshed()?;
    let (files, graph) = warm(&here)?;
    let id = named(&files, &graph, asked)?;
    let refs = reading::refs(&files, &graph, &id).ok_or_else(left)?;
    match json {
        true => as_json(&refs),
        false => Ok(refs_written(&refs)),
    }
}

/// The graph of the repository `here`, read back where the index kept it
/// for these files and built where not, and the files it was built from.
fn warm(here: &Place) -> Result<(Warm<'_>, Graph), Failure> {
    graph::warm(&here.index, &here.root, &here.languages)
        .map_err(failed)?
        .ok_or_else(|| failed("the repository is not indexed"))
}

/// The part `asked` names, or why none is: a name several parts carry is
/// refused with them listed rather than one picked.
fn named(files: &Warm<'_>, graph: &Graph, asked: &str) -> Result<NodeId, Failure> {
    naming::part_named(graph.tree(), files, Some(asked))
}

fn left() -> Failure {
    failed("the part left the tree while it was read")
}

fn utf8(asked: &OsStr) -> Result<&str, Failure> {
    asked
        .to_str()
        .ok_or_else(|| failed("a part or a text is named in UTF-8"))
}

fn as_json(answer: &impl Serialize) -> Result<String, Failure> {
    let mut text = serde_json::to_string_pretty(answer).map_err(failed)?;
    text.push('\n');
    Ok(text)
}

/// A card as text.
pub(crate) fn card_written(card: &CardRead) -> String {
    let mut out = String::new();
    let within = card
        .parent
        .as_ref()
        .map(|parent| format!(", in {}", shown(parent)))
        .unwrap_or_default();
    line(
        &mut out,
        &format!("{} {}{within}", card.kind, shown(&card.part)),
        card.provenance,
    );
    if let Some(at) = &card.at {
        line(&mut out, &format!("  at {}", place(at)), card.provenance);
    }
    if let Some(signature) = &card.signature {
        for row in defuse(signature, Shape::Lines, SIGNATURE_SHOWN).lines() {
            line(&mut out, &format!("  {row}"), card.provenance);
        }
    }
    parameters_written(&mut out, card);
    let used = &card.used_by;
    line(
        &mut out,
        &format!(
            "used by {} part{}, {} use{}{}; {} read by a compiler",
            used.parts,
            plural(used.parts as u64),
            grouped(used.uses),
            plural(used.uses),
            kinds(used),
            grouped(used.exact)
        ),
        used.provenance,
    );
    for user in &used.users {
        line(
            &mut out,
            &format!(
                "  {}, a {}: {} use{}, {}",
                shown(&user.part),
                user.kind,
                grouped(user.uses),
                plural(user.uses),
                known(user.known)
            ),
            user.provenance,
        );
    }
    if used.left_out > 0 {
        line(
            &mut out,
            &format!(
                "  and {} more part{}",
                used.left_out,
                plural(used.left_out as u64)
            ),
            used.provenance,
        );
    }
    graded(&mut out, card.known, &card.best_effort_because);
    for unread in &card.unread {
        line(&mut out, &format!("not read: {unread}"), card.provenance);
    }
    out
}

/// A card's parameters, one to a row, each as the file writes it.
fn parameters_written(out: &mut String, card: &CardRead) {
    if card.parameters.is_empty() {
        return;
    }
    let count = card
        .parameters
        .len()
        .saturating_add(card.parameters_left_out);
    line(
        out,
        &format!("{count} parameter{}", plural(count as u64)),
        card.provenance,
    );
    for parameter in &card.parameters {
        line(
            out,
            &format!(
                "  {}, at {}",
                defuse(&parameter.written, Shape::Line, SIGNATURE_SHOWN),
                place(&parameter.at)
            ),
            card.provenance,
        );
    }
    if card.parameters_left_out > 0 {
        line(
            out,
            &format!("  and {} more", card.parameters_left_out),
            card.provenance,
        );
    }
}

/// The parts found, as text.
pub(crate) fn find_written(found: &FindRead) -> String {
    let mut out = String::new();
    line(
        &mut out,
        &format!(
            "{} part{} named with `{}`",
            found.total,
            plural(found.total as u64),
            shown(&found.text)
        ),
        Provenance::Derived,
    );
    for one in &found.found {
        let at = one
            .at
            .as_ref()
            .map(|at| format!(", at {}", place(at)))
            .unwrap_or_default();
        line(
            &mut out,
            &format!("  {} {}{at}", one.kind, shown(&one.part)),
            one.provenance,
        );
    }
    if found.left_out > 0 {
        line(
            &mut out,
            &format!("  and {} more", found.left_out),
            Provenance::Derived,
        );
    }
    out
}

/// The uses of a part, as text.
pub(crate) fn refs_written(refs: &RefsRead) -> String {
    let mut out = String::new();
    line(
        &mut out,
        &format!(
            "{} use{} of {} {}, {} read by a compiler",
            refs.total,
            plural(refs.total as u64),
            refs.kind,
            shown(&refs.part),
            refs.exact
        ),
        Provenance::Derived,
    );
    for one in &refs.refs {
        let place = match (&one.path, one.line) {
            (Some(path), Some(line)) => format!("{}:{line}", shown(path)),
            (Some(path), None) => shown(path),
            (None, _) => "no file".to_owned(),
        };
        let through = one
            .through
            .as_ref()
            .map(|through| format!(", through {}", shown(through)))
            .unwrap_or_default();
        let rule = one
            .rule
            .as_ref()
            .map(|rule| format!(" by {}", shown(rule)))
            .unwrap_or_default();
        line(
            &mut out,
            &format!(
                "  {place}  {} {}{through}, {}{rule}",
                shown(&one.from),
                how(one.how),
                known(one.known)
            ),
            one.provenance,
        );
    }
    if refs.left_out > 0 {
        line(
            &mut out,
            &format!("  and {} more", refs.left_out),
            Provenance::Derived,
        );
    }
    graded(&mut out, refs.known, &refs.best_effort_because);
    out
}

/// `text` as a line ending in where its fact came from.
fn line(out: &mut String, text: &str, provenance: Provenance) {
    let _ = writeln!(out, "{text}  · {}", label(provenance));
}

/// Whether the answer is exact, and why not where it is not; Logos derives
/// the grade from what read each file, so it is marked as derived too.
fn graded(out: &mut String, known: Known, because: &[String]) {
    match known {
        Known::Exact => line(
            out,
            "exact: a compiler read every file as it is now",
            Provenance::Derived,
        ),
        Known::BestEffort => {
            line(out, "best effort:", Provenance::Derived);
            for why in because {
                line(out, &format!("  {}", shown(why)), Provenance::Derived);
            }
        }
    }
}

const fn label(provenance: Provenance) -> &'static str {
    match provenance {
        Provenance::Derived => "derived",
        Provenance::Recorded => "recorded",
        Provenance::Asserted => "asserted",
    }
}

const fn known(known: Known) -> &'static str {
    match known {
        Known::Exact => "exact",
        Known::BestEffort => "best effort",
    }
}

const fn how(how: How) -> &'static str {
    match how {
        How::Calls => "calls it",
        How::References => "names it",
        How::Imports => "imports it",
        How::Implements => "implements it",
        How::Passes => "passes a value to it",
    }
}

/// The kinds of uses counted, those with none left out.
fn kinds(used: &UsedBy) -> String {
    let named: Vec<String> = [
        (used.calls, "call", "calls"),
        (used.references, "naming", "namings"),
        (used.imports, "import", "imports"),
        (used.implements, "implementation", "implementations"),
        (used.passes, "value passed", "values passed"),
    ]
    .into_iter()
    .filter(|(count, _, _)| *count > 0)
    .map(|(count, one, many)| format!("{} {}", grouped(count), if count == 1 { one } else { many }))
    .collect();
    match named.is_empty() {
        true => String::new(),
        false => format!(": {}", named.join(", ")),
    }
}

fn place(at: &Lines) -> String {
    match at.first == at.last {
        true => format!("{}:{}", shown(&at.path), at.first),
        false => format!("{}:{}-{}", shown(&at.path), at.first, at.last),
    }
}

const fn plural(count: u64) -> &'static str {
    if count == 1 { "" } else { "s" }
}

fn shown(text: &str) -> String {
    defuse(text, Shape::Line, PATH_SHOWN)
}
