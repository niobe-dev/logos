// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A file added under a directory, and a directory's files listed, by the
//! directories on the way from it, none followed where it is a link.
//!
//! A file is added once and never written over: its bytes go to a file of
//! a name nobody else is using, flushed to the disk, and that file is then
//! linked under the name asked for, which the system refuses where anything
//! is there already. Two writers adding the same name at once leave one
//! file, and a crash leaves either nothing under the name or the whole file.

use std::collections::BinaryHeap;
use std::fmt;
use std::fs::File;
use std::io::{self, Write as _};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use niobe_logos_core::RepoPath;
use rustix::fd::OwnedFd;
use rustix::fs::{AtFlags, Dir, FileType, Mode, OFlags};
use rustix::io::Errno;

use crate::read::{Refusal, Root};

/// How many names a file's bytes are first written under are tried before
/// adding it is given up: each is new, so a clash means another writer
/// picked the same moment and count, which a second try does not.
const TRIES: u32 = 8;

/// Who may read what is added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Anyone the system lets: a file the repository shares, `0644`, and a
    /// directory, `0755`, before the process's umask.
    Shared,
    /// Its owner alone: `0600` and `0700`.
    Owner,
}

impl Access {
    const fn file(self) -> Mode {
        match self {
            Self::Shared => Mode::from_raw_mode(0o644),
            Self::Owner => Mode::from_raw_mode(0o600),
        }
    }

    const fn directory(self) -> Mode {
        match self {
            Self::Shared => Mode::from_raw_mode(0o755),
            Self::Owner => Mode::from_raw_mode(0o700),
        }
    }
}

/// What adding a file did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Added {
    /// The file was written.
    Written,
    /// A file was already there under the name, and was left as it is.
    AlreadyThere,
}

/// What replacing a file did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Replaced {
    /// The file now holds the new bytes.
    Written,
    /// The file no longer held the bytes it was to be replaced from, and
    /// was left as it is.
    Changed,
}

/// What removing a file did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removed {
    /// The file is gone.
    Removed,
    /// The file no longer held the bytes it was to be removed as, and was
    /// left as it is.
    Changed,
}

/// The most of a file read to see that it still holds what it is to be
/// replaced from or removed as: what Logos changes is a small file of
/// settings or a record.
const REPLACED_MOST: u64 = 1 << 20;

/// A directory's regular files and directories, by name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listed {
    names: Vec<String>,
    folders: Vec<String>,
    others: usize,
    past: usize,
}

impl Listed {
    /// The names of the regular files, in order.
    #[must_use]
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The names of the directories, in order; a link to one is none.
    #[must_use]
    pub fn folders(&self) -> &[String] {
        &self.folders
    }

    /// How many entries are something else: a link, a FIFO, or a name that
    /// is not UTF-8.
    #[must_use]
    pub const fn others(&self) -> usize {
        self.others
    }

    /// How many regular files and directories were past the most a
    /// listing of the first keeps, and left out; none for a listing that
    /// refuses them.
    #[must_use]
    pub const fn past(&self) -> usize {
        self.past
    }
}

/// What a listing does past the most entries it may hold.
#[derive(Clone, Copy)]
enum Past {
    /// Refuses the directory.
    Refused,
    /// Keeps the first regular files and the first directories by name,
    /// and counts the rest.
    Counted,
}

/// The first names by name, at most `most` of them, and how many more
/// were offered.
struct First {
    kept: BinaryHeap<String>,
    most: usize,
    past: usize,
}

impl First {
    const fn new(most: usize) -> Self {
        Self {
            kept: BinaryHeap::new(),
            most,
            past: 0,
        }
    }

    fn offer(&mut self, name: String) {
        self.kept.push(name);
        if self.kept.len() > self.most {
            self.kept.pop();
            self.past = self.past.saturating_add(1);
        }
    }

    fn sorted(self) -> (Vec<String>, usize) {
        (self.kept.into_sorted_vec(), self.past)
    }
}

impl Root {
    /// Adds a file holding `bytes` at `path`, making each directory on the
    /// way that is not there with `access`'s mode; a regular file already
    /// there is left as it is.
    pub fn add(&self, path: &RepoPath, bytes: &[u8], access: Access) -> Result<Added, WriteError> {
        self.add_file(path, bytes, access)
            .map_err(|why| WriteError {
                path: path.clone(),
                why,
            })
    }

    /// Replaces the regular file at `path` with one holding `bytes`, where
    /// it still holds `was`, its permissions kept: the new bytes are
    /// written to a file of a name nobody else is using, flushed, and
    /// renamed over it, so a crash leaves the old file or the new one
    /// whole. A link under the name, or nothing, is refused, as reading it
    /// is.
    ///
    /// What the file holds is read just before the rename, not with it:
    /// a writer that changes it in between is written over.
    pub fn replace(
        &self,
        path: &RepoPath,
        was: &[u8],
        bytes: &[u8],
    ) -> Result<Replaced, WriteError> {
        self.replace_file(path, was, bytes)
            .map_err(|why| WriteError {
                path: path.clone(),
                why,
            })
    }

    /// Removes the regular file at `path` where it still holds `was`. A
    /// link under the name or on the way, or nothing, is refused, as
    /// reading it is.
    ///
    /// What the file holds is read just before it is removed, not with it,
    /// as [`Root::replace`] reads it.
    pub fn remove(&self, path: &RepoPath, was: &[u8]) -> Result<Removed, WriteError> {
        self.remove_file(path, was).map_err(|why| WriteError {
            path: path.clone(),
            why,
        })
    }

    /// The regular files and directories of the directory at `path`,
    /// refused past `most` entries of any kind.
    pub fn list(&self, path: &RepoPath, most: usize) -> Result<Listed, WriteError> {
        self.list_files(path, most, Past::Refused)
            .map_err(|why| WriteError {
                path: path.clone(),
                why,
            })
    }

    /// The first `most` regular files and the first `most` directories of
    /// the directory at `path`, by name, and how many more of either it
    /// holds: every entry is looked at, and only those kept.
    pub fn list_first(&self, path: &RepoPath, most: usize) -> Result<Listed, WriteError> {
        self.list_files(path, most, Past::Counted)
            .map_err(|why| WriteError {
                path: path.clone(),
                why,
            })
    }

    fn add_file(&self, path: &RepoPath, bytes: &[u8], access: Access) -> Result<Added, Unwritable> {
        let parts: Vec<&str> = path.as_str().split('/').collect();
        let Some((name, directories)) = parts.split_last().filter(|_| !path.is_root()) else {
            return Err(Unwritable::Root);
        };
        let dir = self.directories(path, &parts, directories, Some(access))?;
        let dir = dir.as_ref().unwrap_or(self.held());
        match rustix::fs::statat(dir, *name, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(found) => {
                return match FileType::from_raw_mode(found.st_mode) {
                    FileType::RegularFile => Ok(Added::AlreadyThere),
                    _ => Err(Unwritable::Occupied),
                };
            }
            Err(Errno::NOENT) => {}
            Err(errno) => return Err(failed(errno)),
        }
        let (staged, file) = stage(dir, name, access)?;
        let added = write_staged(file, bytes).and_then(|()| {
            match rustix::fs::linkat(dir, &staged, dir, *name, AtFlags::empty()) {
                Ok(()) => Ok(Added::Written),
                Err(Errno::EXIST) => Ok(Added::AlreadyThere),
                Err(errno) => Err(failed(errno)),
            }
        });
        let removed = rustix::fs::unlinkat(dir, &staged, AtFlags::empty());
        let added = added?;
        removed.map_err(failed)?;
        rustix::fs::fsync(dir).map_err(failed)?;
        Ok(added)
    }

    fn replace_file(
        &self,
        path: &RepoPath,
        was: &[u8],
        bytes: &[u8],
    ) -> Result<Replaced, Unwritable> {
        if !self.holds(path, was)? {
            return Ok(Replaced::Changed);
        }
        let parts: Vec<&str> = path.as_str().split('/').collect();
        let Some((name, directories)) = parts.split_last() else {
            return Err(Unwritable::Root);
        };
        let dir = self.directories(path, &parts, directories, None)?;
        let dir = dir.as_ref().unwrap_or(self.held());
        let found = rustix::fs::statat(dir, *name, AtFlags::SYMLINK_NOFOLLOW).map_err(failed)?;
        // Its owner's alone until it has the mode of the file it replaces,
        // so that one nobody else may read is never readable on the way.
        let (staged, file) = stage(dir, name, Access::Owner)?;
        let kept = Mode::from_raw_mode(found.st_mode) & Mode::from_raw_mode(0o777);
        let renamed = rustix::fs::fchmod(&file, kept)
            .map_err(failed)
            .and_then(|()| write_staged(file, bytes))
            .and_then(|()| rustix::fs::renameat(dir, &staged, dir, *name).map_err(failed));
        if renamed.is_err() {
            let _ = rustix::fs::unlinkat(dir, &staged, AtFlags::empty());
        }
        renamed?;
        rustix::fs::fsync(dir).map_err(failed)?;
        Ok(Replaced::Written)
    }

    fn remove_file(&self, path: &RepoPath, was: &[u8]) -> Result<Removed, Unwritable> {
        if !self.holds(path, was)? {
            return Ok(Removed::Changed);
        }
        let parts: Vec<&str> = path.as_str().split('/').collect();
        let Some((name, directories)) = parts.split_last() else {
            return Err(Unwritable::Root);
        };
        let dir = self.directories(path, &parts, directories, None)?;
        let dir = dir.as_ref().unwrap_or(self.held());
        rustix::fs::unlinkat(dir, *name, AtFlags::empty()).map_err(failed)?;
        rustix::fs::fsync(dir).map_err(failed)?;
        Ok(Removed::Removed)
    }

    /// Whether the regular file at `path` holds `was` and nothing else.
    fn holds(&self, path: &RepoPath, was: &[u8]) -> Result<bool, Unwritable> {
        self.read(path, REPLACED_MOST)
            .map(|held| held == was)
            .map_err(|error| Unwritable::Unread(error.why().clone()))
    }

    fn list_files(&self, path: &RepoPath, most: usize, past: Past) -> Result<Listed, Unwritable> {
        let parts: Vec<&str> = path.as_str().split('/').collect();
        let directories = if path.is_root() { &[][..] } else { &parts[..] };
        let dir = self.directories(path, &parts, directories, None)?;
        let dir = dir.as_ref().unwrap_or(self.held());
        let mut names = First::new(most);
        let mut folders = First::new(most);
        let mut others = 0_usize;
        let mut seen = 0_usize;
        for entry in Dir::read_from(dir).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            let name = entry.file_name().to_bytes();
            if name == b"." || name == b".." {
                continue;
            }
            seen = seen.saturating_add(1);
            if seen > most && matches!(past, Past::Refused) {
                return Err(Unwritable::TooMany { most });
            }
            let kind = match entry.file_type() {
                FileType::Unknown => {
                    rustix::fs::statat(dir, entry.file_name(), AtFlags::SYMLINK_NOFOLLOW)
                        .map(|found| FileType::from_raw_mode(found.st_mode))
                        .map_err(failed)?
                }
                known => known,
            };
            match (kind, std::str::from_utf8(name)) {
                (FileType::RegularFile, Ok(name)) => names.offer(name.to_owned()),
                (FileType::Directory, Ok(name)) => folders.offer(name.to_owned()),
                _ => others = others.saturating_add(1),
            }
        }
        let (names, names_past) = names.sorted();
        let (folders, folders_past) = folders.sorted();
        Ok(Listed {
            names,
            folders,
            others,
            past: names_past.saturating_add(folders_past),
        })
    }

    /// Opens each of `directories`, the leading parts of `path`, from the
    /// one above it, none where it is a link; one that is not there is made
    /// with `make`'s mode, and refused as missing where `make` is `None`.
    fn directories(
        &self,
        path: &RepoPath,
        parts: &[&str],
        directories: &[&str],
        make: Option<Access>,
    ) -> Result<Option<OwnedFd>, Unwritable> {
        let mut held: Option<OwnedFd> = None;
        for (index, part) in directories.iter().enumerate() {
            let at = leading(path, parts, index);
            let dir = held.as_ref().unwrap_or(self.held());
            if let Some(access) = make {
                match rustix::fs::mkdirat(dir, *part, access.directory()) {
                    Ok(()) | Err(Errno::EXIST) => {}
                    Err(errno) => return Err(at_part(errno, dir, part, &at)),
                }
            }
            let next = rustix::fs::openat(
                dir,
                *part,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(|errno| at_part(errno, dir, part, &at))?;
            held = Some(next);
        }
        Ok(held)
    }
}

/// A new file in `dir` to write `name`'s bytes to first, under a name no
/// other file has: hidden, `name` in it, and the process, the moment and a
/// count after it.
fn stage(dir: &OwnedFd, name: &str, access: Access) -> Result<(String, File), Unwritable> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    for _ in 0..TRIES {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos());
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let staged = format!(".{name}.{}-{nanos}-{count}.part", std::process::id());
        if let Some(file) = create_new(dir, &staged, access)? {
            return Ok((staged, file));
        }
    }
    Err(Unwritable::Failed {
        kind: io::ErrorKind::AlreadyExists,
    })
}

/// A new file `name` in `dir`, or `None` where anything is there already,
/// a link included, which is neither followed nor written through.
fn create_new(dir: &OwnedFd, name: &str, access: Access) -> Result<Option<File>, Unwritable> {
    match rustix::fs::openat(
        dir,
        name,
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        access.file(),
    ) {
        Ok(fd) => Ok(Some(File::from(fd))),
        Err(Errno::EXIST) => Ok(None),
        Err(errno) => Err(failed(errno)),
    }
}

/// Writes `bytes` to `file` and flushes them to the disk.
fn write_staged(mut file: File, bytes: &[u8]) -> Result<(), Unwritable> {
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|error| Unwritable::Failed { kind: error.kind() })
}

fn failed(errno: Errno) -> Unwritable {
    Unwritable::Failed {
        kind: io::Error::from(errno).kind(),
    }
}

/// The refusal an error opening or making the directory `part` of `dir`,
/// at `at`, stands for. A link opened as a directory with no link followed
/// is refused as a loop on Linux and as no directory on macOS, so what is
/// there is looked at to say which.
fn at_part(errno: Errno, dir: &OwnedFd, part: &str, at: &RepoPath) -> Unwritable {
    match errno {
        Errno::LOOP | Errno::NOTDIR => {
            match rustix::fs::statat(dir, part, AtFlags::SYMLINK_NOFOLLOW) {
                Ok(found) if FileType::from_raw_mode(found.st_mode) == FileType::Symlink => {
                    Unwritable::Link { at: at.clone() }
                }
                Ok(_) | Err(_) => Unwritable::NotDirectory { at: at.clone() },
            }
        }
        Errno::NOENT => Unwritable::Missing { at: at.clone() },
        other => failed(other),
    }
}

/// The path of `parts` up to and with the one at `index`.
fn leading(path: &RepoPath, parts: &[&str], index: usize) -> RepoPath {
    let leading = parts.get(..=index).unwrap_or_default().join("/");
    RepoPath::new(&leading).unwrap_or_else(|_| path.clone())
}

/// Why a file was not added, or a directory not listed, and which.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteError {
    path: RepoPath,
    why: Unwritable,
}

impl WriteError {
    /// The path that was asked for.
    #[must_use]
    pub const fn path(&self) -> &RepoPath {
        &self.path
    }

    /// What stood in the way.
    #[must_use]
    pub const fn why(&self) -> &Unwritable {
        &self.why
    }
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.as_str(), self.why)
    }
}

impl std::error::Error for WriteError {}

/// What stood in the way of adding a file or listing a directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unwritable {
    /// The root itself was asked for, which is no file.
    Root,
    /// A directory on the way is not there, where nothing is made.
    Missing {
        /// Its path.
        at: RepoPath,
    },
    /// A symbolic link is on the way; none is followed.
    Link {
        /// The path of the link.
        at: RepoPath,
    },
    /// Something on the way that should be a directory is not.
    NotDirectory {
        /// The path of what is there.
        at: RepoPath,
    },
    /// Something other than a regular file is under the name.
    Occupied,
    /// The directory holds more entries than it may be listed to.
    TooMany {
        /// The most that may be listed.
        most: usize,
    },
    /// The file to replace or remove could not be read as it stands.
    Unread(Refusal),
    /// The system refused.
    Failed {
        /// What the system said, in its own word.
        kind: io::ErrorKind,
    },
}

impl fmt::Display for Unwritable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Root => f.write_str("the root, which is no file"),
            Self::Missing { at } => write!(f, "`{}` is not there", at.as_str()),
            Self::Link { at } => write!(
                f,
                "`{}` is a symbolic link, which is not followed",
                at.as_str()
            ),
            Self::NotDirectory { at } => write!(f, "`{}` is not a directory", at.as_str()),
            Self::Occupied => f.write_str("something other than a regular file is there"),
            Self::TooMany { most } => write!(f, "more than {most} entries"),
            Self::Unread(why) => write!(f, "not read: {why}"),
            Self::Failed { kind } => write!(f, "refused: {kind}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    #[test]
    fn a_file_is_made_new_and_never_through_what_is_there() {
        let at = std::env::temp_dir().join(format!("logos-create-new-{}", std::process::id()));
        std::fs::create_dir_all(&at).expect("a scratch directory is made");
        let target = at.join("target");
        symlink(&target, at.join("planted")).expect("a link is planted");
        let dir = rustix::fs::open(&at, OFlags::RDONLY | OFlags::DIRECTORY, Mode::empty())
            .expect("the directory opens");
        let planted = create_new(&dir, "planted", Access::Owner).expect("asked");
        let made = create_new(&dir, "made", Access::Owner).expect("asked");
        let again = create_new(&dir, "made", Access::Owner).expect("asked");
        let target_made = target.exists();
        let _ = std::fs::remove_dir_all(&at);
        assert!(planted.is_none(), "a link is something there");
        assert!(!target_made, "the link was not followed");
        assert!(made.is_some());
        assert!(again.is_none(), "a file made is something there");
    }
}
