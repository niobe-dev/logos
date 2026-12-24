// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! `logos attention [<part>]`: the tokens each model spent on a part and on
//! each part under it, as each turn's are shared out among the places its
//! calls worked on, and the repository's ledger of what was measured and
//! what no turn tied to code.

use std::ffi::OsStr;
use std::fmt::Write as _;
use std::time::Instant;

use niobe_logos_cli::attention::shared::{RULE_SAID, Shared};
use niobe_logos_cli::graph;
use niobe_logos_core::printable::{Shape, defuse};
use niobe_logos_core::{Attention, NodeId, Tokens};

use crate::deciding;
use crate::{Failure, PATH_SHOWN, failed, index_syntax, place, read_attention};

/// The most parts under the one asked about listed.
const MOST_LISTED: usize = 20;

/// The attention on `asked`, the root where none is named.
pub(crate) fn run_attention(asked: Option<&OsStr>) -> Result<String, Failure> {
    let mut here = place()?;
    index_syntax(&mut here, Instant::now())?;
    read_attention(&mut here)?;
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
    let kept = here.index.attention(&here.root).map_err(failed)?;
    let shared = Shared::new(tree, &kept).map_err(failed)?;
    let mut under: Vec<(NodeId, Attention)> = tree
        .children(&level)
        .map(|child| (child.id().clone(), shared.all(child.id())))
        .filter(|(_, given)| given.total().sum() > 0)
        .collect();
    under.sort_by_key(|(id, given)| (std::cmp::Reverse(weight(&given.total())), id.clone()));
    Ok(written(&level, &shared, &under))
}

/// What a part's tokens are ranked by: all but cache reads, which grow with
/// how long a session ran rather than with what it did.
const fn weight(tokens: &Tokens) -> u64 {
    tokens
        .input
        .saturating_add(tokens.output)
        .saturating_add(tokens.cache_write)
}

fn written(level: &NodeId, shared: &Shared, under: &[(NodeId, Attention)]) -> String {
    let shown_level = match level {
        NodeId::Path(path) if path.is_root() => "the repository's root".to_owned(),
        other => defuse(&other.to_string(), Shape::Line, PATH_SHOWN),
    };
    let mut out = format!(
        "attention on {shown_level}, shared out as an estimate: {RULE_SAID}\n  {} turns read, {} of them on a place in the repository\n",
        shared.turns(),
        shared.tied()
    );
    let _ = writeln!(
        out,
        "  {:<40} {:>12} {:>12} {:>13} {:>13}",
        "", "input", "output", "cache writes", "cache reads"
    );
    out.push_str("  with the parts under it\n");
    rows(&mut out, &shared.all(level));
    out.push_str("  itself\n");
    rows(&mut out, &shared.own(level));
    if !under.is_empty() {
        out.push_str("  under it, the models added together, the most first\n");
        for (id, given) in under.iter().take(MOST_LISTED) {
            row(
                &mut out,
                &defuse(&id.to_string(), Shape::Line, 40),
                &given.total(),
            );
        }
        if under.len() > MOST_LISTED {
            let _ = writeln!(out, "    and {} more", under.len() - MOST_LISTED);
        }
    }
    out.push_str("  the repository, measured\n");
    for (model, entry) in shared.ledger().iter() {
        row(
            &mut out,
            &defuse(model.as_str(), Shape::Line, 40),
            &entry.measured,
        );
    }
    out.push_str("  of which no turn tied to code\n");
    for (model, entry) in shared.ledger().iter() {
        row(
            &mut out,
            &defuse(model.as_str(), Shape::Line, 40),
            &entry.untied,
        );
    }
    out
}

fn rows(out: &mut String, given: &Attention) {
    if given.iter().next().is_none() {
        out.push_str("    none\n");
    }
    for (model, tokens) in given.iter() {
        row(out, &defuse(model.as_str(), Shape::Line, 40), tokens);
    }
}

fn row(out: &mut String, name: &str, tokens: &Tokens) {
    let _ = writeln!(
        out,
        "    {name:<38} {:>12} {:>12} {:>13} {:>13}",
        grouped(tokens.input),
        grouped(tokens.output),
        grouped(tokens.cache_write),
        grouped(tokens.cache_read)
    );
}

/// `count` with its thousands parted by commas.
pub(crate) fn grouped(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}
