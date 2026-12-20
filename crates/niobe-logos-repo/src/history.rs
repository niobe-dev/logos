// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A repository's history as git tells it: the commits on the way to the
//! one checked out, merges left out, and for each the lines it changed in
//! each file, with the versions of the file before and after.
//!
//! Git is run with nothing the repository configures that runs a program —
//! no external diff, no text converter, no signature check, no pager, no
//! file monitor — and with what changes the output it is read by set on
//! the command line, so a repository's configuration can neither run code
//! nor make a change read as another.

use std::fmt;
use std::path::Path;

use niobe_logos_core::RepoPath;
use niobe_logos_core::ids::CommitId;

use crate::git::{Git, GitError, success};
use crate::program::Limits;

/// Set before the command, over what the repository configures: the root
/// commit's change shown, renames found the same way everywhere, and
/// messages read as UTF-8.
const SETTINGS: [&str; 8] = [
    "-c",
    "log.showRoot=true",
    "-c",
    "diff.renameLimit=1000",
    "-c",
    "diff.algorithm=myers",
    "-c",
    "i18n.logOutputEncoding=UTF-8",
];

/// What each commit is read with: its header, git's list of the files it
/// changed and its change to each, without context lines.
const PATCHES: [&str; 18] = [
    "log",
    "--no-walk=unsorted",
    "--no-merges",
    "--no-show-signature",
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--no-abbrev",
    "--full-index",
    "--submodule=short",
    "--no-relative",
    "--find-renames",
    "--unified=0",
    "--raw",
    "--patch",
    "--encoding=UTF-8",
    "--format=%x00%H%x00%an%x00%at%x00%s",
    "--end-of-options",
];

/// The mode of a regular file and of an executable one; anything else — a
/// link, a submodule — has no version the syntax reads.
const FILE_MODES: [&str; 2] = ["100644", "100755"];

/// A version of a file, by git's name for its bytes: 40 or 64 lowercase hex
/// digits.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlobId(String);

impl BlobId {
    /// Reads `id`, or `None` where it is not a full object name, or names
    /// no object, as git's name of all zeros does.
    #[must_use]
    pub fn new(id: &str) -> Option<Self> {
        let hex = matches!(id.len(), 40 | 64)
            && id
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        (hex && id.bytes().any(|byte| byte != b'0')).then(|| Self(id.to_owned()))
    }

    /// The name as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for BlobId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A file as it was on one side of a commit.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Version {
    /// Where it was.
    pub path: RepoPath,
    /// Its bytes, by name.
    pub blob: BlobId,
}

/// A run of lines a commit changed: the lines it removed, counted in the
/// file before, and those it added, counted in the file after. A count of
/// 0 is no line, at the line it would have followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hunk {
    /// The first line removed, counted from 1.
    pub old_first: usize,
    /// How many were removed.
    pub old_count: usize,
    /// The first line added, counted from 1.
    pub new_first: usize,
    /// How many were added.
    pub new_count: usize,
}

/// What a commit did to one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    /// The file before, where it was a regular file.
    pub before: Option<Version>,
    /// The file after, where it is a regular file.
    pub after: Option<Version>,
    /// The lines it changed; none for a file renamed and not changed, or
    /// one git shows no lines of.
    pub hunks: Vec<Hunk>,
    /// Whether git took the file for binary and showed no lines of it.
    pub binary: bool,
}

/// A commit and what it changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    /// Its full name.
    pub id: CommitId,
    /// Its author's name, as written; it holds what the commit holds, so a
    /// caller that shows it escapes it first.
    pub author: String,
    /// When it was authored, in seconds since 1970.
    pub at: i64,
    /// Its subject line, as written.
    pub subject: String,
    /// What it did to each file, in the order git lists them.
    pub files: Vec<FileChange>,
    /// Files whose name is no [`RepoPath`], left out.
    pub unnamed: usize,
}

impl Git {
    /// The commits on the way to the one checked out in the repository at
    /// `root`, merges left out, newest first, at most `most` of them, and
    /// how many there are in all. None where nothing is committed yet.
    pub fn commits(
        &self,
        root: &Path,
        most: usize,
        limits: Limits,
    ) -> Result<(Vec<CommitId>, usize), GitError> {
        if self.head(root, limits)?.is_none() {
            return Ok((Vec::new(), 0));
        }
        let most = format!("--max-count={most}");
        let listed = self.listed(root, &["rev-list", "--no-merges", &most, "HEAD"], limits)?;
        let counted = success(self.run(
            root,
            &["rev-list", "--no-merges", "--count", "HEAD"],
            limits,
        )?)?;
        let total = std::str::from_utf8(&counted)
            .ok()
            .and_then(|text| text.trim_end().parse::<usize>().ok())
            .unwrap_or(listed.len());
        let total = total.max(listed.len());
        Ok((listed, total))
    }

    /// The commits on the way to the one checked out that `since` is not on
    /// the way to, merges left out, newest first: what came after it.
    pub fn after(
        &self,
        root: &Path,
        since: &CommitId,
        limits: Limits,
    ) -> Result<Vec<CommitId>, GitError> {
        let range = format!("{since}..HEAD");
        self.listed(
            root,
            &["rev-list", "--no-merges", "--end-of-options", &range],
            limits,
        )
    }

    /// Each of `ids` with what it changed, in the order given; a merge
    /// among them is left out.
    pub fn read_commits(
        &self,
        root: &Path,
        ids: &[CommitId],
        limits: Limits,
    ) -> Result<Vec<Commit>, GitError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut args: Vec<&str> = SETTINGS.iter().chain(&PATCHES).copied().collect();
        args.extend(ids.iter().map(CommitId::as_str));
        let output = success(self.run(root, &args, limits)?)?;
        Ok(read_log(&output))
    }

    /// The bytes of each of `ids` no larger than `each`, in the order given;
    /// `None` for one larger, missing, or not a file's bytes.
    pub fn blobs(
        &self,
        root: &Path,
        ids: &[BlobId],
        each: usize,
        limits: Limits,
    ) -> Result<Vec<Option<Vec<u8>>>, GitError> {
        let sizes = self.sizes(root, ids, limits)?;
        let mut found: Vec<Option<Vec<u8>>> = vec![None; ids.len()];
        let wanted: Vec<usize> = (0..ids.len())
            .filter(|&at| {
                sizes
                    .get(at)
                    .copied()
                    .flatten()
                    .is_some_and(|size| size <= each)
            })
            .collect();
        let mut batch: Vec<usize> = Vec::new();
        let mut batch_size = 0_usize;
        let room = limits.output / 2;
        for at in wanted {
            let size = sizes.get(at).copied().flatten().unwrap_or(0);
            if !batch.is_empty() && batch_size.saturating_add(size) > room {
                self.fill(root, ids, &batch, &mut found, limits)?;
                batch.clear();
                batch_size = 0;
            }
            batch.push(at);
            batch_size = batch_size.saturating_add(size).saturating_add(100);
        }
        if !batch.is_empty() {
            self.fill(root, ids, &batch, &mut found, limits)?;
        }
        Ok(found)
    }

    /// The size of each of `ids` that names a file's bytes.
    fn sizes(
        &self,
        root: &Path,
        ids: &[BlobId],
        limits: Limits,
    ) -> Result<Vec<Option<usize>>, GitError> {
        let input = names(ids.iter().collect::<Vec<_>>().as_slice());
        let output = success(self.run_fed(root, &["cat-file", "--batch-check"], input, limits)?)?;
        let mut lines = output.split(|byte| *byte == b'\n');
        Ok(ids
            .iter()
            .map(|id| {
                let line = std::str::from_utf8(lines.next()?).ok()?;
                let mut fields = line.split(' ');
                let (name, kind, size) = (fields.next()?, fields.next()?, fields.next()?);
                (name == id.as_str() && kind == "blob")
                    .then(|| size.parse::<usize>().ok())
                    .flatten()
            })
            .collect())
    }

    /// Reads the bytes of `ids` at `batch` into `found`.
    fn fill(
        &self,
        root: &Path,
        ids: &[BlobId],
        batch: &[usize],
        found: &mut [Option<Vec<u8>>],
        limits: Limits,
    ) -> Result<(), GitError> {
        let asked: Vec<&BlobId> = batch.iter().filter_map(|&at| ids.get(at)).collect();
        let output =
            success(self.run_fed(root, &["cat-file", "--batch"], names(&asked), limits)?)?;
        let mut rest: &[u8] = &output;
        for &at in batch {
            let Some(end) = rest.iter().position(|byte| *byte == b'\n') else {
                break;
            };
            let header = std::str::from_utf8(&rest[..end]).unwrap_or_default();
            rest = &rest[end + 1..];
            let mut fields = header.split(' ');
            let (name, kind, size) = (fields.next(), fields.next(), fields.next());
            let Some(size) = size.and_then(|size| size.parse::<usize>().ok()) else {
                continue;
            };
            let Some(bytes) = rest.get(..size) else {
                break;
            };
            let named = ids.get(at).map(BlobId::as_str);
            if name == named
                && kind == Some("blob")
                && let Some(slot) = found.get_mut(at)
            {
                *slot = Some(bytes.to_vec());
            }
            rest = rest.get(size + 1..).unwrap_or_default();
        }
        Ok(())
    }

    /// The commit names a `rev-list` with `args` writes.
    fn listed(
        &self,
        root: &Path,
        args: &[&str],
        limits: Limits,
    ) -> Result<Vec<CommitId>, GitError> {
        let ran = self.run(root, args, limits)?;
        let command = ran.command.clone();
        let output = success(ran)?;
        output
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(|line| {
                std::str::from_utf8(line)
                    .ok()
                    .and_then(|name| CommitId::new(name).ok())
                    .ok_or_else(|| GitError::Malformed {
                        command: command.clone(),
                        what: "a commit's full name",
                    })
            })
            .collect()
    }
}

/// The names of `ids`, one to a line, as `cat-file --batch` reads them.
fn names(ids: &[&BlobId]) -> Vec<u8> {
    let mut input = Vec::new();
    for id in ids {
        input.extend_from_slice(id.as_str().as_bytes());
        input.push(b'\n');
    }
    input
}

/// What [`PATCHES`] wrote, commit by commit.
fn read_log(output: &[u8]) -> Vec<Commit> {
    let mut commits: Vec<Commit> = Vec::new();
    let mut reading = Reading::default();
    for line in output.split(|byte| *byte == b'\n') {
        if let Some(header) = line.strip_prefix(b"\0") {
            reading.finish(&mut commits);
            reading = Reading::start(header);
            continue;
        }
        reading.line(line);
    }
    reading.finish(&mut commits);
    commits
}

/// One commit being read.
#[derive(Default)]
struct Reading {
    commit: Option<Commit>,
    /// Each file in git's list, with its bytes' names before and after.
    listed: Vec<(Option<BlobId>, Option<BlobId>, Option<FileChange>)>,
    /// The file the change being read is to, by its place in `listed`.
    current: Option<usize>,
    /// Whether the changes have begun, after which no line is git's list.
    patching: bool,
}

impl Reading {
    fn start(header: &[u8]) -> Self {
        let text = String::from_utf8_lossy(header);
        let mut fields = text.splitn(4, '\0');
        let commit = (|| {
            let id = CommitId::new(fields.next()?).ok()?;
            let author = fields.next()?.to_owned();
            let at = fields.next()?.parse::<i64>().ok()?;
            let subject = fields.next().unwrap_or_default().to_owned();
            Some(Commit {
                id,
                author,
                at,
                subject,
                files: Vec::new(),
                unnamed: 0,
            })
        })();
        Self {
            commit,
            ..Self::default()
        }
    }

    fn line(&mut self, line: &[u8]) {
        let Some(commit) = self.commit.as_mut() else {
            return;
        };
        if !self.patching
            && let Some(raw) = line.strip_prefix(b":")
        {
            match listed(raw) {
                Some(entry) => self.listed.push(entry),
                None => commit.unnamed = commit.unnamed.saturating_add(1),
            }
            return;
        }
        if line.starts_with(b"diff --git ") {
            self.patching = true;
            self.current = None;
        } else if let Some(index) = line.strip_prefix(b"index ") {
            self.current = self.matching(index);
        } else if line.starts_with(b"Binary files ") {
            if let Some(file) = self.file() {
                file.binary = true;
            }
        } else if let Some(header) = line.strip_prefix(b"@@ ")
            && let Some(hunk) = hunk(header)
            && let Some(file) = self.file()
        {
            file.hunks.push(hunk);
        }
    }

    /// The file in git's list whose bytes before and after `index` names,
    /// the first not yet matched.
    fn matching(&self, index: &[u8]) -> Option<usize> {
        let text = std::str::from_utf8(index).ok()?;
        let pair = text.split(' ').next()?;
        let (old, new) = pair.split_once("..")?;
        let (old, new) = (BlobId::new(old), BlobId::new(new));
        self.listed.iter().position(|(before, after, file)| {
            *before == old
                && *after == new
                && file
                    .as_ref()
                    .is_some_and(|f| f.hunks.is_empty() && !f.binary)
        })
    }

    fn file(&mut self) -> Option<&mut FileChange> {
        let at = self.current?;
        self.listed.get_mut(at)?.2.as_mut()
    }

    fn finish(&mut self, commits: &mut Vec<Commit>) {
        if let Some(mut commit) = self.commit.take() {
            commit.files = self
                .listed
                .drain(..)
                .filter_map(|(_, _, file)| file)
                .collect();
            commits.push(commit);
        }
    }
}

/// One line of git's list of the files a commit changed, after its colon:
/// `<mode> <mode> <blob> <blob> <status>`, a tab, the path, and a second
/// path after another tab for a rename or a copy. `None` where a path is
/// no [`RepoPath`].
fn listed(raw: &[u8]) -> Option<(Option<BlobId>, Option<BlobId>, Option<FileChange>)> {
    let mut parts = raw.split(|byte| *byte == b'\t');
    let head = std::str::from_utf8(parts.next()?).ok()?;
    let mut fields = head.split(' ');
    let (old_mode, new_mode) = (fields.next()?, fields.next()?);
    let (old_blob, new_blob) = (BlobId::new(fields.next()?), BlobId::new(fields.next()?));
    let status = fields.next()?;
    let first = path(parts.next()?)?;
    let second = match status.as_bytes().first() {
        Some(b'R' | b'C') => Some(path(parts.next()?)?),
        _ => None,
    };
    let (old_path, new_path) = match second {
        Some(second) => (first, second),
        None => (first.clone(), first),
    };
    let version = |mode: &str, blob: &Option<BlobId>, path: RepoPath| {
        let blob = blob.clone()?;
        FILE_MODES.contains(&mode).then_some(Version { path, blob })
    };
    let before = version(old_mode, &old_blob, old_path);
    let after = version(new_mode, &new_blob, new_path);
    let file = (before.is_some() || after.is_some()).then_some(FileChange {
        before,
        after,
        hunks: Vec::new(),
        binary: false,
    });
    Some((old_blob, new_blob, file))
}

/// A path as git writes it in its list: as it is, or in double quotes with
/// C's escapes where it holds a byte git quotes.
fn path(written: &[u8]) -> Option<RepoPath> {
    let bytes = match written
        .strip_prefix(b"\"")
        .and_then(|inner| inner.strip_suffix(b"\""))
    {
        Some(quoted) => unquote(quoted)?,
        None => written.to_vec(),
    };
    RepoPath::new(std::str::from_utf8(&bytes).ok()?).ok()
}

/// The bytes a quoted path's escapes stand for.
fn unquote(quoted: &[u8]) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(quoted.len());
    let mut rest = quoted;
    while let Some((&first, after)) = rest.split_first() {
        rest = after;
        if first != b'\\' {
            bytes.push(first);
            continue;
        }
        let (&escape, after) = rest.split_first()?;
        rest = after;
        let byte = match escape {
            b'a' => 0x07,
            b'b' => 0x08,
            b't' => b'\t',
            b'n' => b'\n',
            b'v' => 0x0b,
            b'f' => 0x0c,
            b'r' => b'\r',
            b'0'..=b'7' => {
                let digits = [escape, *rest.first()?, *rest.get(1)?];
                rest = rest.get(2..)?;
                let text = std::str::from_utf8(&digits).ok()?;
                u8::from_str_radix(text, 8).ok()?
            }
            other => other,
        };
        bytes.push(byte);
    }
    Some(bytes)
}

/// A hunk's header after its opening `@@ `: `-a[,b] +c[,d] @@`.
fn hunk(header: &[u8]) -> Option<Hunk> {
    let text = std::str::from_utf8(header).ok()?;
    let mut fields = text.split(' ');
    let (old_first, old_count) = side(fields.next()?.strip_prefix('-')?)?;
    let (new_first, new_count) = side(fields.next()?.strip_prefix('+')?)?;
    Some(Hunk {
        old_first,
        old_count,
        new_first,
        new_count,
    })
}

/// `first[,count]`, a count of 1 where none is written.
fn side(written: &str) -> Option<(usize, usize)> {
    match written.split_once(',') {
        Some((first, count)) => Some((first.parse().ok()?, count.parse().ok()?)),
        None => Some((written.parse().ok()?, 1)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quoted_path_is_read_back_to_its_bytes() {
        assert_eq!(
            path(br#""dir/a\"quote\\.rs""#).map(|p| p.as_str().to_owned()),
            Some("dir/a\"quote\\.rs".to_owned())
        );
        assert_eq!(
            path(br#""dir/tab\there.rs""#),
            None,
            "a control character is in no path Logos holds"
        );
        assert_eq!(
            path(br#""caf\303\251.rs""#).map(|p| p.as_str().to_owned()),
            Some("café.rs".to_owned())
        );
        assert_eq!(
            path(b"plain.rs").map(|p| p.as_str().to_owned()),
            Some("plain.rs".to_owned())
        );
        assert_eq!(path(br#""cut\30""#), None);
    }

    #[test]
    fn a_hunks_header_reads_with_and_without_its_counts() {
        assert_eq!(
            hunk(b"-3,0 +4,2 @@ fn x"),
            Some(Hunk {
                old_first: 3,
                old_count: 0,
                new_first: 4,
                new_count: 2
            })
        );
        assert_eq!(
            hunk(b"-7 +7 @@"),
            Some(Hunk {
                old_first: 7,
                old_count: 1,
                new_first: 7,
                new_count: 1
            })
        );
        assert_eq!(hunk(b"+1 -1 @@"), None);
    }

    #[test]
    fn a_blob_name_of_zeros_names_nothing() {
        assert_eq!(BlobId::new(&"0".repeat(40)), None);
        assert!(BlobId::new(&"a".repeat(64)).is_some());
        assert_eq!(BlobId::new("abc"), None);
        assert_eq!(BlobId::new(&"A".repeat(40)), None);
    }
}
