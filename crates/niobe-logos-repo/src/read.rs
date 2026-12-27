// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A file of a repository, read by the directories on the way from its root.

use std::fmt;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use niobe_logos_core::RepoPath;
use rustix::fd::OwnedFd;
use rustix::fs::{AtFlags, FileType, Mode, OFlags, Stat};
use rustix::io::Errno;

/// A repository's root directory, held open so every file is opened from
/// it and not from a path a link could redirect.
#[derive(Debug)]
pub struct Root {
    dir: OwnedFd,
}

impl Root {
    /// Opens the directory at `path` as the root files are read from. The
    /// operator named it, so a link on the way to it is followed.
    pub fn open(path: &Path) -> io::Result<Self> {
        let dir = rustix::fs::open(
            path,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )?;
        Ok(Self { dir })
    }

    /// The bytes of the regular file at `path`, at most `most` of them.
    ///
    /// Each directory on the way is opened from the one above it, and the
    /// file from the last, none of them where it is a symbolic link; the
    /// file is looked at before it is opened, so a FIFO or a device is
    /// refused without being opened, and what is opened is held to be
    /// what was looked at.
    pub fn read(&self, path: &RepoPath, most: u64) -> Result<Vec<u8>, ReadError> {
        self.read_bytes(path, most).map_err(|why| ReadError {
            path: path.clone(),
            why,
        })
    }

    /// The text of the regular file at `path`, at most `most` bytes of it,
    /// refused where it is not UTF-8.
    pub fn read_text(&self, path: &RepoPath, most: u64) -> Result<String, ReadError> {
        let bytes = self.read(path, most)?;
        String::from_utf8(bytes).map_err(|error| ReadError {
            path: path.clone(),
            why: Refusal::NotUtf8 {
                at: error.utf8_error().valid_up_to(),
            },
        })
    }

    /// The root directory, held open.
    pub(crate) const fn held(&self) -> &OwnedFd {
        &self.dir
    }

    fn read_bytes(&self, path: &RepoPath, most: u64) -> Result<Vec<u8>, Refusal> {
        let parts: Vec<&str> = path.as_str().split('/').collect();
        let Some((name, directories)) = parts.split_last().filter(|_| !path.as_str().is_empty())
        else {
            return Err(Refusal::Root);
        };
        let mut held: Option<OwnedFd> = None;
        for (index, part) in directories.iter().enumerate() {
            let at = leading(path, &parts, index);
            let dir = held.as_ref().unwrap_or(&self.dir);
            let found = look(dir, part, &at)?;
            match FileType::from_raw_mode(found.st_mode) {
                FileType::Directory => {}
                FileType::Symlink => return Err(Refusal::Link { at }),
                _ => return Err(Refusal::NotDirectory { at }),
            }
            let next = rustix::fs::openat(
                dir,
                *part,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(|errno| refused(errno, &at))?;
            held = Some(next);
        }
        let dir = held.as_ref().unwrap_or(&self.dir);
        let found = look(dir, name, path)?;
        regular(&found, path)?;
        let size = u64::try_from(found.st_size).unwrap_or(0);
        if size > most {
            return Err(Refusal::TooLarge { size, most });
        }
        let opened = rustix::fs::openat(
            dir,
            *name,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|errno| refused(errno, path))?;
        let now = rustix::fs::fstat(&opened).map_err(|errno| refused(errno, path))?;
        if (now.st_dev, now.st_ino) != (found.st_dev, found.st_ino)
            || FileType::from_raw_mode(now.st_mode) != FileType::RegularFile
        {
            return Err(Refusal::Changed);
        }
        let mut bytes = Vec::new();
        File::from(opened)
            .take(most.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|error| Refusal::Unreadable { kind: error.kind() })?;
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > most {
            return Err(Refusal::Grew { most });
        }
        Ok(bytes)
    }
}

/// What `name` in `dir` is, a link looked at and not followed.
fn look(dir: &OwnedFd, name: &str, at: &RepoPath) -> Result<Stat, Refusal> {
    rustix::fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW).map_err(|errno| refused(errno, at))
}

/// Refuses whatever `found` is but a regular file.
fn regular(found: &Stat, at: &RepoPath) -> Result<(), Refusal> {
    match FileType::from_raw_mode(found.st_mode) {
        FileType::RegularFile => Ok(()),
        FileType::Symlink => Err(Refusal::Link { at: at.clone() }),
        other => Err(Refusal::NotRegular { kind: kind(other) }),
    }
}

/// What a file of `kind` is, in a word, where it is not a regular file.
const fn kind(kind: FileType) -> &'static str {
    match kind {
        FileType::RegularFile => "a regular file",
        FileType::Symlink => "a symbolic link",
        FileType::Directory => "a directory",
        FileType::Fifo => "a FIFO",
        FileType::Socket => "a socket",
        FileType::CharacterDevice | FileType::BlockDevice => "a device",
        FileType::Unknown => "something of no known kind",
    }
}

/// Whether [`open_regular`] follows a link where the path's last name is
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Links {
    /// The link is followed: the path was named by whoever runs Logos.
    Followed,
    /// The link is refused: the path is one a program run on the
    /// repository wrote.
    Refused,
}

/// The regular file at `path`, a path outside any repository's root,
/// opened for reading.
///
/// It is opened first, without waiting — a FIFO or a device opened so
/// answers at once — and what was opened is then held to be a regular
/// file, so nothing put at the name between a look and the open is waited
/// on or read. A refusal for what is there is `InvalidInput`, saying what
/// it is.
pub fn open_regular(path: &Path, links: Links) -> io::Result<File> {
    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::CLOEXEC;
    let flags = match links {
        Links::Followed => flags,
        Links::Refused => flags | OFlags::NOFOLLOW,
    };
    let opened = rustix::fs::open(path, flags, Mode::empty())?;
    match FileType::from_raw_mode(rustix::fs::fstat(&opened)?.st_mode) {
        FileType::RegularFile => Ok(File::from(opened)),
        other => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{}, not a regular file", kind(other)),
        )),
    }
}

/// The refusal an error the system gave at `at` stands for.
fn refused(errno: Errno, at: &RepoPath) -> Refusal {
    match errno {
        // What was looked at a moment before became a link, or stopped
        // being a directory, as it was opened.
        Errno::LOOP => Refusal::Link { at: at.clone() },
        Errno::NOTDIR => Refusal::NotDirectory { at: at.clone() },
        Errno::NOENT => Refusal::Missing,
        other => Refusal::Unreadable {
            kind: io::Error::from(other).kind(),
        },
    }
}

/// The path of `parts` up to and with the one at `index`.
fn leading(path: &RepoPath, parts: &[&str], index: usize) -> RepoPath {
    let leading = parts.get(..=index).unwrap_or_default().join("/");
    RepoPath::new(&leading).unwrap_or_else(|_| path.clone())
}

/// Why a file of the repository was not read, and which.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadError {
    path: RepoPath,
    why: Refusal,
}

impl ReadError {
    /// The path that was asked for.
    #[must_use]
    pub const fn path(&self) -> &RepoPath {
        &self.path
    }

    /// What was found there.
    #[must_use]
    pub const fn why(&self) -> &Refusal {
        &self.why
    }
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.as_str(), self.why)
    }
}

impl std::error::Error for ReadError {}

/// What was found where a file was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// Nothing is there.
    Missing,
    /// The root itself was asked for, which is no file.
    Root,
    /// A symbolic link is on the way, or is what is there; none is followed.
    Link {
        /// The path of the link.
        at: RepoPath,
    },
    /// Something on the way that should be a directory is not.
    NotDirectory {
        /// The path of what is there.
        at: RepoPath,
    },
    /// What is there is no regular file.
    NotRegular {
        /// What it is, in a word: a FIFO, a socket, a device, a directory.
        kind: &'static str,
    },
    /// The file is larger than it may be read to.
    TooLarge {
        /// Its size.
        size: u64,
        /// The most that may be read.
        most: u64,
    },
    /// The file grew past the limit while it was read.
    Grew {
        /// The most that may be read.
        most: u64,
    },
    /// What was opened is not what was looked at a moment before: it was
    /// swapped in between.
    Changed,
    /// The bytes are not UTF-8, where text was asked for.
    NotUtf8 {
        /// The first byte that is not, counted from 0.
        at: usize,
    },
    /// The system refused to read it.
    Unreadable {
        /// What the system said, in its own word.
        kind: io::ErrorKind,
    },
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => f.write_str("nothing is there"),
            Self::Root => f.write_str("the repository's root, which is no file"),
            Self::Link { at } => write!(
                f,
                "`{}` is a symbolic link, which is not followed",
                at.as_str()
            ),
            Self::NotDirectory { at } => write!(f, "`{}` is not a directory", at.as_str()),
            Self::NotRegular { kind } => write!(f, "{kind}, not a regular file"),
            Self::TooLarge { size, most } => {
                write!(f, "{size} bytes, past the {most} it may be read to")
            }
            Self::Grew { most } => {
                write!(f, "grew past the {most} bytes it may be read to while read")
            }
            Self::Changed => f.write_str("swapped for something else while it was opened"),
            Self::NotUtf8 { at } => write!(f, "not UTF-8 at byte {at}"),
            Self::Unreadable { kind } => write!(f, "unreadable: {kind}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> RepoPath {
        RepoPath::new(text).expect("the test names a path")
    }

    #[test]
    fn a_link_or_a_file_met_as_a_directory_is_opened_is_said_as_such() {
        assert_eq!(
            refused(Errno::LOOP, &at("src")),
            Refusal::Link { at: at("src") }
        );
        assert_eq!(
            refused(Errno::NOTDIR, &at("src")),
            Refusal::NotDirectory { at: at("src") }
        );
        assert_eq!(refused(Errno::NOENT, &at("src")), Refusal::Missing);
        assert_eq!(
            refused(Errno::ACCESS, &at("src")),
            Refusal::Unreadable {
                kind: io::ErrorKind::PermissionDenied
            }
        );
    }
}
