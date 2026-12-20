// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The package and module a Rust file is read as, from where it lies.
//!
//! Read from the path alone, as Cargo lays a package out by default: the
//! package is the directory holding `src`, `tests`, `benches` or
//! `examples`, named as that directory is, and the module is the path
//! below `src`. A `Cargo.toml` that names the package otherwise, a target
//! with a path of its own, or a `#[path]` attribute is not read, so a file
//! laid out otherwise is placed by its path all the same, as a best effort.

/// The package and module a file is read as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    package: String,
    module: Vec<String>,
}

impl Place {
    /// A file of `package` that is `module`, from the package's root.
    #[must_use]
    pub fn new(package: &str, module: &[&str]) -> Self {
        Self {
            package: package.to_owned(),
            module: module.iter().map(|part| (*part).to_owned()).collect(),
        }
    }

    /// The package, as the directory holding it is named.
    #[must_use]
    pub fn package(&self) -> &str {
        &self.package
    }

    /// The module, from the crate's root; empty for the root.
    #[must_use]
    pub fn module(&self) -> &[String] {
        &self.module
    }

    /// The place written so that no other place writes it the same: the
    /// package and each module's name, each after its length in bytes, so
    /// a name holding a `/` or a digit cannot read as two. A file's parts
    /// are named from where it lies, so what a file is read into is kept
    /// under this beside its content.
    #[must_use]
    pub fn key(&self) -> String {
        std::iter::once(&self.package)
            .chain(&self.module)
            .map(|name| format!("{}:{name}", name.len()))
            .collect::<Vec<_>>()
            .join("/")
    }
}

/// Where the targets of a package lie, below its directory.
const TARGETS: [&str; 4] = ["src", "tests", "benches", "examples"];

/// Where the Rust file at `path` is read as lying. `root_package` names a
/// package whose directory is the repository's root, which a path cannot.
#[must_use]
pub fn place(path: &niobe_logos_core::RepoPath, root_package: &str) -> Place {
    let parts: Vec<&str> = path.parts().collect();
    let Some(target) = parts.iter().position(|part| TARGETS.contains(part)) else {
        let package = match parts.len() {
            0 | 1 => root_package,
            n => parts.get(n - 2).copied().unwrap_or(root_package),
        };
        return root(package);
    };
    let package = match target {
        0 => root_package,
        n => parts.get(n - 1).copied().unwrap_or(root_package),
    };
    let below = parts.get(target + 1..).unwrap_or_default();
    let module = match (parts.get(target).copied(), below) {
        (Some("src"), ["bin", rest @ ..]) => crate_module(rest),
        (Some("src"), _) => module_of(below, true),
        (_, rest) => crate_module(rest),
    };
    Place {
        package: package.to_owned(),
        module,
    }
}

fn root(package: &str) -> Place {
    Place {
        package: package.to_owned(),
        module: Vec::new(),
    }
}

/// The module of a file below a directory of crates, each a file of its
/// own or a directory holding a `main.rs`.
fn crate_module(below: &[&str]) -> Vec<String> {
    match below {
        [_] | [_, "main.rs"] => Vec::new(),
        _ => module_of(below, false),
    }
}

/// The module a path below a crate's directory names: a file's stem, a
/// `mod.rs` its directory's name, and, where `roots` says, a `lib.rs` or
/// `main.rs` at the top the crate's root.
fn module_of(below: &[&str], roots: bool) -> Vec<String> {
    let Some((file, directories)) = below.split_last() else {
        return Vec::new();
    };
    let stem = file.strip_suffix(".rs").unwrap_or(file);
    let top = directories.is_empty() && roots && matches!(stem, "lib" | "main");
    let mut module: Vec<String> = directories.iter().map(|part| (*part).to_owned()).collect();
    if !top && stem != "mod" {
        module.push(stem.to_owned());
    }
    module
}

#[cfg(test)]
mod tests {
    use super::Place;

    #[test]
    fn two_places_whose_names_run_together_alike_are_keyed_apart() {
        let key = |package: &str, module: &[&str]| Place::new(package, module).key();
        assert_eq!(key("units", &["a", "b"]), "5:units/1:a/1:b");
        assert_ne!(key("a", &["bc"]), key("ab", &["c"]));
        assert_ne!(key("p", &["a/b"]), key("p", &["a", "b"]));
        assert_ne!(key("p", &["1:a"]), key("p", &["1", "a"]));
        assert_ne!(key("p", &[]), key("p", &[""]));
    }
}
