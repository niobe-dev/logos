// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The compiler tier: a language's compiler-grade indexer run over the
//! repository, and the SCIP index it wrote kept for each file whose content
//! stayed what it read.
//!
//! The indexer builds the code it reads, running its build scripts and
//! procedural macros, so it runs only when the operator asks for it by name;
//! nothing a repository holds can ask for it. It costs a minute or more and
//! gigabytes of memory on a large workspace, so it is never run on the way to
//! answering a question. It is run with nothing on its standard input, in a
//! process group ended past a deadline, with its build written under the
//! cache directory rather than the repository's `target`.

use std::fmt;
use std::fs::{self, DirBuilder};
use std::io::{self, Read};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use niobe_logos_core::{CommitId, RepoPath, Sha256, Symbol};
use niobe_logos_index::{Precise, PreciseFile, Snapshot};
use niobe_logos_repo::{Limits, Links, Program, RunError, open_regular};
use niobe_logos_scip::{LARGEST, Role, Scip, ScipError};
use niobe_logos_syntax::{Before, Directory, Indexer, Invocation, Surroundings};

/// How long the indexer is waited for. It took 60 s on a workspace of 1,600
/// Rust files and 90 s on one of 230 with heavier dependencies.
pub const DEADLINE: Duration = Duration::from_secs(15 * 60);

/// The most of the indexer's standard output read; it writes its index to a
/// file and says little else.
const OUTPUT: usize = 1024 * 1024;

/// The file the indexer writes, in the directory of the repository's own
/// under the cache.
const WRITTEN: &str = "index.scip";

/// The most of what a program run before the indexer says that is read
/// from the file it is told to write it to.
const SAID: u64 = 16 * 1024 * 1024;

/// The directory under the cache holding a directory for each repository
/// indexed this way.
const PRECISE: &str = "precise";

/// The directory under `cache` the indexer works in for the repository at
/// `root`, named by the SHA-256 of the root's path, so that two
/// repositories never share a build.
#[must_use]
pub fn work_directory(cache: &Path, root: &Path) -> PathBuf {
    let named = Sha256::of(root.as_os_str().as_encoded_bytes());
    cache.join(PRECISE).join(named.to_string())
}

/// Where an indexer runs and what it is handed: the repository's root,
/// the directory of its own it works in, where the files are placed, and
/// the files indexed of the languages it serves, in path order.
#[derive(Debug, Clone, Copy)]
pub struct Run<'a> {
    /// The repository's root, where the indexer is run unless it says it
    /// runs in its work directory.
    pub root: &'a Path,
    /// The directory of its own it works in, under the cache.
    pub work: &'a Path,
    /// Where the repository's files are placed.
    pub around: &'a Surroundings,
    /// The files indexed of the languages it serves, in path order.
    pub sources: &'a [RepoPath],
    /// Every file indexed, in path order, of which what is built before it
    /// is handed those it claims.
    pub indexed: &'a [RepoPath],
    /// The `PATH` a program run before it is found on.
    pub path: Option<&'a std::ffi::OsStr>,
}

/// What was built before an indexer ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Built {
    /// The program that built it.
    pub program: &'static str,
    /// How many files it was handed.
    pub handed: usize,
    /// How many of them its last round compiled whole; none where no round
    /// did.
    pub compiled: usize,
    /// How many times it was run.
    pub rounds: usize,
    /// Why it built nothing, where it did not.
    pub failed: Option<String>,
}

/// What an indexer wrote, and what was built before it ran.
#[derive(Debug)]
pub struct Indexed {
    /// The index it wrote.
    pub scip: Scip,
    /// What was built before it ran, where its indexer builds something.
    pub built: Option<Built>,
}

/// Runs `indexer`, found as `program`, as `at` says, after what it is to
/// be handed is built, and reads what it wrote. The file it wrote is removed
/// once read, what it held being kept in the index.
pub fn run(indexer: &Indexer, program: &Program, at: Run<'_>) -> Result<Indexed, PreciseError> {
    let Run {
        root,
        work,
        around,
        sources,
        indexed,
        path,
    } = at;
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(work)
        .map_err(|error| PreciseError::Work(error.kind()))?;
    let written = work.join(WRITTEN);
    match fs::remove_file(&written) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(PreciseError::Work(error.kind())),
    }
    let invocation = Invocation {
        root,
        written: &written,
        work,
        around,
        sources,
    };
    let built = match indexer.before {
        Some(before) => Some(build(&before, &invocation, indexed, path)?),
        None => None,
    };
    for (name, text) in (indexer.files)(&invocation) {
        fs::write(work.join(name), text).map_err(|error| PreciseError::Work(error.kind()))?;
    }
    let arguments = indexer.arguments_for(&invocation);
    let arguments: Vec<&std::ffi::OsStr> = arguments.iter().map(AsRef::as_ref).collect();
    let environment = (indexer.environment)(&invocation);
    let environment: Vec<(&str, &std::ffi::OsStr)> = environment
        .iter()
        .map(|(name, value)| (*name, value.as_os_str()))
        .collect();
    let directory = match indexer.directory {
        Directory::Root => root,
        Directory::Work => work,
    };
    let ran = program
        .run(
            directory,
            &arguments,
            &environment,
            Limits {
                output: OUTPUT,
                deadline: DEADLINE,
            },
        )
        .map_err(PreciseError::Run)?;
    if !ran.status.success() {
        let said = ran.first_said();
        return Err(PreciseError::Failed {
            program: indexer.name.to_string(),
            status: ran.status.to_string(),
            said: (!said.is_empty()).then_some(said),
        });
    }
    let bytes = read_written(&written, &indexer.name)?;
    // What was read is all that is needed of it; an index of a large
    // workspace runs to hundreds of megabytes.
    let _ = fs::remove_file(&written);
    let scip = niobe_logos_scip::read(&bytes).map_err(|error| PreciseError::Unreadable {
        program: indexer.name.to_string(),
        error,
    })?;
    Ok(Indexed { scip, built })
}

/// Runs `before` at the repository's root on the files of `indexed` it
/// claims, again without each it refused, into its own directory under the
/// work directory, emptied first. Only that directory failing to be made
/// stops the indexer; a program that is not found or builds nothing leaves
/// it to run on nothing built, which [`Built::failed`] says.
fn build(
    before: &Before,
    invocation: &Invocation<'_>,
    indexed: &[RepoPath],
    path: Option<&std::ffi::OsStr>,
) -> Result<Built, PreciseError> {
    let output = invocation.work.join(before.output);
    match fs::remove_dir_all(&output) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(PreciseError::Work(error.kind())),
    }
    DirBuilder::new()
        .mode(0o700)
        .create(&output)
        .map_err(|error| PreciseError::Work(error.kind()))?;
    let mut compiling: Vec<RepoPath> = indexed
        .iter()
        .filter(|file| (before.claims)(file))
        .cloned()
        .collect();
    let mut built = Built {
        program: before.program,
        handed: compiling.len(),
        compiled: 0,
        rounds: 0,
        failed: None,
    };
    if compiling.is_empty() {
        return Ok(built);
    }
    let Some(program) = Program::find(before.program, path) else {
        built.failed = Some(format!(
            "{} was not found on the absolute entries of PATH",
            before.program
        ));
        return Ok(built);
    };
    while built.rounds < before.rounds {
        built.rounds = built.rounds.saturating_add(1);
        let said = match round(before, &program, invocation, &compiling)? {
            Round::Compiled => {
                built.compiled = compiling.len();
                return Ok(built);
            }
            Round::Refused(said) => said,
            Round::Stopped(why) => {
                built.failed = Some(why);
                return Ok(built);
            }
        };
        let refused: std::collections::HashSet<RepoPath> =
            (before.refused)(&said, &compiling).into_iter().collect();
        if refused.is_empty() {
            built.failed = Some(format!(
                "{} failed and refused no file it was handed",
                before.program
            ));
            return Ok(built);
        }
        compiling.retain(|file| !refused.contains(file));
        if compiling.is_empty() {
            built.failed = Some(format!(
                "{} refused every file it was handed",
                before.program
            ));
            return Ok(built);
        }
    }
    built.failed = Some(format!(
        "{} refused files in each of its {} rounds",
        before.program, built.rounds
    ));
    Ok(built)
}

/// How a round of what is built before an indexer ended.
enum Round {
    /// It compiled every file it was handed.
    Compiled,
    /// It failed, saying this.
    Refused(String),
    /// It could not be run, or was ended past its deadline.
    Stopped(String),
}

/// One round of `before` on `compiling`.
fn round(
    before: &Before,
    program: &Program,
    invocation: &Invocation<'_>,
    compiling: &[RepoPath],
) -> Result<Round, PreciseError> {
    let work = invocation.work;
    if let Some(said_to) = before.said_to {
        match fs::remove_file(work.join(said_to)) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(PreciseError::Work(error.kind())),
        }
    }
    for (name, text) in (before.files)(invocation, compiling) {
        fs::write(work.join(name), text).map_err(|error| PreciseError::Work(error.kind()))?;
    }
    let arguments = (before.arguments)(invocation, compiling);
    let arguments: Vec<&std::ffi::OsStr> = arguments.iter().map(AsRef::as_ref).collect();
    let ran = match program.run(
        invocation.root,
        &arguments,
        &[],
        Limits {
            output: OUTPUT,
            deadline: DEADLINE,
        },
    ) {
        Ok(ran) => ran,
        Err(error) => return Ok(Round::Stopped(error.to_string())),
    };
    if ran.status.success() {
        return Ok(Round::Compiled);
    }
    let said = match before.said_to {
        Some(said_to) => read_said(&work.join(said_to)),
        None => String::from_utf8_lossy(&ran.said).into_owned(),
    };
    Ok(Round::Refused(said))
}

/// What a program wrote to `file`, as far as [`SAID`], and only where it is
/// a regular file and no link ([`open_regular`]); nothing otherwise.
fn read_said(file: &Path) -> String {
    let mut bytes = Vec::new();
    match open_regular(file, Links::Refused) {
        Ok(opened) => {
            let _ = opened.take(SAID).read_to_end(&mut bytes);
        }
        Err(_) => return String::new(),
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The file the indexer wrote, no larger than a SCIP index is read, and
/// only where it is a regular file and no link — opened without waiting
/// and then looked at ([`open_regular`]), so a FIFO is never waited on.
fn read_written(written: &Path, program: &str) -> Result<Vec<u8>, PreciseError> {
    let missing = |error: io::Error| PreciseError::Unwritten {
        program: program.to_owned(),
        kind: error.kind(),
    };
    let file = open_regular(written, Links::Refused).map_err(missing)?;
    let found = file.metadata().map_err(missing)?;
    let most = u64::try_from(LARGEST).unwrap_or(u64::MAX);
    if found.len() > most {
        return Err(PreciseError::Unreadable {
            program: program.to_owned(),
            error: ScipError::TooLarge {
                bytes: usize::try_from(found.len()).unwrap_or(usize::MAX),
            },
        });
    }
    let mut bytes = Vec::new();
    file.take(most.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(missing)?;
    Ok(bytes)
}

/// What is kept of `scip`: each document of a file both snapshots hold with
/// one content — `before` taken as the indexer started, `after` once it
/// ended — so a file changed while it ran is left to the syntax tier, a
/// file a generator wrote among them, whose definitions say which uses
/// are of the code generated from a schema. A
/// document keeps only the symbols of the repository's own packages, those
/// its definitions are in.
#[must_use]
pub fn kept(
    scip: &Scip,
    program: &str,
    before: &Snapshot,
    after: &Snapshot,
    taken: i64,
) -> Precise {
    let ours: std::collections::HashSet<&str> = scip
        .documents()
        .iter()
        .flat_map(|document| {
            document
                .occurrences()
                .iter()
                .filter(|occurrence| occurrence.role() == Role::Definition)
                .map(|occurrence| document.symbol(occurrence).package())
        })
        .collect();
    let content = |snapshot: &Snapshot, path: &RepoPath| {
        let read = snapshot
            .files
            .binary_search_by(|file| file.path.cmp(path))
            .ok()
            .and_then(|at| snapshot.files.get(at))
            .map(|file| file.content);
        read.or_else(|| {
            snapshot
                .generated_files
                .binary_search_by(|file| file.path.cmp(path))
                .ok()
                .and_then(|at| snapshot.generated_files.get(at))
                .map(|file| file.content)
        })
    };
    let mut files: Vec<PreciseFile> = scip
        .documents()
        .iter()
        .filter_map(|document| {
            let path = document.path();
            let read = content(before, path)?;
            (content(after, path)? == read).then(|| PreciseFile {
                path: path.clone(),
                content: read,
                document: document
                    .only(|symbol: &Symbol| ours.contains(symbol.package()))
                    .encode(),
            })
        })
        .collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    files.dedup_by(|a, b| a.path == b.path);
    Precise {
        indexer: program.to_owned(),
        tool: scip.tool().map_or_else(
            || program.to_owned(),
            |tool| format!("{} {}", tool.name, tool.version),
        ),
        head: before.head.clone(),
        taken,
        files,
    }
}

/// The commit a record of the compiler's was taken at, in words.
#[must_use]
pub fn commit(head: Option<&CommitId>) -> String {
    head.map_or_else(
        || "no commit yet".to_owned(),
        |head| format!("commit {head}"),
    )
}

/// Why the compiler's index could not be kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreciseError {
    /// The directory it works in could not be made or cleared.
    Work(io::ErrorKind),
    /// It could not be run, or was ended past its deadline or output.
    Run(RunError),
    /// It ran and failed.
    Failed {
        /// The indexer.
        program: String,
        /// How it ended.
        status: String,
        /// The first line it said, defused.
        said: Option<String>,
    },
    /// It ended well and wrote no file that could be read.
    Unwritten {
        /// The indexer.
        program: String,
        /// Why the file could not be read.
        kind: io::ErrorKind,
    },
    /// What it wrote is not an index that can be read whole: cut short, or
    /// too large.
    Unreadable {
        /// The indexer.
        program: String,
        /// Why.
        error: ScipError,
    },
}

impl fmt::Display for PreciseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Work(kind) => write!(f, "its working directory could not be made: {kind}"),
            Self::Run(error) => error.fmt(f),
            Self::Failed {
                program,
                status,
                said,
            } => match said {
                Some(said) => write!(f, "{program} failed ({status}): {said}"),
                None => write!(f, "{program} failed ({status})"),
            },
            Self::Unwritten { program, kind } => write!(f, "{program} wrote no index: {kind}"),
            Self::Unreadable { program, error } => {
                write!(f, "what {program} wrote cannot be read: {error}")
            }
        }
    }
}

impl std::error::Error for PreciseError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_indexer_wrote_is_read_only_where_it_opens_as_a_regular_file() {
        let dir = std::env::temp_dir().join(format!("logos-precise-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("the temporary directory is writable");
        let written = dir.join("index.scip");
        fs::write(&written, b"\x0a\x00").expect("the file is written");
        assert_eq!(
            read_written(&written, "scip-x").ok(),
            Some(b"\x0a\x00".to_vec())
        );
        assert_eq!(read_said(&written), "\n\0");

        let pipe = dir.join("pipe.scip");
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.is_ok_and(|made| made.success()), "mkfifo makes a FIFO");
        assert!(matches!(
            read_written(&pipe, "scip-x"),
            Err(PreciseError::Unwritten {
                kind: io::ErrorKind::InvalidInput,
                ..
            })
        ));
        assert_eq!(read_said(&pipe), "");

        let link = dir.join("link.scip");
        std::os::unix::fs::symlink(&written, &link).expect("a link is made");
        assert!(
            read_written(&link, "scip-x").is_err(),
            "a link is not followed"
        );
        assert_eq!(read_said(&link), "");
        let _ = fs::remove_dir_all(&dir);
    }
}
