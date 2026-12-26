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

use std::collections::HashMap;

use niobe_logos_core::link::{Known, LinkKind, Route, Use};
use niobe_logos_core::node::{NodeId, NodeKind, Tree};
use niobe_logos_core::{RepoPath, Symbol};
use niobe_logos_scip::{Document, Role};
use niobe_logos_syntax::{Call, Parameter, Rule, bound};

use super::File;

/// The parameters of `file` the tree holds, each under its function there
/// rather than as one an earlier file named.
fn placed<'f>(file: &File<'f>, tree: &Tree) -> Vec<&'f Parameter> {
    let at = NodeId::Path(file.path.clone());
    file.items
        .parameters()
        .unwrap_or_default()
        .iter()
        .filter(|parameter| tree.child_holding(&at, &id(parameter.symbol())).is_some())
        .collect()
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

/// The uses of `file`'s parameters the compiler's `document` names: each
/// reference to a local it defines where a parameter's name is written.
pub(super) fn exact(file: &File<'_>, document: &Document, tree: &Tree, uses: &mut Vec<Use>) {
    let mut on_line: HashMap<usize, Vec<&Parameter>> = HashMap::new();
    for parameter in placed(file, tree) {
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

/// The uses of `file`'s parameters the syntax read, best effort.
pub(super) fn best_effort(file: &File<'_>, tree: &Tree, uses: &mut Vec<Use>) {
    let Some(label) = Rule::ParameterName.label() else {
        return;
    };
    for parameter in placed(file, tree) {
        uses.extend(
            parameter
                .uses()
                .iter()
                .map(|line| reference(parameter, *line, Known::BestEffort(label.clone()))),
        );
    }
}

/// Each argument of a call among `uses` bound to the parameter of the
/// callee it reaches, as `passes` from the part calling.
pub(super) fn passes(files: &[File<'_>], tree: &Tree, uses: &[Use]) -> Vec<Use> {
    let mut callees: HashMap<&Symbol, Vec<&Parameter>> = HashMap::new();
    let mut calls: HashMap<(&RepoPath, usize, &str), Vec<&Call>> = HashMap::new();
    for file in files {
        for parameter in placed(file, tree) {
            callees
                .entry(parameter.function())
                .or_default()
                .push(parameter);
        }
        for call in file.items.calls() {
            calls
                .entry((file.path, call.line(), call.name()))
                .or_default()
                .push(call);
        }
    }
    let mut taken: HashMap<(&RepoPath, usize, &str), usize> = HashMap::new();
    let mut passed = Vec::new();
    for one in uses.iter().filter(|one| one.kind == LinkKind::Calls) {
        let NodeId::Symbol(function) = &one.to else {
            continue;
        };
        let Some(parameters) = callees.get(function.as_ref()) else {
            continue;
        };
        let (Some(line), Some(path)) = (one.line, file_of(tree, &one.from)) else {
            continue;
        };
        let key = (path, line, function.name().as_str());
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
