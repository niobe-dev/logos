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
//! What a re-export passes a name through is not followed: a use reaches a
//! part by the path it is defined at or by a name, so a use it joins says
//! nothing of the way the name came ([`Route::Unwritten`]).

use std::collections::HashMap;

use niobe_logos_core::link::{Known, LinkKind, Route, Use};
use niobe_logos_core::symbol::Descriptor;
use niobe_logos_core::{NodeId, NodeKind, RepoPath};

use crate::reference::{Candidate, Root, Rule};
use crate::{FileItems, Reference};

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
        }
        Self {
            packages,
            libraries,
        }
    }

    /// The part `reference`, made in `package`, reaches by its likeliest
    /// path that reaches any.
    fn reach(&self, package: &str, reference: &Reference) -> Reach {
        for candidate in reference.candidates() {
            match self.reach_one(package, reference.kind(), candidate) {
                Reach::None => {}
                reached => return reached,
            }
        }
        Reach::None
    }

    fn reach_one(&self, package: &str, kind: LinkKind, candidate: &Candidate) -> Reach {
        let name = match candidate.path().root() {
            Root::This => Some(package),
            Root::Other(library) => self.libraries.get(library).map(String::as_str),
            // A file's path is the graph's to join, whatever language it is in.
            Root::Folder | Root::Specifier => None,
        };
        let Some(found) = name.and_then(|name| self.packages.get(name)) else {
            return Reach::None;
        };
        found.reach(kind, candidate)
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

    fn reach(&self, kind: LinkKind, candidate: &Candidate) -> Reach {
        let path = candidate.path().segments();
        let rule = candidate.rule();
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
