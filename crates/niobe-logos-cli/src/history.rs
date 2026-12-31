// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! What each commit did to each part, read from git: the lines it removed,
//! put on the parts that held them before it, and the lines it added, put
//! on the parts that hold them after it, by the syntax tier over the file's
//! versions on either side; and the parts it renamed or moved.
//!
//! What was read of a commit is kept in the index by the commit's name, so
//! a commit is read once; only the commits made since are read again.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::path::Path;

use niobe_logos_core::{NodeId, NodeKind, RepoPath, Sha256, Symbol};
use niobe_logos_index::{HistoryCommit, HistoryPart, Index, IndexError};
use niobe_logos_repo::{BlobId, Commit, FileChange, Git, GitError, Limits};
use niobe_logos_syntax::{FileItems, Item, LARGEST, Languages, Reading, Surroundings};

use crate::indexing::parallel;

/// The most commits read, newest first: past them a part's history says
/// how many it left out.
pub const MOST: usize = 5_000;

/// The most commits a question reads that the index does not keep yet:
/// reading one takes milliseconds to tens of them, so a repository whose
/// history was never read answers in seconds with its newest commits, and
/// `logos index` reads the rest.
pub const ASKED: usize = 200;

/// How many commits git is asked for at once, and kept at once, so a run
/// stopped on the way keeps what it read.
const BATCH: usize = 100;

/// The version of how a commit is read into parts; a change to it reads
/// every commit again.
const READER: &str = "history/1";

/// The history read of a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History {
    /// What was read of each commit, newest first.
    pub commits: Vec<HistoryCommit>,
    /// How many commits there are in all, merges left out.
    pub total: usize,
    /// How many of `commits` were read now rather than kept from before.
    pub read_now: usize,
    /// Whether `commits` holds every one of the newest [`MOST`], none left
    /// for a later read, so reading again with nothing committed finds
    /// nothing new.
    pub whole: bool,
}

impl History {
    /// The history of a folder that is in no repository.
    #[must_use]
    pub const fn none() -> Self {
        Self {
            commits: Vec::new(),
            total: 0,
            read_now: 0,
            whole: true,
        }
    }
}

/// Why the history could not be read.
#[derive(Debug)]
pub enum HistoryError {
    /// Git failed.
    Git(GitError),
    /// The index failed.
    Index(IndexError),
}

impl fmt::Display for HistoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Git(error) => error.fmt(f),
            Self::Index(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for HistoryError {}

/// The package a file directly under the repository's root at `root` is
/// read as part of: the root's own name.
#[must_use]
pub fn root_package(root: &Path) -> &str {
    root.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("root")
}

/// The newest [`MOST`] commits of the repository at `root`, newest first,
/// each file's versions read in the language of `languages` that claims it,
/// read where the index does not keep them already — no more than
/// `at_most` of those, the newest — and only the newest run of them with
/// none left unread between, so a part's history is never missing a
/// commit in its middle.
pub fn read(
    git: &Git,
    index: &mut Index,
    root: &Path,
    at_most: usize,
    languages: &Languages,
) -> Result<History, HistoryError> {
    let limits = Limits {
        deadline: std::time::Duration::from_secs(300),
        ..Limits::default()
    };
    let (ids, total) = git.commits(root, MOST, limits).map_err(HistoryError::Git)?;
    let manifests = index.manifests_of(root).map_err(HistoryError::Index)?;
    let around = crate::indexing::surroundings(root, &manifests);
    let parsers: Vec<&str> = languages.iter().map(|language| language.parser()).collect();
    let reader = format!("{READER} {} {}", parsers.join(" "), around.key());
    let mut kept = index.history(&reader, &ids).map_err(HistoryError::Index)?;
    let missing: Vec<usize> = kept
        .iter()
        .enumerate()
        .filter_map(|(at, commit)| commit.is_none().then_some(at))
        .collect();
    let slot_of: HashMap<&niobe_logos_core::CommitId, usize> =
        ids.iter().enumerate().map(|(at, id)| (id, at)).collect();
    let missing = missing
        .get(..at_most.min(missing.len()))
        .unwrap_or_default();
    for batch in missing.chunks(BATCH) {
        let asked: Vec<_> = batch
            .iter()
            .filter_map(|&at| ids.get(at).cloned())
            .collect();
        let commits = git
            .read_commits(root, &asked, limits)
            .map_err(HistoryError::Git)?;
        let read = read_batch(git, root, &asked, &commits, limits, languages, &around)?;
        index
            .save_history(&reader, &read)
            .map_err(HistoryError::Index)?;
        for commit in read {
            if let Some(slot) = slot_of.get(&commit.id).and_then(|&at| kept.get_mut(at)) {
                *slot = Some(commit);
            }
        }
    }
    let read_now = missing.len();
    let listed = kept.len();
    let commits: Vec<HistoryCommit> = kept.into_iter().map_while(|commit| commit).collect();
    Ok(History {
        whole: commits.len() == listed,
        commits,
        total,
        read_now,
    })
}

/// What each of `asked` changed, part by part; a commit git gave nothing of
/// is kept as unread, so it is not asked again.
fn read_batch(
    git: &Git,
    root: &Path,
    asked: &[niobe_logos_core::CommitId],
    commits: &[Commit],
    limits: Limits,
    languages: &Languages,
    around: &Surroundings,
) -> Result<Vec<HistoryCommit>, HistoryError> {
    let versions: Vec<&niobe_logos_repo::Version> = commits
        .iter()
        .flat_map(|commit| &commit.files)
        .flat_map(|file| [&file.before, &file.after])
        .flatten()
        .filter(|version| languages.of(&version.path).is_some())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let wanted: Vec<BlobId> = versions
        .iter()
        .map(|version| version.blob.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let bytes = git
        .blobs(root, &wanted, LARGEST, limits)
        .map_err(HistoryError::Git)?;
    let texts: HashMap<BlobId, String> = wanted
        .into_iter()
        .zip(bytes)
        .filter_map(|(id, bytes)| Some((id, String::from_utf8(bytes?).ok()?)))
        .collect();
    // A version is parsed once however many commits it stands on either
    // side of: the file after one commit is the file before the next.
    let parsed: Parsed = versions
        .iter()
        .zip(parallel(&versions, |version| {
            parse(version, &texts, languages, around)
        }))
        .filter_map(|(version, items)| Some(((*version).clone(), items?)))
        .collect();
    drop(texts);
    let mut read: Vec<HistoryCommit> = parallel(commits, |commit| parts_of(commit, &parsed));
    for id in asked {
        if !read.iter().any(|commit| commit.id == *id) {
            read.push(HistoryCommit {
                id: id.clone(),
                author: String::new(),
                at: 0,
                subject: String::new(),
                parts: Vec::new(),
                moves: Vec::new(),
                unread: Some("git gave nothing of it".to_owned()),
            });
        }
    }
    Ok(read)
}

/// A file as the syntax tier read one of its versions.
struct Side<'a> {
    path: &'a RepoPath,
    items: Option<&'a FileItems>,
}

impl Side<'_> {
    /// The node holding line `line`: the narrowest part, or the file.
    fn node(&self, innermost: &[Option<u32>], line: usize) -> NodeId {
        let item = innermost
            .get(line)
            .copied()
            .flatten()
            .and_then(|at| self.items?.items().get(usize::try_from(at).ok()?));
        match item {
            Some(item) => NodeId::from(item.symbol().clone()),
            None => NodeId::Path(self.path.clone()),
        }
    }
}

/// For each line of a file, counted from 1, the narrowest part holding it.
fn innermost(items: Option<&FileItems>) -> Vec<Option<u32>> {
    let Some(items) = items else {
        return Vec::new();
    };
    let last = items
        .items()
        .iter()
        .map(|item| item.span().last_line())
        .max()
        .unwrap_or(0);
    let mut lines = vec![None; last.saturating_add(1)];
    let mut by_size: Vec<(usize, &Item)> = items.items().iter().enumerate().collect();
    by_size.sort_by_key(|(_, item)| {
        let span = item.span();
        std::cmp::Reverse((span.last_line() - span.first_line(), span.bytes().len()))
    });
    for (at, item) in by_size {
        let Ok(at) = u32::try_from(at) else {
            continue;
        };
        let span = item.span();
        for slot in lines
            .iter_mut()
            .take(span.last_line().saturating_add(1))
            .skip(span.first_line())
        {
            *slot = Some(at);
        }
    }
    lines
}

/// Each version of a file a language claims that a batch of commits stands
/// on, as the syntax tier read it.
type Parsed = HashMap<niobe_logos_repo::Version, FileItems>;

/// The parts of `version`'s text, in the language that claims it, where
/// one does and it was read.
fn parse(
    version: &niobe_logos_repo::Version,
    texts: &HashMap<BlobId, String>,
    languages: &Languages,
    around: &Surroundings,
) -> Option<FileItems> {
    let text = texts.get(&version.blob)?;
    let language = languages.of(&version.path)?;
    let place = language.place(&version.path, around);
    language.read(text, &place, Reading::Parts).ok()
}

/// `version` as the syntax tier read it, where a language claims it and it
/// was read.
fn side<'a>(
    version: Option<&'a niobe_logos_repo::Version>,
    parsed: &'a Parsed,
) -> Option<Side<'a>> {
    let version = version?;
    Some(Side {
        path: &version.path,
        items: parsed.get(version),
    })
}

/// Lines added and removed, and the file a part was in.
#[derive(Default)]
struct Tally {
    file: String,
    added: u64,
    removed: u64,
}

/// What `commit` did to each part, and the parts it renamed or moved.
fn parts_of(commit: &Commit, parsed: &Parsed) -> HistoryCommit {
    let mut tallies: BTreeMap<String, Tally> = BTreeMap::new();
    let mut moves: Vec<(String, String)> = Vec::new();
    let mut gone: Vec<(Movable, &RepoPath)> = Vec::new();
    let mut came: Vec<(Movable, &RepoPath)> = Vec::new();
    let sides: Vec<(Option<Side<'_>>, Option<Side<'_>>, &FileChange)> = commit
        .files
        .iter()
        .map(|file| {
            (
                side(file.before.as_ref(), parsed),
                side(file.after.as_ref(), parsed),
                file,
            )
        })
        .collect();
    for (before, after, file) in &sides {
        tally_lines(before.as_ref(), after.as_ref(), file, &mut tallies);
        if let (Some(before), Some(after)) = (before, after)
            && before.path != after.path
        {
            moves.push((
                before.path.as_str().to_owned(),
                after.path.as_str().to_owned(),
            ));
        }
    }
    let before_symbols: HashSet<&Symbol> = sides
        .iter()
        .filter_map(|(before, _, _)| before.as_ref()?.items)
        .flat_map(|items| items.items().iter().map(Item::symbol))
        .collect();
    let after_symbols: HashSet<&Symbol> = sides
        .iter()
        .filter_map(|(_, after, _)| after.as_ref()?.items)
        .flat_map(|items| items.items().iter().map(Item::symbol))
        .collect();
    for (before, after, _) in &sides {
        if let Some(side) = before
            && let Some(items) = side.items
        {
            gone.extend(
                items
                    .items()
                    .iter()
                    .filter(|item| !after_symbols.contains(item.symbol()))
                    .map(|item| (Movable::of(item, items), side.path)),
            );
        }
        if let Some(side) = after
            && let Some(items) = side.items
        {
            came.extend(
                items
                    .items()
                    .iter()
                    .filter(|item| !before_symbols.contains(item.symbol()))
                    .map(|item| (Movable::of(item, items), side.path)),
            );
        }
    }
    let renamed: HashMap<&str, &str> = moves
        .iter()
        .map(|(old, new)| (old.as_str(), new.as_str()))
        .collect();
    moves.extend(moved(&gone, &came, &renamed));
    HistoryCommit {
        id: commit.id.clone(),
        author: commit.author.clone(),
        at: commit.at,
        subject: commit.subject.clone(),
        parts: tallies
            .into_iter()
            .map(|(node, tally)| HistoryPart {
                node,
                file: tally.file,
                added: tally.added,
                removed: tally.removed,
            })
            .collect(),
        moves,
        unread: None,
    }
}

/// Puts the lines `file` removed on the parts of `before` that held them,
/// and those it added on the parts of `after`; a file it changed no line of
/// — renamed, binary, its mode changed — is touched with none.
fn tally_lines(
    before: Option<&Side<'_>>,
    after: Option<&Side<'_>>,
    file: &FileChange,
    tallies: &mut BTreeMap<String, Tally>,
) {
    let mut touch = |side: &Side<'_>, node: NodeId, added: u64, removed: u64| {
        let tally = tallies.entry(node.to_string()).or_default();
        if tally.file.is_empty() {
            side.path.as_str().clone_into(&mut tally.file);
        }
        tally.added = tally.added.saturating_add(added);
        tally.removed = tally.removed.saturating_add(removed);
    };
    if file.hunks.is_empty() {
        if let Some(side) = after.or(before) {
            touch(side, NodeId::Path(side.path.clone()), 0, 0);
        }
        return;
    }
    if let Some(side) = before {
        let lines = innermost(side.items);
        for hunk in &file.hunks {
            for line in hunk.old_first..hunk.old_first.saturating_add(hunk.old_count) {
                touch(side, side.node(&lines, line), 0, 1);
            }
        }
    }
    if let Some(side) = after {
        let lines = innermost(side.items);
        for hunk in &file.hunks {
            for line in hunk.new_first..hunk.new_first.saturating_add(hunk.new_count) {
                touch(side, side.node(&lines, line), 1, 0);
            }
        }
    }
}

/// A part as a move is found by: its symbol, its kind, its hashes, and its
/// descriptors below the module its file is.
#[derive(Clone)]
struct Movable {
    symbol: String,
    hashes: (Sha256, Option<Sha256>, NodeKind),
    local: String,
}

impl Movable {
    fn of(item: &Item, file: &FileItems) -> Self {
        let module_depth = file.module().len();
        let local = item
            .symbol()
            .descriptors()
            .iter()
            .skip(module_depth)
            .map(ToString::to_string)
            .collect::<String>();
        Self {
            symbol: item.symbol().to_string(),
            hashes: (
                *item.signature_hash(),
                item.body_hash().copied(),
                item.kind(),
            ),
            local,
        }
    }
}

/// The parts a commit moved: each part gone from where it was matched to
/// one that came where it was not — by its signature and body, where one
/// part alone on each side has them, else by its place in a file the commit
/// renamed, where one alone on each side is there.
fn moved(
    gone: &[(Movable, &RepoPath)],
    came: &[(Movable, &RepoPath)],
    renamed: &HashMap<&str, &str>,
) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    let mut taken_gone: HashSet<usize> = HashSet::new();
    let mut taken_came: HashSet<usize> = HashSet::new();
    let by_hash = |list: &[(Movable, &RepoPath)]| {
        let mut counted: HashMap<(Sha256, Option<Sha256>, NodeKind), Vec<usize>> = HashMap::new();
        for (at, (part, _)) in list.iter().enumerate() {
            counted.entry(part.hashes).or_default().push(at);
        }
        counted
    };
    let gone_hashes = by_hash(gone);
    let came_hashes = by_hash(came);
    for (hashes, gone_at) in &gone_hashes {
        if let ([one], Some([other])) = (
            gone_at.as_slice(),
            came_hashes.get(hashes).map(Vec::as_slice),
        ) && let (Some((from, _)), Some((to, _))) = (gone.get(*one), came.get(*other))
        {
            found.push((from.symbol.clone(), to.symbol.clone()));
            taken_gone.insert(*one);
            taken_came.insert(*other);
        }
    }
    let mut by_place: HashMap<(&str, &str), Vec<usize>> = HashMap::new();
    for (at, (part, path)) in came.iter().enumerate() {
        if !taken_came.contains(&at) {
            by_place
                .entry((path.as_str(), part.local.as_str()))
                .or_default()
                .push(at);
        }
    }
    let mut gone_by_place: HashMap<(&str, &str), Vec<usize>> = HashMap::new();
    for (at, (part, path)) in gone.iter().enumerate() {
        if taken_gone.contains(&at) {
            continue;
        }
        if let Some(new_path) = renamed.get(path.as_str()) {
            gone_by_place
                .entry((new_path, part.local.as_str()))
                .or_default()
                .push(at);
        }
    }
    for (key, gone_at) in &gone_by_place {
        if let ([one], Some([other])) = (gone_at.as_slice(), by_place.get(key).map(Vec::as_slice))
            && let (Some((from, _)), Some((to, _))) = (gone.get(*one), came.get(*other))
        {
            found.push((from.symbol.clone(), to.symbol.clone()));
        }
    }
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use niobe_logos_core::CommitId;
    use niobe_logos_repo::{Hunk, Version};

    const PACKAGE: &str = "units";

    fn blob(n: u8) -> BlobId {
        BlobId::new(&format!("{n:040x}")).unwrap_or_else(|| unreachable!("a blob's name"))
    }

    fn path(written: &str) -> RepoPath {
        RepoPath::new(written).unwrap_or_else(|_| unreachable!("a plain path"))
    }

    fn version(written: &str, n: u8) -> Version {
        Version {
            path: path(written),
            blob: blob(n),
        }
    }

    /// `commit` read with `texts` as the files' versions, by blob.
    fn read(files: Vec<FileChange>, texts: &[(u8, &str)]) -> HistoryCommit {
        let commit = Commit {
            id: CommitId::new(&"a".repeat(40)).unwrap_or_else(|_| unreachable!("a name")),
            author: "A".to_owned(),
            at: 0,
            subject: "refactor: move".to_owned(),
            files,
            unnamed: 0,
        };
        let parsed: Parsed = commit
            .files
            .iter()
            .flat_map(|file| [&file.before, &file.after])
            .flatten()
            .filter_map(|version| {
                let text = texts
                    .iter()
                    .find(|(n, _)| blob(*n) == version.blob)
                    .map(|(_, text)| (*text).to_owned())?;
                let texts = HashMap::from([(version.blob.clone(), text)]);
                let languages = Languages::built_in();
                Some((
                    version.clone(),
                    parse(version, &texts, &languages, &Surroundings::new(PACKAGE))?,
                ))
            })
            .collect();
        parts_of(&commit, &parsed)
    }

    fn hunk(old_first: usize, old_count: usize, new_first: usize, new_count: usize) -> Hunk {
        Hunk {
            old_first,
            old_count,
            new_first,
            new_count,
        }
    }

    #[test]
    fn a_line_goes_to_the_narrowest_part_holding_it() {
        let text = "pub mod outer {\n    pub fn inner() {\n        let _ = 1;\n    }\n}\n";
        let parsed = parse(
            &version("src/lib.rs", 1),
            &HashMap::from([(blob(1), text.to_owned())]),
            &Languages::built_in(),
            &Surroundings::new(PACKAGE),
        );
        let lines = innermost(parsed.as_ref());
        let side = Side {
            path: &path("src/lib.rs"),
            items: parsed.as_ref(),
        };
        assert_eq!(
            side.node(&lines, 3).to_string(),
            "cargo units . outer/inner()."
        );
        assert_eq!(side.node(&lines, 1).to_string(), "cargo units . outer/");
        assert_eq!(side.node(&lines, 9).to_string(), "src/lib.rs");
    }

    #[test]
    fn a_function_moved_whole_to_another_file_is_followed() {
        let moved = "pub fn hours(seconds: u64) -> u64 {\n    seconds / 3600\n}\n";
        let read = read(
            vec![
                FileChange {
                    before: Some(version("src/time.rs", 1)),
                    after: Some(version("src/time.rs", 2)),
                    hunks: vec![hunk(1, 3, 0, 0)],
                    binary: false,
                },
                FileChange {
                    before: Some(version("src/lib.rs", 3)),
                    after: Some(version("src/lib.rs", 4)),
                    hunks: vec![hunk(0, 0, 2, 3)],
                    binary: false,
                },
            ],
            &[
                (1, moved),
                (2, ""),
                (3, "pub mod time;\n"),
                (4, &format!("pub mod time;\n{moved}")),
            ],
        );
        assert_eq!(
            read.moves,
            [(
                "cargo units . time/hours().".to_owned(),
                "cargo units . hours().".to_owned()
            )]
        );
    }

    /// The moves read of a commit that deletes `src/x.rs` holding `gone`
    /// and adds `src/y.rs` holding `came`.
    fn across(gone: &str, came: &str) -> Vec<(String, String)> {
        read(
            vec![
                FileChange {
                    before: Some(version("src/x.rs", 1)),
                    after: None,
                    hunks: vec![hunk(1, gone.lines().count(), 0, 0)],
                    binary: false,
                },
                FileChange {
                    before: None,
                    after: Some(version("src/y.rs", 2)),
                    hunks: vec![hunk(0, 0, 1, came.lines().count())],
                    binary: false,
                },
            ],
            &[(1, gone), (2, came)],
        )
        .moves
    }

    #[test]
    fn two_parts_alike_moved_at_once_are_not_guessed_between() {
        let one = "pub fn a() {\n    work();\n}\n";
        assert_eq!(
            across(one, one),
            [(
                "cargo units . x/a().".to_owned(),
                "cargo units . y/a().".to_owned()
            )],
            "one part alike is followed"
        );
        let two = format!("{one}{}", one.replace("a()", "b()"));
        let moved = across(&two, &two);
        assert!(moved.is_empty(), "{moved:?}");
    }
}
