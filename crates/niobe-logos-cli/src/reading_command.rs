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
    CardRead, DecisionFound, DecisionsFound, FindRead, How, Known, Lines, Place, Provenance,
    RefsRead, UsedBy,
};
use niobe_logos_proto::ask;
use niobe_logos_proto::budget::{Json, MOST};
use serde::Serialize;

use niobe_logos_cli::freshness::Now;
use niobe_logos_cli::graph::{self, Graph, Warm};
use niobe_logos_cli::reading;
use niobe_logos_core::NodeId;

use crate::answering;
use crate::attention_command::grouped;
use crate::deciding::{claimed, short};
use crate::node_command::who;
use crate::{Failure, PATH_SHOWN, failed, finding, naming};

/// The most characters of a signature shown.
const SIGNATURE_SHOWN: usize = 2_000;

/// The most characters of a recorded text shown on its line: past the 300 a
/// record holds of anything but a reason, and past the words of a reason
/// around a text a few words long.
const RECORDED_SHOWN: usize = 600;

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
    let asked = ask::Find {
        text: asked.to_owned(),
        budget: Some(MOST),
    };
    let found = finding::find::<Json>(&asked, &files, &graph, &here, || {
        let loaded = graph::load(&here.index, &here.root)
            .map_err(failed)?
            .ok_or_else(|| failed("the repository is not indexed"))?;
        Ok(Now::new(loaded.files()))
    })?;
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
fn warm(here: &crate::Place) -> Result<(Warm<'_>, Graph), Failure> {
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

/// The parts found and then the decisions, as text.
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
    decisions_written(&mut out, &found.decisions, &shown(&found.text));
    out
}

/// The decisions found by `text`, each on lines of its own.
fn decisions_written(out: &mut String, found: &DecisionsFound, text: &str) {
    let hidden: Vec<String> = [
        (found.superseded, "superseded"),
        (found.withdrawn, "withdrawn"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, how)| format!("{count} {how}"))
    .collect();
    let hidden = match hidden.is_empty() {
        true => String::new(),
        false => format!(" ({}, not listed)", hidden.join(", ")),
    };
    let (many, hold) = match found.total {
        1 => ("", "holds"),
        _ => ("s", "hold"),
    };
    line(
        out,
        &format!(
            "{} decision{many} in force {hold} `{text}`{hidden}",
            found.total
        ),
        Provenance::Derived,
    );
    for one in &found.found {
        decision_written(out, one);
    }
    if found.left_out > 0 {
        line(
            out,
            &format!("  and {} more", found.left_out),
            Provenance::Derived,
        );
    }
    if found.unreadable > 0 {
        line(
            out,
            &format!(
                "{} record{} not read, so not searched",
                found.unreadable,
                plural(found.unreadable as u64)
            ),
            Provenance::Derived,
        );
    }
}

/// A decision found: what it says, then the part it is on and how that
/// stands, whose it is, and who decided.
fn decision_written(out: &mut String, one: &DecisionFound) {
    let quoted = |text: &str| defuse(text, Shape::Line, RECORDED_SHOWN);
    let says = one.provenance;
    line(
        out,
        &format!("  {}: {}", short(&one.record), quoted(&one.quoted.what)),
        says,
    );
    if let Some(why) = &one.quoted.why {
        let cut = if why.cut { ", in part" } else { "" };
        line(out, &format!("    why{cut}: {}", quoted(&why.text)), says);
    }
    for choice in &one.quoted.turned_down {
        line(out, &format!("    turned down: {}", quoted(choice)), says);
    }
    if let Some(rule) = &one.quoted.rule {
        line(out, &format!("    rule: {}", quoted(rule)), says);
    }
    if one.parts.is_empty() {
        line(out, "    about the whole repository", Provenance::Derived);
    }
    for part in &one.parts {
        let stands = part.stands.as_deref().unwrap_or("not compared");
        line(
            out,
            &format!("    about {}: {}", shown(&part.part), shown(stands)),
            Provenance::Derived,
        );
    }
    let kept = match (one.place, &one.introduced.commit) {
        (Place::Private, _) => "private: ".to_owned(),
        (Place::Shared, Some(commit)) => format!("commit {}: ", short(commit)),
        (Place::Shared, None) => String::new(),
    };
    line(
        out,
        &format!("    {kept}{}", one.introduced.said),
        Provenance::Derived,
    );
    for (claims, named, more) in [
        (
            "supersedes",
            &one.superseded_by_someone_else,
            one.superseded_by_more,
        ),
        (
            "withdraws",
            &one.withdrawn_by_someone_else,
            one.withdrawn_by_more,
        ),
    ] {
        let named = named.iter().map(String::as_str);
        for said in claimed(claims, named, more.unwrap_or_default()) {
            line(out, &format!("    {said}"), Provenance::Derived);
        }
    }
    let day: String = one.at.chars().take(10).collect();
    line(out, &format!("    decided {day} by {}", who(&one.by)), says);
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
