// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A path inside the repository, read by its parts and never against the
//! disk.

use std::fmt;

/// The longest a [`RepoPath`] may be, in bytes.
pub const LONGEST: usize = 4096;

/// The longest one part of a [`RepoPath`] may be, in bytes.
pub const LONGEST_PART: usize = 255;

/// A folder or a file inside the repository, as git names it: relative to
/// the repository's root, parts separated by `/`, none empty, `.` or `..`,
/// and no control character anywhere. The empty path is the root itself.
///
/// A path git can hold that is not UTF-8, or holds a control character, is
/// not one: it is said where it is met, as a notice, rather than carried
/// into a fact it would garble.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RepoPath(String);

impl RepoPath {
    /// The repository's root.
    #[must_use]
    pub const fn root() -> Self {
        Self(String::new())
    }

    /// Reads `path`, or says why it is not a path inside the repository.
    pub fn new(path: &str) -> Result<Self, PathError> {
        if path.is_empty() {
            return Ok(Self::root());
        }
        if path.len() > LONGEST {
            return Err(PathError::TooLong);
        }
        if path.starts_with('/') {
            return Err(PathError::Absolute);
        }
        if let Some(at) = path
            .char_indices()
            .find(|(_, c)| c.is_control())
            .map(|(at, _)| at)
        {
            return Err(PathError::Control { at });
        }
        path.split('/')
            .enumerate()
            .try_for_each(|(part, name)| plain(part, name))?;
        Ok(Self(path.to_owned()))
    }

    /// Whether this is the repository's root.
    #[must_use]
    pub fn is_root(&self) -> bool {
        self.0.is_empty()
    }

    /// The path as git writes it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The parts, from the root down; none for the root.
    pub fn parts(&self) -> impl Iterator<Item = &str> {
        self.0.split('/').filter(|part| !part.is_empty())
    }

    /// The last part, or `None` for the root.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.parts().last()
    }

    /// The folder holding this path, or `None` for the root.
    #[must_use]
    pub fn parent(&self) -> Option<Self> {
        match self.0.rsplit_once('/') {
            Some((folder, _)) => Some(Self(folder.to_owned())),
            None if self.is_root() => None,
            None => Some(Self::root()),
        }
    }

    /// The path of `part` inside this one.
    pub fn child(&self, part: &str) -> Result<Self, PathError> {
        if part.contains('/') {
            return Err(PathError::Separator);
        }
        if part.is_empty() {
            return Err(PathError::EmptyPart { part: 0 });
        }
        match self.is_root() {
            true => Self::new(part),
            false => Self::new(&format!("{}/{part}", self.0)),
        }
    }
}

/// Whether `name`, part `part` of a path, names something rather than
/// climbing or being empty, within its bound.
fn plain(part: usize, name: &str) -> Result<(), PathError> {
    match name {
        "" => Err(PathError::EmptyPart { part }),
        "." | ".." => Err(PathError::Climbs { part }),
        _ if name.len() > LONGEST_PART => Err(PathError::PartTooLong { part }),
        _ => Ok(()),
    }
}

/// Why a path could not be read as a [`RepoPath`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathError {
    /// The path opens with `/`, and so is not relative to the root.
    Absolute,
    /// The path is longer than [`LONGEST`] bytes.
    TooLong,
    /// A part is longer than [`LONGEST_PART`] bytes.
    PartTooLong {
        /// Which part, counted from 0.
        part: usize,
    },
    /// A part is empty, as `a//b` or a trailing `/` makes one.
    EmptyPart {
        /// Which part, counted from 0.
        part: usize,
    },
    /// A part is `.` or `..`, which climbs rather than names.
    Climbs {
        /// Which part, counted from 0.
        part: usize,
    },
    /// A control character, which a terminal may act on and a line of a
    /// record would break on.
    Control {
        /// Where it is, in bytes from 0.
        at: usize,
    },
    /// A part handed in alone holds a `/`, and so is more than one part.
    Separator,
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Absolute => f.write_str("the path is absolute, not relative to the repository"),
            Self::TooLong => write!(f, "the path is longer than {LONGEST} bytes"),
            Self::PartTooLong { part } => {
                write!(
                    f,
                    "part {part} of the path is longer than {LONGEST_PART} bytes"
                )
            }
            Self::EmptyPart { part } => write!(f, "part {part} of the path is empty"),
            Self::Climbs { part } => write!(f, "part {part} of the path is `.` or `..`"),
            Self::Control { at } => {
                write!(f, "the path holds a control character at byte {at}")
            }
            Self::Separator => f.write_str("the part holds a `/`, and is more than one part"),
        }
    }
}

impl std::error::Error for PathError {}

#[cfg(test)]
mod tests {
    use super::{LONGEST, LONGEST_PART, PathError, RepoPath};

    #[test]
    fn a_relative_path_is_read_by_its_parts() {
        let path = RepoPath::new("crates/core/src/lib.rs").expect("a plain path");
        assert_eq!(path.as_str(), "crates/core/src/lib.rs");
        assert_eq!(
            path.parts().collect::<Vec<_>>(),
            ["crates", "core", "src", "lib.rs"]
        );
        assert_eq!(path.name(), Some("lib.rs"));
        assert!(!path.is_root());
    }

    #[test]
    fn the_empty_path_is_the_root_and_has_no_parent_or_name() {
        let root = RepoPath::new("").expect("the root");
        assert_eq!(root, RepoPath::root());
        assert!(root.is_root());
        assert_eq!(root.name(), None);
        assert_eq!(root.parent(), None);
        assert_eq!(root.parts().count(), 0);
    }

    #[test]
    fn a_path_climbs_to_its_parent_and_down_to_a_child() {
        let file = RepoPath::new("src/lib.rs").expect("a plain path");
        let src = file.parent().expect("a file has a folder");
        assert_eq!(src.as_str(), "src");
        assert_eq!(src.parent(), Some(RepoPath::root()));
        assert_eq!(src.child("lib.rs"), Ok(file));
        assert_eq!(RepoPath::root().child("src"), Ok(src));
    }

    #[test]
    fn a_child_must_be_one_plain_part() {
        let root = RepoPath::root();
        assert_eq!(root.child("a/b"), Err(PathError::Separator));
        assert_eq!(root.child(".."), Err(PathError::Climbs { part: 0 }));
        assert_eq!(root.child(""), Err(PathError::EmptyPart { part: 0 }));
    }

    #[test]
    fn a_path_that_leaves_the_root_or_climbs_is_refused() {
        assert_eq!(RepoPath::new("/etc/passwd"), Err(PathError::Absolute));
        assert_eq!(RepoPath::new("a/../b"), Err(PathError::Climbs { part: 1 }));
        assert_eq!(RepoPath::new("./a"), Err(PathError::Climbs { part: 0 }));
        assert_eq!(RepoPath::new("a//b"), Err(PathError::EmptyPart { part: 1 }));
        assert_eq!(RepoPath::new("a/"), Err(PathError::EmptyPart { part: 1 }));
    }

    #[test]
    fn a_path_with_a_control_character_is_refused_where_it_is() {
        assert_eq!(RepoPath::new("a\nb"), Err(PathError::Control { at: 1 }));
        assert_eq!(
            RepoPath::new("src/\u{1b}]8"),
            Err(PathError::Control { at: 4 })
        );
        assert!(RepoPath::new("docs/Résumé ü.md").is_ok());
        assert!(RepoPath::new("odd\\name").is_ok());
    }

    #[test]
    fn a_path_or_a_part_past_its_bound_is_refused() {
        let part = "a".repeat(LONGEST_PART);
        assert!(RepoPath::new(&part).is_ok());
        assert_eq!(
            RepoPath::new(&format!("x/{part}a")),
            Err(PathError::PartTooLong { part: 1 })
        );
        let long = vec!["a"; LONGEST / 2 + 1].join("/");
        assert_eq!(RepoPath::new(&long), Err(PathError::TooLong));
    }
}
