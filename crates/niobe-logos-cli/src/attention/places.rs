// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The places in the repository a tool call worked on, read off its
//! arguments: a read's lines, an edit's new text, a file written, a search's
//! folder, and every path a shell command names that git lists — each as the
//! narrowest part holding its lines where the call says which, else the
//! file or the folder.
//!
//! A path is read from the root the session ran in, or as an absolute path
//! under it; one outside the repository, or one git does not list, is no
//! place. An edit's lines are found where its new text is in the file now,
//! the first time it is; where it is not, the edit is the file's.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use niobe_logos_core::{NodeId, RepoPath};
use niobe_logos_index::{AttentionPlace, Index, Snapshot};
use niobe_logos_repo::Root;
use niobe_logos_syntax::FileItems;
use serde_json::Value;

use super::Call;

/// The most bytes of a file read to find an edit's lines in.
const LONGEST_FILE: u64 = 16 * 1024 * 1024;

/// The most places one shell command is read for.
const MOST_PER_COMMAND: usize = 64;

/// What places are read against: the files git lists and the folders
/// holding them, and the parts of each file read.
pub struct Placer<'a> {
    root: &'a Path,
    files: HashSet<&'a str>,
    folders: HashSet<String>,
    snapshot: &'a Snapshot,
    index: &'a Index,
    reader: Option<Root>,
    items: HashMap<String, Option<FileItems>>,
}

impl<'a> Placer<'a> {
    /// Places read against the files of `listed` at `root`, the parts of
    /// those `snapshot` holds read back from `index`.
    pub fn new(
        root: &'a Path,
        listed: &'a [RepoPath],
        snapshot: &'a Snapshot,
        index: &'a Index,
    ) -> Self {
        let files: HashSet<&str> = listed.iter().map(RepoPath::as_str).collect();
        let mut folders: HashSet<String> = HashSet::from([String::new()]);
        for file in &files {
            let mut at = *file;
            while let Some((folder, _)) = at.rsplit_once('/') {
                if !folders.insert(folder.to_owned()) {
                    break;
                }
                at = folder;
            }
        }
        Self {
            root,
            files,
            folders,
            snapshot,
            index,
            reader: Root::open(root).ok(),
            items: HashMap::new(),
        }
    }

    /// The places `call` worked on, a place once.
    pub fn places(&mut self, call: &Call) -> Vec<AttentionPlace> {
        let input = &call.input;
        let text = |key: &str| input.get(key).and_then(Value::as_str);
        let mut found: Vec<AttentionPlace> = Vec::new();
        match call.tool.as_str() {
            "Read" => {
                if let Some(file) = text("file_path").and_then(|path| self.file(path)) {
                    let first = input.get("offset").and_then(Value::as_u64);
                    let limit = input.get("limit").and_then(Value::as_u64);
                    let lines = first.zip(limit).map(|(first, limit)| {
                        let first = first.max(1);
                        (first, first.saturating_add(limit.saturating_sub(1)))
                    });
                    found.push(self.within(&file, lines));
                }
            }
            "Edit" => {
                if let Some(file) = text("file_path").and_then(|path| self.file(path)) {
                    let lines = text("new_string").and_then(|new| self.lines_of(&file, new));
                    found.push(self.within(&file, lines));
                }
            }
            "MultiEdit" => {
                if let Some(file) = text("file_path").and_then(|path| self.file(path)) {
                    let edits = input.get("edits").and_then(Value::as_array);
                    for edit in edits.into_iter().flatten() {
                        let new = edit.get("new_string").and_then(Value::as_str);
                        let lines = new.and_then(|new| self.lines_of(&file, new));
                        found.push(self.within(&file, lines));
                    }
                }
            }
            "Write" | "NotebookEdit" | "NotebookRead" => {
                let path = text("file_path").or_else(|| text("notebook_path"));
                if let Some(file) = path.and_then(|path| self.file(path)) {
                    found.push(self.within(&file, None));
                }
            }
            "Grep" | "Glob" | "LS" => {
                let place = text("path").map_or(Some(String::new()), |path| self.any(path));
                if let Some(place) = place {
                    found.push(self.within(&place, None));
                }
            }
            "Bash" => {
                for word in text("command").map(words).into_iter().flatten() {
                    if found.len() >= MOST_PER_COMMAND {
                        break;
                    }
                    if let Some(place) = self.any(word) {
                        found.push(self.within(&place, None));
                    }
                }
            }
            _ => {}
        }
        let mut seen = HashSet::new();
        found.retain(|place| seen.insert(place.node.clone()));
        found
    }

    /// The narrowest part of `file` holding `lines`, else `file` itself.
    fn within(&mut self, file: &str, lines: Option<(u64, u64)>) -> AttentionPlace {
        let part = lines.and_then(|(first, last)| {
            let first = usize::try_from(first).ok()?;
            let last = usize::try_from(last).ok()?;
            let items = self.items_of(file)?;
            items
                .narrowest(first, last)
                .map(|item| NodeId::from(item.symbol().clone()).to_string())
        });
        AttentionPlace {
            node: part.unwrap_or_else(|| file.to_owned()),
            file: file.to_owned(),
        }
    }

    /// The parts of `file` the snapshot holds, read back once.
    fn items_of(&mut self, file: &str) -> Option<&FileItems> {
        if !self.items.contains_key(file) {
            let read = self
                .snapshot
                .files
                .iter()
                .find(|indexed| indexed.path.as_str() == file)
                .and_then(|indexed| {
                    self.index
                        .stored(&indexed.content, &indexed.parser, &indexed.place)
                        .ok()
                        .flatten()
                })
                .and_then(|stored| FileItems::decode(&stored).ok());
            self.items.insert(file.to_owned(), read);
        }
        self.items.get(file).and_then(Option::as_ref)
    }

    /// The lines `new` takes in `file` now, where it is there.
    fn lines_of(&self, file: &str, new: &str) -> Option<(u64, u64)> {
        if new.is_empty() {
            return None;
        }
        let path = RepoPath::new(file).ok()?;
        let text = self.reader.as_ref()?.read_text(&path, LONGEST_FILE).ok()?;
        let at = text.find(new)?;
        let first = text[..at].matches('\n').count() + 1;
        let last = first + new.trim_end_matches('\n').matches('\n').count();
        Some((u64::try_from(first).ok()?, u64::try_from(last).ok()?))
    }

    /// The file git lists that `written` names, from the repository's
    /// root.
    pub fn file(&self, written: &str) -> Option<String> {
        self.inside(written)
            .filter(|path| self.files.contains(path.as_str()))
    }

    /// The file or folder git lists that `written` names.
    fn any(&self, written: &str) -> Option<String> {
        self.inside(written).filter(|path| {
            self.files.contains(path.as_str()) || self.folders.contains(path.as_str())
        })
    }

    /// `written` as a path from the root, read from it or as an absolute
    /// path under it; `None` where it leads out of the repository.
    fn inside(&self, written: &str) -> Option<String> {
        let written = trimmed(written);
        let relative = match written.strip_prefix('/') {
            Some(_) => {
                let root = self.root.to_str()?;
                let rest = written.strip_prefix(root)?;
                if !rest.is_empty() && !rest.starts_with('/') {
                    return None;
                }
                rest
            }
            None => written,
        };
        let mut parts: Vec<&str> = Vec::new();
        for part in relative.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    parts.pop()?;
                }
                name => parts.push(name),
            }
        }
        Some(parts.join("/"))
    }
}

/// A path as a command or a tool writes it, without the quotes, the line and
/// column after it or the slash that ends a folder.
fn trimmed(written: &str) -> &str {
    let written = written.trim_matches(|c| matches!(c, '\'' | '"' | '`' | ',' | ':' | ';'));
    let mut at = written;
    for _ in 0..2 {
        if let Some((before, after)) = at.rsplit_once(':')
            && !after.is_empty()
            && after.bytes().all(|byte| byte.is_ascii_digit())
        {
            at = before;
        }
    }
    let at = at.trim_end_matches('/');
    if at.is_empty() && written.starts_with('/') {
        "/"
    } else {
        at
    }
}

/// The words of a shell command that may be paths.
fn words(command: &str) -> impl Iterator<Item = &str> {
    command
        .split(|c: char| {
            c.is_whitespace()
                || matches!(c, ';' | '|' | '&' | '(' | ')' | '<' | '>' | '=' | '{' | '}')
        })
        .filter(|word| !word.is_empty() && !word.starts_with('-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_loses_its_quotes_its_line_and_column_and_its_closing_slash() {
        assert_eq!(trimmed("'src/a.rs'"), "src/a.rs");
        assert_eq!(trimmed("src/a.rs:12"), "src/a.rs");
        assert_eq!(trimmed("src/a.rs:12:5"), "src/a.rs");
        assert_eq!(trimmed("src/"), "src");
        assert_eq!(trimmed("src/a.rs:x"), "src/a.rs:x");
    }

    #[test]
    fn a_commands_words_are_split_where_the_shell_splits_them_and_flags_left_out() {
        let found: Vec<&str> = words("cd src && grep -n area report.py|head -3 >out.txt").collect();
        assert_eq!(
            found,
            ["cd", "src", "grep", "area", "report.py", "head", "out.txt"]
        );
    }
}
