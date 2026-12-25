// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A program Logos starts in a repository — git, or an indexer — found
//! where a clone cannot plant one, and never allowed to hold Logos up.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use niobe_logos_core::printable::{Shape, defuse_bytes};
use rustix::process::{Pid, Signal, WaitId, WaitIdOptions};

/// The most of a program's standard output read, in bytes, unless the
/// caller says.
pub const OUTPUT: usize = 64 * 1024 * 1024;

/// How long a program is waited for, unless the caller says.
pub const DEADLINE: Duration = Duration::from_secs(30);

/// The most of a program's standard error kept; the rest is read and
/// dropped so that the program never waits on it.
const SAID: u64 = 64 * 1024;

/// The most of what a program said, or of the command, shown in an error.
const SHOWN: usize = 400;

/// How often a running program is looked at.
const POLL: Duration = Duration::from_millis(5);

/// How much of a program's output is read and how long it is waited for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The most of its standard output read, in bytes; past it the
    /// program is ended.
    pub output: usize,
    /// How long it is waited for; past it the program is ended.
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

/// A program, found on the absolute entries of `PATH`.
#[derive(Debug, Clone)]
pub struct Program {
    program: PathBuf,
    path: OsString,
}

impl Program {
    /// Finds `name` on the absolute entries of `path`, the value of `PATH`,
    /// or, where it is an absolute path, there.
    ///
    /// An empty or relative entry is passed over, since Logos runs in the
    /// repository, where such an entry finds a program the clone commits;
    /// the program is handed the same entries, for what it runs by name. A
    /// relative path, which would be found from wherever Logos runs, finds
    /// nothing.
    #[must_use]
    pub fn find(name: &str, path: Option<&OsStr>) -> Option<Self> {
        let entries: Vec<PathBuf> = path
            .map(|path| {
                std::env::split_paths(path)
                    .filter(|entry| entry.is_absolute())
                    .collect()
            })
            .unwrap_or_default();
        let program = if Path::new(name).is_absolute() {
            let program = PathBuf::from(name);
            executable(&program).then_some(program)?
        } else if name.contains('/') {
            return None;
        } else {
            entries
                .iter()
                .map(|entry| entry.join(name))
                .find(|candidate| executable(candidate))?
        };
        let path = std::env::join_paths(&entries).unwrap_or_default();
        Some(Self { program, path })
    }

    /// Where the program found is.
    #[must_use]
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// Runs the program with `args` in `dir`, with `env` set over what
    /// Logos was started with and `PATH` kept to its absolute entries.
    ///
    /// It is started in a process group of its own, with nothing on its
    /// standard input; the whole group is ended as the program ends, and
    /// past `limits` before then, so nothing it started in that group
    /// holds the answer up or outlives it. A process that left the group
    /// with `setsid` is not reached.
    pub fn run(
        &self,
        dir: &Path,
        args: &[&OsStr],
        env: &[(&str, &OsStr)],
        limits: Limits,
    ) -> Result<Ran, RunError> {
        self.start(dir, args, env, None, limits)
    }

    /// Runs the program as [`Program::run`] does, with `input` written to
    /// its standard input from a thread of its own, so a program that
    /// writes before it has read all of it never waits on Logos.
    pub fn run_fed(
        &self,
        dir: &Path,
        args: &[&OsStr],
        env: &[(&str, &OsStr)],
        input: Vec<u8>,
        limits: Limits,
    ) -> Result<Ran, RunError> {
        self.start(dir, args, env, Some(input), limits)
    }

    fn start(
        &self,
        dir: &Path,
        args: &[&OsStr],
        env: &[(&str, &OsStr)],
        input: Option<Vec<u8>>,
        limits: Limits,
    ) -> Result<Ran, RunError> {
        let command = self.command(args);
        let io = |error: io::Error| RunError::Io {
            command: command.clone(),
            kind: error.kind(),
        };
        let mut started = Command::new(&self.program);
        started
            .args(args)
            .current_dir(dir)
            .env("PATH", &self.path)
            .stdin(match input {
                Some(_) => Stdio::piped(),
                None => Stdio::null(),
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0);
        env.iter().for_each(|(name, value)| {
            started.env(name, value);
        });
        let mut child = started.spawn().map_err(io)?;
        let group = Pid::from_child(&child);
        if let (Some(input), Some(stdin)) = (input, child.stdin.take())
            && let Err(error) = feed(stdin, input)
        {
            end(group, &mut child);
            return Err(io(error));
        }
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
        match wait(group, &mut child, [&output, &said], &over, limits.deadline) {
            Ok(status) => finish(status, output, said, command),
            Err(Bail::Io(error)) => {
                end(group, &mut child);
                Err(io(error))
            }
            Err(Bail::TooMuch) => {
                end(group, &mut child);
                Err(RunError::TooMuch {
                    command,
                    most: limits.output,
                })
            }
            Err(Bail::TimedOut) => {
                end(group, &mut child);
                Err(RunError::TimedOut {
                    command,
                    after: limits.deadline,
                })
            }
        }
    }

    /// What is run, as an error names it.
    fn command(&self, args: &[&OsStr]) -> String {
        let mut written = self.program.as_os_str().as_encoded_bytes().to_vec();
        for arg in args {
            written.push(b' ');
            written.extend_from_slice(arg.as_encoded_bytes());
        }
        defuse_bytes(&written, Shape::Line, SHOWN)
    }
}

/// Whether `candidate` is a regular file, links followed, someone may run.
fn executable(candidate: &Path) -> bool {
    fs::metadata(candidate)
        .is_ok_and(|found| found.is_file() && found.permissions().mode() & 0o111 != 0)
}

/// Why a program was given up on before it ended with its output read.
enum Bail {
    Io(io::Error),
    TooMuch,
    TimedOut,
}

/// A program that ended, with what it wrote and what it said.
#[derive(Debug)]
pub struct Ran {
    /// What was run, defused.
    pub command: String,
    /// How it ended.
    pub status: ExitStatus,
    /// What it wrote on its standard output.
    pub output: Vec<u8>,
    /// The first of what it wrote on its standard error.
    pub said: Vec<u8>,
}

impl Ran {
    /// The first line it wrote on its standard error, defused.
    #[must_use]
    pub fn first_said(&self) -> String {
        let line = self
            .said
            .split(|byte| *byte == b'\n')
            .next()
            .unwrap_or_default();
        defuse_bytes(line, Shape::Line, SHOWN)
    }
}

/// Why a program could not be run to its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    /// It wrote more than it may be read to, and was ended.
    TooMuch {
        /// What was run, defused.
        command: String,
        /// The most it may write, in bytes.
        most: usize,
    },
    /// It did not end in time, and was ended.
    TimedOut {
        /// What was run, defused.
        command: String,
        /// How long it was waited for.
        after: Duration,
    },
    /// It could not be started, or its output read.
    Io {
        /// What was run, defused.
        command: String,
        /// What the system answered.
        kind: io::ErrorKind,
    },
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooMuch { command, most } => {
                write!(f, "`{command}` wrote more than {most} bytes and was ended")
            }
            Self::TimedOut { command, after } => write!(
                f,
                "`{command}` did not end within {} ms and was ended",
                after.as_millis()
            ),
            Self::Io { command, kind } => write!(f, "`{command}` could not be run: {kind}"),
        }
    }
}

impl std::error::Error for RunError {}

/// Reads what the program writes, at most `most` bytes and one more to
/// tell it went past them, which `over` then says.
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

/// Writes `input` to the program's standard input and closes it. A program
/// that ends before reading it all is not waited on: the write fails and
/// the thread ends.
fn feed(mut stdin: ChildStdin, input: Vec<u8>) -> io::Result<()> {
    thread::Builder::new()
        .spawn(move || {
            let _ = stdin.write_all(&input);
        })
        .map(drop)
}

/// Reads what the program says on its standard error, keeping the first.
fn read_said(stderr: ChildStderr) -> io::Result<JoinHandle<io::Result<Vec<u8>>>> {
    thread::Builder::new().spawn(move || {
        let mut kept = Vec::new();
        let mut stderr = stderr;
        (&mut stderr).take(SAID).read_to_end(&mut kept)?;
        io::copy(&mut stderr, &mut io::sink())?;
        Ok(kept)
    })
}

/// Waits for the program to end and both its pipes to be read to their
/// end, until the deadline or until its output goes past its bound.
///
/// The moment the program has ended its group is ended too, before the
/// program is reaped: a pid is not given to another process while it is
/// still to be reaped, so the group named by it is still the program's,
/// and what the program left in it can neither outlive it nor hold a pipe
/// open past it.
fn wait(
    group: Pid,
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
        if ended.is_none() && has_ended(group).map_err(Bail::Io)? {
            let _ = rustix::process::kill_process_group(group, Signal::KILL);
            ended = Some(child.wait().map_err(Bail::Io)?);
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

/// Whether the program led by `group` has ended, leaving it to be reaped.
fn has_ended(group: Pid) -> io::Result<bool> {
    let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
    Ok(rustix::process::waitid(WaitId::Pid(group), options)?.is_some())
}

/// Ends the program's process group and reaps the program. A reader still
/// waiting on a pipe something outside the group holds is left to end when
/// that does.
fn end(group: Pid, child: &mut Child) {
    let _ = rustix::process::kill_process_group(group, Signal::KILL);
    let _ = child.wait();
}

/// A program that ended, with both its pipes read.
fn finish(
    status: ExitStatus,
    output: JoinHandle<io::Result<Vec<u8>>>,
    said: JoinHandle<io::Result<Vec<u8>>>,
    command: String,
) -> Result<Ran, RunError> {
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
        (Err(kind), _) | (_, Err(kind)) => Err(RunError::Io { command, kind }),
    }
}
