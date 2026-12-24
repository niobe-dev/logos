// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The part a question names: by its symbol, by its path from the
//! repository's root, by a `path:line`, the narrowest part holding that
//! line, or by its name alone where it is no symbol or path the tree holds.
//! A name several parts carry is refused with each of them listed, so the
//! asker picks one rather than being answered about a part they did not
//! mean.

use niobe_logos_cli::anchoring::Asked;
use niobe_logos_cli::graph::Loaded;
use niobe_logos_core::node::Tree;
use niobe_logos_core::printable::{Shape, defuse};
use niobe_logos_core::{NodeId, RepoPath};

use crate::{Failure, PATH_SHOWN, failed};

/// The most parts a name several carry lists.
const MOST_LISTED: usize = 20;

/// The part `written` names in `tree`, the root where none is named; the
/// parts the syntax tier read of each file in `loaded` place a line.
pub(crate) fn part_named(
    tree: &Tree,
    loaded: &Loaded,
    written: Option<&str>,
) -> Result<NodeId, Failure> {
    let Some(written) = written.map(|written| written.trim_end_matches('/')) else {
        return Ok(NodeId::Path(RepoPath::root()));
    };
    match Asked::parse(written) {
        Ok(Asked::Symbol(symbol)) => {
            let id = NodeId::from(symbol);
            if tree.get(&id).is_some() {
                return Ok(id);
            }
        }
        Ok(Asked::Path { path, line: None }) => {
            let id = NodeId::Path(path);
            if tree.get(&id).is_some() {
                return Ok(id);
            }
        }
        Ok(Asked::Path {
            path,
            line: Some(line),
        }) => return at_line(tree, loaded, path, line),
        Err(_) => {}
    }
    let carrying = carrying(tree, written);
    match carrying.as_slice() {
        [] => Err(failed(format!(
            "`{}` is no part the index holds; `logos graph` lists the parts under the root",
            shown(written)
        ))),
        [one] => Ok(one.clone()),
        // Each line of the list is defused as it is written, so it is kept
        // on its lines rather than defused again as one.
        several => Err(Failure {
            done: String::new(),
            why: listed(tree, written, several),
        }),
    }
}

/// The narrowest part of the file at `path` holding `line`, the file where
/// no part does.
fn at_line(tree: &Tree, loaded: &Loaded, path: RepoPath, line: usize) -> Result<NodeId, Failure> {
    let file = NodeId::Path(path);
    if tree.get(&file).is_none() {
        return Err(failed(format!(
            "`{}` is no file the index holds",
            shown(&file.to_string())
        )));
    }
    let NodeId::Path(path) = &file else {
        return Ok(file);
    };
    let narrowest = loaded
        .files()
        .find(|(read, _)| *read == path)
        .and_then(|(_, items)| items.narrowest(line, line))
        .map(|item| NodeId::from(item.symbol().clone()))
        .filter(|id| tree.get(id).is_some());
    Ok(narrowest.unwrap_or(file))
}

/// Every part of `tree` whose name is `written`, a function's with or
/// without its `()`, in the order their ids sort.
fn carrying(tree: &Tree, written: &str) -> Vec<NodeId> {
    let bare = written.strip_suffix("()").unwrap_or(written);
    let mut found = Vec::new();
    let mut walk = vec![tree.root().id().clone()];
    while let Some(at) = walk.pop() {
        for child in tree.children(&at) {
            let name = child.name();
            if name == written || name.strip_suffix("()").unwrap_or(name) == bare {
                found.push(child.id().clone());
            }
            walk.push(child.id().clone());
        }
    }
    found.sort();
    found
}

/// The refusal of a name `several` parts carry, each listed with the part
/// holding it.
fn listed(tree: &Tree, written: &str, several: &[NodeId]) -> String {
    let mut out = format!(
        "`{}` names {} parts; name one by its symbol or its path:",
        shown(written),
        several.len()
    );
    for id in several.iter().take(MOST_LISTED) {
        let within = tree
            .get(id)
            .and_then(|node| node.parent())
            .map(|parent| format!(", in {}", shown(&parent.to_string())))
            .unwrap_or_default();
        out.push_str(&format!("\n  {}{within}", shown(&id.to_string())));
    }
    if several.len() > MOST_LISTED {
        out.push_str(&format!("\n  and {} more", several.len() - MOST_LISTED));
    }
    out
}

fn shown(text: &str) -> String {
    defuse(text, Shape::Line, PATH_SHOWN)
}
