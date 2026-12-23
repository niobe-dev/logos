// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The routes a JavaScript or TypeScript file serves and requests, read
//! from the calls a server registers its handlers with and a client
//! requests a path with.

use std::collections::HashMap;

use tree_sitter::Node;

use super::{
    Endpoint, Found, Role, closing, first_argument, placed, requested_path, served_path, walk,
    written_on,
};
use crate::FileItems;

/// The methods a JavaScript server registers a handler with, as Express,
/// Fastify, Hono and Koa's router write them.
const SCRIPT_SERVES: [&str; 8] = [
    "get", "post", "put", "patch", "delete", "head", "options", "all",
];

/// The methods a JavaScript client requests a path with.
const SCRIPT_REQUESTS: [&str; 6] = ["get", "post", "put", "patch", "delete", "head"];

/// The functions a JavaScript client requests a path with, the path first.
const SCRIPT_FETCHES: [&str; 4] = ["fetch", "$fetch", "ofetch", "useFetch"];

/// The routes a JavaScript or TypeScript file serves and requests, each
/// placed in `file`.
pub(crate) fn read(root: Node<'_>, source: &[u8], file: &FileItems) -> Vec<Endpoint> {
    let constants = script_constants(root, source);
    let mut found = Vec::new();
    walk(root, |node| {
        if node.kind() != "call_expression" {
            return;
        }
        if let Some(route) = script_call(node, source, &constants) {
            found.push(route);
        }
    });
    placed(found, file)
}

/// The route a JavaScript call serves or requests, where it is one.
fn script_call(
    call: Node<'_>,
    source: &[u8],
    constants: &HashMap<String, String>,
) -> Option<Found> {
    let function = call.child_by_field_name("function")?;
    let line = written_on(call);
    let written = || {
        first_argument(call)
            .and_then(|path| script_string(path, source))
            .map(|written| based(written, constants))
    };
    match function.kind() {
        "identifier" => {
            let name = function.utf8_text(source).ok()?;
            if !SCRIPT_FETCHES.contains(&name) {
                return None;
            }
            requested(line, fetched_method(call, source), &written()?)
        }
        "member_expression" => {
            let method = function
                .child_by_field_name("property")?
                .utf8_text(source)
                .ok()?;
            let object = object_name(function.child_by_field_name("object")?, source)?;
            if SCRIPT_SERVES.contains(&method) && serves(object) {
                Some(Found {
                    role: Role::Serves,
                    line,
                    method: (method != "all").then(|| method.to_ascii_uppercase()),
                    path: served_path(&written()?, &[])?,
                    handler_line: None,
                    handler_name: handler_name(call, source),
                })
            } else if SCRIPT_REQUESTS.contains(&method) && requests(object) {
                requested(line, Some(method.to_ascii_uppercase()), &written()?)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn requested(line: usize, method: Option<String>, written: &str) -> Option<Found> {
    Some(Found {
        role: Role::Requests,
        line,
        method,
        path: requested_path(written)?,
        handler_line: None,
        handler_name: None,
    })
}

/// The text each constant at a script's top holds, by its name, where it
/// is a string: `const BASE = '/api/shapes'`, or `` `${HOST}/api` ``, whose
/// own substitution is read as any other.
fn script_constants(root: Node<'_>, source: &[u8]) -> HashMap<String, String> {
    let mut constants = HashMap::new();
    let mut cursor = root.walk();
    for statement in root.named_children(&mut cursor) {
        let declaration = match statement.kind() {
            "export_statement" => statement.child_by_field_name("declaration"),
            _ => Some(statement),
        };
        let Some(declaration) = declaration.filter(|declaration| {
            matches!(
                declaration.kind(),
                "lexical_declaration" | "variable_declaration"
            )
        }) else {
            continue;
        };
        let mut cursor = declaration.walk();
        for declarator in declaration.named_children(&mut cursor) {
            let name = declarator
                .child_by_field_name("name")
                .filter(|name| name.kind() == "identifier")
                .and_then(|name| name.utf8_text(source).ok());
            let value = declarator
                .child_by_field_name("value")
                .and_then(|value| script_string(value, source));
            if let (Some(name), Some(value)) = (name, value) {
                constants.insert(name.to_owned(), value);
            }
        }
    }
    constants
}

/// A path written after a substitution of a constant `constants` holds,
/// `${BASE}/users`, with the constant's text in its place.
fn based(written: String, constants: &HashMap<String, String>) -> String {
    let Some(rest) = written.strip_prefix("${") else {
        return written;
    };
    let Some(end) = closing(rest) else {
        return written;
    };
    let name = rest.get(..end.saturating_sub(1)).map(str::trim);
    match name.and_then(|name| constants.get(name)) {
        Some(base) => format!("{base}{}", rest.get(end..).unwrap_or_default()),
        None => written,
    }
}

/// The method a `fetch` call's options name: `GET` where it is given no
/// options or options with no `method`, as `fetch` then requests; `None`
/// where the options are not an object written there or the method is not
/// a literal.
fn fetched_method(call: Node<'_>, source: &[u8]) -> Option<String> {
    let arguments = call.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    let Some(options) = arguments
        .named_children(&mut cursor)
        .filter(|argument| argument.kind() != "comment")
        .nth(1)
    else {
        return Some("GET".to_owned());
    };
    if options.kind() != "object" {
        return None;
    }
    let mut cursor = options.walk();
    let method = options.named_children(&mut cursor).find(|pair| {
        pair.kind() == "pair"
            && pair
                .child_by_field_name("key")
                .and_then(|key| key.utf8_text(source).ok())
                .is_some_and(|key| key.trim_matches(['"', '\'']) == "method")
    });
    match method {
        None => Some("GET".to_owned()),
        Some(pair) => pair
            .child_by_field_name("value")
            .and_then(|value| script_string(value, source))
            .filter(|method| !method.contains("${"))
            .map(|method| method.to_ascii_uppercase()),
    }
}

/// Whether an object a route is registered on is named as a server or a
/// router is: `app`, `server`, `fastify`, `hono`, `routes`, or a name
/// ending in `router` or `app` whatever its case.
fn serves(object: &str) -> bool {
    let lower = object.to_ascii_lowercase();
    matches!(lower.as_str(), "server" | "fastify" | "hono" | "routes")
        || lower.ends_with("router")
        || lower.ends_with("app")
}

/// Whether an object a path is requested on is named as a client is:
/// `axios`, `ky`, `request`, or a name ending in `api`, `http`, `client`,
/// `axios`, `instance` or `fetcher` whatever its case.
fn requests(object: &str) -> bool {
    let lower = object.to_ascii_lowercase();
    matches!(lower.as_str(), "ky" | "request")
        || ["api", "http", "client", "axios", "instance", "fetcher"]
            .iter()
            .any(|end| lower.ends_with(end))
}

/// The name an object is written with: an identifier's, or the last
/// property of `this.app` or `deps.api`.
fn object_name<'s>(object: Node<'_>, source: &'s [u8]) -> Option<&'s str> {
    match object.kind() {
        "identifier" | "this" => object.utf8_text(source).ok(),
        "member_expression" => object
            .child_by_field_name("property")?
            .utf8_text(source)
            .ok(),
        _ => None,
    }
}

/// The last argument of a registration that is a bare name, which names
/// the handler: `app.get("/users", auth, listUsers)` is served by
/// `listUsers`.
fn handler_name(call: Node<'_>, source: &[u8]) -> Option<String> {
    let arguments = call.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    let last = arguments.named_children(&mut cursor).last()?;
    match last.kind() {
        "identifier" => last.utf8_text(source).ok().map(str::to_owned),
        _ => None,
    }
}

/// A JavaScript string or template literal's text, its quotes left out
/// and its substitutions kept as written, `${id}`.
fn script_string(node: Node<'_>, source: &[u8]) -> Option<String> {
    match node.kind() {
        "string" | "template_string" => {
            let written = node.utf8_text(source).ok()?;
            let inner = written.get(1..written.len().checked_sub(1)?)?;
            Some(inner.to_owned())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(written: &[&str]) -> Vec<String> {
        written
            .iter()
            .map(|segment| (*segment).to_owned())
            .collect()
    }

    #[test]
    fn a_base_is_put_in_place_only_where_a_constant_holds_it() {
        let constants = HashMap::from([("BASE".to_owned(), "/api/shapes".to_owned())]);
        let based = |written: &str| based(written.to_owned(), &constants);
        assert_eq!(based("${BASE}/7"), "/api/shapes/7");
        assert_eq!(based("${ BASE }"), "/api/shapes");
        assert_eq!(based("${OTHER}/7"), "${OTHER}/7");
        assert_eq!(based("${BASE"), "${BASE");
        assert_eq!(based("/api/${BASE}"), "/api/${BASE}");
        let constants = HashMap::from([("BASE".to_owned(), "${HOST}/api".to_owned())]);
        let written = super::based("${BASE}/shapes".to_owned(), &constants);
        assert_eq!(requested_path(&written), Some(path(&["api", "shapes"])));
    }

    #[test]
    fn a_server_and_a_client_are_told_by_the_name_they_are_written_on() {
        for server in [
            "app",
            "server",
            "fastify",
            "hono",
            "routes",
            "userRouter",
            "router",
            "expressApp",
        ] {
            assert!(serves(server), "{server}");
        }
        for client in [
            "axios",
            "api",
            "http",
            "apiClient",
            "$http",
            "ky",
            "request",
            "axiosInstance",
            "fetcher",
        ] {
            assert!(requests(client), "{client}");
        }
        for neither in ["map", "cache", "params", "res", "headers"] {
            assert!(!serves(neither) && !requests(neither), "{neither}");
        }
    }
}
