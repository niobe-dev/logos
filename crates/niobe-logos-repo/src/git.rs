// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The files of a repository, as git lists them.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use niobe_logos_core::RepoPath;
use niobe_logos_core::ids::CommitId;
use niobe_logos_core::path::PathError;
use niobe_logos_core::printable::{Shape, defuse_bytes};

use crate::program::{Limits, Program, Ran, RunError};

/// The most of a name git listed shown where it cannot be carried.
const SHOWN: usize = 400;

/// What every git command is run with: `core.fsmonitor` off because it
/// names a program git runs, and a clone's own `.git/config` can set it;
/// optional locks off so that a command that would refresh `.git/index` on
/// the way, as `status` does, writes nothing in the repository.
const COMMON: [&str; 3] = ["--no-optional-locks", "-c", "core.fsmonitor=false"];

/// The files tracked, and untracked but not ignored.
const LIST: [&str; 5] = [
    "ls-files",
    "-z",
    "--cached",
    "--others",
    "--exclude-standard",
];

/// The top of the work tree a directory is in.
const TOPLEVEL: [&str; 2] = ["rev-parse", "--show-toplevel"];

/// Where the repository's hooks are: in its git directory, or where
/// `core.hooksPath` points.
const HOOKS: [&str; 3] = ["rev-parse", "--git-path", "hooks"];

/// The commit checked out, or nothing where there is none yet.
const HEAD: [&str; 4] = ["rev-parse", "--verify", "--quiet", "HEAD^{commit}"];

/// Each file whose content differs from the commit checked out: edited,
/// staged, or untracked and not ignored.
const STATUS: [&str; 5] = [
    "status",
    "--porcelain=v1",
    "-z",
    "--untracked-files=all",
    "--no-renames",
];

/// The lines of one file that differ from the commit checked out, with no
/// external diff, converter or driver the repository's configuration names
/// run, and the path read as written rather than as a pattern.
const DIFF: [&str; 7] = [
    "--literal-pathspecs",
    "diff",
    "-U0",
    "--no-ext-diff",
    "--no-textconv",
    "--no-color",
    "HEAD",
];

/// The files each commit on the way to the one checked out added, oldest
/// commit first, each commit opened by a header holding its name and its
/// author's email behind a byte no path git lists can hold: no signature
/// checked, which runs the program the configuration names, no rename
/// paired, and the path read as written.
const ADDED: [&str; 10] = [
    "--literal-pathspecs",
    "log",
    "--no-show-signature",
    "--no-renames",
    "--reverse",
    "--diff-filter=A",
    "--name-only",
    "-z",
    "--format=%x01%H %ae",
    "HEAD",
];

/// The files of the index, each path read as written.
const INDEXED: [&str; 4] = ["--literal-pathspecs", "ls-files", "-z", "--cached"];

/// The identity git would author a commit with now, by the configuration,
/// the environment and what it works out of the machine.
const AUTHOR: [&str; 2] = ["var", "GIT_AUTHOR_IDENT"];

/// Each remote's URL, as the repository's configuration holds it: each
/// key, a line break, then its value, and a NUL after each.
const REMOTES: [&str; 4] = ["config", "-z", "--get-regexp", r"^remote\..*\.url$"];

/// How a file differs from the commit checked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// Its content changed, or it was added to the index.
    Edited,
    /// Git does not track it, and it is not ignored.
    Untracked,
    /// It was removed.
    Removed,
}

/// The commit that first added a file, and the email of its author as the
/// commit holds it, which whoever made the commit wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brought {
    /// The commit.
    pub commit: CommitId,
    /// Its author's email, as written in it.
    pub author: String,
}

/// The `git` program, found on the absolute entries of `PATH`.
#[derive(Debug, Clone)]
pub struct Git {
    program: Program,
}

impl Git {
    /// Finds `git` on the absolute entries of `path`, the value of `PATH`,
    /// as [`Program::find`] finds a program.
    pub fn find(path: Option<&OsStr>) -> Result<Self, GitError> {
        Program::find("git", path)
            .map(|program| Self { program })
            .ok_or(GitError::NotFound)
    }

    /// The git repository `dir` is in, by the `git` found on `path` as
    /// [`Git::find`] finds it, with the top of its work tree; `None` where
    /// `dir` is in no repository, which needs no `git` to be told.
    ///
    /// Git answers alike for a folder in no repository and for a repository
    /// it refuses — another user's, one whose `.git` leads nowhere — so what
    /// tells them apart is a `.git` in `dir` or above it, `dir` lying in a
    /// repository's own directory, as a bare one, or `named`: whether the
    /// environment names a repository to git (`GIT_DIR`). A repository git
    /// refuses is its error, never read as a folder with no history.
    pub fn repository(
        dir: &Path,
        path: Option<&OsStr>,
        named: bool,
        limits: Limits,
    ) -> Result<Option<(Self, PathBuf)>, GitError> {
        let asked = Self::find(path).and_then(|git| {
            let top = git.toplevel(dir, limits)?;
            Ok((git, top))
        });
        match asked {
            Ok(found) => Ok(Some(found)),
            Err(GitError::NotFound | GitError::Failed { code: Some(_), .. })
                if !named && !in_a_repository(dir) =>
            {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    /// Where the program found is.
    #[must_use]
    pub fn program(&self) -> &Path {
        self.program.program()
    }

    /// The files git lists in the repository at `root`: tracked, and
    /// untracked but not ignored.
    pub fn list(&self, root: &Path, limits: Limits) -> Result<Listing, GitError> {
        let output = success(self.run(root, &LIST, limits)?)?;
        Ok(Listing::read(&output))
    }

    /// The top of the work tree `dir` is in, as git writes it.
    pub fn toplevel(&self, dir: &Path, limits: Limits) -> Result<PathBuf, GitError> {
        one_directory(self.run(dir, &TOPLEVEL, limits)?)
    }

    /// The directory git runs the hooks of the repository at `root` from:
    /// its git directory's `hooks`, or where `core.hooksPath` points, a
    /// relative answer read from `root`.
    pub fn hooks(&self, root: &Path, limits: Limits) -> Result<PathBuf, GitError> {
        Ok(root.join(one_directory(self.run(root, &HOOKS, limits)?)?))
    }

    /// The commit checked out in the repository at `root`, or `None` where
    /// none has been made yet.
    pub fn head(&self, root: &Path, limits: Limits) -> Result<Option<CommitId>, GitError> {
        let ran = self.run(root, &HEAD, limits)?;
        if ran.status.code() == Some(1) && ran.output.is_empty() {
            return Ok(None);
        }
        let command = ran.command.clone();
        let output = success(ran)?;
        let malformed = || GitError::Malformed {
            command: command.clone(),
            what: "a commit's full name",
        };
        let name = std::str::from_utf8(&output).map_err(|_| malformed())?;
        CommitId::new(name.trim_end_matches('\n'))
            .map(Some)
            .map_err(|_| malformed())
    }

    /// The files of the repository at `root` whose content differs from
    /// the commit checked out — edited, staged, or untracked and not
    /// ignored — sorted, each once. A name that is no [`RepoPath`] is left
    /// out here; [`Git::list`] keeps it apart.
    pub fn changed(&self, root: &Path, limits: Limits) -> Result<Vec<RepoPath>, GitError> {
        let output = success(self.run(root, &STATUS, limits)?)?;
        let mut changed: Vec<RepoPath> = output
            .split(|byte| *byte == 0)
            .filter_map(|entry| entry.get(3..))
            .filter_map(|name| std::str::from_utf8(name).ok())
            .filter_map(|name| RepoPath::new(name).ok())
            .filter(|path| !path.is_root())
            .collect();
        changed.sort();
        changed.dedup();
        Ok(changed)
    }

    /// Each file of the repository at `root` whose content differs from the
    /// commit checked out, and how, sorted, each once.
    pub fn changes(
        &self,
        root: &Path,
        limits: Limits,
    ) -> Result<Vec<(RepoPath, Change)>, GitError> {
        let output = success(self.run(root, &STATUS, limits)?)?;
        let mut changes: Vec<(RepoPath, Change)> = output
            .split(|byte| *byte == 0)
            .filter_map(|entry| {
                let (code, name) = (entry.get(..2)?, entry.get(3..)?);
                let path = RepoPath::new(std::str::from_utf8(name).ok()?).ok()?;
                let change = match code {
                    b"??" => Change::Untracked,
                    [b'D', _] | [_, b'D'] => Change::Removed,
                    _ => Change::Edited,
                };
                (!path.is_root()).then_some((path, change))
            })
            .collect();
        changes.sort_by(|a, b| a.0.cmp(&b.0));
        changes.dedup_by(|a, b| a.0 == b.0);
        Ok(changes)
    }

    /// The lines of the file at `path`, first and last counted from 1, that
    /// differ from the commit checked out, as the file reads now; a run of
    /// lines only removed is the line where they were. None for a file git
    /// shows no lines of, as a binary file.
    pub fn changed_lines(
        &self,
        root: &Path,
        path: &RepoPath,
        limits: Limits,
    ) -> Result<Vec<(usize, usize)>, GitError> {
        let mut args: Vec<&str> = DIFF.to_vec();
        args.extend(["--", path.as_str()]);
        let output = success(self.run(root, &args, limits)?)?;
        Ok(output
            .split(|byte| *byte == b'\n')
            .filter_map(hunk_lines)
            .collect())
    }

    /// Each file under `dir` of the repository at `root` that a commit on
    /// the way to the one checked out added, with the first commit that
    /// did and its author: one removed and added again keeps the commit
    /// that added it first. A file never committed is not there. A name
    /// that is no [`RepoPath`] is left out.
    pub fn added(
        &self,
        root: &Path,
        dir: &RepoPath,
        limits: Limits,
    ) -> Result<BTreeMap<RepoPath, Brought>, GitError> {
        let mut args: Vec<&str> = ADDED.to_vec();
        args.extend(["--", dir.as_str()]);
        let output = success(self.run(root, &args, limits)?)?;
        let mut added = BTreeMap::new();
        let mut commit: Option<Brought> = None;
        for entry in output.split(|byte| *byte == 0) {
            let entry = entry.strip_prefix(b"\n").unwrap_or(entry);
            if let Some(header) = entry.strip_prefix(b"\x01") {
                commit = brought(header);
                continue;
            }
            let Ok(entry) = std::str::from_utf8(entry) else {
                continue;
            };
            let (Some(by), Ok(path)) = (&commit, RepoPath::new(entry)) else {
                continue;
            };
            if under(&path, dir) {
                added.entry(path).or_insert_with(|| by.clone());
            }
        }
        Ok(added)
    }

    /// Whether the index of the repository at `root` holds the file at
    /// `path`, so that the next commit there would keep it: staged,
    /// committed before, or brought by a merge not yet concluded.
    pub fn in_index(&self, root: &Path, path: &RepoPath, limits: Limits) -> Result<bool, GitError> {
        let mut args: Vec<&str> = INDEXED.to_vec();
        args.extend(["--", path.as_str()]);
        success(self.run(root, &args, limits)?).map(|listed| !listed.is_empty())
    }

    /// The email git would author a commit with in the repository at
    /// `root` now; none where git cannot work one out.
    pub fn author(&self, root: &Path, limits: Limits) -> Result<Option<String>, GitError> {
        let ran = self.run(root, &AUTHOR, limits)?;
        if !ran.status.success() {
            return Ok(None);
        }
        let ident = String::from_utf8_lossy(&ran.output);
        Ok(ident
            .rsplit_once('<')
            .and_then(|(_, rest)| rest.split_once('>'))
            .map(|(email, _)| email.to_owned()))
    }

    /// The name and URL of each remote of the repository at `root`, in the
    /// order its configuration holds them; none where it has none. A name
    /// or URL that is not UTF-8 is left out.
    pub fn remotes(&self, root: &Path, limits: Limits) -> Result<Vec<(String, String)>, GitError> {
        let ran = self.run(root, &REMOTES, limits)?;
        if ran.status.code() == Some(1) && ran.output.is_empty() {
            return Ok(Vec::new());
        }
        let output = success(ran)?;
        Ok(output
            .split(|byte| *byte == 0)
            .filter_map(|entry| {
                let entry = std::str::from_utf8(entry).ok()?;
                let (key, url) = entry.split_once('\n')?;
                let name = key.strip_prefix("remote.")?.strip_suffix(".url")?;
                Some((name.to_owned(), url.to_owned()))
            })
            .collect())
    }

    /// Runs git with `args` in `root`, after [`COMMON`], as
    /// [`Program::run`] runs a program.
    pub(crate) fn run(&self, root: &Path, args: &[&str], limits: Limits) -> Result<Ran, GitError> {
        let all: Vec<&OsStr> = COMMON.iter().chain(args).map(OsStr::new).collect();
        self.program
            .run(root, &all, &[], limits)
            .map_err(failed_run)
    }

    /// Runs git as [`Git::run`] does, with `input` on its standard input.
    pub(crate) fn run_fed(
        &self,
        root: &Path,
        args: &[&str],
        input: Vec<u8>,
        limits: Limits,
    ) -> Result<Ran, GitError> {
        let all: Vec<&OsStr> = COMMON.iter().chain(args).map(OsStr::new).collect();
        self.program
            .run_fed(root, &all, &[], input, limits)
            .map_err(failed_run)
    }
}

/// Whether `dir` or a directory above it holds a `.git` of any kind, or is
/// itself what a `.git` directory is, as a bare repository is: by the three
/// entries git knows one by.
fn in_a_repository(dir: &Path) -> bool {
    dir.ancestors().any(|at| {
        at.join(".git").symlink_metadata().is_ok()
            || (at.join("HEAD").symlink_metadata().is_ok()
                && at.join("objects").is_dir()
                && at.join("refs").is_dir())
    })
}

/// The one directory a successful run printed on a line of its own.
fn one_directory(ran: Ran) -> Result<PathBuf, GitError> {
    let command = ran.command.clone();
    let mut output = success(ran)?;
    if output.last() == Some(&b'\n') {
        output.pop();
    }
    match output.is_empty() || output.contains(&b'\n') || output.contains(&0) {
        true => Err(GitError::Malformed {
            command,
            what: "a directory",
        }),
        false => Ok(PathBuf::from(OsString::from_vec(output))),
    }
}

/// The lines a hunk's header, `@@ -a,b +c,d @@`, says it holds in the file
/// as it reads now: `c` to `c + d - 1`, or line `c` alone where `d` is 0.
fn hunk_lines(line: &[u8]) -> Option<(usize, usize)> {
    let line = std::str::from_utf8(line.strip_prefix(b"@@ ")?).ok()?;
    let new = line.split(' ').nth(1)?.strip_prefix('+')?;
    let (first, count) = match new.split_once(',') {
        Some((first, count)) => (first.parse::<usize>().ok()?, count.parse::<usize>().ok()?),
        None => (new.parse::<usize>().ok()?, 1),
    };
    let first = first.max(1);
    Some((first, first.saturating_add(count.max(1)) - 1))
}

/// Whether `path` lies under the directory `dir`.
/// The commit a header of [`ADDED`] names, and its author; none where the
/// name is no commit's.
fn brought(header: &[u8]) -> Option<Brought> {
    let header = std::str::from_utf8(header).ok()?;
    let (commit, author) = header.split_once(' ').unwrap_or((header, ""));
    Some(Brought {
        commit: CommitId::new(commit).ok()?,
        author: author.to_owned(),
    })
}

fn under(path: &RepoPath, dir: &RepoPath) -> bool {
    dir.is_root()
        || path
            .as_str()
            .strip_prefix(dir.as_str())
            .is_some_and(|rest| rest.starts_with('/'))
}

/// A run that did not end with git's answer, as a [`GitError`].
fn failed_run(failure: RunError) -> GitError {
    match failure {
        RunError::TooMuch { command, most } => GitError::TooMuch { command, most },
        RunError::TimedOut { command, after } => GitError::TimedOut { command, after },
        RunError::Io { command, kind } => GitError::Io { command, kind },
    }
}

/// What git wrote, where it succeeded.
pub(crate) fn success(ran: Ran) -> Result<Vec<u8>, GitError> {
    match ran.status.success() {
        true => Ok(ran.output),
        false => Err(GitError::Failed {
            said: ran.first_said(),
            command: ran.command,
            code: ran.status.code(),
        }),
    }
}

/// The files of a repository git lists, and those it names that are no
/// path Logos can carry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
    paths: Vec<RepoPath>,
    unlisted: Vec<Unlisted>,
}

impl Listing {
    /// Reads git's NUL-separated names.
    fn read(output: &[u8]) -> Self {
        let mut listing = Self::default();
        for name in output
            .split(|byte| *byte == 0)
            .filter(|name| !name.is_empty())
        {
            match std::str::from_utf8(name) {
                Ok(text) => match RepoPath::new(text) {
                    Ok(path) => listing.paths.push(path),
                    Err(error) => listing
                        .unlisted
                        .push(Unlisted::new(name, Unlistable::Path(error))),
                },
                Err(_) => listing
                    .unlisted
                    .push(Unlisted::new(name, Unlistable::NotUtf8)),
            }
        }
        listing.paths.sort();
        listing.paths.dedup();
        listing
    }

    /// The paths, sorted, each once.
    #[must_use]
    pub fn paths(&self) -> &[RepoPath] {
        &self.paths
    }

    /// The names git gave that are no [`RepoPath`], in the order given.
    #[must_use]
    pub fn unlisted(&self) -> &[Unlisted] {
        &self.unlisted
    }
}

/// A name git gave that is no [`RepoPath`]: shown defused, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unlisted {
    shown: String,
    why: Unlistable,
}

impl Unlisted {
    fn new(name: &[u8], why: Unlistable) -> Self {
        Self {
            shown: defuse_bytes(name, Shape::Line, SHOWN),
            why,
        }
    }

    /// The name, with every byte that would act on a terminal shown as
    /// its value.
    #[must_use]
    pub fn shown(&self) -> &str {
        &self.shown
    }

    /// Why it is not listed.
    #[must_use]
    pub const fn why(&self) -> &Unlistable {
        &self.why
    }
}

impl fmt::Display for Unlisted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.shown, self.why)
    }
}

/// Why a name git gave is not listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unlistable {
    /// The name is not UTF-8.
    NotUtf8,
    /// The name is UTF-8 but no path inside the repository.
    Path(PathError),
}

impl fmt::Display for Unlistable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotUtf8 => f.write_str("not UTF-8"),
            Self::Path(error) => error.fmt(f),
        }
    }
}

/// Why git gave no listing, each naming what was run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitError {
    /// No absolute entry of `PATH` holds an executable `git`.
    NotFound,
    /// Git ended without success.
    Failed {
        /// What was run, defused.
        command: String,
        /// The code it exited with, or `None` where a signal ended it.
        code: Option<i32>,
        /// The first line it wrote on its standard error, defused.
        said: String,
    },
    /// Git wrote more than it may be read to, and was ended.
    TooMuch {
        /// What was run, defused.
        command: String,
        /// The most it may write, in bytes.
        most: usize,
    },
    /// Git did not end in time, and was ended.
    TimedOut {
        /// What was run, defused.
        command: String,
        /// How long it was waited for.
        after: Duration,
    },
    /// Git answered with something that is not what was asked for.
    Malformed {
        /// What was run, defused.
        command: String,
        /// What its answer should have been.
        what: &'static str,
    },
    /// Git could not be started, or its output read.
    Io {
        /// What was run, defused.
        command: String,
        /// What the system answered.
        kind: io::ErrorKind,
    },
}

impl fmt::Display for GitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => f.write_str("git was not found on any absolute entry of PATH"),
            Self::Failed {
                command,
                code: Some(code),
                said,
            } => write!(f, "`{command}` exited with {code}: {said}"),
            Self::Failed {
                command,
                code: None,
                said,
            } => write!(f, "`{command}` was ended by a signal: {said}"),
            Self::TooMuch { command, most } => {
                write!(f, "`{command}` wrote more than {most} bytes and was ended")
            }
            Self::TimedOut { command, after } => write!(
                f,
                "`{command}` did not end within {} ms and was ended",
                after.as_millis()
            ),
            Self::Malformed { command, what } => {
                write!(f, "`{command}` answered with something other than {what}")
            }
            Self::Io { command, kind } => write!(f, "`{command}` could not be run: {kind}"),
        }
    }
}

impl std::error::Error for GitError {}
