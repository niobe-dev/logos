// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Which decisions a session has been told, so that none is said twice: a
//! file for the session and one for each of its sub-agents, each of which
//! has a context of its own, holding the name of each record told, a line
//! each, and whether it may be someone else's.

use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use niobe_logos_core::Sha256;

use crate::{Failure, failed};

/// The directory of a repository's prepared decisions these are kept in.
const DIRECTORY: &str = "told";

/// The most read of one: fifteen thousand records told one reader.
const MOST: u64 = 1024 * 1024;

/// How long a call waits for another of the same reader to finish saying
/// what it says; calls made at once run their hooks at once.
const WAIT: Duration = Duration::from_millis(10);

/// What follows a record's name where it may be someone else's.
const FOREIGN: &str = " foreign";

/// How long after its last line a session's file is kept.
const KEPT: Duration = Duration::from_secs(14 * 24 * 60 * 60);

/// Whose context a decision is told into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Reader(String);

impl Reader {
    /// The session `session`'s own, or that of its sub-agent `agent`. Both
    /// ids are a program's text, so a file is named by their hash.
    pub(super) fn new(session: &str, agent: Option<&str>) -> Self {
        let named = format!("{session}\n{}", agent.unwrap_or_default());
        let hash = Sha256::of(named.as_bytes()).to_string();
        Self(
            hash.strip_prefix(Sha256::PREFIX)
                .unwrap_or(&hash)
                .to_owned(),
        )
    }

    fn file(&self, directory: &Path) -> PathBuf {
        directory.join(DIRECTORY).join(&self.0)
    }
}

/// What a reader was told already.
#[derive(Debug, Default)]
pub(super) struct Already {
    records: BTreeSet<String>,
    foreign: usize,
}

impl Already {
    fn read(text: &str) -> Self {
        let mut already = Self::default();
        for line in text.lines() {
            let record = line.strip_suffix(FOREIGN);
            already.foreign = already.foreign.saturating_add(record.iter().len());
            already.records.insert(record.unwrap_or(line).to_owned());
        }
        already
    }

    pub(super) fn holds(&self, record: &str) -> bool {
        self.records.contains(record)
    }

    /// How many of them may be someone else's.
    pub(super) const fn foreign(&self) -> usize {
        self.foreign
    }
}

/// A record said, by its name.
pub(super) struct Said {
    pub(super) record: String,
    /// Whether it may be someone else's.
    pub(super) foreign: bool,
}

/// What `reader` was told so far, another call of its perhaps telling it
/// more meanwhile.
pub(super) fn already(directory: &Path, reader: &Reader) -> Result<Already, Failure> {
    match File::open(reader.file(directory)) {
        Ok(file) => kept_in(&file),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Already::default()),
        Err(error) => Err(failed(error)),
    }
}

fn kept_in(file: &File) -> Result<Already, Failure> {
    let mut text = String::new();
    file.take(MOST).read_to_string(&mut text).map_err(failed)?;
    Ok(Already::read(&text))
}

/// What `say` makes of what `reader` was told already, each record it then
/// says kept as told before the text is handed over: a text whose telling
/// cannot be kept is not said, since it would be said at every call. Other
/// calls of the reader's wait while `say` runs.
pub(super) fn telling(
    directory: &Path,
    reader: &Reader,
    say: impl FnOnce(&Already) -> Result<Option<(String, Vec<Said>)>, Failure>,
) -> Result<Option<String>, Failure> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory.join(DIRECTORY))
        .map_err(failed)?;
    let mut file = OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .mode(0o600)
        .open(reader.file(directory))
        .map_err(failed)?;
    hold(&file)?;
    let Some((text, said)) = say(&kept_in(&file)?)? else {
        return Ok(None);
    };
    let lines: String = said
        .iter()
        .map(|one| {
            let mark = if one.foreign { FOREIGN } else { "" };
            format!("{}{mark}\n", one.record)
        })
        .collect();
    file.write_all(lines.as_bytes()).map_err(failed)?;
    Ok(Some(text))
}

/// Waits for `file`'s lock, and no longer than [`WAIT`]: past it the call
/// goes on without, and a decision may be said twice.
fn hold(file: &File) -> Result<(), Failure> {
    let until = std::time::Instant::now() + WAIT;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(()),
            Err(TryLockError::WouldBlock) if std::time::Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(1));
            }
            Err(TryLockError::WouldBlock) => return Ok(()),
            Err(TryLockError::Error(error)) => return Err(failed(error)),
        }
    }
}

/// Forgets what `reader` was told of every repository under
/// `repositories`, its context no longer holding it: an agent reads files
/// of other repositories than the one it works in.
pub(super) fn forget(repositories: &Path, reader: &Reader) -> Result<(), Failure> {
    let entries = match fs::read_dir(repositories) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(failed(error)),
    };
    for entry in entries.flatten() {
        match fs::remove_file(reader.file(&entry.path())) {
            Ok(()) => {}
            Err(error)
                if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {}
            Err(error) => return Err(failed(error)),
        }
    }
    Ok(())
}

/// Takes away the files of readers told nothing for [`KEPT`], as far as it
/// can: one left costs its few lines.
pub(super) fn clear_out(directory: &Path) {
    let Ok(entries) = fs::read_dir(directory.join(DIRECTORY)) else {
        return;
    };
    for entry in entries.flatten().filter(|entry| older(entry, KEPT)) {
        let _ = fs::remove_file(entry.path());
    }
}

/// Whether `entry` was last written longer than `than` ago.
pub(super) fn older(entry: &fs::DirEntry, than: Duration) -> bool {
    entry
        .metadata()
        .and_then(|found| found.modified())
        .ok()
        .and_then(|at| SystemTime::now().duration_since(at).ok())
        .is_some_and(|since| since > than)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let at = std::env::temp_dir().join(format!("logos-told-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&at);
            Self(at)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn said(scratch: &Scratch, reader: &Reader, record: &str) -> bool {
        telling(&scratch.0, reader, |already| {
            let said = Said {
                record: record.to_owned(),
                foreign: false,
            };
            Ok((!already.holds(record)).then(|| ("text".to_owned(), vec![said])))
        })
        .expect("it is kept")
        .is_some()
    }

    #[test]
    fn calls_made_at_once_say_a_decision_once_between_them() {
        let scratch = Scratch::new("once");
        let reader = Reader::new("s", None);

        let times: usize = std::thread::scope(|scope| {
            let calls: Vec<_> = (0..8)
                .map(|_| scope.spawn(|| usize::from(said(&scratch, &reader, "a"))))
                .collect();
            calls
                .into_iter()
                .map(|call| call.join().expect("it ends"))
                .sum()
        });

        assert_eq!(times, 1);
    }

    #[test]
    fn a_session_old_enough_is_cleared_out_and_a_newer_one_kept() {
        let scratch = Scratch::new("old");
        let (old, new) = (Reader::new("old", None), Reader::new("new", None));
        assert!(said(&scratch, &old, "a") && said(&scratch, &new, "a"));
        File::options()
            .write(true)
            .open(old.file(&scratch.0))
            .and_then(|file| file.set_modified(SystemTime::now() - KEPT - Duration::from_secs(60)))
            .expect("its time is set");

        clear_out(&scratch.0);

        assert!(said(&scratch, &old, "a"), "forgotten");
        assert!(!said(&scratch, &new, "a"), "kept");
    }

    #[test]
    fn what_was_told_is_read_back_with_how_many_may_be_someone_elses() {
        let scratch = Scratch::new("foreign");
        let reader = Reader::new("s", None);
        for (record, foreign) in [("a", true), ("b", false), ("c", true)] {
            let record = record.to_owned();
            telling(&scratch.0, &reader, |_| {
                Ok(Some(("text".to_owned(), vec![Said { record, foreign }])))
            })
            .expect("it is kept");
        }

        let already = already(&scratch.0, &reader).expect("it reads");

        assert!(["a", "b", "c"].iter().all(|record| already.holds(record)));
        assert_eq!(already.foreign(), 2);
    }

    #[test]
    fn a_sub_agent_is_another_reader_whatever_the_ids_hold() {
        assert_ne!(Reader::new("s", None), Reader::new("s", Some("a")));
        assert_ne!(Reader::new("s", Some("a/../b")).0, "a/../b");
        assert!(!Reader::new("../s", Some("/")).0.contains('/'));
    }
}
