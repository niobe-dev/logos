// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos history [<part>]`: the commits that changed a part and the parts
//! under it, newest first, each with its type of work and the lines it
//! changed there and the session it was made in where one was told, and the
//! decisions recorded on them, and those withdrawn, placed among the commits
//! by when they were recorded or withdrawn.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::time::Instant;

use niobe_logos_cli::freshness::Now;
use niobe_logos_cli::graph;
use niobe_logos_cli::history::{self, History};
use niobe_logos_cli::store;
use niobe_logos_cli::worked::{Touched, Worked};
use niobe_logos_core::printable::{Shape, defuse};
use niobe_logos_core::work::CodeChanges;
use niobe_logos_core::{Anchor, NodeId, Timestamp};
use niobe_logos_records::{Recorded, written_time};
use niobe_logos_repo::Root;

use crate::answering::{seconds, work_name};
use crate::claims::{Sources, Taken};
use crate::deciding::{self, Gathered, Listed};
use crate::origin::Origin;
use crate::{Failure, NO_REPOSITORY, PATH_SHOWN, failed, index_syntax, place, sessioning};

/// The most of a subject or an author's name shown on a line.
const SUBJECT_SHOWN: usize = 100;

/// The commits on `asked`, the root where none is named.
pub(crate) fn run_history(asked: Option<&OsStr>) -> Result<String, Failure> {
    let mut here = place()?;
    index_syntax(&mut here, Instant::now())?;
    let loaded = graph::load(&here.index, &here.root)
        .map_err(failed)?
        .ok_or_else(|| failed("the repository is not indexed"))?;
    let built = loaded.graph(&here.languages).map_err(failed)?;
    let tree = built.tree();
    let level = deciding::level(asked)?;
    if tree.get(&level).is_none() {
        return Err(failed(format!(
            "`{}` is no part the index holds",
            defuse(&level.to_string(), Shape::Line, PATH_SHOWN)
        )));
    }
    let history = match &here.git {
        Some(git) => history::read(
            git,
            &mut here.index,
            &here.root,
            history::MOST,
            &here.languages,
        )
        .map_err(failed)?,
        None => History::none(),
    };
    let worked = Worked::new(tree, &history);
    let shared = store::read_all(
        &Root::open(&here.root).map_err(failed)?,
        &deciding::shared_dir(),
    )
    .map_err(failed)?;
    let private = deciding::private_records(&here.root)?;
    let now = Now::new(loaded.files());
    let root = here.root.clone();
    let stand = |anchor: &Anchor| {
        anchor.freshness(&now.seen(anchor, |path| deciding::on_disk(&root, path)))
    };
    let origins = deciding::origins(here.git.as_ref(), &here.root, &shared)?;
    let kept = Sources {
        shared: &shared,
        private: &private,
        origins: &origins,
    };
    let decisions = deciding::gathered(tree, &level, &kept, &stand);
    let touched = worked.touching(tree, &level);
    let sessions = sessioning::sessions_of(
        &here.root,
        touched.iter().map(|one| one.done.commit.id.as_str()),
    );
    let worked = here.git.is_some().then_some(&worked);
    Ok(written(&level, worked, &touched, &decisions, &sessions))
}

/// How many of the commits read touched `level`, and what they did to it.
fn commits_said(shown: &str, level: &NodeId, worked: &Worked, touched: &[Touched<'_>]) -> String {
    let mut out = format!(
        "history of {shown}: {} of the {} commits read changed it or a part under it",
        touched.len(),
        worked.read()
    );
    if worked.total() > worked.read() {
        let _ = write!(
            out,
            " ({} older not read{})",
            worked.total() - worked.read(),
            worked
                .oldest()
                .and_then(|done| seconds(done.commit.at))
                .map(|at| format!(", the oldest read made {}", day(&at)))
                .unwrap_or_default()
        );
    }
    out.push('\n');
    out.push_str(&summed(&worked.all(level)));
    out
}

/// The history of `level` as `logos history` prints it; `worked` is none in a
/// folder in no repository, which has no commit to count.
fn written(
    level: &NodeId,
    worked: Option<&Worked>,
    touched: &[Touched<'_>],
    decisions: &Gathered<'_>,
    sessions: &BTreeMap<String, String>,
) -> String {
    let shown_level = match level {
        NodeId::Path(path) if path.is_root() => "the repository's root".to_owned(),
        other => defuse(&other.to_string(), Shape::Line, PATH_SHOWN),
    };
    let mut out = match worked {
        Some(worked) => commits_said(&shown_level, level, worked, touched),
        None => format!("history of {shown_level}: {NO_REPOSITORY}, so no commit to read\n"),
    };
    let mut events: Vec<(i64, String)> = touched
        .iter()
        .map(|one| {
            let session = sessions.get(one.done.commit.id.as_str());
            (
                one.done.commit.at.saturating_mul(1000),
                commit_line(one, session.map(String::as_str)),
            )
        })
        .collect();
    events.extend(decisions.shown.iter().map(decision_event));
    let withdrawn = decisions.withdrawn.iter();
    events.extend(withdrawn.map(|(recorded, taken)| withdrawal_event(recorded, taken)));
    events.sort_by_key(|event| std::cmp::Reverse(event.0));
    for (_, line) in events {
        out.push_str(&line);
    }
    out
}

/// A decision among the commits, by when it was recorded.
fn decision_event(one: &Listed<'_>) -> (i64, String) {
    let decision = one.recorded.decision();
    let what = defuse(decision.what().as_str(), Shape::Line, SUBJECT_SHOWN);
    record_event("decision", decision.at(), &what, &one.origin)
}

/// A decision withdrawn, among the commits by when it was, with why.
fn withdrawal_event(recorded: &Recorded, taken: &Taken<'_>) -> (i64, String) {
    let what = recorded.decision().what().as_str();
    let why = taken.withdrawal.why().map_or_else(
        || "no reason given".to_owned(),
        |why| defuse(why.as_str(), Shape::Line, SUBJECT_SHOWN),
    );
    let said = format!("{} ({why})", defuse(what, Shape::Line, SUBJECT_SHOWN));
    record_event("withdrawal", taken.withdrawal.at(), &said, &taken.origin)
}

/// A record's line, `what` as `kind`, and the moment it is placed at: a time
/// still to come read as now.
fn record_event(kind: &str, at: Timestamp, what: &str, origin: &Origin) -> (i64, String) {
    let whose = match origin.foreign() {
        true => format!(" · {}", origin.short()),
        false => String::new(),
    };
    let on = written_time(at).map(|at| day(&at)).unwrap_or_default();
    (
        at.millis().min(crate::now() / 1_000_000),
        format!("  {on}  {kind:<12} {what}{whose}\n"),
    )
}

/// One line for each type of work, its commits and lines.
fn summed(changes: &CodeChanges) -> String {
    let mut out = String::new();
    for (work, counts) in changes.iter() {
        let _ = writeln!(
            out,
            "  {:<12} {:>5} {}  +{} −{}",
            work_name(work),
            counts.commits,
            match counts.commits {
                1 => "commit ",
                _ => "commits",
            },
            counts.added,
            counts.removed
        );
    }
    out
}

/// A commit as `logos history` lists it, and the session it was made in,
/// where the program driving the agent said.
fn commit_line(one: &Touched<'_>, session: Option<&str>) -> String {
    let commit = &one.done.commit;
    format!(
        "  {}  {:<12} {}  +{} −{}  {}  {}{}\n",
        seconds(commit.at).map(|at| day(&at)).unwrap_or_default(),
        work_name(one.done.work),
        commit.id.as_str().get(..10).unwrap_or_default(),
        one.added,
        one.removed,
        defuse(&commit.author, Shape::Line, SUBJECT_SHOWN),
        defuse(&commit.subject, Shape::Line, SUBJECT_SHOWN),
        session
            .map(|session| format!(
                "  (session {})",
                defuse(session, Shape::Line, SUBJECT_SHOWN)
            ))
            .unwrap_or_default()
    )
}

/// The day of a time written in UTC.
fn day(at: &str) -> String {
    at.get(..10).unwrap_or(at).to_owned()
}
