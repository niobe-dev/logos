// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! What a text finds: the parts whose names hold it, then the decisions in
//! force whose words do — what was decided, why, what was turned down and
//! the rule set — private ones among them.
//!
//! The text is looked for as it is written, its letters' case aside, in a
//! decision as in a name. A decision another replaced or a withdrawal took
//! back is counted where it holds the text and never listed, so that none
//! is read as standing that is not.

use niobe_logos_cli::freshness::Now;
use niobe_logos_cli::graph::{Files, Graph};
use niobe_logos_cli::reading;
use niobe_logos_core::Decision;
use niobe_logos_proto::answer::{
    DecisionFound, DecisionsFound, FindRead, Provenance, QuotedFound, QuotedText,
};
use niobe_logos_proto::ask;
use niobe_logos_proto::budget::{Measure, Spend};

use crate::claims::Kept;
use crate::deciding::{self, Listed, Stand};
use crate::{Failure, Place, answering, failed};

/// The most decisions listed.
const DECISIONS_SHOWN: usize = 20;

/// The most characters of a decision's reason given on each side of the
/// text found in it.
const AROUND: usize = 100;

/// What `asked`'s text finds in the repository `here`, read as `files` and
/// `graph`, each entry measured against the budget as `M` says the answer
/// is written. How the parts of a decision stand is read off `now`, every
/// part of the repository, asked for only where a decision is listed.
pub(crate) fn find<M: Measure>(
    asked: &ask::Find,
    files: &impl Files,
    graph: &Graph,
    here: &Place,
    now: impl FnOnce() -> Result<Now, Failure>,
) -> Result<FindRead, Failure> {
    if asked.text.trim().is_empty() {
        return Err(failed("find needs a text to look for"));
    }
    let wanted = asked.text.to_lowercase();
    let named = reading::named(files, graph, &asked.text);
    let kept = Kept::read(here)?;
    let sources = kept.sources();
    let gathered =
        deciding::gathered_where(&sources, |recorded| holds(recorded.decision(), &wanted));
    let total = gathered.shown.len();
    let listed = gathered
        .shown
        .get(..DECISIONS_SHOWN)
        .unwrap_or(&gathered.shown);
    let decisions = match listed.is_empty() {
        true => Vec::new(),
        false => {
            let now = now()?;
            let stand = answering::standing(&now, &here.root);
            listed
                .iter()
                .map(|one| decision(one, &wanted, &stand))
                .collect()
        }
    };

    // The decisions first, to half the budget, as a part's answer spends it.
    let mut spend = Spend::<M>::measured(asked.budget);
    let half = spend.tokens() / 2;
    let (mut shown, rest) = spend.fill_below(decisions, half);
    let (parts, _) = spend.fill(named.found);
    let (more, _) = spend.fill(rest);
    shown.extend(more);
    Ok(FindRead {
        text: asked.text.clone(),
        total: named.total,
        left_out: named.total.saturating_sub(parts.len()),
        found: parts,
        decisions: DecisionsFound {
            total,
            superseded: gathered.superseded,
            withdrawn: gathered.withdrawn.len(),
            unreadable: answering::unreadable(&kept.shared, &kept.private),
            left_out: total.saturating_sub(shown.len()),
            found: shown,
        },
        budget: spend.budget(),
    })
}

/// Whether any text `decision` records holds `wanted`, which is lowercased.
fn holds(decision: &Decision, wanted: &str) -> bool {
    let rule = decision.rule().map(|rule| rule.text());
    std::iter::once(decision.what())
        .chain(decision.why())
        .chain(decision.turned_down())
        .chain(rule)
        .any(|text| in_text(text.as_str(), wanted))
}

/// Whether `text` holds `wanted`, which is lowercased, its own letters'
/// case aside, as a part's name is asked.
fn in_text(text: &str, wanted: &str) -> bool {
    text.to_lowercase().contains(wanted)
}

/// A decision found by `wanted`, as an answer lists it.
fn decision(one: &Listed<'_>, wanted: &str, stand: &Stand<'_>) -> DecisionFound {
    let recorded = one.recorded.decision();
    let listed = answering::decision(one, stand, &[]);
    DecisionFound {
        quoted: QuotedFound {
            why: recorded.why().and_then(|why| around(why.as_str(), wanted)),
            turned_down: listed
                .quoted
                .turned_down
                .into_iter()
                .filter(|choice| in_text(choice, wanted))
                .collect(),
            what: listed.quoted.what,
            rule: listed.quoted.rule,
        },
        record: listed.record,
        by: listed.by,
        at: listed.at,
        introduced: listed.introduced,
        superseded_by_someone_else: listed.superseded_by_someone_else,
        superseded_by_more: listed.superseded_by_more,
        withdrawn_by_someone_else: listed.withdrawn_by_someone_else,
        withdrawn_by_more: listed.withdrawn_by_more,
        parts: listed.parts,
        place: listed.place,
        provenance: Provenance::Asserted,
    }
}

/// The first place `text` holds `wanted`, which is lowercased, with the
/// words on each side of it; `None` where it does not.
fn around(text: &str, wanted: &str) -> Option<QuotedText> {
    let lowered = text.to_lowercase();
    let first = lowered.find(wanted)?;
    let begin = written_at(text, first, false);
    let end = written_at(text, first.saturating_add(wanted.len()), true);
    let (before, held) = text.split_at_checked(begin)?;
    let (held, after) = held.split_at_checked(end.saturating_sub(begin))?;
    let (before, after) = (last_words(before), first_words(after));
    Some(QuotedText {
        text: format!("{before}{held}{after}"),
        cut: before
            .len()
            .saturating_add(held.len())
            .saturating_add(after.len())
            < text.len(),
    })
}

/// Where the byte `at` of `text` lowercased is in `text` as it is written,
/// a letter's lowercase taking other than the letter's own bytes for some:
/// the start of the letter that byte belongs to, or its end where `after`.
fn written_at(text: &str, at: usize, after: bool) -> usize {
    let mut lowered = 0_usize;
    for (start, letter) in text.char_indices() {
        let next = lowered.saturating_add(letter.to_lowercase().map(char::len_utf8).sum());
        if lowered >= at {
            return start;
        }
        if next > at {
            return match after {
                true => start.saturating_add(letter.len_utf8()),
                false => start,
            };
        }
        lowered = next;
    }
    text.len()
}

/// The end of `text`, [`AROUND`] characters at most, cut before a word.
fn last_words(text: &str) -> &str {
    let Some((at, _)) = text.char_indices().rev().nth(AROUND) else {
        return text;
    };
    let kept = text.get(at..).unwrap_or(text);
    kept.find(char::is_whitespace)
        .and_then(|space| kept.get(space..))
        .map_or(kept, str::trim_start)
}

/// The start of `text`, [`AROUND`] characters at most, cut after a word.
fn first_words(text: &str) -> &str {
    let Some((at, _)) = text.char_indices().nth(AROUND) else {
        return text;
    };
    let kept = text.get(..at).unwrap_or(text);
    kept.rfind(char::is_whitespace)
        .and_then(|space| kept.get(..space))
        .map_or(kept, str::trim_end)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str, wanted: &str) -> Option<(String, bool)> {
        around(text, &wanted.to_lowercase()).map(|found| (found.text, found.cut))
    }

    #[test]
    fn a_short_text_is_given_whole_and_one_without_the_words_not_at_all() {
        let whole = Some(("Kept in an Arena.".to_owned(), false));
        assert_eq!(read("Kept in an Arena.", "aRENA"), whole);
        assert_eq!(read("Kept in an Arena.", "pool"), None);
    }

    #[test]
    fn the_words_are_found_past_letters_whose_lowercase_takes_other_bytes() {
        // The dotted capital I takes two bytes and its lowercase three.
        let text = format!("{}needle{}", "İ".repeat(150), "İ".repeat(150));
        let (found, cut) = read(&text, "NEEDLE").expect("found");
        assert!(cut);
        assert_eq!(found.matches("needle").count(), 1);
        assert_eq!(found.chars().filter(|one| *one == 'İ').count(), 201);
        let (inside, _) = read("aİb", "i").expect("the i its lowercase opens with");
        assert_eq!(inside, "aİb");
    }

    #[test]
    fn a_long_text_is_cut_between_words_or_mid_word_where_there_is_no_space() {
        let text = format!("{} needle {}", "left ".repeat(60), "right ".repeat(60));
        let (found, cut) = read(&text, "needle").expect("found");
        assert!(cut);
        assert!(found.starts_with("left left"), "{found}");
        assert!(found.ends_with("right right"), "{found}");

        let text = format!("{}needle{}", "字".repeat(500), "字".repeat(500));
        let (found, _) = read(&text, "needle").expect("found");
        assert!(found.chars().count() <= 2 * AROUND + 1 + "needle".len());
    }
}
