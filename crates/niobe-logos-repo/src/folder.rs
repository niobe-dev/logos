// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The files of a folder that is in no git repository, walked on the disk.

use std::fmt;
use std::io;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use niobe_logos_core::RepoPath;

use crate::add::Unwritable;
use crate::ignore::Rules;
use crate::program::Limits;
use crate::read::Root;

/// The most files and folders looked at. Every answer walks the folder
/// again, and one past this is a home directory or a disk rather than a
/// project.
pub const ENTRIES: usize = 500_000;

/// The most of an ignore file read; one larger ignores nothing.
const IGNORE_MOST: u64 = 256 << 10;

/// The file naming what is not a folder's source.
const IGNORE: &str = ".gitignore";

/// Folders of packages installed and of code compiled, left out by name
/// whether or not an ignore file names them.
const NOT_SOURCE: [&str; 2] = ["node_modules", "__pycache__"];

/// A folder holding one of these is a cache, by the convention cargo and
/// others mark theirs with, or a Python virtual environment.
const MARKS: [&str; 2] = ["CACHEDIR.TAG", "pyvenv.cfg"];

/// The files under the folder at `root`, sorted: what its `.gitignore`
/// files leave, each read as git reads one, less what no repository would
/// be there to keep apart — hidden folders, installed packages, caches and
/// virtual environments. No link is followed or listed, and a folder that
/// cannot be opened is passed over, as git passes over it, and counted.
///
/// `limits` gives how long the walk may take; its output bound is git's.
pub fn files_under(root: &Path, limits: Limits) -> Result<Walked, FolderError> {
    let reader = Root::open(root).map_err(|error| FolderError::Unreadable(error.kind()))?;
    let mut walk = Walk {
        reader: &reader,
        started: Instant::now(),
        deadline: limits.deadline,
        looked: 0,
        found: Walked::default(),
    };
    let mut pending = vec![Folder {
        at: RepoPath::root(),
        rules: Vec::new(),
    }];
    while let Some(folder) = pending.pop() {
        walk.folder(folder, &mut pending)?;
    }
    walk.found.files.sort();
    Ok(walk.found)
}

/// What a folder was found to hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Walked {
    /// Its files, sorted.
    pub files: Vec<RepoPath>,
    /// How many of the folders under it could not be opened, so that what
    /// they hold is in no count.
    pub unopened: usize,
}

/// A folder still to be listed, with the rules above it, each beside how
/// many parts deep the ignore file they are from lies.
struct Folder {
    at: RepoPath,
    rules: Vec<(usize, Rc<Rules>)>,
}

struct Walk<'a> {
    reader: &'a Root,
    started: Instant,
    deadline: Duration,
    looked: usize,
    found: Walked,
}

impl Walk<'_> {
    fn folder(&mut self, mut folder: Folder, pending: &mut Vec<Folder>) -> Result<(), FolderError> {
        self.in_time()?;
        let left = ENTRIES.saturating_sub(self.looked);
        let listed = match self.reader.list(&folder.at, left) {
            Ok(listed) => listed,
            Err(error) => {
                return match error.why() {
                    Unwritable::TooMany { .. } => Err(FolderError::TooMany { most: ENTRIES }),
                    Unwritable::Failed { kind } if folder.at.is_root() => {
                        Err(FolderError::Unreadable(*kind))
                    }
                    Unwritable::Failed { .. } | Unwritable::Unread(_) => {
                        self.found.unopened = self.found.unopened.saturating_add(1);
                        Ok(())
                    }
                    // Taken away, or changed for a link, since it was listed.
                    Unwritable::Root
                    | Unwritable::Missing { .. }
                    | Unwritable::Link { .. }
                    | Unwritable::NotDirectory { .. }
                    | Unwritable::Occupied => Ok(()),
                };
            }
        };
        let (names, folders) = (listed.names(), listed.folders());
        self.looked = self
            .looked
            .saturating_add(names.len())
            .saturating_add(folders.len())
            .saturating_add(listed.others());
        if !folder.at.is_root()
            && MARKS
                .iter()
                .any(|mark| names.iter().any(|name| name == mark))
        {
            return Ok(());
        }
        let depth = folder.at.parts().count();
        if names.iter().any(|name| name == IGNORE)
            && let Ok(path) = folder.at.child(IGNORE)
            && let Ok(bytes) = self.reader.read(&path, IGNORE_MOST)
        {
            folder.rules.push((depth, Rc::new(Rules::read(&bytes))));
        }
        for name in names {
            self.in_time()?;
            // A name no path can hold is left out, as it is of git's list.
            let Ok(path) = folder.at.child(name) else {
                continue;
            };
            if !ignored(&folder.rules, &path, false) {
                self.found.files.push(path);
            }
        }
        for name in folders {
            self.in_time()?;
            let Ok(path) = folder.at.child(name) else {
                continue;
            };
            if name.starts_with('.')
                || NOT_SOURCE.contains(&name.as_str())
                || ignored(&folder.rules, &path, true)
            {
                continue;
            }
            pending.push(Folder {
                at: path,
                rules: folder.rules.clone(),
            });
        }
        Ok(())
    }

    fn in_time(&self) -> Result<(), FolderError> {
        match self.started.elapsed() > self.deadline {
            true => Err(FolderError::TimedOut {
                after: self.deadline,
            }),
            false => Ok(()),
        }
    }
}

/// Whether the nearest of `rules` about `path` ignores it.
fn ignored(rules: &[(usize, Rc<Rules>)], path: &RepoPath, directory: bool) -> bool {
    if rules.is_empty() {
        return false;
    }
    let parts: Vec<&str> = path.parts().collect();
    rules
        .iter()
        .rev()
        .find_map(|(depth, rules)| rules.ignores(parts.get(*depth..)?, directory))
        .unwrap_or(false)
}

/// Why a folder's files were not listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderError {
    /// It could not be opened or listed.
    Unreadable(io::ErrorKind),
    /// It holds more files and folders than are looked at.
    TooMany {
        /// The most looked at.
        most: usize,
    },
    /// The walk did not end in time.
    TimedOut {
        /// How long it was given.
        after: Duration,
    },
}

impl fmt::Display for FolderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const INSTEAD: &str =
            "run logos in the project's own folder, or name what is not its source in a .gitignore";
        match self {
            Self::Unreadable(kind) => write!(f, "the folder could not be listed: {kind}"),
            Self::TooMany { most } => write!(
                f,
                "the folder is in no git repository and holds more than {most} files and folders: {INSTEAD}"
            ),
            Self::TimedOut { after } => write!(
                f,
                "the folder is in no git repository and was not walked within {} ms: {INSTEAD}",
                after.as_millis()
            ),
        }
    }
}

impl std::error::Error for FolderError {}
