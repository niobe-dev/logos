// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The type of work a commit did, read from its subject, and the code
//! changes a part saw, kept per type of work.
//!
//! A commit's type is the whole commit's: the test lines of a `feat` count
//! as feature work. Merges are the caller's to leave out, since only the
//! commit's parents say it is one.

use std::collections::BTreeMap;

use crate::node::Total;

/// Each conventional commit type and the work it stands for.
const TYPES: [(&str, WorkType); 13] = [
    ("feat", WorkType::Feature),
    ("fix", WorkType::BugFix),
    ("perf", WorkType::Performance),
    ("bench", WorkType::Performance),
    ("refactor", WorkType::Refactoring),
    ("style", WorkType::Refactoring),
    ("test", WorkType::Tests),
    ("docs", WorkType::Docs),
    ("chore", WorkType::Upkeep),
    ("build", WorkType::Upkeep),
    ("ci", WorkType::Upkeep),
    ("release", WorkType::Upkeep),
    ("revert", WorkType::Upkeep),
];

/// The gitmoji whose published meaning names one type of work: the emoji
/// without the variation selector some are written with, its code, and the
/// work. One whose meaning could be any of several, such as removing code
/// or files, fixing typos or introducing breaking changes, is not here and
/// reads as `Unknown`.
const GITMOJI: [(&str, &str, WorkType); 33] = [
    ("✨", "sparkles", WorkType::Feature),
    ("🐛", "bug", WorkType::BugFix),
    ("🚑", "ambulance", WorkType::BugFix),
    ("🩹", "adhesive_bandage", WorkType::BugFix),
    ("🔒", "lock", WorkType::BugFix),
    ("⚡", "zap", WorkType::Performance),
    ("🎨", "art", WorkType::Refactoring),
    ("♻", "recycle", WorkType::Refactoring),
    ("🚚", "truck", WorkType::Refactoring),
    ("⚰", "coffin", WorkType::Refactoring),
    ("🏗", "building_construction", WorkType::Refactoring),
    ("✅", "white_check_mark", WorkType::Tests),
    ("🧪", "test_tube", WorkType::Tests),
    ("📸", "camera_flash", WorkType::Tests),
    ("🤡", "clown_face", WorkType::Tests),
    ("📝", "memo", WorkType::Docs),
    ("💡", "bulb", WorkType::Docs),
    ("🔧", "wrench", WorkType::Upkeep),
    ("🔨", "hammer", WorkType::Upkeep),
    ("👷", "construction_worker", WorkType::Upkeep),
    ("💚", "green_heart", WorkType::Upkeep),
    ("🚨", "rotating_light", WorkType::Upkeep),
    ("⬆", "arrow_up", WorkType::Upkeep),
    ("⬇", "arrow_down", WorkType::Upkeep),
    ("📌", "pushpin", WorkType::Upkeep),
    ("➕", "heavy_plus_sign", WorkType::Upkeep),
    ("➖", "heavy_minus_sign", WorkType::Upkeep),
    ("🔖", "bookmark", WorkType::Upkeep),
    ("🚀", "rocket", WorkType::Upkeep),
    ("⏪", "rewind", WorkType::Upkeep),
    ("🙈", "see_no_evil", WorkType::Upkeep),
    ("📦", "package", WorkType::Upkeep),
    ("🧱", "bricks", WorkType::Upkeep),
];

/// The variation selector that asks for an emoji's colour form, which one
/// writer adds and another leaves off.
const VARIATION: char = '\u{fe0f}';

/// The type of work a commit did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WorkType {
    /// Something new the code does.
    Feature,
    /// Something wrong it stopped doing.
    BugFix,
    /// The same done faster or with less.
    Performance,
    /// The same done by other code.
    Refactoring,
    /// Tests alone.
    Tests,
    /// Documentation alone.
    Docs,
    /// Builds, dependencies, CI, releases and reverts.
    Upkeep,
    /// A commit whose subject says none of the above.
    Unknown,
}

impl WorkType {
    /// Every type of work, in order.
    pub const ALL: [Self; 8] = [
        Self::Feature,
        Self::BugFix,
        Self::Performance,
        Self::Refactoring,
        Self::Tests,
        Self::Docs,
        Self::Upkeep,
        Self::Unknown,
    ];

    /// The type of work a conventional commit type stands for, its letters'
    /// case ignored; `Unknown` for a type outside the table.
    #[must_use]
    pub fn of(commit_type: &str) -> Self {
        TYPES
            .iter()
            .find(|(written, _)| written.eq_ignore_ascii_case(commit_type))
            .map_or(Self::Unknown, |&(_, work)| work)
    }

    /// The type of work an emoji stands for, by gitmoji's published meaning,
    /// written as the emoji or its `:code:`; `Unknown` for one whose meaning
    /// names no single type of work, or no gitmoji at all.
    #[must_use]
    pub fn of_emoji(emoji: &str) -> Self {
        let code = emoji
            .strip_prefix(':')
            .and_then(|inner| inner.strip_suffix(':'));
        let found = match code {
            Some(code) => GITMOJI.iter().find(|(_, known, _)| *known == code),
            None => GITMOJI
                .iter()
                .find(|(known, _, _)| emoji.chars().filter(|&c| c != VARIATION).eq(known.chars())),
        };
        found.map_or(Self::Unknown, |&(_, _, work)| work)
    }

    /// The type of work a commit subject states: its conventional type,
    /// after an emoji where one opens it, or else the emoji's meaning, or
    /// else `Unknown`.
    #[must_use]
    pub fn of_subject(subject: &str) -> Self {
        let (emoji, rest) = opening_emoji(subject.trim_start());
        let stated = conventional_type(rest.trim_start()).map(Self::of);
        match stated {
            Some(work) if work != Self::Unknown => work,
            Some(_) | None => emoji.map_or(Self::Unknown, Self::of_emoji),
        }
    }
}

/// The emoji or `:code:` a subject opens with, and the rest of it.
fn opening_emoji(subject: &str) -> (Option<&str>, &str) {
    if let Some(inner) = subject.strip_prefix(':') {
        let code = inner
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '+')))
            .filter(|&end| end > 0 && inner[end..].starts_with(':'));
        if let Some(end) = code {
            let after = end + 2;
            return (Some(&subject[..after]), &subject[after..]);
        }
    }
    let end = subject
        .find(|c: char| c.is_ascii() || c.is_whitespace())
        .unwrap_or(subject.len());
    match end {
        0 => (None, subject),
        _ => (Some(&subject[..end]), &subject[end..]),
    }
}

/// The type a conventional commit header opens with: letters, a scope in
/// parentheses where there is one, a `!` where the change breaks something,
/// then a colon.
fn conventional_type(header: &str) -> Option<&str> {
    let letters = header
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(header.len());
    let (commit_type, mut rest) = header.split_at(letters);
    if commit_type.is_empty() {
        return None;
    }
    if let Some(scope) = rest.strip_prefix('(') {
        let close = scope.find([')', '\n'])?;
        rest = scope[close..].strip_prefix(')')?;
    }
    let rest = rest.strip_prefix('!').unwrap_or(rest);
    rest.starts_with(':').then_some(commit_type)
}

/// Commits and the lines they added and removed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Changes {
    /// How many commits.
    pub commits: u64,
    /// Lines they added.
    pub added: u64,
    /// Lines they removed.
    pub removed: u64,
}

impl Total for Changes {
    fn add(&mut self, other: &Self) {
        self.commits = self.commits.saturating_add(other.commits);
        self.added = self.added.saturating_add(other.added);
        self.removed = self.removed.saturating_add(other.removed);
    }
}

/// The code changes a part saw, per type of work.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodeChanges {
    by_work: BTreeMap<WorkType, Changes>,
}

impl CodeChanges {
    /// The changes of one type of work.
    #[must_use]
    pub fn one(work: WorkType, changes: Changes) -> Self {
        Self {
            by_work: BTreeMap::from([(work, changes)]),
        }
    }

    /// The changes of `work`, nothing where there were none.
    #[must_use]
    pub fn get(&self, work: WorkType) -> Changes {
        self.by_work.get(&work).copied().unwrap_or_default()
    }

    /// Each type of work that saw changes, with them, in order.
    pub fn iter(&self) -> impl Iterator<Item = (WorkType, Changes)> + '_ {
        self.by_work.iter().map(|(&work, &changes)| (work, changes))
    }

    /// Every type of work's changes together.
    #[must_use]
    pub fn all(&self) -> Changes {
        let mut all = Changes::default();
        self.by_work.values().for_each(|changes| all.add(changes));
        all
    }
}

impl Total for CodeChanges {
    fn add(&mut self, other: &Self) {
        for (work, changes) in &other.by_work {
            self.by_work.entry(*work).or_default().add(changes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Changes, CodeChanges, WorkType};
    use crate::node::Total;

    #[test]
    fn each_conventional_type_stands_for_its_row_of_the_table() {
        let table = [
            ("feat", WorkType::Feature),
            ("fix", WorkType::BugFix),
            ("perf", WorkType::Performance),
            ("bench", WorkType::Performance),
            ("refactor", WorkType::Refactoring),
            ("style", WorkType::Refactoring),
            ("test", WorkType::Tests),
            ("docs", WorkType::Docs),
            ("chore", WorkType::Upkeep),
            ("build", WorkType::Upkeep),
            ("ci", WorkType::Upkeep),
            ("release", WorkType::Upkeep),
            ("revert", WorkType::Upkeep),
            ("Feat", WorkType::Feature),
            ("wip", WorkType::Unknown),
            ("checkpoint", WorkType::Unknown),
            ("", WorkType::Unknown),
        ];
        for (commit_type, work) in table {
            assert_eq!(WorkType::of(commit_type), work, "{commit_type}");
        }
    }

    #[test]
    fn an_emoji_stands_for_the_work_its_gitmoji_meaning_names() {
        let table = [
            ("✨", WorkType::Feature),
            ("🐛", WorkType::BugFix),
            ("🚑️", WorkType::BugFix),
            ("⚡️", WorkType::Performance),
            ("⚡", WorkType::Performance),
            ("♻️", WorkType::Refactoring),
            ("✅", WorkType::Tests),
            ("🧪", WorkType::Tests),
            ("📝", WorkType::Docs),
            ("🔧", WorkType::Upkeep),
            ("⬆️", WorkType::Upkeep),
            (":bug:", WorkType::BugFix),
            (":zap:", WorkType::Performance),
            ("🔥", WorkType::Unknown),
            ("🔀", WorkType::Unknown),
            ("📋", WorkType::Unknown),
            (":nonsense:", WorkType::Unknown),
            ("", WorkType::Unknown),
        ];
        for (emoji, work) in table {
            assert_eq!(WorkType::of_emoji(emoji), work, "{emoji}");
        }
    }

    #[test]
    fn a_subjects_conventional_type_wins_then_its_emoji_then_nothing() {
        let table = [
            ("feat(core)!: a new part", WorkType::Feature),
            ("fix: a cast keeps its form", WorkType::BugFix),
            ("Feat: shouted", WorkType::Feature),
            ("  docs: indented", WorkType::Docs),
            ("🐛 fix: a cast keeps an index's form", WorkType::BugFix),
            ("📋 docs: mark where a launch is idle", WorkType::Docs),
            ("🧱 refactor: the emoji means upkeep", WorkType::Refactoring),
            (":bug: fix(parse): by code", WorkType::BugFix),
            ("⚡ Bolt: fewer allocations", WorkType::Performance),
            ("⚡️ faster", WorkType::Performance),
            ("🧪 upgrade the checks", WorkType::Tests),
            (":sparkles: a new view", WorkType::Feature),
            ("🛡️ Sentinel: a bound", WorkType::Unknown),
            ("checkpoint: midway", WorkType::Unknown),
            ("Update README", WorkType::Unknown),
            ("Merge branch 'main'", WorkType::Unknown),
            ("feat a missing colon", WorkType::Unknown),
            ("feat(open: an open scope", WorkType::Unknown),
            ("", WorkType::Unknown),
        ];
        for (subject, work) in table {
            assert_eq!(WorkType::of_subject(subject), work, "{subject}");
        }
    }

    #[test]
    fn code_changes_add_per_type_of_work_and_saturate() {
        let fix = Changes {
            commits: 1,
            added: 10,
            removed: 2,
        };
        let feat = Changes {
            commits: 2,
            added: u64::MAX,
            removed: 0,
        };
        let mut changes = CodeChanges::one(WorkType::BugFix, fix);
        changes.add(&CodeChanges::one(WorkType::Feature, feat));
        changes.add(&CodeChanges::one(WorkType::BugFix, fix));
        assert_eq!(
            changes.get(WorkType::BugFix),
            Changes {
                commits: 2,
                added: 20,
                removed: 4
            }
        );
        assert_eq!(changes.get(WorkType::Docs), Changes::default());
        assert_eq!(
            changes.iter().map(|(work, _)| work).collect::<Vec<_>>(),
            [WorkType::Feature, WorkType::BugFix]
        );
        assert_eq!(
            changes.all(),
            Changes {
                commits: 4,
                added: u64::MAX,
                removed: 4
            }
        );
    }
}
