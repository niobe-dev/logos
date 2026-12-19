// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Where the index is kept: the user's cache directory, never a repository.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

/// The directory under the user's cache directory the index is kept in.
const NAME: &str = "logos";

/// The directory the index is kept in, read from the environment `var`
/// gives: `LOGOS_CACHE_DIR` where it is set, else `logos` under
/// `XDG_CACHE_HOME`, else under `~/Library/Caches` on macOS and `~/.cache`
/// elsewhere. A relative value is passed over, as the XDG specification
/// says, since it would name a place under wherever `logos` was run.
pub fn directory(
    var: impl Fn(&str) -> Option<OsString>,
    macos: bool,
) -> Result<PathBuf, CacheError> {
    let absolute = |name: &str| {
        var(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    if let Some(chosen) = absolute("LOGOS_CACHE_DIR") {
        return Ok(chosen);
    }
    if let Some(cache) = absolute("XDG_CACHE_HOME") {
        return Ok(cache.join(NAME));
    }
    let home = absolute("HOME").ok_or(CacheError::NoHome)?;
    Ok(match macos {
        true => home.join("Library/Caches").join(NAME),
        false => home.join(".cache").join(NAME),
    })
}

/// The cache directory of this process's environment.
pub fn of_this_process() -> Result<PathBuf, CacheError> {
    directory(|name| std::env::var_os(name), cfg!(target_os = "macos"))
}

/// Refuses a cache directory inside the repository at `root`, since the
/// index writes nothing in a repository.
pub fn outside(cache: &Path, root: &Path) -> Result<(), CacheError> {
    match cache.starts_with(root) {
        true => Err(CacheError::InsideRepository {
            cache: cache.to_path_buf(),
        }),
        false => Ok(()),
    }
}

/// Why no cache directory could be chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CacheError {
    /// Neither `LOGOS_CACHE_DIR`, `XDG_CACHE_HOME` nor `HOME` names an
    /// absolute directory.
    NoHome,
    /// The directory chosen is inside the repository indexed.
    InsideRepository {
        /// The directory chosen.
        cache: PathBuf,
    },
}

impl fmt::Display for CacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoHome => f.write_str(
                "no cache directory: set LOGOS_CACHE_DIR, XDG_CACHE_HOME or HOME to an absolute path",
            ),
            Self::InsideRepository { cache } => write!(
                f,
                "the cache directory {} is inside the repository, and logos writes nothing there",
                cache.display()
            ),
        }
    }
}

impl std::error::Error for CacheError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn chosen(vars: &[(&str, &str)], macos: bool) -> Result<PathBuf, CacheError> {
        directory(
            |name| {
                vars.iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| OsString::from(value))
            },
            macos,
        )
    }

    #[test]
    fn logos_own_variable_wins_then_xdg_then_the_platforms_place() {
        let all = [
            ("LOGOS_CACHE_DIR", "/chosen"),
            ("XDG_CACHE_HOME", "/xdg"),
            ("HOME", "/home/a"),
        ];
        assert_eq!(chosen(&all, true), Ok(PathBuf::from("/chosen")));
        assert_eq!(chosen(&all[1..], true), Ok(PathBuf::from("/xdg/logos")));
        assert_eq!(
            chosen(&all[2..], true),
            Ok(PathBuf::from("/home/a/Library/Caches/logos"))
        );
        assert_eq!(
            chosen(&all[2..], false),
            Ok(PathBuf::from("/home/a/.cache/logos"))
        );
    }

    #[test]
    fn a_relative_value_is_passed_over() {
        let vars = [
            ("LOGOS_CACHE_DIR", "here"),
            ("XDG_CACHE_HOME", ".cache"),
            ("HOME", "/home/a"),
        ];
        assert_eq!(
            chosen(&vars, false),
            Ok(PathBuf::from("/home/a/.cache/logos"))
        );
        assert_eq!(
            chosen(&[("HOME", "relative")], false),
            Err(CacheError::NoHome)
        );
        assert_eq!(chosen(&[], false), Err(CacheError::NoHome));
    }

    #[test]
    fn a_cache_inside_the_repository_is_refused() {
        assert!(outside(Path::new("/work/repo/.cache"), Path::new("/work/repo")).is_err());
        assert!(outside(Path::new("/work/repo-cache"), Path::new("/work/repo")).is_ok());
        assert!(outside(Path::new("/home/a/.cache/logos"), Path::new("/work/repo")).is_ok());
    }
}
