// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A function's parameters, each a part under it, and the uses that reach
//! one: its function's body naming it — exact where the compiler's
//! document defines a local at the parameter's name and refers to that
//! local, best effort under `parameter-name` where only the syntax read
//! the body — and a call's argument binding to it, `passes`, known as the
//! call it is passed in is known. A call is matched to the syntax's call
//! by its file, its line and the name it calls, the first use of a name
//! on a line to the first call of it written there and so on, and its
//! arguments are bound as [`bound`] binds them.

use std::collections::{HashMap, HashSet};

use niobe_logos_core::link::{Known, LinkKind, Route, Use};
use niobe_logos_core::node::{NodeId, NodeKind, Tree};
use niobe_logos_core::{RepoPath, Symbol};
use niobe_logos_scip::{Document, Role};
use niobe_logos_syntax::{Call, Parameter, Rule, bound};

use super::File;

/// The parameters of each file the tree holds, in the order of the files,
/// each under its function there rather than as one an earlier file named.
/// Read once per graph, since the uses of the parameters and the arguments
/// bound to them both start from it.
pub(super) struct Placed<'f> {
    each: Vec<Vec<&'f Parameter>>,
}

impl<'f> Placed<'f> {
    pub(super) fn of(files: &[File<'f>], tree: &Tree) -> Self {
        let each = files
            .iter()
            .map(|file| {
                let at = NodeId::Path(file.path.clone());
                file.items
                    .parameters()
                    .unwrap_or_default()
                    .iter()
                    .filter(|parameter| tree.child_holding(&at, &id(parameter.symbol())).is_some())
                    .collect()
            })
            .collect();
        Self { each }
    }

    /// The parameters of the file at `at` among the files read.
    pub(super) fn in_file(&self, at: usize) -> &[&'f Parameter] {
        self.each.get(at).map_or(&[], Vec::as_slice)
    }
}

fn id(symbol: &Symbol) -> NodeId {
    NodeId::Symbol(Box::new(symbol.clone()))
}

/// A use of `parameter` by its function, on `line`.
fn reference(parameter: &Parameter, line: usize, known: Known) -> Use {
    Use {
        from: id(parameter.function()),
        to: id(parameter.symbol()),
        kind: LinkKind::References,
        known,
        route: Route::Unwritten,
        line: Some(line),
    }
}

/// The uses of a file's `parameters` the compiler's `document` names: each
/// reference to a local it defines where a parameter's name is written.
pub(super) fn exact(parameters: &[&Parameter], document: &Document, uses: &mut Vec<Use>) {
    let mut on_line: HashMap<usize, Vec<&Parameter>> = HashMap::new();
    for &parameter in parameters {
        on_line
            .entry(parameter.name().line())
            .or_default()
            .push(parameter);
    }
    if on_line.is_empty() {
        return;
    }
    let mut locals: HashMap<u32, &Parameter> = HashMap::new();
    for local in document.locals() {
        if local.role() != Role::Definition {
            continue;
        }
        let named = on_line.get(&local.line()).and_then(|here| {
            here.iter()
                .find(|parameter| parameter.name().starts_at(local.column()))
        });
        if let Some(parameter) = named {
            locals.insert(local.local(), parameter);
        }
    }
    for local in document.locals() {
        if local.role() == Role::Definition {
            continue;
        }
        if let Some(parameter) = locals.get(&local.local()) {
            uses.push(reference(parameter, local.line(), Known::Exact));
        }
    }
}

/// The uses of a file's `parameters` the syntax read, best effort.
pub(super) fn best_effort(parameters: &[&Parameter], uses: &mut Vec<Use>) {
    let Some(label) = Rule::ParameterName.label() else {
        return;
    };
    for &parameter in parameters {
        uses.extend(
            parameter
                .uses()
                .iter()
                .map(|line| reference(parameter, *line, Known::BestEffort(label.clone()))),
        );
    }
}

/// Each argument of a call among `uses` bound to the parameter of the
/// callee it reaches, as `passes` from the part calling. Only the calls
/// of a name some function with parameters has are kept to be matched,
/// and the file of each part calling is found once however many calls
/// it makes.
pub(super) fn passes(
    files: &[File<'_>],
    placed: &Placed<'_>,
    tree: &Tree,
    uses: &[Use],
) -> Vec<Use> {
    let mut callees: HashMap<&Symbol, Vec<&Parameter>> = HashMap::new();
    for &parameter in placed.each.iter().flatten() {
        callees
            .entry(parameter.function())
            .or_default()
            .push(parameter);
    }
    if callees.is_empty() {
        return Vec::new();
    }
    let names: HashSet<&str> = callees
        .keys()
        .map(|function| function.name().as_str())
        .collect();
    let mut file_at: HashMap<&RepoPath, usize> = HashMap::with_capacity(files.len());
    let mut calls: HashMap<(usize, usize, &str), Vec<&Call>> = HashMap::new();
    for (at, file) in files.iter().enumerate() {
        file_at.insert(file.path, at);
        for call in file.items.calls() {
            if names.contains(call.name()) {
                calls
                    .entry((at, call.line(), call.name()))
                    .or_default()
                    .push(call);
            }
        }
    }
    let mut calling: HashMap<&NodeId, Option<usize>> = HashMap::new();
    let mut taken: HashMap<(usize, usize, &str), usize> = HashMap::new();
    let mut passed = Vec::new();
    for one in uses.iter().filter(|one| one.kind == LinkKind::Calls) {
        let NodeId::Symbol(function) = &one.to else {
            continue;
        };
        let Some(parameters) = callees.get(function.as_ref()) else {
            continue;
        };
        let file = *calling.entry(&one.from).or_insert_with(|| {
            file_of(tree, &one.from).and_then(|path| file_at.get(path).copied())
        });
        let (Some(line), Some(file)) = (one.line, file) else {
            continue;
        };
        let key = (file, line, function.name().as_str());
        let rank = taken.entry(key).or_default();
        let Some(call) = calls.get(&key).and_then(|here| here.get(*rank)) else {
            continue;
        };
        *rank = rank.saturating_add(1);
        passed.extend(bound(call, parameters).into_iter().map(|parameter| Use {
            from: one.from.clone(),
            to: id(parameter.symbol()),
            kind: LinkKind::Passes,
            known: one.known.clone(),
            route: Route::Unwritten,
            line: Some(line),
        }));
    }
    passed
}

/// The file holding the part `id` names.
fn file_of<'t>(tree: &'t Tree, id: &NodeId) -> Option<&'t RepoPath> {
    let mut at = tree.get(id)?;
    loop {
        match (at.kind(), at.id()) {
            (NodeKind::File, NodeId::Path(path)) => return Some(path),
            (NodeKind::File, NodeId::Symbol(_)) | (NodeKind::Folder, _) => return None,
            (
                NodeKind::Namespace | NodeKind::Type | NodeKind::Function | NodeKind::Parameter,
                _,
            ) => {
                at = tree.get(at.parent()?)?;
            }
        }
    }
}
