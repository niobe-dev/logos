// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The languages a user added to the ones Logos is built with: each a
//! description and the WebAssembly build of its grammar, in the `languages`
//! directory under the user's config directory, never a repository's.
//!
//! The directory is the user's own, so a repository can neither add a
//! language nor change how one is read. Each description is read only where
//! it is a regular file of at most [`DESCRIPTION_MOST`] bytes, and its
//! grammar of at most [`GRAMMAR_MOST`], neither through a link, so a FIFO or a
//! device is refused rather than waited on; at most [`MOST_FILES`]
//! descriptions are read, in the order of their names.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

use niobe_logos_core::RepoPath;
use niobe_logos_repo::Root;
use niobe_logos_syntax::{Described, Description};

/// The directory under the user's config directory Logos's files are in.
const NAME: &str = "logos";

/// The directory under it the languages are in.
pub const LANGUAGES: &str = "languages";

/// The most descriptions read.
pub const MOST_FILES: usize = 64;

/// The largest description read, in bytes.
pub const DESCRIPTION_MOST: u64 = 1024 * 1024;

/// The largest grammar read, in bytes: far more than a published grammar's
/// WebAssembly, the largest of which is a few mebibytes.
pub const GRAMMAR_MOST: u64 = 64 * 1024 * 1024;

/// The user's config directory, read from the environment `var` gives:
/// `LOGOS_CONFIG_DIR` where it is set, else `logos` under
/// `XDG_CONFIG_HOME`, else `~/.config/logos` on every platform, where a
/// file a person edits is looked for. A relative value is passed over, as
/// the XDG specification says.
pub fn directory(var: impl Fn(&str) -> Option<OsString>) -> Result<PathBuf, ConfigError> {
    let absolute = |name: &str| {
        var(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    if let Some(chosen) = absolute("LOGOS_CONFIG_DIR") {
        return Ok(chosen);
    }
    if let Some(config) = absolute("XDG_CONFIG_HOME") {
        return Ok(config.join(NAME));
    }
    let home = absolute("HOME").ok_or(ConfigError::NoHome)?;
    Ok(home.join(".config").join(NAME))
}

/// The config directory of this process's environment.
pub fn of_this_process() -> Result<PathBuf, ConfigError> {
    directory(|name| std::env::var_os(name))
}

/// Why no config directory could be chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// Neither `LOGOS_CONFIG_DIR`, `XDG_CONFIG_HOME` nor `HOME` names an
    /// absolute directory.
    NoHome,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoHome => f.write_str(
                "no config directory: set LOGOS_CONFIG_DIR, XDG_CONFIG_HOME or HOME to an absolute path",
            ),
        }
    }
}

impl std::error::Error for ConfigError {}

/// The languages read from a directory, and the files that were not.
#[derive(Debug, Default)]
pub struct Read {
    /// Each language, beside the name of the file describing it, in the
    /// order of their names.
    pub described: Vec<(String, Described)>,
    /// Each file not read as a language, by its name, and why.
    pub refused: Vec<(String, String)>,
}

/// The languages described in `directory`: every `.toml` file in it, read
/// as a description, with the grammar it names beside it. A directory that
/// is not there describes none.
#[must_use]
pub fn read(directory: &Path) -> Read {
    let mut read = Read::default();
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return read,
        Err(error) => {
            read.refused.push((
                String::new(),
                format!("the directory cannot be listed: {error}"),
            ));
            return read;
        }
    };
    let mut names: Vec<OsString> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.file_name())
        .filter(|name| name.as_encoded_bytes().ends_with(b".toml"))
        .collect();
    names.sort();
    if names.len() > MOST_FILES {
        read.refused.push((
            String::new(),
            format!(
                "{} descriptions, of which the first {MOST_FILES} by name are read",
                names.len()
            ),
        ));
        names.truncate(MOST_FILES);
    }
    let root = match Root::open(directory) {
        Ok(root) => root,
        Err(error) => {
            read.refused.push((
                String::new(),
                format!("the directory cannot be opened: {error}"),
            ));
            return read;
        }
    };
    for name in names {
        let shown = name.to_string_lossy().into_owned();
        match one(&root, &name) {
            Ok(language) => read.described.push((shown, language)),
            Err(why) => read.refused.push((shown, why)),
        }
    }
    read
}

/// The language the file `name` in `root` describes.
fn one(root: &Root, name: &OsString) -> Result<Described, String> {
    let path = name
        .to_str()
        .and_then(|name| RepoPath::new(name).ok())
        .ok_or_else(|| "the name is not a plain UTF-8 file name".to_owned())?;
    let text = root
        .read_text(&path, DESCRIPTION_MOST)
        .map_err(|error| error.why().to_string())?;
    let description = Description::parse(&text).map_err(|error| error.to_string())?;
    let grammar_path = RepoPath::new(description.grammar())
        .map_err(|_| "the grammar's name is not a plain file name".to_owned())?;
    let grammar = root
        .read(&grammar_path, GRAMMAR_MOST)
        .map_err(|error| format!("the grammar {error}"))?;
    Ok(Described::new(description, grammar))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chosen(vars: &[(&str, &str)]) -> Result<PathBuf, ConfigError> {
        directory(|name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        })
    }

    #[test]
    fn logos_own_variable_wins_then_xdg_then_the_home_directorys_config() {
        let all = [
            ("LOGOS_CONFIG_DIR", "/chosen"),
            ("XDG_CONFIG_HOME", "/xdg"),
            ("HOME", "/home/a"),
        ];
        assert_eq!(chosen(&all), Ok(PathBuf::from("/chosen")));
        assert_eq!(chosen(&all[1..]), Ok(PathBuf::from("/xdg/logos")));
        assert_eq!(
            chosen(&all[2..]),
            Ok(PathBuf::from("/home/a/.config/logos"))
        );
    }

    #[test]
    fn a_relative_value_is_passed_over() {
        let vars = [
            ("LOGOS_CONFIG_DIR", "here"),
            ("XDG_CONFIG_HOME", ".config"),
            ("HOME", "/home/a"),
        ];
        assert_eq!(chosen(&vars), Ok(PathBuf::from("/home/a/.config/logos")));
        assert_eq!(chosen(&[("HOME", "relative")]), Err(ConfigError::NoHome));
        assert_eq!(chosen(&[]), Err(ConfigError::NoHome));
    }

    #[test]
    fn a_directory_that_is_not_there_describes_no_language() {
        let read = read(Path::new("/nonexistent/logos/languages"));
        assert!(read.described.is_empty());
        assert!(read.refused.is_empty());
    }
}
