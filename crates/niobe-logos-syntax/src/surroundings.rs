// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! What a file is placed by beyond its own path: the name of the package
//! whose directory is the repository's root, and the manifests the
//! repository lists — each file a language names its packages in, such as
//! a `package.json`, by the folder holding it and the package it names.
//!
//! A path alone cannot say which package a file is in where a package is
//! wherever its manifest lies, so the place of such a file is worked out
//! from the nearest manifest above it, and what that manifest names is
//! read once for every file below it.

use std::collections::BTreeMap;

use niobe_logos_core::RepoPath;
use niobe_logos_core::sha256::Hasher;

/// A file a language names its packages in, and how the package's name is
/// read from it.
#[derive(Debug, Clone, Copy)]
pub struct Manifest {
    /// The file's name, in whichever folder it lies.
    pub file: &'static str,
    /// The package a manifest's text names, where it names one that can be
    /// read.
    pub package: fn(&str) -> Option<String>,
}

impl Manifest {
    /// Whether the file at `path` is one.
    #[must_use]
    pub fn is(&self, path: &RepoPath) -> bool {
        file_name(path) == self.file
    }
}

/// The root package's name and the manifests a repository lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Surroundings {
    root_package: String,
    /// What each manifest names, by its file's name and the folder holding
    /// it, the root being the empty folder.
    manifests: BTreeMap<(String, String), Option<String>>,
}

impl Surroundings {
    /// A repository whose root directory is the package `root_package`,
    /// with no manifest listed yet.
    #[must_use]
    pub fn new(root_package: &str) -> Self {
        Self {
            root_package: root_package.to_owned(),
            manifests: BTreeMap::new(),
        }
    }

    /// Keeps the manifest at `path`, naming `package` where it names one
    /// that can be read.
    pub fn add(&mut self, path: &RepoPath, package: Option<String>) {
        self.manifests.insert(
            (file_name(path).to_owned(), folder(path).to_owned()),
            package,
        );
    }

    /// The package a file directly under the repository's root is read as
    /// part of, where no manifest says otherwise.
    #[must_use]
    pub fn root_package(&self) -> &str {
        &self.root_package
    }

    /// The nearest manifest `file` in a folder holding `path`: that folder,
    /// the root being the empty one, and the package it names, where it
    /// names one that can be read.
    #[must_use]
    pub fn nearest(&self, path: &RepoPath, file: &str) -> Option<(&str, Option<&str>)> {
        let text = path.as_str();
        let mut end = text.len();
        while let Some(slash) = text.get(..end).and_then(|above| above.rfind('/')) {
            end = slash;
            if let Some(found) = self.lookup(file, text.get(..end).unwrap_or_default()) {
                return Some(found);
            }
        }
        self.lookup(file, "")
    }

    /// The manifest `file` in `folder`, the root being the empty one, where
    /// one is listed there: the package it names, where it names one that
    /// can be read.
    #[must_use]
    pub fn at(&self, folder: &str, file: &str) -> Option<Option<&str>> {
        self.lookup(file, folder).map(|(_, package)| package)
    }

    /// The folders holding a manifest `file`, in order, the root being the
    /// empty one.
    pub fn holding(&self, file: &str) -> impl Iterator<Item = &str> {
        self.manifests
            .keys()
            .filter(move |(name, _)| name == file)
            .map(|(_, folder)| folder.as_str())
    }

    fn lookup(&self, file: &str, folder: &str) -> Option<(&str, Option<&str>)> {
        self.manifests
            .get_key_value(&(file.to_owned(), folder.to_owned()))
            .map(|((_, folder), package)| (folder.as_str(), package.as_deref()))
    }

    /// Everything a file is placed by, written so that two surroundings
    /// that would place some file apart are keyed apart: the root
    /// package's name where no manifest is listed, and otherwise a hash of
    /// it and every manifest with what it names.
    #[must_use]
    pub fn key(&self) -> String {
        if self.manifests.is_empty() {
            return self.root_package.clone();
        }
        let mut hasher = Hasher::new();
        let mut field = |text: &str| {
            hasher.update(&(text.len() as u64).to_le_bytes());
            hasher.update(text.as_bytes());
        };
        field(&self.root_package);
        for ((file, folder), package) in &self.manifests {
            field(file);
            field(folder);
            match package {
                Some(package) => field(package),
                None => field("\u{0}"),
            }
        }
        hasher.finish().to_string()
    }
}

/// Whether `text` can be a symbol's package: not empty, and no space or
/// control character in it.
pub(crate) fn is_field(text: &str) -> bool {
    !text.is_empty() && !text.chars().any(|c| c == ' ' || c.is_control())
}

/// The last name of `path`.
fn file_name(path: &RepoPath) -> &str {
    let text = path.as_str();
    text.rsplit_once('/').map_or(text, |(_, name)| name)
}

/// The folder holding `path`, the root being the empty one.
fn folder(path: &RepoPath) -> &str {
    path.as_str()
        .rsplit_once('/')
        .map_or("", |(folder, _)| folder)
}

#[cfg(test)]
mod tests {
    use niobe_logos_core::RepoPath;

    use super::{Manifest, Surroundings};

    fn path(text: &str) -> RepoPath {
        RepoPath::new(text).expect("a test path")
    }

    #[test]
    fn a_file_is_in_the_package_of_the_nearest_manifest_above_it() {
        let mut around = Surroundings::new("repo");
        around.add(&path("package.json"), Some("root".to_owned()));
        around.add(
            &path("packages/a/package.json"),
            Some("@scope/a".to_owned()),
        );
        around.add(&path("packages/b/package.json"), None);
        let nearest = |text: &str| around.nearest(&path(text), "package.json");
        assert_eq!(
            nearest("packages/a/src/x.ts"),
            Some(("packages/a", Some("@scope/a")))
        );
        assert_eq!(
            nearest("packages/b/src/inner/y.ts"),
            Some(("packages/b", None))
        );
        assert_eq!(nearest("packages/ab/z.ts"), Some(("", Some("root"))));
        assert_eq!(nearest("top.ts"), Some(("", Some("root"))));
        assert_eq!(around.nearest(&path("x.ts"), "Cargo.toml"), None);
        assert!(
            !Manifest {
                file: "package.json",
                package: |_| None
            }
            .is(&path("a/xpackage.json"))
        );
    }

    #[test]
    fn surroundings_that_place_a_file_apart_are_keyed_apart() {
        let mut one = Surroundings::new("repo");
        let two = Surroundings::new("repo");
        assert_eq!(one.key(), two.key());
        one.add(&path("a/package.json"), Some("b".to_owned()));
        let mut three = Surroundings::new("repo");
        three.add(&path("a/package.json"), None);
        let mut four = Surroundings::new("repo");
        four.add(&path("ab/package.json"), None);
        let keys = [
            one.key(),
            two.key(),
            three.key(),
            four.key(),
            Surroundings::new("rep").key(),
        ];
        for (at, key) in keys.iter().enumerate() {
            assert!(
                keys.iter().skip(at + 1).all(|other| other != key),
                "{keys:?}"
            );
        }
    }
}
