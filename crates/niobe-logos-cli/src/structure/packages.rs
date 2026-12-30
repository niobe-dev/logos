// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The packages a repository is laid out in, read from the manifests that
//! name them and never by running one: `[package]` of a `Cargo.toml`, a
//! `package.json`, `[project]` of a `pyproject.toml` and the module line of
//! a `go.mod`, each with the description it carries, where it carries one.

use std::collections::BTreeMap;

use niobe_logos_core::RepoPath;
use toml::de::{DeTable, DeValue};

/// The most manifests read, the ones nearest the root first.
const MOST: usize = 500;

/// A package: the folder its manifest is in, and what the manifest says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    /// The folder.
    pub at: RepoPath,
    /// Its name.
    pub name: String,
    /// What it is for, by its description.
    pub purpose: Option<String>,
}

/// The packages the manifests among `listed` name, ordered by their
/// folders, each manifest read with `read`, which answers `None` for a file
/// that cannot be read. A folder of two manifests is the package of the
/// first that names one, a `Cargo.toml` before the others.
pub fn read(listed: &[RepoPath], read: impl Fn(&RepoPath) -> Option<String>) -> Vec<Package> {
    let mut manifests: Vec<(usize, &RepoPath, Kind)> = listed
        .iter()
        .filter_map(|path| Some((path.parts().count(), path, Kind::of(path.name()?)?)))
        .collect();
    manifests.sort_by_key(|(deep, path, kind)| (*deep, *kind, path.as_str()));
    let mut packages: BTreeMap<RepoPath, Package> = BTreeMap::new();
    for (_, path, kind) in manifests.into_iter().take(MOST) {
        let Some(at) = path.parent() else { continue };
        if packages.contains_key(&at) {
            continue;
        }
        if let Some((name, purpose)) = read(path).and_then(|text| kind.named(&text)) {
            packages.insert(at.clone(), Package { at, name, purpose });
        }
    }
    packages.into_values().collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Cargo,
    Node,
    Python,
    Go,
}

impl Kind {
    fn of(name: &str) -> Option<Self> {
        match name {
            "Cargo.toml" => Some(Self::Cargo),
            "package.json" => Some(Self::Node),
            "pyproject.toml" => Some(Self::Python),
            "go.mod" => Some(Self::Go),
            _ => None,
        }
    }

    /// The package's name and description in `text`.
    fn named(self, text: &str) -> Option<(String, Option<String>)> {
        let (name, purpose) = match self {
            Self::Cargo => in_table(text, "package")?,
            Self::Python => in_table(text, "project")?,
            Self::Node => {
                let value: serde_json::Value = serde_json::from_str(text).ok()?;
                let field = |key: &str| value.get(key)?.as_str().map(str::to_owned);
                (field("name")?, field("description"))
            }
            Self::Go => {
                let module = text
                    .lines()
                    .find_map(|line| line.trim().strip_prefix("module "))?
                    .trim()
                    .trim_matches('"');
                (module.rsplit('/').next()?.to_owned(), None)
            }
        };
        let name = one_line(&name).filter(|name| !name.is_empty())?;
        Some((name, purpose.as_deref().and_then(one_line)))
    }
}

/// `name` and `description` of the table `named` of a TOML manifest.
fn in_table(text: &str, named: &str) -> Option<(String, Option<String>)> {
    let manifest = DeTable::parse(text).ok()?;
    let DeValue::Table(table) = manifest.get_ref().get(named)?.get_ref() else {
        return None;
    };
    let field = |key: &str| match table.get(key)?.get_ref() {
        DeValue::String(text) => Some(text.to_string()),
        _ => None,
    };
    Some((field("name")?, field("description")))
}

/// `text` as one line, its runs of white space and controls each a space.
fn one_line(text: &str) -> Option<String> {
    let line = text
        .split(|character: char| character.is_whitespace() || character.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (!line.is_empty()).then_some(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_manifest_names_its_folder_with_what_it_is_for() {
        let files = [
            ("Cargo.toml", "[workspace]\nmembers = [\"a\"]\n"),
            (
                "a/Cargo.toml",
                "[package]\nname = \"alpha\"\ndescription = \"\"\"Reads\n  things.\"\"\"\n",
            ),
            (
                "b/package.json",
                "{\"name\": \"@x/beta\", \"description\": \"Draws.\"}",
            ),
            ("c/pyproject.toml", "[project]\nname = \"gamma\"\n"),
            (
                "d/go.mod",
                "// said\nmodule example.com/x/delta\n\ngo 1.24\n",
            ),
            ("e/package.json", "not json"),
        ];
        let listed: Vec<RepoPath> = files
            .iter()
            .map(|(path, _)| RepoPath::new(path).expect("a path"))
            .collect();
        let packages = read(&listed, |path| {
            files
                .iter()
                .find(|(named, _)| *named == path.as_str())
                .map(|(_, text)| (*text).to_owned())
        });
        let said: Vec<(&str, &str, Option<&str>)> = packages
            .iter()
            .map(|one| (one.at.as_str(), one.name.as_str(), one.purpose.as_deref()))
            .collect();
        assert_eq!(
            said,
            [
                ("a", "alpha", Some("Reads things.")),
                ("b", "@x/beta", Some("Draws.")),
                ("c", "gamma", None),
                ("d", "delta", None),
            ]
        );
    }
}
