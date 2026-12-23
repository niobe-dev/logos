// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! scip-dotnet, the compiler-grade indexer of C#, and the project it is
//! handed.
//!
//! scip-dotnet compiles a project or solution with MSBuild, and by default
//! runs `dotnet restore` first where it is run, which for a repository's own
//! solution fetches its packages and runs its build's tasks. So Logos writes
//! a project of its own into the work directory from the paths of the files
//! indexed alone — every C# file compiled against the newest .NET the SDK
//! targets, with no package, analyzer or source generator of the
//! repository's — and hands it over with restore skipped, run in the work
//! directory, so that a `global.json` of the repository's naming an SDK not
//! installed is never read. The `Directory.Build.props` and `.targets`
//! MSBuild would import from above the work directory are turned off too.
//! A type a package defines, or a file a source generator writes, is not
//! there; the code that names it is read as the compiler sees it without.

use std::borrow::Cow;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::Path;

use niobe_logos_core::RepoPath;

use crate::language::{Arguments, Directory, Indexer, Invocation};

/// The project's name in the work directory.
const PROJECT: &str = "logos.csproj";

/// The project's opening, up to its first source: the newest framework the
/// SDK targets, every language feature it knows, and the implicit `using`s a
/// project made with `dotnet new` has, so that code written for one reads.
const OPENING: &str = concat!(
    "<Project Sdk=\"Microsoft.NET.Sdk\">\n",
    "  <PropertyGroup>\n",
    "    <TargetFramework>net$(NETCoreAppMaximumVersion)</TargetFramework>\n",
    "    <EnableDefaultItems>false</EnableDefaultItems>\n",
    "    <ImplicitUsings>enable</ImplicitUsings>\n",
    "    <Nullable>enable</Nullable>\n",
    "    <LangVersion>preview</LangVersion>\n",
    "    <AllowUnsafeBlocks>true</AllowUnsafeBlocks>\n",
    "    <NuGetAudit>false</NuGetAudit>\n",
    "  </PropertyGroup>\n",
    "  <ItemGroup>\n",
);

/// scip-dotnet: the project in the work directory, run there, the index
/// written where the invocation says.
pub(crate) const SCIP_DOTNET: Indexer = Indexer {
    name: Cow::Borrowed("scip-dotnet"),
    program: Cow::Borrowed("scip-dotnet"),
    directory: Directory::Work,
    arguments: Arguments::Made(arguments),
    environment,
    files,
    before: None,
};

fn arguments(invocation: &Invocation<'_>) -> Vec<OsString> {
    vec![
        OsString::from("index"),
        invocation.work.join(PROJECT).into_os_string(),
        OsString::from("--output"),
        invocation.written.as_os_str().to_owned(),
        OsString::from("--working-directory"),
        invocation.root.as_os_str().to_owned(),
        OsString::from("--skip-dotnet-restore"),
    ]
}

/// No telemetry, banner or build server left running, and none of the
/// `Directory.*.props` and `.targets` files MSBuild looks for above the
/// project, which an environment variable sets as a property before any is
/// imported.
fn environment(invocation: &Invocation<'_>) -> Vec<(&'static str, OsString)> {
    let _ = invocation;
    [
        ("DOTNET_CLI_TELEMETRY_OPTOUT", "1"),
        ("DOTNET_NOLOGO", "1"),
        ("MSBUILDDISABLENODEREUSE", "1"),
        ("ImportDirectoryBuildProps", "false"),
        ("ImportDirectoryBuildTargets", "false"),
        ("ImportDirectoryPackagesProps", "false"),
    ]
    .into_iter()
    .map(|(name, value)| (name, OsString::from(value)))
    .collect()
}

fn files(invocation: &Invocation<'_>) -> Vec<(&'static str, String)> {
    vec![(PROJECT, project(invocation.root, invocation.sources))]
}

/// The project compiling `sources`, each by its path under `root`, but
/// a path MSBuild cannot be handed: one that is not UTF-8, which the
/// project's XML cannot hold, one holding a control character, which XML
/// cannot write or reads back as a space, and one holding a backslash,
/// which MSBuild reads as a separator.
fn project(root: &Path, sources: &[RepoPath]) -> String {
    let mut out = String::from(OPENING);
    let handed = |full: &str| !full.chars().any(|c| c.is_control() || c == '\\');
    for path in sources.iter().filter(|path| path.as_str().ends_with(".cs")) {
        let full = root.join(path.as_str());
        if let Some(full) = full.to_str().filter(|full| handed(full)) {
            out.push_str("    <Compile Include=\"");
            out.push_str(&xml(&escaped(full)));
            out.push_str("\" />\n");
        }
    }
    out.push_str("  </ItemGroup>\n</Project>\n");
    out
}

/// `path` with each character MSBuild reads in an item's `Include` as more
/// than itself — a wildcard, a separator, a property, an item or metadata —
/// written as its `%xx` escape, which MSBuild reads back as the character.
fn escaped(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for character in path.chars() {
        match character {
            '%' | '$' | '@' | '\'' | ';' | '?' | '*' => {
                let _ = write!(out, "%{:02X}", u32::from(character));
            }
            _ => out.push(character),
        }
    }
    out
}

/// `text` inside an XML attribute in double quotes.
fn xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(character),
        }
    }
    out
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

    fn compiled(project: &str) -> Vec<&str> {
        project
            .lines()
            .filter_map(|line| line.trim().strip_prefix("<Compile Include=\""))
            .filter_map(|line| line.strip_suffix("\" />"))
            .collect()
    }

    #[test]
    fn every_cs_file_is_compiled_by_its_whole_path_and_nothing_else() {
        let project = project(
            Path::new("/work/repo"),
            &paths(&["README.md", "src/A.cs", "src/deep/B.cs", "tools/x.csx"]),
        );

        assert!(project.starts_with(OPENING));
        assert!(project.ends_with("  </ItemGroup>\n</Project>\n"));
        assert_eq!(
            compiled(&project),
            ["/work/repo/src/A.cs", "/work/repo/src/deep/B.cs"]
        );
    }

    #[test]
    fn what_msbuild_or_xml_reads_as_more_than_itself_is_escaped() {
        let project = project(
            Path::new("/r"),
            &paths(&["$(Root)/@(All)/100%;a'b?*.cs", "a&b<c>\"d\".cs"]),
        );

        assert_eq!(
            compiled(&project),
            [
                "/r/%24(Root)/%40(All)/100%25%3Ba%27b%3F%2A.cs",
                "/r/a&amp;b&lt;c&gt;&quot;d&quot;.cs",
            ]
        );
    }

    #[test]
    fn a_path_with_a_control_character_or_a_backslash_is_left_out() {
        let sources = paths(&["a\\b.cs", "kept.cs"]);

        assert_eq!(
            compiled(&project(Path::new("/r"), &sources)),
            ["/r/kept.cs"]
        );
        assert!(
            compiled(&project(Path::new("/r\nroot"), &sources)).is_empty(),
            "a repository path holds no control character, but its root may"
        );
    }

    #[test]
    fn it_is_run_in_its_work_directory_on_the_project_with_restore_skipped() {
        let sources = paths(&["A.cs"]);
        let around = crate::Surroundings::new("repo");
        let invocation = Invocation {
            root: Path::new("/r"),
            written: Path::new("/cache/w/index.scip"),
            work: Path::new("/cache/w"),
            around: &around,
            sources: &sources,
        };

        assert_eq!(SCIP_DOTNET.directory, Directory::Work);
        assert_eq!(
            arguments(&invocation),
            [
                "index",
                "/cache/w/logos.csproj",
                "--output",
                "/cache/w/index.scip",
                "--working-directory",
                "/r",
                "--skip-dotnet-restore",
            ]
            .map(OsString::from)
        );
        let set: Vec<&str> = environment(&invocation)
            .iter()
            .map(|(name, _)| *name)
            .collect();
        assert!(set.contains(&"ImportDirectoryBuildProps"), "{set:?}");
        assert_eq!(
            files(&invocation).first().map(|(name, _)| *name),
            Some(PROJECT)
        );
    }
}
