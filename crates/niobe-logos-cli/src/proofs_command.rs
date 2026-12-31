// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos proofs [<part>]`: the reports `code-proof` left on a part and on
//! each part under it, each with the function it checked, its outcome,
//! whether the function still reads as the run read it, the rule as the
//! run quoted it, what it left unchecked and the commit that brought it.

use std::ffi::OsStr;
use std::fmt::Write as _;
use std::time::Instant;

use niobe_logos_cli::graph;
use niobe_logos_cli::proofs::{Quoted, Reports};
use niobe_logos_core::NodeId;
use niobe_logos_core::printable::{Shape, defuse};

use crate::origin::Origin;
use crate::proving::{self, Proven};
use crate::{Failure, PATH_SHOWN, deciding, failed, index_syntax, place};

/// The most characters of a quoted field the listing shows on its line.
const FIELD_SHOWN: usize = 300;

/// The reports on `asked`, the root where none is named.
pub(crate) fn run_proofs(asked: Option<&OsStr>) -> Result<String, Failure> {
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
    let reports = proving::read(&here, &loaded)?;
    let proven = proving::placed(&here, &loaded, &reports)?;
    let shown = proving::under(tree, &level, &proven);
    Ok(written(&level, &reports, &shown))
}

fn written(level: &NodeId, reports: &Reports, shown: &[&Proven<'_>]) -> String {
    let shown_level = match level {
        NodeId::Path(path) if path.is_root() => "the repository's root".to_owned(),
        other => defuse(&other.to_string(), Shape::Line, PATH_SHOWN),
    };
    let mut out = format!(
        "proofs on {shown_level}: {} on it of {} runs read from {}; each is code-proof's agent checking its own encoding of the code, never the code itself\n",
        shown.len(),
        reports.reports.len(),
        niobe_logos_cli::proofs::RUNS
    );
    for one in shown {
        let report = one.report;
        let _ = writeln!(
            out,
            "  {} (run {}): {}",
            line(&report.entry),
            defuse(&report.run, Shape::Line, PATH_SHOWN),
            report.outcome.map_or_else(
                || format!(
                    "an outcome the template does not name, \"{}\"",
                    line(&report.said)
                ),
                |outcome| outcome.name().to_owned()
            )
        );
        let _ = writeln!(
            out,
            "    on {}: {}",
            defuse(&one.node.to_string(), Shape::Line, PATH_SHOWN),
            one.stands
        );
        let _ = writeln!(
            out,
            "    checked at {}, {}",
            report.commit.as_ref().map_or_else(
                || "a commit it does not name".to_owned(),
                |commit| short(commit.as_str())
            ),
            match &one.origin {
                Origin::Private | Origin::Uncommitted =>
                    "not committed: on this machine only".to_owned(),
                said @ (Origin::Unsaid | Origin::Committed { .. }) => said.short(),
            }
        );
        if let Some(rule) = &report.rule {
            let _ = writeln!(out, "    rule, as the run quoted it: {}", line(rule));
        }
        if let Some(not_checked) = &report.not_checked {
            let _ = writeln!(out, "    not checked: {}", line(not_checked));
        }
    }
    for unread in &reports.unread {
        let _ = writeln!(
            out,
            "  run {} not read: {}",
            defuse(&unread.run, Shape::Line, PATH_SHOWN),
            defuse(&unread.why, Shape::Line, PATH_SHOWN)
        );
    }
    if reports.left_out > 0 {
        let _ = writeln!(
            out,
            "  {} runs past the {} read",
            reports.left_out,
            niobe_logos_cli::proofs::MOST_RUNS
        );
    }
    out
}

/// A quoted field on one line, its runs of white space one space.
fn line(quoted: &Quoted) -> String {
    let joined = quoted.text.split_whitespace().collect::<Vec<_>>().join(" ");
    let shown = defuse(&joined, Shape::Line, FIELD_SHOWN);
    match quoted.cut && joined.chars().count() <= FIELD_SHOWN {
        true => format!("{shown} … (cut where the report was read)"),
        false => shown,
    }
}

fn short(commit: &str) -> String {
    commit.chars().take(12).collect()
}
