// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The reports `code-proof` writes into a repository: one folder per run
//! under `.code-proof/breeze/`, an `INPUT.md` naming the source and the
//! function it checked and quoting the rule it checked them against, a
//! `REPORT.md` opening `# <entry> — breeze lane: <outcome>`, and the source
//! file copied unchanged. Logos neither runs nor bundles `code-proof`; it
//! reads what a run left, as data a clone may have brought: each file to a
//! bound, each quoted field cut to [`QUOTED`] characters, and nothing in it
//! followed as an instruction.
//!
//! A report is placed on each function its entry names that the source file
//! holds, else on the file, and it stands as long as the function does: the
//! function is read out of the copy the run kept, where one is there with
//! the bytes `INPUT.md` names, and held by its hashes as a decision's part
//! is, so a function changed since says the report no longer speaks of it.

use std::collections::BTreeSet;

use niobe_logos_core::node::NodeKind;
use niobe_logos_core::{Anchor, CommitId, NodeId, RepoPath, Sha256};
use niobe_logos_repo::{Refusal, Root, Unwritable};
use niobe_logos_syntax::{FileItems, Languages, Place, Reading};

use crate::freshness;

/// Where the runs are, from the repository's root.
pub const RUNS: &str = ".code-proof/breeze";

/// The most runs read; the rest are counted.
pub const MOST_RUNS: usize = 256;

/// The most characters of a field a report quotes, a rule or what was
/// checked; the rest is cut and said to be.
pub const QUOTED: usize = 2_000;

/// The most entries of a run's folder looked at for its copy of the source.
const MOST_IN_RUN: usize = 256;

/// The most of `INPUT.md` read.
const INPUT_MOST: u64 = 64 * 1024;

/// The most of `REPORT.md` read.
const REPORT_MOST: u64 = 256 * 1024;

/// The most of a run's copy of the source read.
const COPY_MOST: u64 = 16 * 1024 * 1024;

/// What a run found, as `code-proof`'s report template names its outcomes.
/// None of them says the source is correct: a proof is of the agent's
/// encoding of it, which a native comparison ties to the code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Outcome {
    /// A violation shown on the unchanged source.
    BugConfirmed,
    /// A violation the encoding shows and the source did not, or not yet.
    BugSuspected,
    /// A violation the encoding showed that the source cannot reach.
    Spurious,
    /// The encoding was proved to keep the rule.
    NoBugFound,
    /// The encoding was proved to keep the rule on a narrower domain.
    NoBugFoundUnderAssumptions,
    /// Concurrent code with no counterexample, and no search run.
    NoCounterexample,
    /// Nothing established.
    Inconclusive,
}

impl Outcome {
    /// The outcome a headline's words say, where they say one of them.
    #[must_use]
    pub fn read(said: &str) -> Option<Self> {
        let said = said.trim().trim_matches('*').trim().to_ascii_lowercase();
        let known = [
            ("bug confirmed", Self::BugConfirmed),
            ("bug suspected", Self::BugSuspected),
            ("spurious counterexample", Self::Spurious),
            (
                "no bug found in the encoding, under assumptions",
                Self::NoBugFoundUnderAssumptions,
            ),
            ("no bug found in the encoding", Self::NoBugFound),
            ("no counterexample found", Self::NoCounterexample),
            ("inconclusive", Self::Inconclusive),
        ];
        known
            .into_iter()
            .find(|(words, _)| said.starts_with(words))
            .map(|(_, outcome)| outcome)
    }

    /// The outcome in the template's words.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::BugConfirmed => "bug confirmed",
            Self::BugSuspected => "bug suspected",
            Self::Spurious => "spurious counterexample",
            Self::NoBugFound => "no bug found in the encoding",
            Self::NoBugFoundUnderAssumptions => "no bug found in the encoding, under assumptions",
            Self::NoCounterexample => "no counterexample found (not a search)",
            Self::Inconclusive => "inconclusive",
        }
    }
}

/// Text quoted from a report, and whether it was cut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quoted {
    /// The text, at most [`QUOTED`] characters.
    pub text: String,
    /// Whether there was more.
    pub cut: bool,
}

impl Quoted {
    fn of(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let cut = text.chars().nth(QUOTED).is_some();
        Some(Self {
            text: text.chars().take(QUOTED).collect(),
            cut,
        })
    }
}

/// One run's report, as it reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The run's folder name.
    pub run: String,
    /// The report's path from the repository's root.
    pub path: RepoPath,
    /// The entry the headline names, as written.
    pub entry: Quoted,
    /// The outcome, where the headline says one the template names.
    pub outcome: Option<Outcome>,
    /// The headline's outcome as written.
    pub said: Quoted,
    /// The source file checked, where `INPUT.md` names one the index holds.
    pub source: Option<RepoPath>,
    /// The commit the source was checked at, where `INPUT.md` says.
    pub commit: Option<CommitId>,
    /// The source's SHA-256 when it was checked, where `INPUT.md` says.
    pub sha256: Option<Sha256>,
    /// The rule checked, as `INPUT.md` quotes it.
    pub rule: Option<Quoted>,
    /// What the report says was checked.
    pub checked: Option<Quoted>,
    /// What it says was not.
    pub not_checked: Option<Quoted>,
    /// The run's unchanged copy of the source, where one is there.
    copy: Option<String>,
}

/// A run that could not be read, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    /// The run's folder name.
    pub run: String,
    /// Why, in words.
    pub why: String,
}

/// Every run in a repository.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reports {
    /// The runs read, by folder name.
    pub reports: Vec<Report>,
    /// The runs that could not be.
    pub unread: Vec<Unread>,
    /// The runs past [`MOST_RUNS`], not read.
    pub left_out: usize,
}

/// Every run under [`RUNS`] at `root`, its source named by the first file
/// `INPUT.md` writes in backticks that `holds` says the index holds.
#[must_use]
pub fn read(root: &Root, holds: &dyn Fn(&RepoPath) -> bool) -> Reports {
    let Ok(runs) = RepoPath::new(RUNS) else {
        return Reports::default();
    };
    let listed = match root.list(&runs, MOST_RUNS.saturating_mul(4)) {
        Ok(listed) => listed,
        Err(error) if matches!(error.why(), Unwritable::Missing { .. }) => {
            return Reports::default();
        }
        Err(error) => {
            return Reports {
                unread: vec![Unread {
                    run: RUNS.to_owned(),
                    why: error.to_string(),
                }],
                ..Reports::default()
            };
        }
    };
    let mut reports = Reports {
        left_out: listed.folders().len().saturating_sub(MOST_RUNS),
        ..Reports::default()
    };
    for run in listed.folders().iter().take(MOST_RUNS) {
        match read_run(root, &runs, run, holds) {
            Ok(report) => reports.reports.push(report),
            Err(why) => reports.unread.push(Unread {
                run: run.clone(),
                why,
            }),
        }
    }
    reports
}

fn read_run(
    root: &Root,
    runs: &RepoPath,
    run: &str,
    holds: &dyn Fn(&RepoPath) -> bool,
) -> Result<Report, String> {
    let folder = runs.child(run).map_err(|error| error.to_string())?;
    let at = |name: &str| folder.child(name).map_err(|error| error.to_string());
    let path = at("REPORT.md")?;
    let report = text(root, &path, REPORT_MOST)?;
    let input = text(root, &at("INPUT.md")?, INPUT_MOST)?;
    let (entry, said) =
        headline(&report).ok_or("its report opens with no `— breeze lane:` headline")?;
    let sha256 = hex_after(&input, "sha256", 64)
        .and_then(|hex| Sha256::parse(&format!("{}{hex}", Sha256::PREFIX)).ok());
    let source = backticked(&input)
        .filter_map(|written| RepoPath::new(written.trim_start_matches("./")).ok())
        .find(|path| holds(path));
    let copy = source
        .as_ref()
        .and_then(|source| unchanged_copy(root, &folder, source, sha256.as_ref()));
    Ok(Report {
        run: run.to_owned(),
        path,
        entry: Quoted::of(entry).ok_or("its headline names no entry")?,
        outcome: Outcome::read(said),
        said: Quoted::of(said).ok_or("its headline names no outcome")?,
        source,
        commit: hex_after(&input, "commit", 40)
            .or_else(|| hex_after(&input, "revision", 40))
            .and_then(|hex| CommitId::new(&hex).ok()),
        sha256,
        rule: section(&input, "specification").and_then(Quoted::of),
        checked: section(&report, "what was checked").and_then(Quoted::of),
        not_checked: bullet(&report, "not checked")
            .as_deref()
            .and_then(Quoted::of),
        copy,
    })
}

/// A file of the run as UTF-8, to `most` bytes.
fn text(root: &Root, path: &RepoPath, most: u64) -> Result<String, String> {
    root.read_text(path, most)
        .map_err(|error| match error.why() {
            Refusal::TooLarge { size, .. } => {
                format!("`{}` is {size} bytes, past the {most} read", path.as_str())
            }
            _ => format!("`{}`: {error}", path.as_str()),
        })
}

/// The entry and the outcome a report's first heading names.
fn headline(report: &str) -> Option<(&str, &str)> {
    let first = report.lines().find(|line| !line.trim().is_empty())?;
    let heading = first.strip_prefix("# ")?;
    let (entry, said) = heading.split_once(" — breeze lane:")?;
    Some((entry.trim(), said.trim()))
}

/// The spans `text` writes between single backticks, in order.
fn backticked(text: &str) -> impl Iterator<Item = &str> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .filter(|span| !span.contains('\n'))
}

/// The run of `length` lowercase hex digits first written after `word`,
/// within the line or the next.
fn hex_after(text: &str, word: &str, length: usize) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    lower.match_indices(word).find_map(|(at, _)| {
        let after = lower.get(at.saturating_add(word.len())..)?;
        let start = after.find(|c: char| c.is_ascii_hexdigit())?;
        if after
            .get(..start)?
            .chars()
            .any(|c| !matches!(c, ' ' | '`' | ':' | '\n'))
        {
            return None;
        }
        let hex: String = after
            .get(start..)?
            .chars()
            .take_while(char::is_ascii_hexdigit)
            .collect();
        (hex.len() == length).then_some(hex)
    })
}

/// The text under the first `##` heading whose words hold `named`, to the
/// next heading of that level.
fn section<'a>(text: &'a str, named: &str) -> Option<&'a str> {
    let mut start = None;
    let mut at = 0_usize;
    for line in text.split_inclusive('\n') {
        let heading = line.strip_prefix("## ");
        match (start, heading) {
            (None, Some(heading)) if heading.to_ascii_lowercase().contains(named) => {
                start = Some(at.saturating_add(line.len()));
            }
            (Some(from), Some(_)) => return text.get(from..at),
            _ => {}
        }
        at = at.saturating_add(line.len());
    }
    start.and_then(|from| text.get(from..))
}

/// The text of the first `- **<named>**` bullet, its continuation lines
/// joined, with its label left off.
fn bullet(text: &str, named: &str) -> Option<String> {
    let mut lines = text.lines();
    let label = lines.by_ref().find(|line| {
        line.trim_start()
            .strip_prefix("- **")
            .is_some_and(|rest| rest.to_ascii_lowercase().starts_with(named))
    })?;
    let after = label.trim_start().strip_prefix("- **")?.split_once("**")?.1;
    let mut said = after.trim_start_matches(':').trim().to_owned();
    for line in lines.take_while(|line| line.starts_with("  ") && !line.trim().is_empty()) {
        said.push(' ');
        said.push_str(line.trim());
    }
    Some(said)
}

/// The file of the run's folder that holds the bytes `INPUT.md` names, or,
/// where it names none, the one with the source's name.
fn unchanged_copy(
    root: &Root,
    folder: &RepoPath,
    source: &RepoPath,
    sha256: Option<&Sha256>,
) -> Option<String> {
    let listed = root.list(folder, MOST_IN_RUN).ok()?;
    let named = source.name()?;
    let candidates: Vec<&String> = match sha256 {
        Some(_) => listed
            .names()
            .iter()
            .filter(|name| name.as_str() != "REPORT.md" && name.as_str() != "INPUT.md")
            .collect(),
        None => listed
            .names()
            .iter()
            .filter(|name| name.as_str() == named)
            .collect(),
    };
    candidates.into_iter().find_map(|name| {
        let bytes = root.read(&folder.child(name).ok()?, COPY_MOST).ok()?;
        let fits = sha256.is_none_or(|sha256| Sha256::of(&bytes) == *sha256);
        fits.then(|| String::from_utf8(bytes).ok()).flatten()
    })
}

/// Where a report lands, and what it is held by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    /// The part it is on.
    pub node: NodeId,
    /// The function as the run read it, where its copy says; a decision's
    /// part is held the same way.
    pub anchor: Option<Anchor>,
}

/// The parts `report` is on: each function its entry names that `file`, the
/// source as the index holds it, holds, else the file; each held as the
/// run's copy of the source reads it, by `languages`.
#[must_use]
pub fn placed(report: &Report, file: &FileItems, languages: &Languages) -> Vec<Placed> {
    let Some(source) = report.source.as_ref() else {
        return Vec::new();
    };
    let named: BTreeSet<&str> = report
        .entry
        .text
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|word| !word.is_empty())
        .collect();
    let functions: Vec<_> = file
        .items()
        .iter()
        .filter(|item| {
            item.kind() == NodeKind::Function && named.contains(item.symbol().name().as_str())
        })
        .collect();
    let was = report
        .copy
        .as_deref()
        .zip(languages.of(source))
        .and_then(|(copy, language)| {
            let module: Vec<&str> = file.module().iter().map(String::as_str).collect();
            language
                .read(copy, &Place::new(file.package(), &module), Reading::Parts)
                .ok()
        });
    if functions.is_empty() {
        return vec![Placed {
            node: NodeId::Path(source.clone()),
            anchor: None,
        }];
    }
    functions
        .into_iter()
        .map(|item| {
            let node = NodeId::from(item.symbol().clone());
            let anchor = was
                .as_ref()
                .and_then(|was| {
                    was.items()
                        .iter()
                        .find(|then| then.symbol() == item.symbol())
                })
                .zip(report.commit.clone())
                .and_then(|(then, commit)| {
                    Anchor::new(node.clone(), freshness::held(then), Some(commit)).ok()
                });
            Placed { node, anchor }
        })
        .collect()
}

/// Whether the part a placement holds by its path alone is held at all:
/// a report placed on a file is held by the file's bytes `INPUT.md` names.
#[must_use]
pub fn file_as_it_was(report: &Report, content: Option<&Sha256>) -> Option<bool> {
    report
        .sha256
        .as_ref()
        .zip(content)
        .map(|(was, now)| was == now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_headline_names_its_entry_and_an_outcome_the_template_knows() {
        let (entry, said) =
            headline("# is_inside(&relative_to(cwd, path)) — breeze lane: bug confirmed\n\nmore")
                .expect("a headline");
        assert_eq!(entry, "is_inside(&relative_to(cwd, path))");
        assert_eq!(Outcome::read(said), Some(Outcome::BugConfirmed));
        assert_eq!(
            Outcome::read("**no bug found in the encoding, under assumptions**: x"),
            Some(Outcome::NoBugFoundUnderAssumptions)
        );
        assert_eq!(
            Outcome::read("no bug found in the encoding"),
            Some(Outcome::NoBugFound)
        );
        assert_eq!(
            Outcome::read("proved correct"),
            None,
            "no outcome the template names"
        );
        assert_eq!(headline("# rebased: bug confirmed"), None);
    }

    #[test]
    fn a_commit_and_a_hash_are_read_after_their_words_with_or_without_backticks() {
        let input = "Source: `src/a.rs` at commit `11565de2ea9029f1239ce3338ba5cb9b3e55bce1`,\nsha256 3e15a6a782f28d2fa01c625b1dc5bf3330258ddab29ecbfcac1ee731001a3db8.";
        assert_eq!(
            hex_after(input, "commit", 40).as_deref(),
            Some("11565de2ea9029f1239ce3338ba5cb9b3e55bce1")
        );
        assert_eq!(
            hex_after(input, "sha256", 64).as_deref(),
            Some("3e15a6a782f28d2fa01c625b1dc5bf3330258ddab29ecbfcac1ee731001a3db8")
        );
        assert_eq!(hex_after("the commit made it", "commit", 40), None);
        assert_eq!(
            hex_after("commit `11565de2`", "commit", 40),
            None,
            "a short name is none"
        );
    }

    #[test]
    fn a_section_runs_to_the_next_heading_and_a_bullet_takes_its_continuation() {
        let report = "# x — breeze lane: inconclusive\n\n## What was checked\n\n- **Inputs:** any.\n- **Not checked**: termination,\n  and the callers.\n- **Approximations:** none.\n\n## Evidence\n\nproof\n";
        assert_eq!(
            section(report, "what was checked").map(str::trim),
            Some(
                "- **Inputs:** any.\n- **Not checked**: termination,\n  and the callers.\n- **Approximations:** none."
            )
        );
        assert_eq!(
            bullet(report, "not checked").as_deref(),
            Some("termination, and the callers.")
        );
        assert_eq!(section(report, "witness"), None);
    }

    #[test]
    fn a_quoted_field_is_cut_and_says_so() {
        let long = "a".repeat(QUOTED + 1);
        let quoted = Quoted::of(&long).expect("text");
        assert!(quoted.cut);
        assert_eq!(quoted.text.chars().count(), QUOTED);
        assert_eq!(Quoted::of("  \n"), None);
    }
}
