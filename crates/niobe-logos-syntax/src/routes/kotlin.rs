// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The routes a Kotlin file serves: those its classes map by their
//! annotations, read into the rules `jvm.rs` holds, and Ktor's, a `get`,
//! `post`, … called bare with the handler as its trailing lambda,
//! `get("/shapes/{id}") { … }`, after the prefix of each `route("/api") { … }`
//! whose lambda holds it.

use tree_sitter::Node;

use super::jvm::{self, Annotation, LISTED, Value, listed, rooted};
use super::{ABOVE, Endpoint, Found, Role, placed, segments, served_path, walk_under};
use crate::FileItems;

/// The methods Ktor registers a handler with, by their own name.
const VERBS: [&str; 7] = ["get", "post", "put", "patch", "delete", "head", "options"];

/// The routes a Kotlin file serves or, by a Feign client, requests, each
/// placed in `file`.
pub(crate) fn read(root: Node<'_>, source: &[u8], file: &FileItems) -> Vec<Endpoint> {
    let mut found = Vec::new();
    walk_under(root, |node, above| match node.kind() {
        "class_declaration" => found.extend(mapped(node, source)),
        "call_expression" => found.extend(ktor(node, source, above)),
        _ => {}
    });
    placed(found, file)
}

/// The routes a class's functions map by their annotations.
fn mapped(class: Node<'_>, source: &[u8]) -> Vec<Found> {
    let owner = jvm::owner(&annotations(class, source));
    let Some(body) = child_of(class, "class_body") else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut cursor = body.walk();
    for member in body
        .named_children(&mut cursor)
        .filter(|member| member.kind() == "function_declaration")
    {
        if let Some(name) = child_of(member, "simple_identifier") {
            let line = name.start_position().row.saturating_add(1);
            found.extend(jvm::routes(&owner, &annotations(member, source), line));
        }
    }
    found
}

/// The route a bare `get("/shapes") { … }` registers, after the prefix of
/// each `route("/api") { … }` around it. A path written without its
/// leading `/` is read only inside a `routing` or `route` lambda, where
/// Ktor joins it to the route's.
fn ktor(call: Node<'_>, source: &[u8], above: &[Node<'_>]) -> Option<Found> {
    let verb = call
        .named_child(0)
        .filter(|name| name.kind() == "simple_identifier")?
        .utf8_text(source)
        .ok()
        .filter(|verb| VERBS.contains(verb))?;
    let suffix = child_of(call, "call_suffix")?;
    child_of(suffix, "annotated_lambda")?;
    let argument =
        child_of(suffix, "value_arguments").and_then(|arguments| arguments.named_child(0));
    let written = match argument {
        Some(argument) => kotlin_string(unnamed(argument)?, source)?,
        None => String::new(),
    };
    let (prefix, routed) = routes_around(above, source);
    if !written.starts_with('/') && !routed {
        return None;
    }
    Some(Found {
        role: Role::Serves,
        line: argument
            .unwrap_or(call)
            .start_position()
            .row
            .saturating_add(1),
        method: Some(verb.to_ascii_uppercase()),
        path: served_path(&rooted(&written), &prefix)?,
        handler_line: None,
        handler_name: None,
    })
}

/// The prefixes of the `route` calls whose lambda holds a call, outermost
/// first, and whether a `routing` or `route` lambda holds it at all.
fn routes_around(above: &[Node<'_>], source: &[u8]) -> (Vec<String>, bool) {
    let nearest = above.len().saturating_sub(ABOVE);
    let mut prefix = Vec::new();
    let mut routed = false;
    for at in nearest..above.len() {
        let (Some(lambda), Some(annotated), Some(suffix), Some(outer)) = (
            above.get(at),
            at.checked_sub(1).and_then(|at| above.get(at)),
            at.checked_sub(2).and_then(|at| above.get(at)),
            at.checked_sub(3).and_then(|at| above.get(at)),
        ) else {
            continue;
        };
        if lambda.kind() != "lambda_literal"
            || annotated.kind() != "annotated_lambda"
            || suffix.kind() != "call_suffix"
        {
            continue;
        }
        let name = outer
            .named_child(0)
            .filter(|name| name.kind() == "simple_identifier")
            .and_then(|name| name.utf8_text(source).ok());
        match name {
            Some("routing") => routed = true,
            Some("route") => {
                routed = true;
                if let Some(written) = child_of(*suffix, "value_arguments")
                    .and_then(|arguments| arguments.named_child(0))
                    .and_then(unnamed)
                    .and_then(|path| kotlin_string(path, source))
                {
                    prefix.extend(segments(&rooted(&written)));
                }
            }
            _ => {}
        }
    }
    (prefix, routed)
}

/// The annotations a declaration's modifiers hold.
fn annotations(declaration: Node<'_>, source: &[u8]) -> Vec<Annotation> {
    let Some(modifiers) = child_of(declaration, "modifiers") else {
        return Vec::new();
    };
    let mut cursor = modifiers.walk();
    modifiers
        .named_children(&mut cursor)
        .filter(|child| child.kind() == "annotation")
        .filter_map(|annotation| read_annotation(annotation, source))
        .collect()
}

/// An annotation, `@RestController` or `@GetMapping("/shapes")`, by the
/// last name its type is written with.
fn read_annotation(annotation: Node<'_>, source: &[u8]) -> Option<Annotation> {
    let invocation = child_of(annotation, "constructor_invocation");
    let written = invocation.unwrap_or(annotation);
    let kind = child_of(written, "user_type")?;
    let mut cursor = kind.walk();
    let name = kind
        .named_children(&mut cursor)
        .filter(|part| part.kind() == "type_identifier")
        .last()?;
    let mut read = Annotation {
        name: name.utf8_text(source).ok()?.to_owned(),
        line: annotation.start_position().row.saturating_add(1),
        unnamed: Vec::new(),
        named: Vec::new(),
    };
    if let Some(arguments) =
        invocation.and_then(|invocation| child_of(invocation, "value_arguments"))
    {
        let mut cursor = arguments.walk();
        for argument in arguments
            .named_children(&mut cursor)
            .filter(|argument| argument.kind() == "value_argument")
        {
            match (named_key(argument, source), unnamed(argument)) {
                (Some(key), Some(value)) => read.named.push((key, value_of(value, source))),
                (None, Some(value)) => read.unnamed.push(value_of(value, source)),
                (_, None) => {}
            }
        }
    }
    Some(read)
}

/// The name an argument is given, `path` of `path = "/shapes"`.
fn named_key(argument: Node<'_>, source: &[u8]) -> Option<String> {
    let mut cursor = argument.walk();
    let assigned = argument
        .children(&mut cursor)
        .any(|child| child.kind() == "=");
    let key = argument
        .named_child(0)
        .filter(|key| assigned && key.kind() == "simple_identifier")?;
    key.utf8_text(source).ok().map(str::to_owned)
}

/// The value an argument is: its last child that is not a comment.
fn unnamed(argument: Node<'_>) -> Option<Node<'_>> {
    let mut cursor = argument.walk();
    argument
        .named_children(&mut cursor)
        .filter(|child| !child.kind().ends_with("comment"))
        .last()
}

/// What an argument holds: a string literal, a name — `RequestMethod.POST`
/// or `POST` — or a list of either.
fn value_of(node: Node<'_>, source: &[u8]) -> Value {
    match node.kind() {
        "collection_literal" => {
            let mut cursor = node.walk();
            let items: Vec<Value> = node
                .named_children(&mut cursor)
                .filter(|item| !item.kind().ends_with("comment"))
                .take(LISTED)
                .map(|item| value_of(item, source))
                .collect();
            listed(items)
        }
        "string_literal" => {
            kotlin_string(node, source).map_or(Value::Other, |text| Value::Strings(vec![text]))
        }
        "navigation_expression" | "simple_identifier" => {
            last_name(node, source).map_or(Value::Other, |name| Value::Names(vec![name.to_owned()]))
        }
        _ => Value::Other,
    }
}

/// The name an identifier is, or the last a navigation reaches,
/// `POST` of `RequestMethod.POST`.
fn last_name<'s>(node: Node<'_>, source: &'s [u8]) -> Option<&'s str> {
    match node.kind() {
        "simple_identifier" => node.utf8_text(source).ok(),
        "navigation_expression" => {
            let mut cursor = node.walk();
            let suffix = node
                .named_children(&mut cursor)
                .filter(|child| child.kind() == "navigation_suffix")
                .last()?;
            child_of(suffix, "simple_identifier")?
                .utf8_text(source)
                .ok()
        }
        _ => None,
    }
}

/// A Kotlin string literal's text, its quotes left out, where it holds no
/// template and no backslash: an escape, or in a raw string a backslash
/// written as itself, which no route is written with.
fn kotlin_string(node: Node<'_>, source: &[u8]) -> Option<String> {
    if node.kind() != "string_literal" {
        return None;
    }
    let mut cursor = node.walk();
    let mut text = String::new();
    for part in node.named_children(&mut cursor) {
        let content = (part.kind() == "string_content")
            .then(|| part.utf8_text(source).ok())
            .flatten()
            .filter(|content| !content.contains('\\'))?;
        text.push_str(content);
    }
    Some(text)
}

/// A node's first named child of `kind`.
fn child_of<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .find(|child| child.kind() == kind)
}
