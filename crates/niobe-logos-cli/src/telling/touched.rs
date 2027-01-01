// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Which files of a repository a tool call is about to open: the one a
//! file tool names, and every one a shell command names, since most files
//! an agent reads and edits it reads and edits through its shell.
//!
//! A command is not run or understood here: a word of it that is a file is
//! a file it opens. What that takes for opened and is not — a path in a
//! commit's message — costs the text of a decision said early, and what it
//! misses — a file a glob or a variable names — is said at the next call
//! that names it.

use std::path::{Path, PathBuf};

use niobe_logos_core::RepoPath;
use serde::Deserialize;

use super::prepared::{self, Prepared};
use crate::Failure;

/// The most of a command read.
const COMMAND_MOST: usize = 64 * 1024;

/// The most words of a command that read as a file's path looked for on
/// the disk.
const WORDS_MOST: usize = 512;

/// The most of its other words looked for, such as the `Makefile` of
/// `cat Makefile`: most of a command's words are these, and none is a file.
const BARE_MOST: usize = 128;

/// The most files one call is taken to open.
const FILES_MOST: usize = 16;

/// A tool call's arguments, as much of them as names a file.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub(super) struct Arguments {
    file_path: Option<PathBuf>,
    notebook_path: Option<PathBuf>,
    path: Option<PathBuf>,
    command: Option<String>,
}

/// The files of one repository a call is about to open.
pub(super) struct Opened {
    /// The repository's root.
    pub(super) root: PathBuf,
    pub(super) prepared: Prepared,
    /// Each file, from the root.
    pub(super) files: Vec<String>,
}

/// What the call of `tool` with `arguments`, made in `cwd`, is about to
/// open; none where that is nothing in a repository decisions were prepared
/// for. Of a command naming files of two repositories, the first's.
pub(super) fn opened(
    cache: &Path,
    tool: &str,
    arguments: &Arguments,
    cwd: &Path,
) -> Result<Option<Opened>, Failure> {
    let (mut named, unplaced) = match tool {
        "Read" | "Edit" | "Write" => (file(arguments.file_path.as_deref(), cwd), Vec::new()),
        "NotebookEdit" => (file(arguments.notebook_path.as_deref(), cwd), Vec::new()),
        "Grep" => (
            file(arguments.path.as_deref(), cwd)
                .into_iter()
                .filter(|path| path.is_file())
                .collect(),
            Vec::new(),
        ),
        "Bash" => in_command(arguments.command.as_deref().unwrap_or_default(), cwd),
        _ => return Ok(None),
    };
    named.truncate(FILES_MOST);
    let mut roots = named.iter().filter_map(|path| {
        let path = resolved(path)?;
        let root = root_of(cache, path.parent()?)?;
        Some((root, path))
    });
    let (root, mut paths) = match roots.next() {
        Some((root, path)) => {
            let mut paths = vec![path];
            paths.extend(
                roots
                    .filter(|(other, _)| *other == root)
                    .map(|(_, path)| path),
            );
            (root, paths)
        }
        None if unplaced.is_empty() => return Ok(None),
        None => match cwd.canonicalize().ok().and_then(|cwd| root_of(cache, &cwd)) {
            Some(root) => (root, Vec::new()),
            None => return Ok(None),
        },
    };
    let Some(prepared) = Prepared::read(&prepared::directory(cache, &root))? else {
        return Ok(None);
    };
    let mut files: Vec<String> = paths
        .drain(..)
        .filter_map(|path| {
            let inside = path.strip_prefix(&root).ok()?.to_str()?;
            RepoPath::new(inside)
                .ok()
                .map(|path| path.as_str().to_owned())
        })
        .collect();
    files.extend(unplaced.iter().filter_map(|word| prepared.only_file(word)));
    files.sort();
    files.dedup();
    files.truncate(FILES_MOST);
    Ok((!files.is_empty()).then_some(Opened {
        root,
        prepared,
        files,
    }))
}

fn file(path: Option<&Path>, cwd: &Path) -> Vec<PathBuf> {
    path.map(|path| cwd.join(path)).into_iter().collect()
}

/// `path` with every link on the way followed, as the root decisions were
/// prepared under was; a file not there yet by the folder it will be in.
fn resolved(path: &Path) -> Option<PathBuf> {
    path.canonicalize().ok().or_else(|| {
        let folder = path.parent()?.canonicalize().ok()?;
        Some(folder.join(path.file_name()?))
    })
}

/// The root, at or above `folder`, decisions were prepared for: none past
/// a repository of its own on the way, whose files are not this one's.
fn root_of(cache: &Path, folder: &Path) -> Option<PathBuf> {
    for above in folder.ancestors() {
        if prepared::directory(cache, above)
            .join(prepared::FILE)
            .is_file()
        {
            return Some(above.to_path_buf());
        }
        if above.join(".git").exists() {
            return None;
        }
    }
    None
}

/// The files `command` names, run in `cwd`, and the words of it that read
/// as a file's path and are none from there: a command that changed
/// directory in a way not followed here, or an earlier one that did.
fn in_command(command: &str, cwd: &Path) -> (Vec<PathBuf>, Vec<String>) {
    let end = command.floor_char_boundary(COMMAND_MOST);
    let mut folder = cwd.to_path_buf();
    let mut files = Vec::new();
    let mut unplaced = Vec::new();
    let mut after_cd = false;
    let words = command[..end]
        .split(separates)
        .filter(|word| !word.is_empty());
    let (mut looked, mut bare) = (0_usize, 0_usize);
    for word in words {
        if std::mem::replace(&mut after_cd, word == "cd") {
            let to = folder.join(word);
            if to.is_dir() {
                folder = to;
            }
            continue;
        }
        let path = reads_as_file(word);
        let (count, most) = match path {
            true => (&mut looked, WORDS_MOST),
            false => (&mut bare, BARE_MOST),
        };
        *count = count.saturating_add(1);
        if *count > most {
            continue;
        }
        match [folder.join(word), cwd.join(word)]
            .into_iter()
            .find(|path| path.is_file())
        {
            Some(path) => files.push(path),
            None if path => unplaced.push(word.trim_start_matches("./").to_owned()),
            None => {}
        }
    }
    (files, unplaced)
}

/// Whether `character` ends a word: what a shell ends one at, and what
/// stands around a path in a script handed to another program or in
/// `<path>:<line>` and `<commit>:<path>`.
const fn separates(character: char) -> bool {
    character.is_ascii_whitespace()
        || matches!(
            character,
            ';' | '|'
                | '&'
                | '<'
                | '>'
                | '('
                | ')'
                | '\''
                | '"'
                | '`'
                | '='
                | ':'
                | ','
                | '{'
                | '}'
        )
}

/// Whether `word` could be a file's path: it holds a folder or an
/// extension, and opens no flag.
fn reads_as_file(word: &str) -> bool {
    !word.starts_with('-') && word.contains(['/', '.']) && word.chars().any(char::is_alphanumeric)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unplaced(command: &str) -> Vec<String> {
        in_command(command, Path::new("/nowhere")).1
    }

    #[test]
    fn the_words_that_could_be_a_files_path_are_taken_out_of_a_command() {
        assert_eq!(
            unplaced("sed -n '1,20p' ./src/a.rs | grep -v x.y > out/b.txt"),
            ["src/a.rs", "x.y", "out/b.txt"]
        );
        assert_eq!(unplaced("git show HEAD:src/a.rs"), ["src/a.rs"]);
        assert_eq!(unplaced("rg size src/a.rs:12"), ["src/a.rs"]);
        assert_eq!(unplaced("x=\"$(cat src/a.rs)\""), ["src/a.rs"]);
        assert_eq!(unplaced("cargo test -- --nocapture .. ."), [""; 0]);
    }

    #[test]
    fn a_command_of_any_length_or_of_half_a_character_is_read_to_a_bound() {
        let long = "src/a.rs ".repeat(100_000);
        assert_eq!(unplaced(&long).len(), WORDS_MOST);
        let wide = "字".repeat(COMMAND_MOST);
        assert_eq!(unplaced(&wide), [""; 0]);
    }
}
