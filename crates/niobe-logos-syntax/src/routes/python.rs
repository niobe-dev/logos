// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The routes a Python module serves, read from the decorators a web
//! framework registers its handlers with.

use std::collections::HashMap;

use tree_sitter::Node;

use super::{Endpoint, Found, Role, first_argument, placed, segments, served_path, walk};
use crate::FileItems;

/// The decorator methods a Python web framework registers a handler with:
/// FastAPI's, Flask's, Starlette's and aiohttp's among them.
const PYTHON_SERVES: [&str; 10] = [
    "get",
    "post",
    "put",
    "patch",
    "delete",
    "head",
    "options",
    "route",
    "api_route",
    "websocket",
];

/// The routes a Python file's decorators serve, each placed in `file`.
pub(crate) fn read(root: Node<'_>, source: &[u8], file: &FileItems) -> Vec<Endpoint> {
    let prefixes = python_prefixes(root, source);
    let mut found = Vec::new();
    walk(root, |node| {
        if node.kind() != "decorated_definition" {
            return;
        }
        let handler_line = node
            .child_by_field_name("definition")
            .map(|definition| definition.start_position().row.saturating_add(1));
        let mut cursor = node.walk();
        for decorator in node.named_children(&mut cursor) {
            if decorator.kind() != "decorator" {
                continue;
            }
            let Some(call) = decorator
                .named_child(0)
                .filter(|call| call.kind() == "call")
            else {
                continue;
            };
            let Some(function) = call
                .child_by_field_name("function")
                .filter(|function| function.kind() == "attribute")
            else {
                continue;
            };
            let Some(registered) = function
                .child_by_field_name("attribute")
                .and_then(|name| name.utf8_text(source).ok())
                .filter(|registered| PYTHON_SERVES.contains(registered))
            else {
                continue;
            };
            let prefix = function
                .child_by_field_name("object")
                .and_then(|object| object.utf8_text(source).ok())
                .and_then(|object| prefixes.get(object))
                .map_or(&[][..], Vec::as_slice);
            let method = match registered {
                "route" | "api_route" => python_methods(call, source),
                "websocket" => None,
                verb => Some(verb.to_ascii_uppercase()),
            };
            let Some(path) = first_argument(call)
                .and_then(|string| python_string(string, source))
                .and_then(|written| served_path(&written, prefix))
            else {
                continue;
            };
            found.push(Found {
                role: Role::Serves,
                line: decorator.start_position().row.saturating_add(1),
                method,
                path,
                handler_line,
                handler_name: None,
            });
        }
    });
    placed(found, file)
}

/// The prefix each router of a Python module is made with at its top, by
/// the name it is assigned to: FastAPI's `APIRouter(prefix="/api")` and
/// Flask's `Blueprint("shapes", __name__, url_prefix="/api")`.
fn python_prefixes(root: Node<'_>, source: &[u8]) -> HashMap<String, Vec<String>> {
    let mut prefixes = HashMap::new();
    let mut cursor = root.walk();
    for statement in root.named_children(&mut cursor) {
        let Some(assignment) = statement
            .named_child(0)
            .filter(|assignment| assignment.kind() == "assignment")
        else {
            continue;
        };
        let name = assignment
            .child_by_field_name("left")
            .filter(|left| left.kind() == "identifier")
            .and_then(|left| left.utf8_text(source).ok());
        let call = assignment
            .child_by_field_name("right")
            .filter(|right| right.kind() == "call");
        let (Some(name), Some(call)) = (name, call) else {
            continue;
        };
        let prefix = keyword(call, source, &["prefix", "url_prefix"])
            .and_then(|value| python_string(value, source))
            .filter(|prefix| prefix.starts_with('/'));
        if let Some(prefix) = prefix {
            prefixes.insert(name.to_owned(), segments(&prefix));
        }
    }
    prefixes
}

/// The value of the first of `names` a Python call is given by keyword.
fn keyword<'t>(call: Node<'t>, source: &[u8], names: &[&str]) -> Option<Node<'t>> {
    let arguments = call.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    let argument = arguments.named_children(&mut cursor).find(|argument| {
        argument.kind() == "keyword_argument"
            && argument
                .child_by_field_name("name")
                .and_then(|name| name.utf8_text(source).ok())
                .is_some_and(|name| names.contains(&name))
    })?;
    argument.child_by_field_name("value")
}

/// The one method a Python `route` decorator's `methods` names, as
/// `methods=["POST"]` does; `None` where it names none, several or not as
/// literals, the route then serving any.
fn python_methods(call: Node<'_>, source: &[u8]) -> Option<String> {
    let list = keyword(call, source, &["methods"])
        .filter(|value| matches!(value.kind(), "list" | "tuple"))?;
    let mut cursor = list.walk();
    let mut named = list.named_children(&mut cursor);
    let only = named.next()?;
    match named.next() {
        Some(_) => None,
        None => python_string(only, source).map(|method| method.to_ascii_uppercase()),
    }
}

/// A Python string literal's text, its prefix and quotes left out; an
/// f-string's fields are kept as written, `{id}`, for the path to read as
/// parameters.
fn python_string(node: Node<'_>, source: &[u8]) -> Option<String> {
    if node.kind() != "string" {
        return None;
    }
    let written = node.utf8_text(source).ok()?;
    let quoted = written.trim_start_matches(|letter: char| letter.is_ascii_alphabetic());
    let quotes = match quoted.starts_with("\"\"\"") || quoted.starts_with("'''") {
        true => 3,
        false => 1,
    };
    let inner = quoted.get(quotes..quoted.len().checked_sub(quotes)?)?;
    Some(inner.to_owned())
}
