// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The files of a repository, as git lists them.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs;
use std::io::{self, Read};
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use niobe_logos_core::RepoPath;
use niobe_logos_core::ids::CommitId;
use niobe_logos_core::path::PathError;
use niobe_logos_core::printable::{Shape, defuse_bytes};
use rustix::process::{Pid, Signal};

/// The most of git's listing read, in bytes, unless the caller says.
pub const OUTPUT: usize = 64 * 1024 * 1024;

/// How long git is given to list the files, unless the caller says.
pub const DEADLINE: Duration = Duration::from_secs(30);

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

/// The most of git's standard error kept; the rest is read and dropped so
/// that git never waits on it.
const SAID: u64 = 64 * 1024;

/// The most of what git said, or of the command, shown in an error.
const SHOWN: usize = 400;

/// How often a running git is looked at.
const POLL: Duration = Duration::from_millis(5);

/// How much of git's listing is read and how long it is waited for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The most of the listing read, in bytes; past it git is ended.
    pub output: usize,
    /// How long git is waited for; past it git is ended.
    pub deadline: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            output: OUTPUT,
            deadline: DEADLINE,
        }
    }
}

/// The `git` program, found on the absolute entries of `PATH`.
#[derive(Debug, Clone)]
pub struct Git {
    program: PathBuf,
    path: OsString,
}

impl Git {
    /// Finds `git` on the absolute entries of `path`, the value of `PATH`.
    ///
    /// An empty or relative entry is passed over, since Logos runs in the
    /// repository, where such an entry finds a `git` the clone commits; git
    /// is handed the same entries, for what it runs by name.
    pub fn find(path: Option<&OsStr>) -> Result<Self, GitError> {
        let entries: Vec<PathBuf> = path
            .map(|path| {
                std::env::split_paths(path)
                    .filter(|entry| entry.is_absolute())
                    .collect()
            })
            .unwrap_or_default();
        let program = entries
            .iter()
            .map(|entry| entry.join("git"))
            .find(|candidate| executable(candidate))
            .ok_or(GitError::NotFound)?;
        let path = std::env::join_paths(&entries).unwrap_or_default();
        Ok(Self { program, path })
    }

    /// Where the program found is.
    #[must_use]
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// The files git lists in the repository at `root`: tracked, and
    /// untracked but not ignored.
    pub fn list(&self, root: &Path, limits: Limits) -> Result<Listing, GitError> {
        let output = self.run(root, &LIST, limits)?.into_success()?;
        Ok(Listing::read(&output))
    }

    /// The top of the work tree `dir` is in, as git writes it.
    pub fn toplevel(&self, dir: &Path, limits: Limits) -> Result<PathBuf, GitError> {
        let ran = self.run(dir, &TOPLEVEL, limits)?;
        let command = ran.command.clone();
        let mut output = ran.into_success()?;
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

    /// The commit checked out in the repository at `root`, or `None` where
    /// none has been made yet.
    pub fn head(&self, root: &Path, limits: Limits) -> Result<Option<CommitId>, GitError> {
        let ran = self.run(root, &HEAD, limits)?;
        if ran.status.code() == Some(1) && ran.output.is_empty() {
            return Ok(None);
        }
        let command = ran.command.clone();
        let output = ran.into_success()?;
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
        let output = self.run(root, &STATUS, limits)?.into_success()?;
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

    /// Runs git with `args` in `root`.
    ///
    /// Git is started in a process group of its own, with nothing on its
    /// standard input; past `limits` the whole group is ended, so nothing
    /// it started holds the answer up.
    fn run(&self, root: &Path, args: &[&str], limits: Limits) -> Result<Ran, GitError> {
        let command = self.command(args);
        let io = |error: io::Error| GitError::Io {
            command: command.clone(),
            kind: error.kind(),
        };
        let mut child = Command::new(&self.program)
            .args(COMMON)
            .args(args)
            .current_dir(root)
            .env("PATH", &self.path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()
            .map_err(io)?;
        let group = Pid::from_child(&child);
        let over = Arc::new(AtomicBool::new(false));
        let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
            end(group, &mut child);
            return Err(io(io::Error::from(io::ErrorKind::BrokenPipe)));
        };
        let readers = read_output(stdout, limits.output, Arc::clone(&over))
            .and_then(|output| read_said(stderr).map(|said| (output, said)));
        let (output, said) = match readers {
            Ok(readers) => readers,
            Err(error) => {
                end(group, &mut child);
                return Err(io(error));
            }
        };
        match wait(&mut child, [&output, &said], &over, limits.deadline) {
            Ok(status) => finish(status, output, said, command),
            Err(Bail::Io(error)) => {
                end(group, &mut child);
                Err(io(error))
            }
            Err(Bail::TooMuch) => {
                end(group, &mut child);
                Err(GitError::TooMuch {
                    command,
                    most: limits.output,
                })
            }
            Err(Bail::TimedOut) => {
                end(group, &mut child);
                Err(GitError::TimedOut {
                    command,
                    after: limits.deadline,
                })
            }
        }
    }

    /// What is run, as an error names it.
    fn command(&self, args: &[&str]) -> String {
        let mut written = self.program.as_os_str().as_encoded_bytes().to_vec();
        for arg in COMMON.iter().chain(args) {
            written.push(b' ');
            written.extend_from_slice(arg.as_bytes());
        }
        defuse_bytes(&written, Shape::Line, SHOWN)
    }
}

/// Whether `candidate` is a regular file, links followed, someone may run.
fn executable(candidate: &Path) -> bool {
    fs::metadata(candidate)
        .is_ok_and(|found| found.is_file() && found.permissions().mode() & 0o111 != 0)
}

/// Why git was given up on before it ended with its output read.
enum Bail {
    Io(io::Error),
    TooMuch,
    TimedOut,
}

/// A git that ended, with what it wrote and what it said.
struct Ran {
    command: String,
    status: ExitStatus,
    output: Vec<u8>,
    said: Vec<u8>,
}

impl Ran {
    /// What git wrote, where it succeeded.
    fn into_success(self) -> Result<Vec<u8>, GitError> {
        match self.status.success() {
            true => Ok(self.output),
            false => Err(GitError::Failed {
                command: self.command,
                code: self.status.code(),
                said: first_line(&self.said),
            }),
        }
    }
}

/// Reads what git writes, at most `most` bytes and one more to tell it went
/// past them, which `over` then says.
fn read_output(
    stdout: ChildStdout,
    most: usize,
    over: Arc<AtomicBool>,
) -> io::Result<JoinHandle<io::Result<Vec<u8>>>> {
    thread::Builder::new().spawn(move || {
        let mut read = Vec::new();
        let bound = u64::try_from(most).unwrap_or(u64::MAX).saturating_add(1);
        stdout.take(bound).read_to_end(&mut read)?;
        if read.len() > most {
            over.store(true, Ordering::Release);
        }
        Ok(read)
    })
}

/// Reads what git says on its standard error, keeping the first of it.
fn read_said(stderr: ChildStderr) -> io::Result<JoinHandle<io::Result<Vec<u8>>>> {
    thread::Builder::new().spawn(move || {
        let mut kept = Vec::new();
        let mut stderr = stderr;
        (&mut stderr).take(SAID).read_to_end(&mut kept)?;
        io::copy(&mut stderr, &mut io::sink())?;
        Ok(kept)
    })
}

/// Waits for git to end and both its pipes to be read to their end, until
/// the deadline or until the listing goes past its bound.
fn wait(
    child: &mut Child,
    readers: [&JoinHandle<io::Result<Vec<u8>>>; 2],
    over: &AtomicBool,
    deadline: Duration,
) -> Result<ExitStatus, Bail> {
    let started = Instant::now();
    let mut ended = None;
    loop {
        if over.load(Ordering::Acquire) {
            return Err(Bail::TooMuch);
        }
        if ended.is_none() {
            ended = child.try_wait().map_err(Bail::Io)?;
        }
        if let Some(status) = ended
            && readers.iter().all(|reader| reader.is_finished())
        {
            return Ok(status);
        }
        if started.elapsed() >= deadline {
            return Err(Bail::TimedOut);
        }
        thread::sleep(POLL);
    }
}

/// Ends git's process group and reaps git. A reader still waiting on a pipe
/// something outside the group holds is left to end when that does.
fn end(group: Pid, child: &mut Child) {
    let _ = rustix::process::kill_process_group(group, Signal::KILL);
    let _ = child.wait();
}

/// A git that ended, with both its pipes read.
fn finish(
    status: ExitStatus,
    output: JoinHandle<io::Result<Vec<u8>>>,
    said: JoinHandle<io::Result<Vec<u8>>>,
    command: String,
) -> Result<Ran, GitError> {
    let joined = |reader: JoinHandle<io::Result<Vec<u8>>>| match reader.join() {
        Ok(read) => read.map_err(|error| error.kind()),
        Err(_) => Err(io::ErrorKind::Other),
    };
    match (joined(said), joined(output)) {
        (Ok(said), Ok(output)) => Ok(Ran {
            command,
            status,
            output,
            said,
        }),
        (Err(kind), _) | (_, Err(kind)) => Err(GitError::Io { command, kind }),
    }
}

/// The first line of what git said, defused.
fn first_line(said: &[u8]) -> String {
    let line = said.split(|byte| *byte == b'\n').next().unwrap_or_default();
    defuse_bytes(line, Shape::Line, SHOWN)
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
