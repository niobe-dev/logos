// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The routes a Rust file serves: the function an attribute registers, as
//! actix's and rocket's `#[get("/shapes")]` do, and the handlers a router's
//! `route` call names, as axum's `.route("/shapes", get(list).post(add))`
//! and actix's `.route("/shapes", web::get().to(list))` do, each after the
//! prefixes of the `nest` around it and of the `scope` it or a router around
//! it is built from, written in the same file.

use std::collections::HashMap;

use tree_sitter::Node;

use super::{
    ABOVE, Endpoint, Found, Role, first_argument, placed, segments, served_path, walk, walk_under,
    written_on,
};
use crate::FileItems;

/// The methods a route is registered for by an attribute or a function of
/// their name; `any` and `route` serve any.
const VERBS: [&str; 9] = [
    "get", "post", "put", "patch", "delete", "head", "options", "any", "route",
];

/// The routes a Rust file serves, each placed in `file`.
pub(crate) fn read(root: Node<'_>, source: &[u8], file: &FileItems) -> Vec<Endpoint> {
    let mut found = Vec::new();
    walk_under(root, |node, above| match node.kind() {
        "attribute_item" => found.extend(attributed(node, source)),
        "call_expression" => found.extend(routed(node, source, above)),
        _ => {}
    });
    placed(found, file)
}

/// The route an attribute registers the function under it for:
/// `#[get("/shapes/{id}")]`, by whatever path the attribute is written.
fn attributed(item: Node<'_>, source: &[u8]) -> Option<Found> {
    let attribute = item.named_child(0)?;
    let name = last_name(attribute.named_child(0)?, source)?;
    if !VERBS.contains(&name) {
        return None;
    }
    let arguments = attribute.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    let written = arguments
        .named_children(&mut cursor)
        .find_map(|token| rust_string(token, source))?;
    Some(Found {
        role: Role::Serves,
        line: item.start_position().row.saturating_add(1),
        method: method(name),
        path: served_path(&written, &[])?,
        handler_line: None,
        handler_name: None,
    })
}

/// The routes a call registers: for a `route` call, one for each method
/// its handler argument names, each served by the function it hands that
/// method, under the path written before it or, as actix's
/// `web::resource("/shapes").route(web::get().to(list))` is, the resource's
/// it is called on; and a `to(list)` called on a resource, for any method.
fn routed(call: Node<'_>, source: &[u8], above: &[Node<'_>]) -> Vec<Found> {
    let (written, handlers) = match call_name(call, source) {
        Some("route") => match first_argument(call).and_then(|path| rust_string(path, source)) {
            Some(written) => (Some(written), second_argument(call)),
            None => (resource(call, source), first_argument(call)),
        },
        Some("to") => {
            let Some(written) = resource(call, source) else {
                return Vec::new();
            };
            let Some(path) = served_path(&written, &prefix(call, source, above)) else {
                return Vec::new();
            };
            return vec![Found {
                role: Role::Serves,
                line: written_on(call),
                method: None,
                path,
                handler_line: None,
                handler_name: handed(call, source),
            }];
        }
        _ => return Vec::new(),
    };
    let (Some(written), Some(handlers)) = (written, handlers) else {
        return Vec::new();
    };
    let prefix = prefix(call, source, above);
    let Some(path) = served_path(&written, &prefix) else {
        return Vec::new();
    };
    let line = written_on(call);
    let mut verbs: Vec<(usize, &str, Option<String>)> = Vec::new();
    let mut handed_on: HashMap<usize, String> = HashMap::new();
    walk(handlers, |node| match call_name(node, source) {
        Some("to") => {
            let verb = node
                .child_by_field_name("function")
                .and_then(|function| function.child_by_field_name("value"));
            if let (Some(verb), Some(handler)) = (verb, handed(node, source)) {
                handed_on.insert(verb.id(), handler);
            }
        }
        Some(verb) if VERBS.contains(&verb) => verbs.push((node.id(), verb, handed(node, source))),
        _ => {}
    });
    verbs
        .into_iter()
        .map(|(id, verb, handler)| Found {
            role: Role::Serves,
            line,
            method: method(verb),
            path: path.clone(),
            handler_line: None,
            handler_name: handler.or_else(|| handed_on.remove(&id)),
        })
        .collect()
}

/// The prefixes a route is registered under, outermost first: for each
/// call whose arguments hold it, the `scope("/api")` that call's receiver is
/// built from, as actix's `web::scope("/api").service(…)` is, and the path
/// of a `nest("/api", …)`, then the `scope` its own receiver is built from.
/// The receivers looked along are `ABOVE` steps between them all.
fn prefix(call: Node<'_>, source: &[u8], above: &[Node<'_>]) -> Vec<String> {
    let nearest = above.len().saturating_sub(ABOVE);
    let mut budget = ABOVE;
    let mut prefix = Vec::new();
    for at in nearest..above.len() {
        let (Some(arguments), Some(outer)) = (
            above.get(at),
            at.checked_sub(1).and_then(|at| above.get(at)),
        ) else {
            continue;
        };
        if arguments.kind() != "arguments" {
            continue;
        }
        scopes(*outer, source, &mut budget, &mut prefix);
        if call_name(*outer, source) == Some("nest")
            && let Some(written) = first_argument(*outer).and_then(|path| rust_string(path, source))
            && written.starts_with('/')
        {
            prefix.extend(segments(&written));
        }
    }
    scopes(call, source, &mut budget, &mut prefix);
    prefix
}

/// The prefix of each `scope("/api")` `call`'s receiver is built from,
/// nearest first, along at most `budget` of its receivers.
fn scopes(call: Node<'_>, source: &[u8], budget: &mut usize, prefix: &mut Vec<String>) {
    for node in receivers(call).take(*budget) {
        *budget = budget.saturating_sub(1);
        if call_name(node, source) == Some("scope")
            && let Some(written) = first_argument(node).and_then(|path| rust_string(path, source))
            && written.starts_with('/')
        {
            prefix.extend(segments(&written));
        }
    }
}

/// The path of the `resource("/shapes")` the receiver of `call` is built
/// from, among its nearest `ABOVE` receivers.
fn resource(call: Node<'_>, source: &[u8]) -> Option<String> {
    receivers(call)
        .take(ABOVE)
        .find(|node| call_name(*node, source) == Some("resource"))
        .and_then(|node| first_argument(node))
        .and_then(|path| rust_string(path, source))
}

/// What a call's receiver is built from, nearest first: each call and each
/// field it is reached through, `scope("/api")` and `App::new()` of
/// `App::new().service(…).scope("/api").route(…)` among them.
fn receivers<'t>(call: Node<'t>) -> impl Iterator<Item = Node<'t>> {
    let first = call
        .child_by_field_name("function")
        .and_then(|function| function.child_by_field_name("value"));
    std::iter::successors(first, |node| {
        if node.kind() == "call_expression" {
            node.child_by_field_name("function")
        } else {
            node.child_by_field_name("value")
        }
    })
}

/// The function a call hands on by its first argument: a method's own,
/// `get(list)`, or the `to` called on a method, `web::get().to(list)`.
fn handed(call: Node<'_>, source: &[u8]) -> Option<String> {
    first_argument(call)
        .and_then(|argument| last_name(argument, source))
        .map(str::to_owned)
}

fn method(verb: &str) -> Option<String> {
    (!matches!(verb, "any" | "route")).then(|| verb.to_ascii_uppercase())
}

/// The name a call calls: `get` of `get(…)`, `web::get(…)` and
/// `router.get(…)`.
fn call_name<'s>(call: Node<'_>, source: &'s [u8]) -> Option<&'s str> {
    if call.kind() != "call_expression" {
        return None;
    }
    let function = call.child_by_field_name("function")?;
    match function.kind() {
        "field_expression" => function
            .child_by_field_name("field")?
            .utf8_text(source)
            .ok(),
        _ => last_name(function, source),
    }
}

/// The last name of a path, `get` of `actix_web::get`, or a name itself.
fn last_name<'s>(node: Node<'_>, source: &'s [u8]) -> Option<&'s str> {
    match node.kind() {
        "identifier" => node.utf8_text(source).ok(),
        "scoped_identifier" => node.child_by_field_name("name")?.utf8_text(source).ok(),
        _ => None,
    }
}

fn second_argument(call: Node<'_>) -> Option<Node<'_>> {
    let arguments = call.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    arguments
        .named_children(&mut cursor)
        .filter(|argument| !argument.kind().ends_with("comment"))
        .nth(1)
}

/// A Rust string literal's text, its quotes left out: a plain string with
/// no escape in it, or a raw one.
fn rust_string(node: Node<'_>, source: &[u8]) -> Option<String> {
    let written = node.utf8_text(source).ok()?;
    match node.kind() {
        "string_literal" => {
            let inner = written.strip_prefix('"')?.strip_suffix('"')?;
            (!inner.contains('\\')).then(|| inner.to_owned())
        }
        "raw_string_literal" => {
            let hashes = written.strip_prefix('r')?;
            let marks = hashes
                .len()
                .saturating_sub(hashes.trim_start_matches('#').len());
            let inner = hashes.get(marks..hashes.len().checked_sub(marks)?)?;
            Some(inner.strip_prefix('"')?.strip_suffix('"')?.to_owned())
        }
        _ => None,
    }
}
