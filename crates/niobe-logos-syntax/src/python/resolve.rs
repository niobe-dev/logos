// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The parts the uses of a set of Python files reach, by Python's rules.
//!
//! Python has one namespace, so a path names the part whose names are the
//! path's: the module's dotted name, then the classes and functions inside
//! it. A path of one name is a module, and reaches its file. A module is
//! found by its dotted name from the repository's root, or, where that
//! names no module, by the name it is imported by: its dotted name without
//! the folders above its outermost package, as a `src` layout's
//! `src.shapes.read` is imported as `shapes.read`. A name a module does
//! not define but imports under its own name, as a package's `__init__.py`
//! gathers its submodules' names, is followed to what that import names,
//! four imports deep at most.

use std::collections::HashMap;

use niobe_logos_core::NodeId;
use niobe_logos_core::link::{Known, LinkKind, Route, Use};
use niobe_logos_core::symbol::Descriptor;

use crate::reference::Rule;
use crate::{ReadFile, Reference, Resolution};

/// The most imports a name is followed through.
const FOLLOWED: usize = 4;

/// The most paths one name a module imports is kept as leading to, so a
/// module importing one name over and over keeps a few of them.
const EXPORTED: usize = 16;

/// The most lookups one use takes, so following imports that each name
/// many paths stays a bounded walk.
const LOOKUPS: usize = 64;

/// Resolves every use in `files`, each to the one part its likeliest path
/// that reaches any reaches.
pub(crate) fn resolve(files: &[ReadFile<'_>]) -> Resolution {
    let index = Index::of(files);
    let mut resolution = Resolution::default();
    for file in files {
        let package = file.items.package();
        for reference in file.items.references() {
            match index.reach(package, reference) {
                Reach::One(to, rule) => {
                    let Some(label) = rule.label() else {
                        resolution.missed();
                        continue;
                    };
                    let from = reference.from().map_or_else(
                        || NodeId::Path(file.path.clone()),
                        |symbol| NodeId::Symbol(Box::new(symbol.clone())),
                    );
                    let kind = kind(reference.kind(), &to);
                    resolution.push(
                        file.path,
                        reference.line(),
                        Use {
                            from,
                            to,
                            kind,
                            known: Known::BestEffort(label),
                            route: Route::Unwritten,
                            line: Some(reference.line()),
                        },
                    );
                }
                Reach::None => resolution.missed(),
                Reach::Many => resolution.many(),
            }
        }
    }
    resolution
}

/// What a use does: an import where it is written in an import statement,
/// else a call where it reaches a function, else a naming — as the
/// compiler tier reads a use, so the two tiers agree on it.
fn kind(written: LinkKind, to: &NodeId) -> LinkKind {
    match (written, to) {
        (LinkKind::Imports, _) => LinkKind::Imports,
        (_, NodeId::Symbol(symbol))
            if matches!(symbol.descriptors().last(), Descriptor::Method { .. }) =>
        {
            LinkKind::Calls
        }
        (_, NodeId::Symbol(_) | NodeId::Path(_)) => LinkKind::References,
    }
}

enum Reach {
    None,
    One(NodeId, Rule),
    Many,
}

/// Every Python part, module and re-export of the files handed in, by
/// package.
#[derive(Default)]
struct Index {
    /// Classes and functions by their names, the module's dotted name first.
    parts: HashMap<(String, Vec<String>), Vec<NodeId>>,
    /// Files by their module's dotted name.
    modules: HashMap<(String, String), Vec<NodeId>>,
    /// Modules' dotted names by the name each is imported by, where that
    /// differs.
    imported: HashMap<(String, String), Vec<String>>,
    /// What a module imports under its own name, by the module and the
    /// name: the paths its import statement names.
    exports: HashMap<(String, String, String), Vec<Vec<String>>>,
}

impl Index {
    fn of(files: &[ReadFile<'_>]) -> Self {
        let mut index = Self::default();
        for file in files {
            let package = file.items.package().to_owned();
            let module = file.items.module().join(".");
            index
                .modules
                .entry((package.clone(), module.clone()))
                .or_default()
                .push(NodeId::Path(file.path.clone()));
            for item in file.items.items() {
                let names = item
                    .symbol()
                    .descriptors()
                    .iter()
                    .map(|descriptor| descriptor.name().as_str().to_owned())
                    .collect();
                index
                    .parts
                    .entry((package.clone(), names))
                    .or_default()
                    .push(NodeId::Symbol(Box::new(item.symbol().clone())));
            }
            for reference in file.items.references() {
                index.export(&package, &module, reference);
            }
        }
        let names: Vec<(String, String)> = index.modules.keys().cloned().collect();
        for (package, module) in names {
            if let Some(imported) = index.imported_name(&package, &module) {
                index
                    .imported
                    .entry((package, imported))
                    .or_default()
                    .push(module);
            }
        }
        index
    }

    /// Keeps what `reference`, an import at a module's top level under the
    /// name imported, makes the module export.
    fn export(&mut self, package: &str, module: &str, reference: &Reference) {
        let Some(first) = reference.candidates().first() else {
            return;
        };
        let segments = first.path().segments();
        if reference.kind() != LinkKind::Imports
            || reference.from().is_some()
            || first.rule() != Rule::ImportStatement
            || segments.len() < 2
        {
            return;
        }
        let Some(name) = segments.last() else {
            return;
        };
        let kept = self
            .exports
            .entry((package.to_owned(), module.to_owned(), name.clone()))
            .or_default();
        let room = EXPORTED.saturating_sub(kept.len());
        kept.extend(
            reference
                .candidates()
                .iter()
                .take(room)
                .map(|candidate| candidate.path().segments().to_vec()),
        );
    }

    /// The name `module` is imported by where the folders above its
    /// outermost package are no package: its dotted name from the first
    /// folder that is one, or its own last name where none is.
    fn imported_name(&self, package: &str, module: &str) -> Option<String> {
        let parts: Vec<&str> = module.split('.').collect();
        let mut from = 0_usize;
        while from.saturating_add(1) < parts.len() {
            let above = parts.get(..=from).unwrap_or_default().join(".");
            if self.modules.contains_key(&(package.to_owned(), above)) {
                break;
            }
            from = from.saturating_add(1);
        }
        (from > 0).then(|| parts.get(from..).unwrap_or_default().join("."))
    }

    /// The dotted name of the module `written` names in `package`.
    fn module(&self, package: &str, written: &str) -> Option<String> {
        let key = (package.to_owned(), written.to_owned());
        if self.modules.contains_key(&key) {
            return Some(written.to_owned());
        }
        match self.imported.get(&key).map(Vec::as_slice) {
            Some([only]) => Some(only.clone()),
            Some(_) | None => None,
        }
    }

    fn reach(&self, package: &str, reference: &Reference) -> Reach {
        let mut budget = LOOKUPS;
        for candidate in reference.candidates() {
            match self.reach_path(package, candidate.path().segments(), 0, &mut budget) {
                Reach::None => {}
                Reach::One(to, followed) => {
                    let rule = match followed {
                        Rule::ReExport => Rule::ReExport,
                        _ => candidate.rule(),
                    };
                    return Reach::One(to, rule);
                }
                Reach::Many => return Reach::Many,
            }
        }
        Reach::None
    }

    /// The part `path` names, with [`Rule::ReExport`] where it was reached
    /// through an import and [`Rule::SameModule`] otherwise — or nothing
    /// once `budget` lookups have been spent.
    fn reach_path(&self, package: &str, path: &[String], deep: usize, budget: &mut usize) -> Reach {
        if *budget == 0 {
            return Reach::None;
        }
        *budget = budget.saturating_sub(1);
        let Some((first, rest)) = path.split_first() else {
            return Reach::None;
        };
        let Some(module) = self.module(package, first) else {
            return Reach::None;
        };
        if rest.is_empty() {
            let files = self
                .modules
                .get(&(package.to_owned(), module))
                .map(Vec::as_slice)
                .unwrap_or_default();
            return one(files);
        }
        let mut names = vec![module.clone()];
        names.extend(rest.iter().cloned());
        if let Some(found) = self.parts.get(&(package.to_owned(), names)) {
            return one(found);
        }
        let (Some(name), true) = (rest.first(), deep < FOLLOWED) else {
            return Reach::None;
        };
        let Some(targets) = self
            .exports
            .get(&(package.to_owned(), module, name.clone()))
        else {
            return Reach::None;
        };
        for target in targets {
            let mut followed = target.clone();
            followed.extend(rest.iter().skip(1).cloned());
            match self.reach_path(package, &followed, deep.saturating_add(1), budget) {
                Reach::None => {}
                Reach::One(to, _) => return Reach::One(to, Rule::ReExport),
                Reach::Many => return Reach::Many,
            }
        }
        Reach::None
    }
}

fn one(found: &[NodeId]) -> Reach {
    match found {
        [] => Reach::None,
        [only] => Reach::One(only.clone(), Rule::SameModule),
        _ => Reach::Many,
    }
}
