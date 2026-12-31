// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Where a decision lands: the narrowest part holding what the decider
//! named, else the parts the uncommitted change touched, else the
//! repository's root.
//!
//! A part is held by the hashes its kind has: a function or a type by its
//! signature and its body, where it has one; a file or a namespace by its
//! public surface; a folder, and a file the index does not read, by its
//! path alone.

use std::collections::BTreeMap;
use std::fmt;

use niobe_logos_core::anchor::AnchorError;
use niobe_logos_core::node::NodeId;
use niobe_logos_core::path::PathError;
use std::path::Path;

use niobe_logos_core::{About, Anchor, CommitId, NonEmpty, Part, RepoPath, Symbol};
use niobe_logos_repo::{Change, Git, GitError, Limits};
use niobe_logos_syntax::{FileItems, Item};

use crate::freshness;

/// The most parts a decision is anchored to from a change: past them it is
/// anchored to the files the change touched, and past as many files it is
/// not anchored from the change at all, since a decision spread over that
/// much says nothing about any of it.
pub const DIFF_PARTS: usize = 32;

/// Where Logos keeps its own records in a repository, which no change a
/// decision is anchored to counts: a decision is never about the record of
/// the one before it.
const OWN: &str = ".logos/";

/// What the decider named with `--about`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// A namespace, a type or a function, by its symbol in Logos's form.
    Symbol(Symbol),
    /// A folder or a file, from the repository's root, and a line of the
    /// file, counted from 1, where one was named.
    Path {
        /// The folder or file.
        path: RepoPath,
        /// The line.
        line: Option<usize>,
    },
}

impl Asked {
    /// Reads `written`: a symbol where it is one, else `<path>[:<line>]`.
    pub fn parse(written: &str) -> Result<Self, AnchoringError> {
        if let Ok(symbol) = Symbol::parse(written) {
            return Ok(Self::Symbol(symbol));
        }
        let (path, line) = match written.rsplit_once(':') {
            Some((path, line)) if !line.is_empty() && line.bytes().all(|b| b.is_ascii_digit()) => {
                let line = line
                    .parse::<usize>()
                    .ok()
                    .filter(|line| *line >= 1)
                    .ok_or(AnchoringError::Line)?;
                (path, Some(line))
            }
            Some(_) | None => (written, None),
        };
        let path =
            RepoPath::new(path.trim_end_matches('/')).map_err(|error| AnchoringError::Path {
                given: path.to_owned(),
                error,
            })?;
        Ok(Self::Path { path, line })
    }
}

/// What is at a path the index holds no file for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnDisk {
    /// A folder.
    Folder,
    /// A file the index does not read.
    File,
    /// Nothing, or something that is neither.
    Nothing,
}

/// A file the uncommitted change touched, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Changed {
    /// Every line of it: a file git does not track yet.
    Whole(RepoPath),
    /// These lines of it, first and last, counted from 1.
    Lines(RepoPath, Vec<(usize, usize)>),
    /// It was removed.
    Gone(RepoPath),
}

/// The files of the repository at `root` that differ from the commit
/// checked out, each with the lines that do. Past [`DIFF_PARTS`] files the
/// lines are not asked for, since a decision is then anchored to the files.
pub fn changed(git: &Git, root: &Path, limits: Limits) -> Result<Vec<Changed>, GitError> {
    let mut changes = git.changes(root, limits)?;
    changes.retain(|(path, _)| !path.as_str().starts_with(OWN));
    let lines_wanted = changes.len() <= DIFF_PARTS;
    changes
        .into_iter()
        .map(|(path, change)| match change {
            Change::Untracked => Ok(Changed::Whole(path)),
            Change::Removed => Ok(Changed::Gone(path)),
            Change::Edited if !lines_wanted => Ok(Changed::Whole(path)),
            Change::Edited => {
                let lines = git.changed_lines(root, &path, limits)?;
                Ok(match lines.is_empty() {
                    true => Changed::Whole(path),
                    false => Changed::Lines(path, lines),
                })
            }
        })
        .collect()
}

/// The lines of `ranges` in `text` that hold code, as ranges: a blank line
/// and one holding only a comment that documents nothing are left out,
/// since no part holds the space between two parts. A range holding
/// nothing else is kept whole; a line past the end of `text` is code.
pub fn code_lines(text: &str, ranges: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut code = Vec::with_capacity(ranges.len());
    for &(first, last) in ranges {
        let before = code.len();
        let mut run: Option<(usize, usize)> = None;
        // Past the text's last line every line is code, so the walk stops
        // there and the rest of the range is one run.
        let read_to = last.min(lines.len());
        for line in first..=read_to {
            let holds_code = line
                .checked_sub(1)
                .and_then(|at| lines.get(at))
                .is_none_or(|t| !spacing(t));
            match (holds_code, run) {
                (true, Some((start, _))) => run = Some((start, line)),
                (true, None) => run = Some((line, line)),
                (false, Some(found)) => {
                    code.push(found);
                    run = None;
                }
                (false, None) => {}
            }
        }
        if last > read_to {
            let start = run.map_or(first.max(read_to.saturating_add(1)), |(start, _)| start);
            run = Some((start, last));
        }
        code.extend(run);
        if code.len() == before {
            code.push((first, last));
        }
    }
    code
}

/// Whether `line` is blank or holds only a comment that documents nothing.
fn spacing(line: &str) -> bool {
    let line = line.trim();
    line.is_empty()
        || (line.starts_with("//") && !line.starts_with("///") && !line.starts_with("//!"))
}

/// The parts the index read, file by file, to anchor a decision to.
#[derive(Debug, Clone, Default)]
pub struct Parts<'a> {
    files: BTreeMap<&'a RepoPath, &'a FileItems>,
}

impl<'a> Parts<'a> {
    /// The parts of `files`.
    pub fn new(files: impl IntoIterator<Item = (&'a RepoPath, &'a FileItems)>) -> Self {
        Self {
            files: files.into_iter().collect(),
        }
    }

    /// The narrowest part holding what `asked` names, at `commit`; what is
    /// at a path the index holds no file for is asked of `on_disk`.
    pub fn named(
        &self,
        asked: &Asked,
        commit: Option<&CommitId>,
        on_disk: impl Fn(&RepoPath) -> OnDisk,
    ) -> Result<Anchor, AnchoringError> {
        let (node, part) = match asked {
            Asked::Symbol(symbol) => {
                let item = self
                    .files
                    .values()
                    .flat_map(|file| file.items())
                    .find(|item| item.symbol() == symbol)
                    .ok_or_else(|| AnchoringError::NoSymbol(symbol.clone()))?;
                held(item)
            }
            Asked::Path { path, line } => match (self.files.get(path), line) {
                (Some(file), Some(line)) => self.in_file(path, file, *line, *line),
                (Some(file), None) => (NodeId::Path(path.clone()), Part::Surface(*file.surface())),
                (None, _) => match on_disk(path) {
                    OnDisk::Folder | OnDisk::File => (NodeId::Path(path.clone()), Part::Path),
                    OnDisk::Nothing => return Err(AnchoringError::Nothing(path.clone())),
                },
            },
        };
        Anchor::new(node, part, commit.cloned()).map_err(AnchoringError::Anchor)
    }

    /// The parts `changes` touched, at `commit`: for each line of code it
    /// changed the narrowest part holding it, none inside another, and the
    /// file where a line of code is in no part; the files themselves past
    /// [`DIFF_PARTS`] parts, and the root where nothing changed. A changed
    /// file the index read is asked of `text`, as it is now, for which of
    /// its lines hold code; where it cannot say, every changed line does.
    pub fn diffed(
        &self,
        changes: &[Changed],
        commit: Option<&CommitId>,
        text: impl Fn(&RepoPath) -> Option<String>,
    ) -> Result<About, AnchoringError> {
        let mut parts: BTreeMap<(String, &'static str), (NodeId, Part)> = BTreeMap::new();
        let mut files: BTreeMap<(String, &'static str), (NodeId, Part)> = BTreeMap::new();
        for change in changes {
            let (path, ranges) = match change {
                Changed::Whole(path) | Changed::Gone(path) => (path, &[][..]),
                Changed::Lines(path, ranges) => (path, &ranges[..]),
            };
            let file = match (self.files.get(path), change) {
                (Some(file), Changed::Whole(_) | Changed::Lines(..)) => {
                    (NodeId::Path(path.clone()), Part::Surface(*file.surface()))
                }
                (Some(_), Changed::Gone(_)) | (None, _) => (NodeId::Path(path.clone()), Part::Path),
            };
            match (self.files.get(path), change) {
                (Some(items), Changed::Lines(..)) => {
                    let ranges =
                        text(path).map_or_else(|| ranges.to_vec(), |t| code_lines(&t, ranges));
                    let holding = items.holding(&ranges);
                    for item in holding.items() {
                        keep(&mut parts, held(item));
                    }
                    if holding.outside() {
                        keep(&mut parts, file.clone());
                    }
                }
                (Some(_) | None, _) => keep(&mut parts, file.clone()),
            }
            keep(&mut files, file);
        }
        let chosen = match (parts.len(), files.len()) {
            (0, _) => return Ok(About::Root),
            (many, _) if many <= DIFF_PARTS => parts,
            (_, many) if many <= DIFF_PARTS => files,
            (_, many) => return Err(AnchoringError::TooMany { files: many }),
        };
        let anchors = chosen
            .into_values()
            .map(|(node, part)| Anchor::new(node, part, commit.cloned()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(AnchoringError::Anchor)?;
        NonEmpty::from_vec(anchors)
            .map(About::Diff)
            .ok_or(AnchoringError::TooMany { files: 0 })
    }

    /// The narrowest part of the file at `path` holding lines `first` to
    /// `last`: an item, or the file's surface where no item holds them.
    fn in_file(
        &self,
        path: &RepoPath,
        file: &FileItems,
        first: usize,
        last: usize,
    ) -> (NodeId, Part) {
        match file.narrowest(first, last) {
            Some(item) => held(item),
            None => (NodeId::Path(path.clone()), Part::Surface(*file.surface())),
        }
    }
}

/// An item, by the hashes its kind is held by.
fn held(item: &Item) -> (NodeId, Part) {
    (NodeId::from(item.symbol().clone()), freshness::held(item))
}

/// Keeps `found` once, in the order of its node.
fn keep(into: &mut BTreeMap<(String, &'static str), (NodeId, Part)>, found: (NodeId, Part)) {
    into.entry((found.0.to_string(), found.1.name()))
        .or_insert(found);
}

/// Why a decision could not be anchored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnchoringError {
    /// The path named is not one inside the repository.
    Path {
        /// The path as the decider wrote it.
        given: String,
        /// Why it is not one.
        error: PathError,
    },
    /// The line named is not a number from 1.
    Line,
    /// No part the index holds has the symbol named.
    NoSymbol(Symbol),
    /// Nothing is at the path named.
    Nothing(RepoPath),
    /// The change touches more files than a decision is anchored to.
    TooMany {
        /// How many.
        files: usize,
    },
    /// The part is not one the node has.
    Anchor(AnchorError),
}

impl fmt::Display for AnchoringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Path { given, error } => {
                write!(f, "`{given}` is not a path inside the repository: {error}")
            }
            Self::Line => f.write_str("a line is counted from 1"),
            Self::NoSymbol(symbol) => write!(f, "no part the index holds is `{symbol}`"),
            Self::Nothing(path) => write!(f, "nothing is at `{}`", path.as_str()),
            Self::TooMany { files } => write!(
                f,
                "the uncommitted change touches {files} files, more than {DIFF_PARTS}: name the part the decision is about with --about"
            ),
            Self::Anchor(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for AnchoringError {}

#[cfg(test)]
mod tests {
    use niobe_logos_syntax::read_rust;

    use super::*;

    const SOURCE: &str = "\
pub struct Header {
    size: usize,
}

impl Header {
    pub fn read(&self) -> usize {
        let doubled = self.size * 2;
        doubled + 1
    }
}

pub mod inner {
    pub fn helper() {}
}

pub trait Declared {
    fn declared(&self);
}
";

    fn commit() -> CommitId {
        CommitId::new(&"a".repeat(40)).expect("40 lowercase hex digits")
    }

    fn path(text: &str) -> RepoPath {
        RepoPath::new(text).expect("a path")
    }

    fn items() -> FileItems {
        read_rust(SOURCE, "example", &["header"]).expect("the source reads")
    }

    fn named(parts: &Parts<'_>, written: &str) -> Result<Anchor, AnchoringError> {
        let asked = Asked::parse(written)?;
        parts.named(&asked, Some(&commit()), |at| match at.as_str() {
            "src" | "docs" => OnDisk::Folder,
            "docs/notes.md" => OnDisk::File,
            _ => OnDisk::Nothing,
        })
    }

    fn shown(anchor: &Anchor) -> String {
        format!("{} {}", anchor.node(), anchor.part().name())
    }

    #[test]
    fn a_line_lands_on_the_narrowest_part_holding_it() {
        let items = items();
        let file = path("src/header.rs");
        let parts = Parts::new([(&file, &items)]);
        let cases = [
            (
                "src/header.rs:7",
                "cargo example . header/impl#[Header]read(). item",
            ),
            ("src/header.rs:2", "cargo example . header/Header# item"),
            (
                "src/header.rs:13",
                "cargo example . header/inner/helper(). item",
            ),
            (
                "src/header.rs:17",
                "cargo example . header/Declared#declared(). item",
            ),
            ("src/header.rs:4", "src/header.rs surface"),
            ("src/header.rs", "src/header.rs surface"),
            ("src", "src path"),
            ("src/", "src path"),
            ("docs/notes.md", "docs/notes.md path"),
            (
                "cargo example . header/impl#[Header]read().",
                "cargo example . header/impl#[Header]read(). item",
            ),
            (
                "cargo example . header/inner/",
                "cargo example . header/inner/ surface",
            ),
        ];
        for (written, expected) in cases {
            let anchor = named(&parts, written).expect(written);
            assert_eq!(shown(&anchor), expected, "{written}");
            assert_eq!(anchor.commit(), Some(&commit()));
        }
    }

    #[test]
    fn a_part_named_that_is_not_there_is_refused() {
        let items = items();
        let file = path("src/header.rs");
        let parts = Parts::new([(&file, &items)]);
        assert_eq!(
            named(&parts, "src/missing.rs"),
            Err(AnchoringError::Nothing(path("src/missing.rs")))
        );
        assert!(matches!(
            named(&parts, "cargo example . header/Gone#"),
            Err(AnchoringError::NoSymbol(_))
        ));
        assert_eq!(named(&parts, "src/header.rs:0"), Err(AnchoringError::Line));
        assert!(matches!(
            named(&parts, "../outside"),
            Err(AnchoringError::Path { .. })
        ));
    }

    #[test]
    fn a_change_lands_on_the_narrowest_part_of_each_range_it_touched() {
        let items = items();
        let file = path("src/header.rs");
        let parts = Parts::new([(&file, &items)]);
        let changes = [
            Changed::Lines(file.clone(), vec![(7, 7), (8, 8), (13, 13)]),
            Changed::Whole(path("docs/notes.md")),
            Changed::Gone(path("old.rs")),
        ];
        let About::Diff(anchors) = parts
            .diffed(&changes, Some(&commit()), |_| None)
            .expect("anchored")
        else {
            panic!("not anchored to the change");
        };
        let shown: Vec<String> = anchors.iter().map(shown).collect();
        assert_eq!(
            shown,
            [
                "cargo example . header/impl#[Header]read(). item",
                "cargo example . header/inner/helper(). item",
                "docs/notes.md path",
                "old.rs path",
            ]
        );
    }

    #[test]
    fn no_change_lands_on_the_root() {
        let parts = Parts::default();
        assert_eq!(
            parts.diffed(&[], Some(&commit()), |_| None),
            Ok(About::Root)
        );
    }

    #[test]
    fn a_change_past_the_parts_held_lands_on_its_files_and_past_as_many_files_is_refused() {
        let items = items();
        let file = path("src/header.rs");
        let parts = Parts::new([(&file, &items)]);
        let mut changes = vec![Changed::Lines(file.clone(), vec![(7, 7), (13, 13)])];
        changes.extend((2..DIFF_PARTS).map(|at| Changed::Whole(path(&format!("n/{at}.md")))));
        let About::Diff(anchors) = parts
            .diffed(&changes, Some(&commit()), |_| None)
            .expect("anchored")
        else {
            panic!("not anchored to the change");
        };
        let held: Vec<String> = anchors.iter().map(shown).collect();
        assert_eq!(
            held.len(),
            DIFF_PARTS,
            "as many parts as are held: {held:?}"
        );
        assert!(
            !held.contains(&"src/header.rs surface".to_owned()),
            "the parts, not their files: {held:?}"
        );
        changes.push(Changed::Whole(path("n/1.md")));
        let About::Diff(anchors) = parts
            .diffed(&changes, Some(&commit()), |_| None)
            .expect("anchored")
        else {
            panic!("not anchored to the change");
        };
        let shown: Vec<String> = anchors.iter().map(shown).collect();
        assert_eq!(shown.len(), DIFF_PARTS, "one part a file: {shown:?}");
        assert!(
            shown.contains(&"src/header.rs surface".to_owned()),
            "{shown:?}"
        );
        changes.push(Changed::Whole(path("n/last.md")));
        assert_eq!(
            parts.diffed(&changes, Some(&commit()), |_| None),
            Err(AnchoringError::TooMany {
                files: DIFF_PARTS + 1
            })
        );
    }

    #[test]
    fn a_blank_or_comment_line_a_change_starts_or_ends_on_is_not_what_it_changed() {
        let ranges = code_lines(SOURCE, &[(11, 18), (4, 4), (40, 41)]);
        assert_eq!(ranges, [(12, 14), (16, 18), (4, 4), (40, 41)]);
        let commented = "fn a() {}\n\n// says why\n/// documents\n//! the module\nfn b() {}\n";
        assert_eq!(code_lines(commented, &[(2, 6)]), [(4, 6)]);
        assert_eq!(code_lines(commented, &[(2, 3)]), [(2, 3)]);
    }

    #[test]
    fn a_change_over_two_parts_and_the_blank_lines_between_lands_on_each_part() {
        let items = items();
        let file = path("src/header.rs");
        let parts = Parts::new([(&file, &items)]);
        let changes = [Changed::Lines(file.clone(), vec![(11, 18)])];
        let About::Diff(anchors) = parts
            .diffed(&changes, Some(&commit()), |at| {
                (at == &file).then(|| SOURCE.to_owned())
            })
            .expect("anchored")
        else {
            panic!("not anchored to the change");
        };
        let shown: Vec<String> = anchors.iter().map(shown).collect();
        assert_eq!(
            shown,
            [
                "cargo example . header/Declared# item",
                "cargo example . header/inner/ surface",
            ]
        );
    }

    #[test]
    fn a_change_holding_code_no_part_holds_lands_on_the_file_beside_its_parts() {
        let items = items();
        let file = path("src/header.rs");
        let parts = Parts::new([(&file, &items)]);
        let changes = [Changed::Lines(file.clone(), vec![(3, 7)])];
        let About::Diff(anchors) = parts
            .diffed(&changes, Some(&commit()), |_| Some(SOURCE.to_owned()))
            .expect("anchored")
        else {
            panic!("not anchored to the change");
        };
        let shown: Vec<String> = anchors.iter().map(shown).collect();
        assert_eq!(
            shown,
            [
                "cargo example . header/Header# item",
                "cargo example . header/impl#[Header]read(). item",
                "src/header.rs surface",
            ]
        );
    }
}
