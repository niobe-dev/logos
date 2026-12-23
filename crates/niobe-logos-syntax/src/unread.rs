// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The kinds of code Logos names without reading, so that what an index
//! leaves out is said rather than left to be guessed from the files it
//! holds. A file is named by its extension alone — a Blade template by its
//! two, `.blade.php` — never by its content, and
//! only where no language claims it: once a language reads a kind, its
//! files are that language's and none is counted here. The one kind told by
//! content is MATLAB's, whose `.m` Objective-C claims and refuses where the
//! text is not its own, which the index counts beside these.
//!
//! The kinds are those a sample of 1,287 public repositories held — other
//! languages, the components and templates written beside them, the schemas
//! two languages share, styles and shell.

use niobe_logos_core::RepoPath;

/// Each kind by the extensions its files end in, lowercased.
const KINDS: &[(&str, &[&str])] = &[
    ("Kotlin script", &["kts"]),
    ("Scala", &["scala"]),
    ("Groovy", &["groovy", "gradle"]),
    ("Clojure", &["clj", "cljs", "cljc"]),
    ("Objective-C++", &["mm"]),
    ("CUDA", &["cu", "cuh"]),
    ("F#", &["fs", "fsi", "fsx"]),
    ("Visual Basic", &["vb"]),
    ("Razor", &["cshtml", "razor"]),
    ("Ruby", &["rb", "rake"]),
    ("ERB", &["erb"]),
    ("Perl", &["pl", "pm"]),
    ("Lua", &["lua"]),
    ("R", &["r"]),
    ("Julia", &["jl"]),
    ("Dart", &["dart"]),
    ("Elixir", &["ex", "exs", "heex"]),
    ("Erlang", &["erl", "hrl"]),
    ("Haskell", &["hs"]),
    ("OCaml", &["ml", "mli"]),
    ("Elm", &["elm"]),
    ("Zig", &["zig"]),
    ("Nim", &["nim"]),
    ("Solidity", &["sol"]),
    ("Fortran", &["f", "f90", "f95"]),
    ("Cython", &["pyx", "pxd"]),
    ("Assembly", &["s", "asm"]),
    ("WebAssembly text", &["wat"]),
    ("VHDL", &["vhd", "vhdl"]),
    ("Shell", &["sh", "bash", "zsh", "fish"]),
    ("PowerShell", &["ps1", "psm1"]),
    ("Batch", &["bat", "cmd"]),
    ("MDX", &["mdx"]),
    ("Handlebars", &["hbs", "handlebars"]),
    ("EJS", &["ejs"]),
    ("Pug", &["pug"]),
    ("Jinja", &["j2", "jinja", "jinja2"]),
    ("Liquid", &["liquid"]),
    ("Twig", &["twig"]),
    ("HTML", &["html", "htm"]),
    ("CSS", &["css"]),
    ("Sass", &["scss", "sass"]),
    ("Less", &["less"]),
    ("Protobuf", &["proto"]),
    ("GraphQL", &["graphql", "gql"]),
    ("Thrift", &["thrift"]),
    ("SQL", &["sql"]),
    ("Prisma", &["prisma"]),
    ("Terraform", &["tf"]),
    ("HCL", &["hcl"]),
    ("Nix", &["nix"]),
    ("Starlark", &["bzl"]),
    ("Jupyter notebook", &["ipynb"]),
];

/// The kind of a Blade template, named by the two extensions its name ends
/// in, since PHP claims every other `.php`.
const BLADE: &str = "Blade";

/// The kind of code the file at `path` holds, by its extension, where it is
/// one Logos names; `None` for any other file — a document, an image, data,
/// configuration.
#[must_use]
pub fn kind(path: &RepoPath) -> Option<&'static str> {
    let name = path.as_str().rsplit('/').next()?;
    if name.to_ascii_lowercase().ends_with(".blade.php") {
        return Some(BLADE);
    }
    let (stem, extension) = name.rsplit_once('.')?;
    if stem.is_empty() {
        return None;
    }
    let extension = extension.to_ascii_lowercase();
    KINDS
        .iter()
        .find(|(_, extensions)| extensions.contains(&extension.as_str()))
        .map(|(kind, _)| *kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(path: &str) -> Option<&'static str> {
        kind(&RepoPath::new(path).expect("a path inside the repository"))
    }

    #[test]
    fn a_file_is_named_by_its_extension_in_any_case() {
        assert_eq!(of("app/build.gradle.KTS"), Some("Kotlin script"));
        assert_eq!(of("docs/Intro.MDX"), Some("MDX"));
        assert_eq!(of("analysis/fit.R"), Some("R"));
        assert_eq!(of("boot/start.S"), Some("Assembly"));
        assert_eq!(of("ios/Shapes.mm"), Some("Objective-C++"));
    }

    #[test]
    fn a_blade_template_is_named_by_both_its_extensions() {
        assert_eq!(of("resources/views/welcome.blade.php"), Some("Blade"));
        assert_eq!(of("resources/views/Welcome.BLADE.PHP"), Some("Blade"));
        assert_eq!(of("src/blade.php"), None, "PHP claims it");
    }

    #[test]
    fn a_file_of_no_kind_named_and_a_hidden_file_with_no_extension_are_none() {
        assert_eq!(of("README.md"), None);
        assert_eq!(of("logo.png"), None);
        assert_eq!(of("Makefile"), None);
        assert_eq!(of("config/.sh"), None);
        assert_eq!(of("archive.tar.gz"), None);
    }

    #[test]
    fn no_extension_is_named_for_two_kinds() {
        let mut seen = std::collections::HashSet::new();
        for (kind, extensions) in KINDS {
            for extension in *extensions {
                assert!(
                    seen.insert(*extension),
                    "{extension} is named twice, by {kind}"
                );
                assert_eq!(*extension, extension.to_ascii_lowercase());
            }
        }
    }
}
