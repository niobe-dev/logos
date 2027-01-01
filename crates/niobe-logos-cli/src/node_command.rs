// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos node [<part>] [--json]`: one part read through each of its
//! facets — what it holds and links to, the decisions on it, the code
//! changes git and the agents made, the tokens spent on it and the
//! code-proof reports on it — as the node answer every client is given,
//! written for a person, or as that answer's JSON.
//!
//! Every figure is the answer's: nothing here counts. Text from a record,
//! a commit or a report is shown defused, a control or an escape as a mark
//! where it was, and a facet with nothing measured says so with an em dash,
//! never a zero.

use std::ffi::OsStr;
use std::fmt::Write as _;

use niobe_logos_core::printable::{Shape, defuse};
use niobe_logos_proto::answer::{
    AttentionRead, Code, Decision, Decisions, Edits, Link, NodeRead, Proofs, Tier, TokenRow, Work,
    WorkRow,
};
use niobe_logos_proto::ask;
use niobe_logos_proto::budget::{Json, MOST};

use crate::attention_command::grouped;
use crate::{Failure, PATH_SHOWN, answering, failed};

/// The most characters of a recorded text shown on its line.
const TEXT_SHOWN: usize = 200;

/// Where no figure was measured.
const NONE: &str = "—";

/// The node answer for `asked`, the root where none is named, as JSON where
/// `json` says, else as text.
pub(crate) fn run_node(asked: Option<&OsStr>, json: bool) -> Result<String, Failure> {
    let part = asked
        .map(|written| {
            written
                .to_str()
                .map(str::to_owned)
                .ok_or_else(|| failed("a part is named in UTF-8"))
        })
        .transpose()?;
    let read = answering::node::<Json>(
        &mut answering::Serving::default(),
        &ask::Node {
            part,
            budget: Some(MOST),
        },
    )?;
    if json {
        let mut text = serde_json::to_string_pretty(&read).map_err(failed)?;
        text.push('\n');
        return Ok(text);
    }
    Ok(written(&read))
}

fn written(read: &NodeRead) -> String {
    let mut out = String::new();
    let _ = write!(out, "{} {}", read.kind, part_shown(&read.part));
    if let Some(parent) = &read.parent {
        let _ = write!(out, ", in {}", part_shown(parent));
    }
    out.push('\n');
    code(&mut out, &read.code);
    decisions(&mut out, &read.decisions);
    work(&mut out, &read.work);
    attention(&mut out, &read.attention);
    proofs(&mut out, &read.proofs);
    if read.budget.used >= read.budget.tokens {
        let _ = writeln!(
            out,
            "cut to {} tokens, as an agent is answered; `--json` gives the same answer",
            grouped(u64::from(read.budget.tokens))
        );
    }
    out
}

fn code(out: &mut String, code: &Code) {
    let under = code.children.len() + code.left_out.parts;
    let _ = writeln!(
        out,
        "code: {under} part{} under it{}",
        if under == 1 { "" } else { "s" },
        left_out(code.left_out.parts)
    );
    for child in &code.children {
        let _ = writeln!(
            out,
            "  {} {}, {} under it",
            child.kind,
            shown(&child.name),
            child.children
        );
    }
    let _ = writeln!(
        out,
        "links with the parts beside it: {}{}",
        code.links.len() + code.left_out.links,
        left_out(code.left_out.links)
    );
    for link in &code.links {
        let _ = writeln!(out, "  {}", link_line(link));
    }
    tier_lines(out, &code.tier);
}

/// A link as a line: who uses whom, how often, how much of it a compiler
/// read and what it passes through.
pub(crate) fn link_line(link: &Link) -> String {
    let through = link
        .through
        .as_ref()
        .map(|through| format!(", through {}", shown(through)))
        .unwrap_or_default();
    format!(
        "{} uses {}: {} use{}, {} read by a compiler{through}",
        shown(&link.from),
        shown(&link.to),
        grouped(link.uses),
        if link.uses == 1 { "" } else { "s" },
        grouped(link.exact)
    )
}

/// What a level's uses were read from, and the files no language reads.
pub(crate) fn tier_lines(out: &mut String, tier: &Tier) {
    let mut read_at: Vec<String> = tier
        .compilers
        .iter()
        .map(|run| {
            format!(
                "{} at {}, {} of {} files still as it read them",
                shown(&run.tool),
                short(&run.commit),
                run.still,
                run.files
            )
        })
        .collect();
    read_at.push(format!(
        "the syntax tier's best effort in {} files",
        tier.best_effort_files
    ));
    let _ = writeln!(out, "  uses read by {}", read_at.join("; "));
    if !tier.unread.is_empty() {
        let unread: Vec<String> = tier
            .unread
            .iter()
            .map(|kind| format!("{} {}", kind.files, shown(&kind.kind)))
            .collect();
        let _ = writeln!(out, "  files no language reads: {}", unread.join(", "));
    }
}

fn decisions(out: &mut String, decisions: &Decisions) {
    let _ = write!(out, "decisions: {}", decisions.total);
    let mut said = Vec::new();
    if decisions.on_changed_code > 0 {
        said.push(format!(
            "{} on code changed since",
            decisions.on_changed_code
        ));
    }
    if decisions.superseded > 0 {
        said.push(format!("{} superseded, not counted", decisions.superseded));
    }
    if decisions.withdrawn > 0 {
        said.push(format!("{} withdrawn, not counted", decisions.withdrawn));
    }
    if decisions.unreadable > 0 {
        said.push(format!("{} records unreadable", decisions.unreadable));
    }
    if decisions.left_out > 0 {
        said.push(format!("{} not listed", decisions.left_out));
    }
    if !said.is_empty() {
        let _ = write!(out, " ({})", said.join(", "));
    }
    out.push_str(match decisions.shown.is_empty() {
        true => "\n",
        false => ", the newest first\n",
    });
    for decision in &decisions.shown {
        self::decision(out, decision);
    }
}

fn decision(out: &mut String, decision: &Decision) {
    let day: String = decision.at.chars().take(10).collect();
    let who = who(&decision.by);
    let stale = decision
        .parts
        .iter()
        .any(|part| part.unchanged == Some(false));
    let stands = match (decision.parts.is_empty(), stale) {
        (true, _) => "on the whole repository",
        (false, true) => "on code changed since",
        (false, false) => "fresh",
    };
    let _ = writeln!(
        out,
        "  {day} by {who}, {stands}: {}",
        recorded(&decision.quoted.what)
    );
    if let Some(why) = &decision.quoted.why {
        let _ = writeln!(out, "    why: {}", recorded(why));
    }
    if let Some(rule) = &decision.quoted.rule {
        let held = decision
            .rule_held
            .as_ref()
            .map(|held| match (&held.outcome, held.found) {
                (Some(outcome), _) => format!(" (held by a proof: {})", shown(outcome)),
                (None, Some(false)) => " (held by a proof not found)".to_owned(),
                _ => format!(" (held by {})", shown(&held.by)),
            })
            .unwrap_or_default();
        let _ = writeln!(out, "    rule: {}{held}", recorded(rule));
    }
    for part in decision
        .parts
        .iter()
        .filter(|part| part.unchanged == Some(false))
    {
        let stands = part.stands.as_deref().unwrap_or("changed");
        let _ = writeln!(out, "    {}: {}", shown(&part.part), shown(stands));
    }
}

/// Who recorded a decision, as they said.
pub(crate) fn who(by: &ask::By) -> String {
    match by {
        ask::By::Person => "a person".to_owned(),
        ask::By::Agent { model, .. } => model.as_ref().map_or_else(
            || "an agent".to_owned(),
            |model| format!("an agent, {}", shown(model)),
        ),
    }
}

fn work(out: &mut String, work: &Work) {
    let counted = |commits: Option<u64>| commits.map_or_else(|| "—".to_owned(), grouped);
    let since = work
        .oldest_read
        .as_ref()
        .map(|at| format!(", back to {}", at.chars().take(10).collect::<String>()))
        .unwrap_or_default();
    match work.read {
        true => {
            let _ = writeln!(
                out,
                "code changes in git: {} of {} commits read{since}",
                counted(work.commits_read),
                counted(work.commits_in_all)
            );
            let _ = writeln!(
                out,
                "  with the parts under it: {}",
                work_rows(&work.with_parts_under)
            );
            let _ = writeln!(out, "  itself: {}", work_rows(&work.own));
        }
        false => {
            let _ = writeln!(out, "code changes in git: not read, {}", shown(&work.said));
        }
    }
    out.push_str("code changes by the agents, as their sessions recorded each edit\n");
    let _ = writeln!(
        out,
        "  with the parts under it: {}",
        edits(&work.agents.with_parts_under)
    );
    let _ = writeln!(out, "  its own file: {}", edits(&work.agents.own));
    let _ = writeln!(
        out,
        "  to files no part holds, in the whole record: {}",
        edits(&work.agents.untied)
    );
}

fn work_rows(rows: &[WorkRow]) -> String {
    if rows.is_empty() {
        return NONE.to_owned();
    }
    rows.iter()
        .map(|row| {
            format!(
                "{} {} commit{} +{} −{}",
                row.work,
                row.commits,
                if row.commits == 1 { "" } else { "s" },
                grouped(row.added),
                grouped(row.removed)
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn edits(edits: &Edits) -> String {
    if edits.edits == 0 {
        return NONE.to_owned();
    }
    let uncounted = edits.edits.saturating_sub(edits.counted);
    let lines = match edits.counted {
        0 => "no lines counted".to_owned(),
        _ => format!("+{} −{}", grouped(edits.added), grouped(edits.removed)),
    };
    let uncounted = match uncounted {
        0 => String::new(),
        _ => format!(", {uncounted} of them with no lines counted"),
    };
    format!(
        "{} edit{} {lines}{uncounted}",
        grouped(edits.edits),
        if edits.edits == 1 { "" } else { "s" }
    )
}

fn attention(out: &mut String, attention: &AttentionRead) {
    let _ = writeln!(
        out,
        "tokens, shared out as an estimate ({}): {} turns read, {} on a place in the repository",
        attention.rule, attention.turns_read, attention.turns_tied
    );
    if let Some(unread) = &attention.unread {
        let _ = writeln!(out, "  not read: {}", shown(unread));
    }
    let _ = writeln!(
        out,
        "  {:<38} {:>12} {:>12} {:>13} {:>13}",
        "", "input", "output", "cache writes", "cache reads"
    );
    for (title, rows) in [
        ("with the parts under it", &attention.with_parts_under),
        ("itself", &attention.own),
        ("the repository, measured", &attention.measured),
        ("of which no turn tied to code", &attention.untied),
    ] {
        let _ = writeln!(out, "  {title}");
        token_rows(out, rows);
    }
}

fn token_rows(out: &mut String, rows: &[TokenRow]) {
    if rows.is_empty() {
        let _ = writeln!(out, "    {NONE}");
    }
    for row in rows {
        let _ = writeln!(
            out,
            "    {:<38} {:>12} {:>12} {:>13} {:>13}",
            defuse(&row.model, Shape::Line, 38),
            grouped(row.input),
            grouped(row.output),
            grouped(row.cache_write),
            grouped(row.cache_read)
        );
    }
}

fn proofs(out: &mut String, proofs: &Proofs) {
    let mut said = Vec::new();
    if proofs.unreadable > 0 {
        said.push(format!("{} runs not read", proofs.unreadable));
    }
    if proofs.left_out > 0 {
        said.push(format!("{} not listed", proofs.left_out));
    }
    let said = match said.is_empty() {
        true => String::new(),
        false => format!(" ({})", said.join(", ")),
    };
    let _ = writeln!(out, "code-proof reports: {}{said}", proofs.total);
    for proof in &proofs.shown {
        let outcome = proof
            .outcome
            .as_deref()
            .map_or_else(|| "an outcome the template does not name".to_owned(), shown);
        let _ = writeln!(
            out,
            "  {} on {}: {outcome}; {}",
            recorded(&proof.quoted.entry.text),
            shown(&proof.part),
            shown(&proof.stands)
        );
    }
}

/// A part as a person reads it: the root by that name, else defused.
pub(crate) fn part_shown(part: &str) -> String {
    match part {
        "" => "the repository's root".to_owned(),
        part => shown(part),
    }
}

pub(crate) fn left_out(count: usize) -> String {
    match count {
        0 => String::new(),
        _ => format!(", {count} not listed"),
    }
}

/// Text from a record or a report, on one line, defused.
fn recorded(text: &str) -> String {
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    defuse(&joined, Shape::Line, TEXT_SHOWN)
}

pub(crate) fn shown(text: &str) -> String {
    defuse(text, Shape::Line, PATH_SHOWN)
}

fn short(commit: &str) -> String {
    commit.chars().take(12).collect()
}
