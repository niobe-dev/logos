// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The routes a Go file serves, read from the calls a router registers its
//! handlers with: the standard library's `HandleFunc` and `Handle`, whose
//! pattern may open with its method (`"GET /shapes/{id}"`), gin's and
//! echo's `GET`, chi's and fiber's `Get`, each after the prefix of the
//! group it is called on (`api := r.Group("/api")`, gorilla's
//! `api := r.PathPrefix("/api").Subrouter()`) or of the `Route` its function
//! is handed to (`r.Route("/api", func(r chi.Router) { … })`).

use std::collections::HashMap;

use tree_sitter::Node;

use super::{
    ABOVE, Endpoint, Found, Role, first_argument, placed, segments, served_path, walk_under,
    written_on,
};
use crate::FileItems;

/// The methods gin and echo register a handler with, by their own name.
const SHOUTED: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];

/// The methods chi and fiber register a handler with, by their own name.
const SPOKEN: [&str; 7] = ["Get", "Post", "Put", "Patch", "Delete", "Head", "Options"];

/// The routes a Go file serves, each placed in `file`.
pub(crate) fn read(root: Node<'_>, source: &[u8], file: &FileItems) -> Vec<Endpoint> {
    let mut groups: HashMap<String, Vec<String>> = HashMap::new();
    let mut found = Vec::new();
    walk_under(root, |node, above| match node.kind() {
        "short_var_declaration" | "assignment_statement" => {
            if let Some((name, prefix)) = group(node, source, &groups) {
                groups.insert(name, prefix);
            }
        }
        "call_expression" => {
            if let Some(route) = registration(node, source, &groups, above) {
                found.push(route);
            }
        }
        _ => {}
    });
    placed(found, file)
}

/// The route a call registers, where it is one.
fn registration(
    call: Node<'_>,
    source: &[u8],
    groups: &HashMap<String, Vec<String>>,
    above: &[Node<'_>],
) -> Option<Found> {
    let (object, registered) = selector(call, source)?;
    let written = go_string(first_argument(call)?, source)?;
    let (method, path) = match registered {
        "HandleFunc" | "Handle" => match written.split_once(' ') {
            Some((method, path)) => (Some(method.to_owned()), path.trim_start().to_owned()),
            None => (None, written),
        },
        "Any" | "All" => (None, written),
        verb if SHOUTED.contains(&verb) => (Some(verb.to_owned()), written),
        verb if SPOKEN.contains(&verb) && serves(object, source) => {
            (Some(verb.to_ascii_uppercase()), written)
        }
        _ => return None,
    };
    let mut prefix = routed_prefix(above, source);
    if let Some(group) = object
        .utf8_text(source)
        .ok()
        .and_then(|object| groups.get(object))
    {
        prefix.extend(group.iter().cloned());
    }
    Some(Found {
        role: Role::Serves,
        line: written_on(call),
        method,
        path: served_path(&path, &prefix)?,
        handler_line: None,
        handler_name: handler_name(call, source),
    })
}

/// The object a call is made on and the name of the method called.
fn selector<'t, 's>(call: Node<'t>, source: &'s [u8]) -> Option<(Node<'t>, &'s str)> {
    let function = call
        .child_by_field_name("function")
        .filter(|function| function.kind() == "selector_expression")?;
    let field = function
        .child_by_field_name("field")?
        .utf8_text(source)
        .ok()?;
    Some((function.child_by_field_name("operand")?, field))
}

/// Whether the object a `Get` is called on is a router rather than a
/// client: not `http`, whose `Get` requests a URL, nor a call's result, as
/// resty's `client.R().Get` is, nor a name ending in `client`.
fn serves(object: Node<'_>, source: &[u8]) -> bool {
    let name = match object.kind() {
        "identifier" => object.utf8_text(source).ok(),
        "selector_expression" => object
            .child_by_field_name("field")
            .and_then(|field| field.utf8_text(source).ok()),
        _ => None,
    };
    name.is_some_and(|name| {
        let lower = name.to_ascii_lowercase();
        lower != "http" && !lower.ends_with("client")
    })
}

/// The group a declaration makes, `api := r.Group("/api")` or
/// `api := r.PathPrefix("/api").Subrouter()`, with its prefix after the
/// prefix of the group it is made from. A prefix written without its
/// leading `/` is the same prefix, as gin, echo and fiber join it.
fn group(
    declaration: Node<'_>,
    source: &[u8],
    groups: &HashMap<String, Vec<String>>,
) -> Option<(String, Vec<String>)> {
    let left = declaration.child_by_field_name("left")?;
    let right = declaration.child_by_field_name("right")?;
    let name = left
        .named_child(0)
        .filter(|name| name.kind() == "identifier")?;
    let call = right
        .named_child(0)
        .filter(|call| call.kind() == "call_expression")?;
    let (object, written) = match selector(call, source)? {
        (object, "Group") => (object, go_string(first_argument(call)?, source)?),
        (made, "Subrouter") => {
            let (object, "PathPrefix") = selector(made, source)? else {
                return None;
            };
            (object, go_string(first_argument(made)?, source)?)
        }
        _ => return None,
    };
    let mut prefix = object
        .utf8_text(source)
        .ok()
        .and_then(|object| groups.get(object))
        .cloned()
        .unwrap_or_default();
    prefix.extend(segments(&written));
    Some((name.utf8_text(source).ok()?.to_owned(), prefix))
}

/// The prefixes of the `Route` calls whose function argument holds `call`,
/// the outermost first.
fn routed_prefix(above: &[Node<'_>], source: &[u8]) -> Vec<String> {
    let nearest = above.len().saturating_sub(ABOVE);
    let mut prefix = Vec::new();
    for at in nearest..above.len() {
        let (Some(literal), Some(arguments), Some(outer)) = (
            above.get(at),
            at.checked_sub(1).and_then(|at| above.get(at)),
            at.checked_sub(2).and_then(|at| above.get(at)),
        ) else {
            continue;
        };
        if literal.kind() == "func_literal"
            && arguments.kind() == "argument_list"
            && let Some((_, "Route")) = selector(*outer, source)
            && let Some(written) = first_argument(*outer).and_then(|path| go_string(path, source))
        {
            prefix.extend(segments(&written));
        }
    }
    prefix
}

/// The handler a registration's last argument names: a function by its
/// name, `listShapes`, or a method by its own, `h.listShapes`, or either
/// converted by `http.HandlerFunc` inside the middleware wrapping it,
/// `protect(http.HandlerFunc(h.listShapes))`.
fn handler_name(call: Node<'_>, source: &[u8]) -> Option<String> {
    let arguments = call.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    let last = arguments.named_children(&mut cursor).last()?;
    match last.kind() {
        "call_expression" => converted(last, source, WRAPPED),
        _ => named(last, source),
    }
}

/// How many middleware calls deep a handler is looked for.
const WRAPPED: usize = 8;

/// The function `http.HandlerFunc` converts in `call` or in a call among
/// its arguments, `depth` calls deep at most.
fn converted(call: Node<'_>, source: &[u8], depth: usize) -> Option<String> {
    if selector(call, source).is_some_and(|(_, name)| name == "HandlerFunc") {
        return named(first_argument(call)?, source);
    }
    let depth = depth.checked_sub(1)?;
    let arguments = call.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    arguments
        .named_children(&mut cursor)
        .filter(|argument| argument.kind() == "call_expression")
        .find_map(|argument| converted(argument, source, depth))
}

/// The name an identifier is, or a selector's field, `listShapes` of
/// `h.listShapes`.
fn named(node: Node<'_>, source: &[u8]) -> Option<String> {
    let name = match node.kind() {
        "identifier" => node,
        "selector_expression" => node.child_by_field_name("field")?,
        _ => return None,
    };
    name.utf8_text(source).ok().map(str::to_owned)
}

/// A Go string literal's text, its quotes left out: an interpreted string
/// with no escape in it, or a raw one.
fn go_string(node: Node<'_>, source: &[u8]) -> Option<String> {
    match node.kind() {
        "interpreted_string_literal" | "raw_string_literal" => {
            let written = node.utf8_text(source).ok()?;
            let inner = written.get(1..written.len().checked_sub(1)?)?;
            (!inner.contains('\\') || node.kind() == "raw_string_literal").then(|| inner.to_owned())
        }
        _ => None,
    }
}
