// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The parts the uses of a set of files reach, joined by name across them.
//!
//! A path names a part where the part's descriptors carry the same names:
//! a call looks among functions, a type's name among types and modules, an
//! import among both, as Rust's two namespaces do. `Type::method` that names
//! no function is looked for among the methods of impl blocks of a type of
//! that name — one whose impl is written where the path says first, and an
//! inherent one before a trait's. A use whose likeliest path
//! reaches more than one part is left out rather than joined to one.
//!
//! A path that names no part where it leads is followed through what the
//! modules on it import, as `pub use` re-exports a name: under the name it is
//! brought in by, or through a glob. Every import is taken for a re-export,
//! since a path through one that is not does not compile. A use says
//! nothing of the way its name came ([`Route::Unwritten`]).

use std::collections::HashMap;

use niobe_logos_core::link::{Known, LinkKind, Route, Use};
use niobe_logos_core::symbol::Descriptor;
use niobe_logos_core::{NodeId, NodeKind, RepoPath};

use crate::reference::{Brings, Candidate, Path, Root, Rule};
use crate::{FileItems, Reference};

/// The most re-exports a name is followed through, so re-exports naming each
/// other end.
const FOLLOWED: usize = 4;

/// The most lookups following re-exports takes for one use, so modules that
/// each re-export from many stay a bounded walk.
const LOOKUPS: usize = 64;

/// How many of a path's names are looked for as re-exports, from the crate's
/// root down: a path longer than modules nest costs no more.
const NAMES_DEEP: usize = 16;

/// One file read, by its path in the repository.
#[derive(Debug, Clone, Copy)]
pub struct ReadFile<'a> {
    /// Where the file is.
    pub path: &'a RepoPath,
    /// What it was read into.
    pub items: &'a FileItems,
}

/// A use resolved to the part it reaches, with where it was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    path: RepoPath,
    line: usize,
    used: Use,
}

impl Resolved {
    /// The file the use is written in.
    #[must_use]
    pub const fn path(&self) -> &RepoPath {
        &self.path
    }

    /// The line it is on, counted from 1.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// The use, best effort and labelled with the rule that resolved it.
    #[must_use]
    pub const fn used(&self) -> &Use {
        &self.used
    }
}

/// What resolving the uses of a set of files came to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Resolution {
    resolved: Vec<Resolved>,
    unresolved: usize,
    ambiguous: usize,
}

impl Resolution {
    /// The uses that reach exactly one part, in the order the files and
    /// their uses were handed in.
    #[must_use]
    pub fn resolved(&self) -> &[Resolved] {
        &self.resolved
    }

    /// How many uses reached no part of the files: the standard library,
    /// a crate not handed in, a local variable.
    #[must_use]
    pub const fn unresolved(&self) -> usize {
        self.unresolved
    }

    /// How many uses reached more than one part, which is left a guess too
    /// far to make.
    #[must_use]
    pub const fn ambiguous(&self) -> usize {
        self.ambiguous
    }
}

impl Resolution {
    /// Takes in what resolving another set of files came to.
    pub(crate) fn extend(&mut self, other: Self) {
        self.resolved.extend(other.resolved);
        self.unresolved = self.unresolved.saturating_add(other.unresolved);
        self.ambiguous = self.ambiguous.saturating_add(other.ambiguous);
    }

    /// A use resolved, written at `line` of the file at `path`.
    pub(crate) fn push(&mut self, path: &RepoPath, line: usize, used: Use) {
        self.resolved.push(Resolved {
            path: path.clone(),
            line,
            used,
        });
    }

    /// A use that reached no part.
    pub(crate) fn missed(&mut self) {
        self.unresolved = self.unresolved.saturating_add(1);
    }

    /// A use that reached more than one part.
    pub(crate) fn many(&mut self) {
        self.ambiguous = self.ambiguous.saturating_add(1);
    }
}

/// Resolves every use in `files`, each to the one part of them its name
/// reaches, by Rust's rules.
#[must_use]
pub fn resolve(files: &[ReadFile<'_>]) -> Resolution {
    let index = Index::of(files);
    let mut resolution = Resolution::default();
    for file in files {
        for reference in file.items.references() {
            match index.reach(file.items.package(), reference) {
                Reach::One(to, rule) => {
                    let Some(label) = rule.label() else {
                        resolution.unresolved = resolution.unresolved.saturating_add(1);
                        continue;
                    };
                    let from = reference.from().map_or_else(
                        || NodeId::Path(file.path.clone()),
                        |symbol| NodeId::Symbol(Box::new(symbol.clone())),
                    );
                    resolution.resolved.push(Resolved {
                        path: file.path.clone(),
                        line: reference.line(),
                        used: Use {
                            from,
                            to,
                            kind: reference.kind(),
                            known: Known::BestEffort(label),
                            route: Route::Unwritten,
                            line: Some(reference.line()),
                        },
                    });
                }
                Reach::None => resolution.unresolved = resolution.unresolved.saturating_add(1),
                Reach::Many => resolution.ambiguous = resolution.ambiguous.saturating_add(1),
            }
        }
    }
    resolution
}

/// What one path reached.
enum Reach {
    /// No part.
    None,
    /// One part, by the rule named.
    One(NodeId, Rule),
    /// More than one.
    Many,
}

/// The parts of one package, by the names a path reaches them with.
#[derive(Default)]
struct Package {
    /// Types and modules, files among them.
    types: HashMap<Vec<String>, Vec<NodeId>>,
    /// Functions, trait methods among them.
    values: HashMap<Vec<String>, Vec<NodeId>>,
    /// Inherent impls' methods.
    inherent: Methods,
    /// Trait impls' methods.
    traits: Methods,
    /// The paths each name a module imports stands for, by the module and
    /// the name.
    exports: HashMap<(Vec<String>, String), Vec<Path>>,
    /// The modules each module imports everything of.
    globs: HashMap<Vec<String>, Vec<Path>>,
}

/// The methods of one kind of impl block.
#[derive(Default)]
struct Methods {
    /// By the path their type is written with from the crate — the impl's
    /// module and its self type, or the self type after `crate::` — and
    /// their own name.
    by_path: HashMap<(Vec<String>, String), Vec<NodeId>>,
    /// By their type's last name and their own.
    by_name: HashMap<(String, String), Vec<NodeId>>,
}

/// Every package handed in, and the name a path writes each with.
struct Index {
    packages: HashMap<String, Package>,
    libraries: HashMap<String, String>,
}

impl Index {
    fn of(files: &[ReadFile<'_>]) -> Self {
        let mut packages: HashMap<String, Package> = HashMap::new();
        let mut libraries = HashMap::new();
        for file in files {
            let name = file.items.package();
            libraries.insert(name.replace('-', "_"), name.to_owned());
            let package = packages.entry(name.to_owned()).or_default();
            package
                .types
                .entry(file.items.module().to_vec())
                .or_default()
                .push(NodeId::Path(file.path.clone()));
            for item in file.items.items() {
                package.add(item.symbol(), item.kind());
            }
            for reference in file.items.references() {
                package.export(file.items.module(), reference);
            }
        }
        Self {
            packages,
            libraries,
        }
    }

    /// The part `reference`, made in `package`, reaches by its likeliest
    /// path that reaches any: where each path leads before what any of them
    /// is re-exported from.
    fn reach(&self, package: &str, reference: &Reference) -> Reach {
        for candidate in reference.candidates() {
            let Some((_, found)) = self.package(package, candidate.path().root()) else {
                continue;
            };
            match found.reach(
                reference.kind(),
                candidate.path().segments(),
                candidate.rule(),
            ) {
                Reach::None => {}
                reached => return reached,
            }
        }
        let mut budget = LOOKUPS;
        for candidate in reference.candidates() {
            match self.follow(package, reference.kind(), candidate.path(), 0, &mut budget) {
                Reach::None => {}
                reached => return reached,
            }
        }
        Reach::None
    }

    /// The package a path written in `package` starts at, with its name.
    fn package(&self, package: &str, root: &Root) -> Option<(&str, &Package)> {
        let name = match root {
            Root::This => package,
            Root::Other(library) => self.libraries.get(library)?,
            // A file's path is the graph's to join, whatever language it is in.
            Root::Folder | Root::Specifier => return None,
        };
        self.packages
            .get_key_value(name)
            .map(|(name, found)| (name.as_str(), found))
    }

    /// The part `path`, written in `package` and naming none where it leads,
    /// reaches through what the modules on it import, the innermost module
    /// first and a name it imports before a glob, as Rust looks a name up.
    fn follow(
        &self,
        package: &str,
        kind: LinkKind,
        path: &Path,
        deep: usize,
        budget: &mut usize,
    ) -> Reach {
        let Some((name, found)) = self.package(package, path.root()) else {
            return Reach::None;
        };
        if deep >= FOLLOWED {
            return Reach::None;
        }
        for (at, exported) in path.segments().iter().enumerate().take(NAMES_DEEP).rev() {
            let (module, from) = path.segments().split_at(at);
            let below = from.get(1..).unwrap_or_default();
            let named = found.exports.get(&(module.to_vec(), exported.clone()));
            let everything = found.globs.get(module);
            let targets = named
                .into_iter()
                .flatten()
                .map(|target| (target, below))
                .chain(
                    everything
                        .into_iter()
                        .flatten()
                        .map(|target| (target, from)),
                );
            for (target, rest) in targets {
                let Some(left) = budget.checked_sub(1) else {
                    return Reach::None;
                };
                *budget = left;
                let onward = Path {
                    root: target.root.clone(),
                    segments: target.segments.iter().chain(rest).cloned().collect(),
                };
                let direct = self
                    .package(name, onward.root())
                    .map_or(Reach::None, |(_, there)| {
                        there.reach(kind, onward.segments(), Rule::ReExport)
                    });
                let reached = match direct {
                    Reach::None => self.follow(name, kind, &onward, deep.saturating_add(1), budget),
                    direct => direct,
                };
                match reached {
                    Reach::None => {}
                    Reach::One(to, _) => return Reach::One(to, Rule::ReExport),
                    Reach::Many => return Reach::Many,
                }
            }
        }
        Reach::None
    }
}

impl Package {
    fn add(&mut self, symbol: &niobe_logos_core::Symbol, kind: NodeKind) {
        // A parameter is named inside its function alone, never by a path.
        if kind == NodeKind::Parameter {
            return;
        }
        let descriptors: Vec<&Descriptor> = symbol.descriptors().iter().collect();
        let id = NodeId::Symbol(Box::new(symbol.clone()));
        if let Some(at) = descriptors.iter().position(
            |descriptor| matches!(descriptor, Descriptor::Type(name) if name.as_str() == "impl"),
        ) {
            let parameters: Vec<&str> = descriptors
                .iter()
                .skip(at.saturating_add(1))
                .filter_map(|descriptor| match descriptor {
                    Descriptor::TypeParameter(name) => Some(name.as_str()),
                    _ => None,
                })
                .collect();
            let (Some(self_type), Some(method)) = (parameters.first(), descriptors.last()) else {
                return;
            };
            let method = method.name().as_str().to_owned();
            let module = descriptors.get(..at).unwrap_or_default();
            let methods = if parameters.len() == 1 {
                &mut self.inherent
            } else {
                &mut self.traits
            };
            methods
                .by_path
                .entry((type_path(module, self_type), method.clone()))
                .or_default()
                .push(id.clone());
            methods
                .by_name
                .entry((last_name(self_type).to_owned(), method))
                .or_default()
                .push(id);
            return;
        }
        let names: Vec<String> = descriptors
            .iter()
            .map(|descriptor| descriptor.name().as_str().to_owned())
            .collect();
        let map = match kind {
            NodeKind::Function | NodeKind::Parameter => &mut self.values,
            NodeKind::Folder | NodeKind::File | NodeKind::Namespace | NodeKind::Type => {
                &mut self.types
            }
        };
        map.entry(names).or_default().push(id);
    }

    /// Keeps what `reference`, made in a file that is `module`, brings into a
    /// module where it is an import: one a function makes is its own alone.
    fn export(&mut self, module: &[String], reference: &Reference) {
        if reference.kind() != LinkKind::Imports {
            return;
        }
        let module: Vec<String> = match reference.from() {
            None => module.to_vec(),
            Some(symbol) => match symbol.descriptors().last() {
                Descriptor::Namespace(_) => symbol
                    .descriptors()
                    .iter()
                    .map(|descriptor| descriptor.name().as_str().to_owned())
                    .collect(),
                _ => return,
            },
        };
        let paths = reference.candidates().iter().map(Candidate::path).cloned();
        let name = match &reference.brings {
            Brings::Everything => {
                self.globs.entry(module).or_default().extend(paths);
                return;
            }
            Brings::Renamed(name) => Some(name),
            Brings::LastName => reference
                .candidates()
                .first()
                .and_then(|candidate| candidate.path().segments().last()),
        };
        if let Some(name) = name {
            self.exports
                .entry((module, name.clone()))
                .or_default()
                .extend(paths);
        }
    }

    fn reach(&self, kind: LinkKind, path: &[String], rule: Rule) -> Reach {
        let none = Vec::new();
        let types = self.types.get(path).unwrap_or(&none);
        let values = self.values.get(path).unwrap_or(&none);
        match kind {
            LinkKind::Calls => match one(values, rule) {
                Reach::None => self.method(path),
                reached => reached,
            },
            LinkKind::References | LinkKind::Implements => one(types, rule),
            LinkKind::Imports => {
                let both: Vec<NodeId> = types.iter().chain(values).cloned().collect();
                one(&both, rule)
            }
            // What a call passes is joined to its parameters from the call,
            // never resolved from a path.
            LinkKind::Passes => Reach::None,
        }
    }

    /// `Type::method` as the method of an impl block of a type of that
    /// name, where the path before the method names one type.
    fn method(&self, path: &[String]) -> Reach {
        let Some((method, owner)) = path.split_last() else {
            return Reach::None;
        };
        let Some(type_name) = owner.last() else {
            return Reach::None;
        };
        if self.types.get(owner).is_none_or(|types| types.len() != 1) {
            return Reach::None;
        }
        let exact = (owner.to_vec(), method.clone());
        let named = (type_name.clone(), method.clone());
        let tables = [
            self.inherent.by_path.get(&exact),
            self.traits.by_path.get(&exact),
            self.inherent.by_name.get(&named),
            self.traits.by_name.get(&named),
        ];
        for found in tables.into_iter().flatten() {
            match one(found, Rule::TypeAndMethod) {
                Reach::None => {}
                reached => return reached,
            }
        }
        Reach::None
    }
}

fn one(found: &[NodeId], rule: Rule) -> Reach {
    match found {
        [] => Reach::None,
        [only] => Reach::One(only.clone(), rule),
        _ => Reach::Many,
    }
}

/// The path a self type is written with from the crate: after `crate::`
/// where it opens with that, else from the module the impl is in, its
/// generic arguments left off.
fn type_path(module: &[&Descriptor], written: &str) -> Vec<String> {
    let bare = written.split('<').next().unwrap_or(written).trim();
    match bare.strip_prefix("crate::") {
        Some(rest) => rest.split("::").map(str::to_owned).collect(),
        None => module
            .iter()
            .map(|descriptor| descriptor.name().as_str().to_owned())
            .chain(bare.split("::").map(str::to_owned))
            .collect(),
    }
}

/// A self type's last name, its generic arguments and path left off:
/// `Square` of `crate::shapes::Square<T>`.
fn last_name(written: &str) -> &str {
    let before = written.split('<').next().unwrap_or(written);
    let last = before.rsplit("::").next().unwrap_or(before);
    last.trim()
        .trim_start_matches('&')
        .trim_start_matches("mut ")
        .trim()
}
