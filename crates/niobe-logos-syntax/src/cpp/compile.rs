// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! scip-clang, the compiler-grade indexer of C and C++, and the compile
//! database it is handed.
//!
//! scip-clang compiles what a `compile_commands.json` lists, running the
//! compiler each entry names. A repository's own database, where it holds
//! one, names whatever program it likes, and making one runs the
//! repository's build, so Logos writes its own into the work directory from
//! the paths of the files indexed alone: every C and C++ source compiled by
//! `clang` or `clang++` found on `PATH`, with `-I` for each directory named
//! `include` and `-iquote` for the directory of each header and every
//! directory above it, so an `#include` written from any of them is found.
//! On curl, fmt and leveldb it found 92 % to 99.5 % of the references
//! CMake's own database does. A macro a build defines, or a header it
//! generates, is not there; the code it guards is read as the compiler sees
//! it without.

use std::borrow::Cow;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::Path;

use niobe_logos_core::RepoPath;

use crate::language::{Arguments, Directory, Indexer, Invocation};

/// The compile database's name in the work directory.
const DATABASE: &str = "compile_commands.json";

/// The most the database's flags may take, summed over its entries: each
/// entry holds them all, and a repository of tens of thousands of sources
/// and thousands of header directories would otherwise write gigabytes.
/// The deepest `-iquote` directories are left out first.
const FLAGS_BUDGET: usize = 64 << 20;

/// The SDKs of macOS where Apple's tools install them, the first that is
/// there handed to scip-clang as `SDKROOT` where none is set, since the C++
/// standard library's headers are found through it.
const SDKS: &[&str] = &[
    "/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk",
    "/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk",
];

/// The extensions of a source C++ compiles, in any case but `.c`, which is
/// C's.
const CPP_SOURCES: &[&str] = &["c", "cc", "cpp", "cxx", "c++"];

/// scip-clang: the database in the work directory, the index written where
/// the invocation says.
pub(crate) const SCIP_CLANG: Indexer = Indexer {
    name: Cow::Borrowed("scip-clang"),
    program: Cow::Borrowed("scip-clang"),
    directory: Directory::Root,
    arguments: Arguments::Made(arguments),
    environment,
    files,
    before: None,
};

fn arguments(invocation: &Invocation<'_>) -> Vec<OsString> {
    vec![
        OsString::from("--compdb-path"),
        invocation.work.join(DATABASE).into_os_string(),
        OsString::from("--index-output-path"),
        invocation.written.as_os_str().to_owned(),
        OsString::from("--no-progress-report"),
    ]
}

fn environment(invocation: &Invocation<'_>) -> Vec<(&'static str, OsString)> {
    let _ = invocation;
    if !cfg!(target_os = "macos") || std::env::var_os("SDKROOT").is_some() {
        return Vec::new();
    }
    SDKS.iter()
        .find(|sdk| Path::new(sdk).is_dir())
        .map(|sdk| vec![("SDKROOT", OsString::from(sdk))])
        .unwrap_or_default()
}

fn files(invocation: &Invocation<'_>) -> Vec<(&'static str, String)> {
    vec![(DATABASE, database(invocation.root, invocation.sources))]
}

/// The compiler of a file, where it is a source rather than a header: a
/// `.c` file is C's, and `.C` with the rest C++'s, as clang reads them.
fn compiler(path: &str) -> Option<&'static str> {
    let name = path.rsplit('/').next()?;
    let (_, extension) = name.rsplit_once('.')?;
    match extension {
        "c" => Some("clang"),
        _ if CPP_SOURCES.contains(&extension.to_ascii_lowercase().as_str()) => Some("clang++"),
        _ => None,
    }
}

/// The compile database of `sources`, run in `root`: an entry for each
/// source, none where `root` is not UTF-8, which JSON cannot hold.
fn database(root: &Path, sources: &[RepoPath]) -> String {
    let Some(root) = root.to_str() else {
        return String::from("[]\n");
    };
    let compiled: Vec<(&RepoPath, &str)> = sources
        .iter()
        .filter_map(|path| compiler(path.as_str()).map(|compiler| (path, compiler)))
        .collect();
    let flags = flags(sources, FLAGS_BUDGET / compiled.len().max(1));
    let directory = quoted(root);
    let mut out = String::from("[");
    for (at, (path, compiler)) in compiled.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        let file = quoted(path.as_str());
        let _ = write!(
            out,
            "\n{{\"directory\":{directory},\"file\":{file},\"arguments\":[\"{compiler}\"{flags},\"-c\",{file}]}}"
        );
    }
    out.push_str("\n]\n");
    out
}

/// The flags every entry is compiled with, each after a comma, as JSON:
/// `-I` for each directory named `include`, then `-iquote` for each
/// directory holding a header and each above it, the root as `.`, the
/// shallowest first, in no more than `budget` bytes.
fn flags(sources: &[RepoPath], budget: usize) -> String {
    let mut includes: Vec<&str> = Vec::new();
    let mut quotes: Vec<&str> = Vec::new();
    for path in sources {
        let path = path.as_str();
        let mut at = 0;
        for (end, _) in path.match_indices('/') {
            let folder = path.get(..end).unwrap_or_default();
            if folder.rsplit('/').next() == Some("include") {
                includes.push(folder);
            }
            at = end;
        }
        if compiler(path).is_none() {
            quotes.push(".");
            let mut above = path.get(..at).unwrap_or_default();
            while !above.is_empty() {
                quotes.push(above);
                above = above.rsplit_once('/').map_or("", |(parent, _)| parent);
            }
        }
    }
    includes.sort_unstable();
    includes.dedup();
    quotes.sort_unstable_by(|one, other| {
        (one.matches('/').count(), *one).cmp(&(other.matches('/').count(), *other))
    });
    quotes.dedup();
    let mut out = String::new();
    let written = includes
        .iter()
        .map(|folder| ("-I", folder))
        .chain(quotes.iter().map(|folder| ("-iquote", folder)));
    for (flag, folder) in written {
        let next = format!(",\"{flag}\",{}", quoted(folder));
        if out.len().saturating_add(next.len()) > budget {
            break;
        }
        out.push_str(&next);
    }
    out
}

/// `text` as a JSON string.
fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(written: &[&str]) -> Vec<RepoPath> {
        written
            .iter()
            .map(|path| RepoPath::new(path).expect("a path inside the repository"))
            .collect()
    }

    #[test]
    fn the_flags_name_each_include_directory_then_each_header_directory_shallowest_first() {
        let sources = paths(&[
            "lib/include/core/a.h",
            "src/deep/b.hpp",
            "src/main.cc",
            "tools/c.c",
        ]);

        assert_eq!(
            flags(&sources, usize::MAX),
            concat!(
                r#","-I","lib/include","#,
                r#""-iquote",".","-iquote","lib","-iquote","src","#,
                r#""-iquote","lib/include","-iquote","src/deep","#,
                r#""-iquote","lib/include/core""#
            )
        );
    }

    #[test]
    fn past_the_budget_the_deepest_directories_are_left_out() {
        let sources = paths(&["include/a/b/c.h"]);
        let whole = flags(&sources, usize::MAX);

        let cut = flags(&sources, whole.len() - 1);

        assert_eq!(
            cut,
            r#","-I","include","-iquote",".","-iquote","include","-iquote","include/a""#
        );
        assert_eq!(flags(&sources, 0), "");
    }
}
