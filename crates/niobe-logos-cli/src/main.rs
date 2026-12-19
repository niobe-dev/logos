// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The `logos` binary.
//!
//! It indexes the repository it is run in and says what the index covers;
//! it answers no question about the code yet.

use std::ffi::OsString;
use std::fmt;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use niobe_logos_cli::{cache, indexing};
use niobe_logos_core::printable::{Shape, defuse, defuse_bytes};
use niobe_logos_index::{Index, Snapshot};
use niobe_logos_repo::{Git, Limits};

/// The exit status of a run that was asked for something `logos` does not do.
const USAGE_ERROR: u8 = 2;

/// The most characters of an unknown argument shown back.
const ARGUMENT_SHOWN: usize = 200;

/// The exit status of a run that was asked for something it could not do.
const FAILED: u8 = 1;

/// The most files lying over the commit `status` names one by one.
const OVERLAID_SHOWN: usize = 20;

/// The most bytes of a path or a reason `status` shows.
const PATH_SHOWN: usize = 300;

const HELP: &str = "\
logos: what is known about a codebase, for the agent and the engineer working in it

usage: logos <command>

commands:
  index      read the repository logos is run in into the index, or bring the
             index up to date: a file is read only where it changed, and parsed
             only where its content was never parsed before
  status     say what the index covers: the commit, the files read, the files
             lying over the commit and the files not read
  --version  print the version
  --help     print this

The index is a cache in the user's cache directory (LOGOS_CACHE_DIR, else
XDG_CACHE_HOME, else ~/Library/Caches on macOS and ~/.cache elsewhere), never in
the repository; removing it loses nothing. Only Rust files are read so far, and
no question about the code is answered yet.
";

/// What a run was asked for, read off its arguments.
#[derive(Debug, PartialEq, Eq)]
enum Request {
    Version,
    Help,
    Index,
    Status,
    /// No argument at all.
    Nothing,
    /// An argument `logos` does not know, as it was given.
    Unknown(OsString),
}

fn request(mut args: impl Iterator<Item = OsString>) -> Request {
    let Some(first) = args.next() else {
        return Request::Nothing;
    };
    match first.to_str() {
        Some("--version" | "-V") => Request::Version,
        Some("--help" | "-h") => Request::Help,
        Some("index") => Request::Index,
        Some("status") => Request::Status,
        _ => Request::Unknown(first),
    }
}

fn main() -> ExitCode {
    let (written, code) = match request(std::env::args_os().skip(1)) {
        Request::Version => (
            writeln!(io::stdout().lock(), "logos {}", env!("CARGO_PKG_VERSION")),
            ExitCode::SUCCESS,
        ),
        Request::Help => (write!(io::stdout().lock(), "{HELP}"), ExitCode::SUCCESS),
        Request::Index => answered(run_index()),
        Request::Status => answered(run_status()),
        Request::Nothing => (
            write!(io::stderr().lock(), "{HELP}"),
            ExitCode::from(USAGE_ERROR),
        ),
        // An argument is bytes from outside, and a terminal acts on an
        // escape sequence it is sent, so it is shown defused.
        Request::Unknown(argument) => (
            writeln!(
                io::stderr().lock(),
                "logos: unknown argument `{}`\n\n{HELP}",
                defuse_bytes(argument.as_encoded_bytes(), Shape::Line, ARGUMENT_SHOWN)
            ),
            ExitCode::from(USAGE_ERROR),
        ),
    };
    // A reader that stopped reading ends the run quietly, with a status that
    // says the answer did not arrive.
    match written {
        Ok(()) => code,
        Err(_) => ExitCode::FAILURE,
    }
}

/// A run's answer written to standard output, or its failure to standard
/// error, with the status each ends with.
fn answered(answer: Result<String, Failure>) -> (io::Result<()>, ExitCode) {
    match answer {
        Ok(text) => (write!(io::stdout().lock(), "{text}"), ExitCode::SUCCESS),
        Err(failure) => (
            writeln!(io::stderr().lock(), "logos: {failure}"),
            ExitCode::from(FAILED),
        ),
    }
}

/// Why a command could not be carried out, in words for the person who
/// ran it.
#[derive(Debug)]
struct Failure(String);

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn failed(error: impl fmt::Display) -> Failure {
    Failure(defuse(&error.to_string(), Shape::Line, 2 * PATH_SHOWN))
}

/// The repository logos runs in, and the index it is kept in.
struct Place {
    git: Git,
    root: PathBuf,
    index: Index,
}

fn place() -> Result<Place, Failure> {
    let git = Git::find(std::env::var_os("PATH").as_deref()).map_err(failed)?;
    let here = std::env::current_dir().map_err(failed)?;
    let top = git.toplevel(&here, Limits::default()).map_err(failed)?;
    let root = std::fs::canonicalize(&top).map_err(failed)?;
    let cache = cache::of_this_process().map_err(failed)?;
    cache::outside(&cache, &root).map_err(failed)?;
    let index = Index::open(&cache).map_err(failed)?;
    Ok(Place { git, root, index })
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_nanos()).unwrap_or(i64::MAX)
        })
}

fn shown(path: &Path) -> String {
    defuse_bytes(path.as_os_str().as_encoded_bytes(), Shape::Line, PATH_SHOWN)
}

fn run_index() -> Result<String, Failure> {
    let started = Instant::now();
    let mut place = place()?;
    let listed = indexing::ask(&place.git, &place.root).map_err(failed)?;
    let report = indexing::index(&place.root, &listed, &mut place.index, now()).map_err(failed)?;
    let commit = match &listed.head {
        Some(head) => format!("commit {head}"),
        None => "no commit yet".to_owned(),
    };
    Ok(format!(
        "indexed {}\n  {} Rust files of {} listed: {} parsed, {} found in the index, {} unchanged, {} not read\n  {commit}, {} of the files lying over it\n  index {}, {} ms\n",
        shown(&place.root),
        report.rust,
        report.listed,
        report.parsed,
        report.reused,
        report.unchanged,
        report.skipped,
        report.overlaid,
        shown(place.index.path()),
        started.elapsed().as_millis()
    ))
}

fn run_status() -> Result<String, Failure> {
    let place = place()?;
    let snapshot = place.index.snapshot(&place.root).map_err(failed)?;
    let mut out = format!(
        "repository {}\nindex      {}\n",
        shown(&place.root),
        shown(place.index.path())
    );
    match snapshot {
        None => out.push_str("not indexed yet: `logos index` reads it\n"),
        Some(snapshot) => out.push_str(&described(&snapshot, now())),
    }
    Ok(out)
}

/// What a snapshot covers, in words.
fn described(snapshot: &Snapshot, now: i64) -> String {
    let mut out = String::new();
    let commit = snapshot
        .head
        .as_ref()
        .map_or_else(|| "none yet".to_owned(), ToString::to_string);
    out.push_str(&format!("commit     {commit}\n"));
    out.push_str(&format!(
        "indexed    {} Rust files of {} listed, {} ago\n",
        snapshot.files.len(),
        snapshot.listed,
        ago(now.saturating_sub(snapshot.taken))
    ));
    let overlaid: Vec<&str> = snapshot
        .files
        .iter()
        .filter(|file| file.overlaid)
        .map(|file| file.path.as_str())
        .collect();
    out.push_str(&format!(
        "overlaid   {} lying over the commit\n",
        overlaid.len()
    ));
    for path in overlaid.iter().take(OVERLAID_SHOWN) {
        out.push_str(&format!("  {}\n", defuse(path, Shape::Line, PATH_SHOWN)));
    }
    if overlaid.len() > OVERLAID_SHOWN {
        out.push_str(&format!("  and {} more\n", overlaid.len() - OVERLAID_SHOWN));
    }
    out.push_str(&format!("not read   {}\n", snapshot.skipped.len()));
    for skipped in &snapshot.skipped {
        out.push_str(&format!(
            "  {}: {}\n",
            defuse(skipped.path.as_str(), Shape::Line, PATH_SHOWN),
            defuse(&skipped.why, Shape::Line, PATH_SHOWN)
        ));
    }
    out
}

/// A span of nanoseconds in the largest whole unit it holds.
fn ago(nanos: i64) -> String {
    let seconds = nanos.max(0) / 1_000_000_000;
    match seconds {
        0..60 => format!("{seconds} s"),
        60..3_600 => format!("{} min", seconds / 60),
        3_600..86_400 => format!("{} h", seconds / 3_600),
        _ => format!("{} days", seconds / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::{Request, request};
    use std::ffi::OsString;

    fn asked(args: &[&str]) -> Request {
        request(args.iter().map(OsString::from))
    }

    #[test]
    fn the_first_argument_decides_what_is_asked() {
        assert_eq!(asked(&[]), Request::Nothing);
        assert_eq!(asked(&["--version"]), Request::Version);
        assert_eq!(asked(&["-V"]), Request::Version);
        assert_eq!(asked(&["--help"]), Request::Help);
        assert_eq!(asked(&["-h"]), Request::Help);
        assert_eq!(asked(&["index"]), Request::Index);
        assert_eq!(asked(&["status"]), Request::Status);
        assert_eq!(
            asked(&["indexes"]),
            Request::Unknown(OsString::from("indexes"))
        );
    }
}
