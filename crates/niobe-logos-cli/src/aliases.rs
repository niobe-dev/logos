// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The aliases an import may name a file of the repository's through, read
//! from the files that set them as indexing lists them, never by running
//! one.
//!
//! - The `compilerOptions.paths` of each `tsconfig.json`, `tsconfig.*.json`
//!   and `jsconfig.json`, after those it `extends` that the repository
//!   holds, each path from the `baseUrl` where one is set and from the file
//!   that set the `paths` otherwise, and a `baseUrl` itself as `*` from it,
//!   tried last: the way TypeScript resolves a specifier through them. An
//!   `extends` naming a package is passed over, since what it holds is not
//!   the repository's.
//! - SvelteKit's `$lib`, which is `src/lib` beside each `svelte.config`.
//! - Nuxt's `~` and `@`, its source directory — `app/` beside a
//!   `nuxt.config` where the repository holds one, as Nuxt 4 lays it out,
//!   and the folder itself otherwise — and `~~` and `@@`, that folder.
//!
//! An alias a bundler's or framework's config sets in code — Vite's
//! `resolve.alias`, `kit.alias` in `svelte.config.js` — is not read, since
//! reading it would mean running it.
//!
//! Each alias is kept for the folder of the file that set it, in the order
//! the graph tries them: by folder, then a folder's `tsconfig.json`,
//! `jsconfig.json` and other `tsconfig.*.json` in name order, then the
//! framework's.

use std::collections::{HashMap, HashSet};

use niobe_logos_core::RepoPath;
use niobe_logos_index::ImportAlias;
use serde_json::{Map, Value};

/// The most `extends` followed from one config, past which the chain is
/// taken to loop or to be no config's.
const DEEPEST: usize = 16;

/// The most patterns one config's `paths` are read for, and the most
/// paths one pattern is read for.
const MOST: usize = 1024;

/// The aliases the files of `listed` set, each read with `read`, which
/// answers `None` for a file that cannot be read.
pub fn read(listed: &[RepoPath], read: impl Fn(&RepoPath) -> Option<String>) -> Vec<ImportAlias> {
    let present: HashSet<&RepoPath> = listed.iter().collect();
    let mut configs: Vec<&RepoPath> = listed
        .iter()
        .filter(|path| config_rank(path).is_some())
        .collect();
    configs.sort_by_key(|path| (folder(path), config_rank(path), path.as_str().to_owned()));
    let mut aliases = Vec::new();
    let mut chain = Chain {
        present: &present,
        read: &read,
        known: HashMap::new(),
        walked: HashMap::new(),
        open: HashSet::new(),
    };
    for config in configs {
        aliases.extend(typescript(config, &mut chain));
        chain.walked.clear();
    }
    let mut frameworks: Vec<&RepoPath> = listed
        .iter()
        .filter(|path| framework(path).is_some())
        .collect();
    frameworks.sort_by_key(|path| (folder(path), path.as_str().to_owned()));
    for config in frameworks {
        aliases.extend(framework_aliases(config, listed));
    }
    aliases.sort_by_key(|alias| alias.scope.clone());
    aliases
}

/// Where a TypeScript config file comes among its folder's, where it is
/// one: `tsconfig.json` first, then `jsconfig.json`, then the rest.
fn config_rank(path: &RepoPath) -> Option<u8> {
    match name(path) {
        "tsconfig.json" => Some(0),
        "jsconfig.json" => Some(1),
        other if other.starts_with("tsconfig.") && other.ends_with(".json") => Some(2),
        _ => None,
    }
}

/// The framework whose config `path` is, where it is one.
fn framework(path: &RepoPath) -> Option<Framework> {
    let file = name(path);
    let stem = file.rsplit_once('.').map(|(stem, _)| stem)?;
    let script = file.ends_with(".js")
        || file.ends_with(".mjs")
        || file.ends_with(".cjs")
        || file.ends_with(".ts");
    match stem {
        "svelte.config" if script => Some(Framework::SvelteKit),
        "nuxt.config" if script => Some(Framework::Nuxt),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Framework {
    SvelteKit,
    Nuxt,
}

/// The aliases a framework sets by default beside its config at `config`.
fn framework_aliases(config: &RepoPath, listed: &[RepoPath]) -> Vec<ImportAlias> {
    let scope = folder(config);
    let under = |sub: &str| joined(&scope, sub);
    let pairs: Vec<(&str, String)> = match framework(config) {
        Some(Framework::SvelteKit) => {
            let lib = under("src/lib");
            vec![("$lib", lib.clone()), ("$lib/*", format!("{lib}/*"))]
        }
        Some(Framework::Nuxt) => {
            let app = under("app");
            let source = match listed
                .iter()
                .any(|path| path.as_str().starts_with(&format!("{app}/")))
            {
                true => app,
                false => scope.clone(),
            };
            let star = |base: &str| match base.is_empty() {
                true => "*".to_owned(),
                false => format!("{base}/*"),
            };
            vec![
                ("~~", scope.clone()),
                ("~~/*", star(&scope)),
                ("@@", scope.clone()),
                ("@@/*", star(&scope)),
                ("~", source.clone()),
                ("~/*", star(&source)),
                ("@", source.clone()),
                ("@/*", star(&source)),
            ]
        }
        None => Vec::new(),
    };
    pairs
        .into_iter()
        .map(|(pattern, target)| ImportAlias {
            scope: scope.clone(),
            pattern: pattern.to_owned(),
            target,
            config: config.clone(),
        })
        .collect()
}

/// Each pattern a config's `paths` sets, with the paths it stands for.
type Patterns = Vec<(String, Vec<String>)>;

/// What a config's `paths` and `baseUrl` come to, once those it extends
/// are laid under it: each from the folder it is written from.
#[derive(Clone, Default)]
struct Options {
    /// The patterns and their paths, and the folder the paths are from
    /// where no `baseUrl` is set: the folder of the file that set them.
    paths: Option<(Patterns, String)>,
    /// The folder `baseUrl` names, from the root.
    base: Option<String>,
}

/// The aliases the config at `config` sets.
fn typescript<F: Fn(&RepoPath) -> Option<String>>(
    config: &RepoPath,
    chain: &mut Chain<'_, F>,
) -> Vec<ImportAlias> {
    let (options, _) = chain.options(config, 0);
    let scope = folder(config);
    let mut aliases = Vec::new();
    let base = options.base.clone();
    if let Some((paths, written_in)) = options.paths {
        let from = base.clone().unwrap_or(written_in);
        for (pattern, targets) in paths {
            for target in targets {
                if let Some(target) = from_folder(&from, &target) {
                    aliases.push(ImportAlias {
                        scope: scope.clone(),
                        pattern: pattern.clone(),
                        target,
                        config: config.clone(),
                    });
                }
            }
        }
    }
    if let Some(base) = base {
        aliases.push(ImportAlias {
            scope,
            pattern: "*".to_owned(),
            target: match base.is_empty() {
                true => "*".to_owned(),
                false => format!("{base}/*"),
            },
            config: config.clone(),
        });
    }
    aliases
}

/// The configs of the repository read so far, and the walk down their
/// `extends`: a config several others extend, or one extends many times,
/// is read once, and one that extends itself, however far down, adds
/// nothing the second time it is reached.
struct Chain<'a, F> {
    present: &'a HashSet<&'a RepoPath>,
    read: &'a F,
    /// Each config's options read whole, its chain never cut at
    /// [`DEEPEST`], so an answer kept is the same however it was reached.
    known: HashMap<RepoPath, Options>,
    /// Each config's options read on the walk from one config, its chain
    /// cut at a loop or at [`DEEPEST`]: what a cut chain comes to depends on
    /// where the walk began, so it is kept for that walk alone.
    walked: HashMap<RepoPath, Options>,
    /// The configs whose options are being read, down the chain to here.
    open: HashSet<RepoPath>,
}

impl<F: Fn(&RepoPath) -> Option<String>> Chain<'_, F> {
    /// The options of the config at `config`, those it extends laid under
    /// its own, `depth` configs down a chain of them; and whether the chain
    /// was cut at [`DEEPEST`] or at a loop below it.
    fn options(&mut self, config: &RepoPath, depth: usize) -> (Options, bool) {
        if let Some(known) = self.known.get(config) {
            return (known.clone(), false);
        }
        if let Some(walked) = self.walked.get(config) {
            return (walked.clone(), true);
        }
        if depth > DEEPEST || !self.open.insert(config.clone()) {
            return (Options::default(), true);
        }
        let (options, cut) = self.read_whole(config, depth);
        self.open.remove(config);
        match cut {
            true => self.walked.insert(config.clone(), options.clone()),
            false => self.known.insert(config.clone(), options.clone()),
        };
        (options, cut)
    }

    fn read_whole(&mut self, config: &RepoPath, depth: usize) -> (Options, bool) {
        let Some(object) = (self.read)(config).and_then(|text| parse(&text)) else {
            return (Options::default(), false);
        };
        let here = folder(config);
        let mut options = Options::default();
        let mut cut = false;
        for extended in extended(&object) {
            let Some(path) = extended_path(&here, &extended, self.present) else {
                continue;
            };
            let (under, under_cut) = self.options(&path, depth.saturating_add(1));
            cut |= under_cut;
            if under.paths.is_some() {
                options.paths = under.paths;
            }
            if under.base.is_some() {
                options.base = under.base;
            }
        }
        let compiler = object.get("compilerOptions").and_then(Value::as_object);
        if let Some(base) = compiler
            .and_then(|options| options.get("baseUrl"))
            .and_then(Value::as_str)
            .and_then(|base| from_folder(&here, base))
        {
            options.base = Some(base);
        }
        if let Some(paths) = compiler
            .and_then(|options| options.get("paths"))
            .and_then(Value::as_object)
        {
            options.paths = Some((patterns(paths), here));
        }
        (options, cut)
    }
}

/// The patterns of a `paths` object and their paths, each holding no more
/// than one `*`, in the order written.
fn patterns(paths: &Map<String, Value>) -> Patterns {
    paths
        .iter()
        .take(MOST)
        .filter(|(pattern, _)| stars(pattern) <= 1 && !pattern.is_empty())
        .filter_map(|(pattern, targets)| {
            let targets: Vec<String> = targets
                .as_array()?
                .iter()
                .take(MOST)
                .filter_map(Value::as_str)
                .filter(|target| stars(target) <= 1)
                .map(str::to_owned)
                .collect();
            Some((pattern.clone(), targets))
        })
        .collect()
}

fn stars(text: &str) -> usize {
    text.matches('*').count()
}

/// What a config's `extends` names, in the order laid down: a string, or
/// a list of them.
fn extended(object: &Map<String, Value>) -> Vec<String> {
    match object.get("extends") {
        Some(Value::String(one)) => vec![one.clone()],
        Some(Value::Array(many)) => many
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

/// The config of the repository's an `extends` written in `here` names:
/// a path from that folder, with `.json` after it where it is written
/// without; none for a package's, which is not the repository's.
fn extended_path(here: &str, written: &str, present: &HashSet<&RepoPath>) -> Option<RepoPath> {
    if !(written.starts_with("./") || written.starts_with("../")) {
        return None;
    }
    let path = from_folder(here, written)?;
    [path.clone(), format!("{path}.json")]
        .iter()
        .filter_map(|candidate| RepoPath::new(candidate).ok())
        .find(|candidate| present.contains(candidate))
}

/// `text`, a config written as JSON with comments and trailing commas, as
/// TypeScript reads one, read as an object.
fn parse(text: &str) -> Option<Map<String, Value>> {
    match serde_json::from_str(&plain_json(text)).ok()? {
        Value::Object(object) => Some(object),
        _ => None,
    }
}

/// `text` without its comments and the commas before a closing bracket,
/// strings left as written.
fn plain_json(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                out.push(c);
                while let Some(inner) = chars.next() {
                    out.push(inner);
                    match inner {
                        '\\' => {
                            if let Some(escaped) = chars.next() {
                                out.push(escaped);
                            }
                        }
                        '"' => break,
                        _ => {}
                    }
                }
            }
            '/' if chars.peek() == Some(&'/') => {
                for skipped in chars.by_ref() {
                    if skipped == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut last = ' ';
                for skipped in chars.by_ref() {
                    if last == '*' && skipped == '/' {
                        break;
                    }
                    last = skipped;
                }
                out.push(' ');
            }
            '}' | ']' => {
                let kept = out.trim_end().len();
                out.truncate(kept);
                if out.ends_with(',') {
                    out.pop();
                }
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

/// The folder `path` is in, from the root, empty for the root's own.
fn folder(path: &RepoPath) -> String {
    path.parent()
        .map(|parent| parent.as_str().to_owned())
        .unwrap_or_default()
}

/// The file name of `path`.
fn name(path: &RepoPath) -> &str {
    path.as_str().rsplit('/').next().unwrap_or_default()
}

/// `sub` under `folder`, both from the root.
fn joined(folder: &str, sub: &str) -> String {
    match folder.is_empty() {
        true => sub.to_owned(),
        false => format!("{folder}/{sub}"),
    }
}

/// The path from the root `written` names from `folder`, its `.` and `..`
/// taken out; none where it climbs out of the repository or is written
/// from the filesystem's root.
fn from_folder(folder: &str, written: &str) -> Option<String> {
    if written.starts_with('/') {
        return None;
    }
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in written.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        reason = "test helpers: a failed expectation is the test failing"
    )]

    use std::collections::HashMap;

    use super::*;

    fn path(written: &str) -> RepoPath {
        RepoPath::new(written).expect("the test writes a plain path")
    }

    /// The aliases a repository of `files`, each `(path, text)`, sets, as
    /// `scope: pattern -> target (config)`.
    fn aliases_of(files: &[(&str, &str)]) -> Vec<String> {
        let listed: Vec<RepoPath> = files.iter().map(|(written, _)| path(written)).collect();
        let texts: HashMap<RepoPath, String> = files
            .iter()
            .map(|(written, text)| (path(written), (*text).to_owned()))
            .collect();
        read(&listed, |path| texts.get(path).cloned())
            .into_iter()
            .map(|alias| {
                format!(
                    "{}: {} -> {} ({})",
                    alias.scope,
                    alias.pattern,
                    alias.target,
                    alias.config.as_str()
                )
            })
            .collect()
    }

    #[test]
    fn a_configs_paths_are_read_from_its_folder_or_its_base_url() {
        let found = aliases_of(&[
            (
                "tsconfig.json",
                r#"{
                    // the workspace's own packages
                    "compilerOptions": {
                        "paths": {
                            "@shapes/*": ["./packages/shapes/src/*", "./vendor/*"],
                            "shapes": ["packages/shapes/src/index.ts"], /* the root */
                        },
                    },
                }"#,
            ),
            (
                "web/jsconfig.json",
                r#"{"compilerOptions": {"baseUrl": "src", "paths": {"@/*": ["./*"]}}}"#,
            ),
        ]);
        assert_eq!(
            found,
            [
                ": @shapes/* -> packages/shapes/src/* (tsconfig.json)",
                ": @shapes/* -> vendor/* (tsconfig.json)",
                ": shapes -> packages/shapes/src/index.ts (tsconfig.json)",
                "web: @/* -> web/src/* (web/jsconfig.json)",
                "web: * -> web/src/* (web/jsconfig.json)",
            ]
        );
    }

    #[test]
    fn what_a_config_extends_in_the_repository_lies_under_its_own() {
        let found = aliases_of(&[
            (
                "tsconfig.base.json",
                r#"{"compilerOptions": {"paths": {"~/*": ["./src/*"]}}}"#,
            ),
            ("app/tsconfig.json", r#"{"extends": "../tsconfig.base"}"#),
            (
                "lib/tsconfig.json",
                r##"{"extends": ["@tsconfig/svelte", "../tsconfig.base.json"], "compilerOptions": {"paths": {"#x": ["./x.ts"]}}}"##,
            ),
            ("loop/tsconfig.json", r#"{"extends": "./tsconfig.json"}"#),
        ]);
        assert_eq!(
            found,
            [
                ": ~/* -> src/* (tsconfig.base.json)",
                "app: ~/* -> src/* (app/tsconfig.json)",
                "lib: #x -> lib/x.ts (lib/tsconfig.json)",
            ],
            "paths come from the file that set them; a later file's replace an earlier's; a package's \
             and a loop add nothing"
        );
    }

    #[test]
    fn configs_that_each_extend_another_many_times_are_each_read_once() {
        let listed = [path("tsconfig.json"), path("a.json"), path("b.json")];
        let fanned = r#"{"extends": ["./a.json", "./b.json", "./a.json", "./b.json"]}"#;
        let reads = std::cell::Cell::new(0_usize);
        let found = read(&listed, |asked| {
            reads.set(reads.get() + 1);
            match asked.as_str() {
                "b.json" => {
                    Some(r#"{"compilerOptions": {"paths": {"~/*": ["./src/*"]}}}"#.to_owned())
                }
                _ => Some(fanned.to_owned()),
            }
        });
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            reads.get() <= 3,
            "a config extended from many places is read once, not once per way to it: {} reads",
            reads.get()
        );
    }

    #[test]
    fn a_loop_through_many_configs_each_extending_the_next_twice_is_read_in_bounded_time() {
        let deep = 12_usize;
        let listed: Vec<RepoPath> = (0..deep)
            .map(|at| path(&format!("c{at}/tsconfig.json")))
            .collect();
        let reads = std::cell::Cell::new(0_usize);
        let found = read(&listed, |asked| {
            reads.set(reads.get() + 1);
            let at: usize = asked.as_str()[1..].split('/').next()?.parse().ok()?;
            let next = format!("../c{}/tsconfig.json", (at + 1) % deep);
            Some(format!(r#"{{"extends": ["{next}", "{next}"]}}"#))
        });
        assert!(found.is_empty(), "{found:?}");
        assert!(
            reads.get() <= deep * deep,
            "each config is read at most once on the walk from each other: {} reads",
            reads.get()
        );
    }

    #[test]
    fn a_frameworks_default_aliases_are_set_beside_its_config() {
        let found = aliases_of(&[
            ("docs/svelte.config.js", "export default {}"),
            ("site/nuxt.config.ts", "export default {}"),
            ("site/app/app.vue", ""),
            ("old/nuxt.config.js", ""),
        ]);
        assert_eq!(
            found,
            [
                "docs: $lib -> docs/src/lib (docs/svelte.config.js)",
                "docs: $lib/* -> docs/src/lib/* (docs/svelte.config.js)",
                "old: ~~ -> old (old/nuxt.config.js)",
                "old: ~~/* -> old/* (old/nuxt.config.js)",
                "old: @@ -> old (old/nuxt.config.js)",
                "old: @@/* -> old/* (old/nuxt.config.js)",
                "old: ~ -> old (old/nuxt.config.js)",
                "old: ~/* -> old/* (old/nuxt.config.js)",
                "old: @ -> old (old/nuxt.config.js)",
                "old: @/* -> old/* (old/nuxt.config.js)",
                "site: ~~ -> site (site/nuxt.config.ts)",
                "site: ~~/* -> site/* (site/nuxt.config.ts)",
                "site: @@ -> site (site/nuxt.config.ts)",
                "site: @@/* -> site/* (site/nuxt.config.ts)",
                "site: ~ -> site/app (site/nuxt.config.ts)",
                "site: ~/* -> site/app/* (site/nuxt.config.ts)",
                "site: @ -> site/app (site/nuxt.config.ts)",
                "site: @/* -> site/app/* (site/nuxt.config.ts)",
            ]
        );
    }

    #[test]
    fn a_path_out_of_the_repository_a_pattern_of_two_stars_and_a_config_unread_set_nothing() {
        let found = aliases_of(&[
            (
                "tsconfig.json",
                r#"{"compilerOptions": {"paths": {"a/*/*": ["./a/*/*"], "up": ["../../up"], "abs": ["/abs"], "ok": ["./ok", 3]}}}"#,
            ),
            ("broken/tsconfig.json", "{ not json"),
            ("list/tsconfig.json", "[1, 2]"),
        ]);
        assert_eq!(found, [": ok -> ok (tsconfig.json)"]);
    }

    #[test]
    fn comments_and_trailing_commas_leave_strings_as_written() {
        assert_eq!(
            plain_json("{\"a\": \"// not a comment, /* nor this */\", // gone\n \"b\": [1, 2,],}"),
            "{\"a\": \"// not a comment, /* nor this */\", \n \"b\": [1, 2]}"
        );
        assert_eq!(plain_json(r#"{"q": "\"}", }"#), r#"{"q": "\"}"}"#);
    }
}
