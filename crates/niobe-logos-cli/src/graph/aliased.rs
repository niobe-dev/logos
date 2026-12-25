// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! An import that names no path from its file's folder joined to the file
//! it names, best effort, through an alias or a workspace package's name.
//!
//! An alias is read for the files of its scope's folder and every folder
//! under it. The scopes holding the importing file are tried from the
//! nearest out to the root; in each, an exact pattern is the specifier's
//! before any with a `*`, and of those the one with the longest part before
//! the `*` that fits, ties going to the first read, as TypeScript picks
//! one. Only that pattern's targets are tried there, in order, each made a
//! file as a relative import's path is: itself, the `.ts` a `.js` is
//! compiled from, with an extension after it, or its folder's `index`. A
//! scope whose pattern reaches no file leaves the specifier to the next.
//!
//! A specifier no alias makes a file of is a workspace package's where its
//! first part, or its first two where the first is a scope's `@name`, is
//! the name one `package.json` listed gives: what follows is a path in the
//! manifest's folder, or in its `src`, and the package alone its `index`.
//! A name two manifests give names neither. What a manifest's `exports`,
//! `main` or `module` say the package is is not read.

use std::collections::{HashMap, HashSet};

use niobe_logos_core::RepoPath;
use niobe_logos_index::{ImportAlias, PackageFile};
use niobe_logos_syntax::Rule;

use super::file_at;

/// The aliases and workspace packages an import may name a file through.
#[derive(Debug, Default)]
pub(super) struct Aliased<'a> {
    by_scope: HashMap<&'a str, Scope<'a>>,
    packages: HashMap<&'a str, Option<String>>,
}

/// The aliases of one scope, looked up by pattern and by what comes
/// before a pattern's `*`, so that an import tries the few patterns that
/// can fit it rather than every pattern the scope holds.
#[derive(Debug, Default)]
struct Scope<'a> {
    /// Each pattern's aliases, one for each of its targets, in the order
    /// read.
    by_pattern: HashMap<&'a str, Vec<&'a ImportAlias>>,
    /// The aliases whose pattern has a `*`, by what comes before it, in
    /// the order read.
    by_before: HashMap<&'a str, Vec<&'a ImportAlias>>,
    /// How long what comes before a `*` is in any of them, the longest
    /// first.
    lengths: Vec<usize>,
}

impl<'a> Scope<'a> {
    fn add(&mut self, alias: &'a ImportAlias) {
        let pattern = alias.pattern.as_str();
        self.by_pattern.entry(pattern).or_default().push(alias);
        if let Some((before, _)) = pattern.split_once('*') {
            self.by_before.entry(before).or_default().push(alias);
            if let Err(at) = self.lengths.binary_search_by(|one| before.len().cmp(one)) {
                self.lengths.insert(at, before.len());
            }
        }
    }

    /// The pattern that is `specifier`'s, and what its `*` stands for: an
    /// exact one before any with a `*`, and of those the one with the
    /// longest part before the `*` that fits, ties going to the first read.
    fn best(&self, specifier: &'a str) -> Option<(&'a str, &'a str)> {
        if let Some((pattern, _)) = self.by_pattern.get_key_value(specifier) {
            return Some((pattern, ""));
        }
        self.lengths
            .iter()
            .filter_map(|&length| specifier.get(..length))
            .filter_map(|before| self.by_before.get(before))
            .find_map(|aliases| {
                aliases.iter().find_map(|alias| {
                    matched(&alias.pattern, specifier).map(|star| (alias.pattern.as_str(), star))
                })
            })
    }
}

impl<'a> Aliased<'a> {
    /// The aliases read, by scope in the order read, and the packages the
    /// `package.json` files among `manifests` name.
    pub(super) fn of(aliases: &'a [ImportAlias], manifests: &'a [PackageFile]) -> Self {
        let mut by_scope: HashMap<&str, Scope<'_>> = HashMap::new();
        for alias in aliases {
            by_scope.entry(alias.scope.as_str()).or_default().add(alias);
        }
        let mut packages: HashMap<&str, Option<String>> = HashMap::new();
        for manifest in manifests {
            let (Some("package.json"), Some(name)) =
                (manifest.path.name(), manifest.package.as_deref())
            else {
                continue;
            };
            let folder = manifest
                .path
                .parent()
                .map(|folder| folder.as_str().to_owned());
            packages
                .entry(name)
                .and_modify(|seen| *seen = None)
                .or_insert(folder);
        }
        Self { by_scope, packages }
    }

    /// The file of `present` the specifier written as `segments` in
    /// `importer` names, and the rule that found it.
    pub(super) fn reached(
        &self,
        importer: &RepoPath,
        segments: &[String],
        present: &HashSet<&RepoPath>,
    ) -> Option<(RepoPath, Rule)> {
        let specifier = segments.join("/");
        self.through_alias(importer, &specifier, present)
            .map(|path| (path, Rule::ImportAlias))
            .or_else(|| {
                self.through_package(segments, present)
                    .map(|path| (path, Rule::WorkspacePackage))
            })
    }

    fn through_alias(
        &self,
        importer: &RepoPath,
        specifier: &str,
        present: &HashSet<&RepoPath>,
    ) -> Option<RepoPath> {
        let mut scope = importer.parent();
        while let Some(folder) = scope {
            if let Some(found) = self
                .by_scope
                .get(folder.as_str())
                .and_then(|scope| best_in(scope, specifier, present))
            {
                return Some(found);
            }
            scope = folder.parent();
        }
        None
    }

    fn through_package(
        &self,
        segments: &[String],
        present: &HashSet<&RepoPath>,
    ) -> Option<RepoPath> {
        let named = if segments.first()?.starts_with('@') {
            2
        } else {
            1
        };
        let name = segments.get(..named)?.join("/");
        let folder = self.packages.get(name.as_str())?.as_deref()?;
        let rest = from_folder("", &segments[named..].join("/"))?;
        [joined(folder, &rest), joined(&joined(folder, "src"), &rest)]
            .iter()
            .find_map(|written| file_at_or_index(written, present))
    }
}

/// The file the best of `scope`'s patterns for `specifier` reaches, by the
/// first of its targets that reaches one.
fn best_in(scope: &Scope<'_>, specifier: &str, present: &HashSet<&RepoPath>) -> Option<RepoPath> {
    let (pattern, star) = scope.best(specifier)?;
    scope.by_pattern.get(pattern)?.iter().find_map(|alias| {
        let target = alias.target.replacen('*', star, 1);
        from_folder("", &target).and_then(|written| file_at_or_index(&written, present))
    })
}

/// What the `*` of `pattern` stands for in `specifier`, where it fits.
fn matched<'s>(pattern: &str, specifier: &'s str) -> Option<&'s str> {
    let (before, after) = pattern.split_once('*')?;
    specifier
        .strip_prefix(before)?
        .strip_suffix(after)
        .filter(|_| specifier.len() >= before.len() + after.len())
}

/// The file `written` names as [`file_at`] finds one, or, for the root,
/// the root's `index`.
fn file_at_or_index(written: &str, present: &HashSet<&RepoPath>) -> Option<RepoPath> {
    if written.is_empty() {
        file_at("index", present)
    } else {
        file_at(written, present)
    }
}

/// `path` inside `folder`, either of which may be the root's empty path.
fn joined(folder: &str, path: &str) -> String {
    match (folder.is_empty(), path.is_empty()) {
        (true, _) => path.to_owned(),
        (false, true) => folder.to_owned(),
        (false, false) => format!("{folder}/{path}"),
    }
}

/// `path` read from `folder`, its `.` and `..` parts taken out, or `None`
/// where it climbs out of the repository.
fn from_folder(folder: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split('/') {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn path(text: &str) -> RepoPath {
        RepoPath::new(text).expect("the tests' paths are plain")
    }

    fn alias(scope: &str, pattern: &str, target: &str) -> ImportAlias {
        ImportAlias {
            scope: scope.to_owned(),
            pattern: pattern.to_owned(),
            target: target.to_owned(),
            config: path("tsconfig.json"),
        }
    }

    fn package(at: &str, name: &str) -> PackageFile {
        PackageFile {
            path: path(at),
            package: Some(name.to_owned()),
        }
    }

    fn reached(
        aliases: &[ImportAlias],
        manifests: &[PackageFile],
        files: &[&str],
        importer: &str,
        specifier: &str,
    ) -> Option<(String, Rule)> {
        let files: Vec<RepoPath> = files.iter().map(|file| path(file)).collect();
        let present: HashSet<&RepoPath> = files.iter().collect();
        let segments: Vec<String> = specifier.split('/').map(str::to_owned).collect();
        Aliased::of(aliases, manifests)
            .reached(&path(importer), &segments, &present)
            .map(|(found, rule)| (found.as_str().to_owned(), rule))
    }

    #[test]
    fn an_exact_pattern_wins_then_the_longest_before_its_star() {
        let aliases = [
            alias("", "*", "vendor/*"),
            alias("", "@app/*", "src/*"),
            alias("", "@app/ui/*", "ui/*"),
            alias("", "@app/ui/button", "special/button.ts"),
        ];
        let files = [
            "vendor/@app/ui/card.ts",
            "src/ui/card.ts",
            "ui/card.ts",
            "ui/button.ts",
            "special/button.ts",
            "src/lib/index.ts",
            "main.ts",
        ];
        let at = |specifier| reached(&aliases, &[], &files, "main.ts", specifier);
        assert_eq!(
            at("@app/ui/card"),
            Some(("ui/card.ts".to_owned(), Rule::ImportAlias))
        );
        assert_eq!(
            at("@app/ui/button"),
            Some(("special/button.ts".to_owned(), Rule::ImportAlias))
        );
        assert_eq!(
            at("@app/lib"),
            Some(("src/lib/index.ts".to_owned(), Rule::ImportAlias))
        );
    }

    #[test]
    fn only_the_best_patterns_targets_are_tried_in_order_and_a_scope_that_reaches_nothing_gives_way()
     {
        let aliases = [
            alias("", "~/*", "shared/*"),
            alias("web", "~/*", "web/missing/*"),
            alias("web", "~/*", "web/src/*"),
            alias("web", "*", "web/everything/*"),
        ];
        let files = [
            "shared/util.ts",
            "web/src/util.ts",
            "web/everything/~/other.ts",
            "web/page.ts",
        ];
        let at = |specifier| reached(&aliases, &[], &files, "web/page.ts", specifier);
        assert_eq!(
            at("~/util"),
            Some(("web/src/util.ts".to_owned(), Rule::ImportAlias))
        );
        assert_eq!(at("~/other"), None, "the longer `~/*` decides in its scope");
        let outside = reached(&aliases, &[], &files, "page.ts", "~/util");
        assert_eq!(
            outside,
            Some(("shared/util.ts".to_owned(), Rule::ImportAlias))
        );
    }

    #[test]
    fn a_workspace_packages_name_is_its_folder_or_its_src_and_alone_its_index() {
        let manifests = [
            package("packages/ui/package.json", "@acme/ui"),
            package("packages/core/package.json", "core"),
            package("tools/Cargo.toml", "tools"),
            package("one/package.json", "twice"),
            package("two/package.json", "twice"),
        ];
        let files = [
            "packages/ui/index.ts",
            "packages/ui/button/index.vue",
            "packages/core/src/index.ts",
            "packages/core/src/math.ts",
            "tools/index.ts",
            "one/index.ts",
            "two/index.ts",
            "app.ts",
        ];
        let at = |specifier| reached(&[], &manifests, &files, "app.ts", specifier);
        let package = |found: &str| Some((found.to_owned(), Rule::WorkspacePackage));
        assert_eq!(at("@acme/ui"), package("packages/ui/index.ts"));
        assert_eq!(
            at("@acme/ui/button"),
            package("packages/ui/button/index.vue")
        );
        assert_eq!(at("core"), package("packages/core/src/index.ts"));
        assert_eq!(at("core/math"), package("packages/core/src/math.ts"));
        assert_eq!(at("tools"), None, "only a package.json names a package");
        assert_eq!(at("twice"), None, "a name two manifests give names neither");
        assert_eq!(at("@acme"), None);
    }

    #[test]
    fn an_alias_is_tried_before_a_package_and_nothing_climbs_out_of_the_repository() {
        let aliases = [alias("", "@acme/*", "src/*")];
        let manifests = [package("packages/ui/package.json", "@acme/ui")];
        let files = ["src/ui.ts", "packages/ui/index.ts", "app.ts"];
        assert_eq!(
            reached(&aliases, &manifests, &files, "app.ts", "@acme/ui"),
            Some(("src/ui.ts".to_owned(), Rule::ImportAlias))
        );
        let climbing = [alias("", "up/*", "../*")];
        assert_eq!(reached(&climbing, &[], &["x.ts"], "x.ts", "up/x"), None);
        let packaged = [package("packages/ui/package.json", "ui")];
        assert_eq!(
            reached(&[], &packaged, &["app.ts"], "app.ts", "ui/../../../app"),
            None
        );
    }
}
