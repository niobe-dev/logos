// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The HTTP routes a file serves and the ones it requests, read from the
//! calls a web framework or a client is written with, so that a request one
//! language writes is joined to the handler another serves it with.
//!
//! Only a route written as a literal path is read, after the prefix the
//! same file gives its router (`APIRouter(prefix="/api")`) or the base a
//! constant of the file holds (`${BASE}/users`): a prefix given in another
//! file, a path built by `+` and a route a file names by convention, as a
//! framework's folder of pages does, are not. What is read is a guess
//! from the names a framework and a client are commonly written with, so a
//! join made from it is best effort.

use std::collections::HashMap;

use niobe_logos_core::{NodeKind, Symbol};
use tree_sitter::Node;

use crate::FileItems;

/// Whether a file serves a route or requests it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A handler is registered for it, as `@app.get("/users")` registers
    /// the function under it.
    Serves,
    /// It is requested, as `fetch("/users")` requests it.
    Requests,
}

/// One HTTP route a file serves or requests: its method where the code
/// states one, and its path, each parameter of which is one `*` segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub(crate) from: Option<Symbol>,
    pub(crate) role: Role,
    pub(crate) line: usize,
    pub(crate) method: Option<String>,
    pub(crate) path: Vec<String>,
}

impl Endpoint {
    /// The part that serves or requests it: for a route served, its
    /// handler where the file defines it, else the part the registration
    /// is written in; `None` where that is no part of the file.
    #[must_use]
    pub const fn from(&self) -> Option<&Symbol> {
        self.from.as_ref()
    }

    /// Whether the file serves or requests it.
    #[must_use]
    pub const fn role(&self) -> Role {
        self.role
    }

    /// The line it is written on, counted from 1.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// Its method in capitals, `GET`; `None` where it is any, as Express's
    /// `app.all` serves, or is not written as a literal.
    #[must_use]
    pub fn method(&self) -> Option<&str> {
        self.method.as_deref()
    }

    /// Its path's segments, a parameter's being `*`; never empty, and at
    /// least one of them is not `*`.
    #[must_use]
    pub fn path(&self) -> &[String] {
        &self.path
    }

    /// Whether a request and a route served meet: the same method, or
    /// either any; the same number of segments, each the same or a
    /// parameter on either side; and at least one segment the same on both,
    /// so that two paths of parameters alone never meet.
    #[must_use]
    pub fn meets(&self, other: &Self) -> bool {
        let methods = match (&self.method, &other.method) {
            (Some(one), Some(two)) => one == two,
            _ => true,
        };
        let other = &other.path;
        methods
            && self.path.len() == other.len()
            && self
                .path
                .iter()
                .zip(other)
                .all(|(one, two)| one == two || one == WILD || two == WILD)
            && self
                .path
                .iter()
                .zip(other)
                .any(|(one, two)| one == two && one != WILD)
    }
}

/// A route found before it is placed in a part of the file.
struct Found {
    role: Role,
    line: usize,
    method: Option<String>,
    path: Vec<String>,
    /// The line a handler's definition starts on, where the registration
    /// decorates it.
    handler_line: Option<usize>,
    /// The name an argument gives the handler, where it names one.
    handler_name: Option<String>,
}

const WILD: &str = "*";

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

/// The methods a JavaScript server registers a handler with, as Express,
/// Fastify, Hono and Koa's router write them.
const SCRIPT_SERVES: [&str; 8] = [
    "get", "post", "put", "patch", "delete", "head", "options", "all",
];

/// The methods a JavaScript client requests a path with.
const SCRIPT_REQUESTS: [&str; 6] = ["get", "post", "put", "patch", "delete", "head"];

/// The functions a JavaScript client requests a path with, the path first.
const SCRIPT_FETCHES: [&str; 4] = ["fetch", "$fetch", "ofetch", "useFetch"];

/// The routes a Python file's decorators serve, each placed in `file`.
pub(crate) fn python(root: Node<'_>, source: &[u8], file: &FileItems) -> Vec<Endpoint> {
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

/// The routes a JavaScript or TypeScript file serves and requests, each
/// placed in `file`.
pub(crate) fn script(root: Node<'_>, source: &[u8], file: &FileItems) -> Vec<Endpoint> {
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
    let line = call.start_position().row.saturating_add(1);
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

fn first_argument(call: Node<'_>) -> Option<Node<'_>> {
    let arguments = call.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    let first = arguments.named_children(&mut cursor).next();
    first.filter(|first| first.kind() != "comment")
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

/// The path a route is registered under, after its router's `prefix`:
/// written from `/`, or empty or `/` alone under a prefix.
fn served_path(written: &str, prefix: &[String]) -> Option<Vec<String>> {
    if !written.starts_with('/') && !(written.is_empty() && !prefix.is_empty()) {
        return None;
    }
    let mut path = prefix.to_vec();
    path.extend(segments(written));
    route(path)
}

/// The path a request names: written from `/`, after a base written as a
/// substitution such as `${API}/users`, or after the host of a whole URL.
fn requested_path(written: &str) -> Option<Vec<String>> {
    let path = if let Some((_, after)) = written.split_once("://") {
        &after[after.find('/')?..]
    } else if let Some(rest) = written.strip_prefix("${") {
        &rest[closing(rest)?..]
    } else {
        written
    };
    path.starts_with('/').then(|| route(segments(path)))?
}

/// Where the substitution `rest` is the inside of ends, past its `}`.
fn closing(rest: &str) -> Option<usize> {
    let mut depth = 1_usize;
    for (at, byte) in rest.bytes().enumerate() {
        match byte {
            b'{' => depth = depth.saturating_add(1),
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(at.saturating_add(1));
                }
            }
            _ => {}
        }
    }
    None
}

/// A path's segments up to its query or fragment, each parameter `*`:
/// `:id`, `{id}`, `<int:id>`, `[id]`, `${id}` or an f-string's `{id}`
/// anywhere in it.
fn segments(path: &str) -> Vec<String> {
    let end = path.find(['?', '#']).unwrap_or(path.len());
    path[..end]
        .split('/')
        .filter(|segment| !segment.is_empty())
        .map(|segment| match parameter(segment) {
            true => WILD.to_owned(),
            false => segment.to_owned(),
        })
        .collect()
}

/// A route's segments, where one of them is not a parameter.
fn route(segments: Vec<String>) -> Option<Vec<String>> {
    segments
        .iter()
        .any(|segment| segment != WILD)
        .then_some(segments)
}

fn parameter(segment: &str) -> bool {
    segment == WILD
        || segment.starts_with(':')
        || segment.contains('{')
        || (segment.starts_with('<') && segment.ends_with('>'))
        || (segment.starts_with('[') && segment.ends_with(']'))
}

/// Each route found, in the part that serves or requests it: the
/// function its handler's name names, the first of that name, else the
/// narrowest part holding its handler's line or its own.
fn placed(found: Vec<Found>, file: &FileItems) -> Vec<Endpoint> {
    let mut functions: HashMap<&str, &Symbol> = HashMap::new();
    for item in file.items() {
        if item.kind() == NodeKind::Function {
            functions
                .entry(item.symbol().name().as_str())
                .or_insert(item.symbol());
        }
    }
    let lines: Vec<usize> = found
        .iter()
        .map(|route| route.handler_line.unwrap_or(route.line))
        .collect();
    let holding = file.narrowest_each(&lines);
    found
        .into_iter()
        .zip(holding)
        .map(|(route, held)| {
            let named = route
                .handler_name
                .as_deref()
                .and_then(|name| functions.get(name).map(|symbol| (*symbol).clone()));
            Endpoint {
                from: named.or_else(|| held.map(|item| item.symbol().clone())),
                role: route.role,
                line: route.line,
                method: route.method,
                path: route.path,
            }
        })
        .collect()
}

/// Calls `visit` on every node under `root`, without recursion, so a deep
/// tree cannot overflow the stack.
fn walk(root: Node<'_>, mut visit: impl FnMut(Node<'_>)) {
    let mut cursor = root.walk();
    loop {
        visit(cursor.node());
        if cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return;
            }
        }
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
    fn each_parameter_form_is_one_wild_segment() {
        for written in [
            "/users/:id",
            "/users/{id}",
            "/users/<int:id>",
            "/users/[id]",
            "/users/${id}",
            "/users/{user_id}.json",
        ] {
            assert_eq!(
                served_path(written, &[]),
                Some(path(&["users", "*"])),
                "{written}"
            );
        }
    }

    #[test]
    fn a_request_is_read_after_a_host_or_a_base_and_before_its_query() {
        assert_eq!(
            requested_path("https://example.com:8000/api/users?page=2"),
            Some(path(&["api", "users"]))
        );
        assert_eq!(
            requested_path("${import.meta.env.VITE_API}/api/users#top"),
            Some(path(&["api", "users"]))
        );
        assert_eq!(
            requested_path("${config({ base: 1 })}/api/users"),
            Some(path(&["api", "users"]))
        );
        assert_eq!(requested_path("users"), None);
        assert_eq!(requested_path("https://example.com"), None);
        assert_eq!(requested_path("${base"), None);
    }

    #[test]
    fn a_route_under_a_prefix_is_read_after_it_even_where_it_writes_nothing_more() {
        let prefix = path(&["api", "shapes"]);
        assert_eq!(served_path("", &prefix), Some(path(&["api", "shapes"])));
        assert_eq!(served_path("/", &prefix), Some(path(&["api", "shapes"])));
        assert_eq!(
            served_path("/{id}", &prefix),
            Some(path(&["api", "shapes", "*"]))
        );
        assert_eq!(served_path("", &[]), None);
        assert_eq!(served_path("{id}", &prefix), None);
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
    fn a_path_of_parameters_alone_or_no_segment_is_no_route() {
        assert_eq!(served_path("/", &[]), None);
        assert_eq!(served_path("/:id", &[]), None);
        assert_eq!(served_path("/*", &[]), None);
        assert_eq!(served_path("users", &[]), None);
    }

    #[test]
    fn two_paths_meet_only_on_a_segment_both_write() {
        let served = Endpoint {
            from: None,
            role: Role::Serves,
            line: 1,
            method: None,
            path: path(&["api", "users", "*"]),
        };
        let request = |written: &[&str]| Endpoint {
            role: Role::Requests,
            path: path(written),
            ..served.clone()
        };
        assert!(served.meets(&request(&["api", "users", "*"])));
        assert!(served.meets(&request(&["api", "users", "7"])));
        assert!(served.meets(&request(&["api", "*", "7"])));
        assert!(!served.meets(&request(&["api", "users"])));
        assert!(!served.meets(&request(&["api", "teams", "7"])));
        let wild = Endpoint {
            path: path(&["*", "users"]),
            ..served.clone()
        };
        assert!(!wild.meets(&request(&["api", "*"])));
        let parameters = Endpoint {
            path: path(&["api", "*", "*"]),
            ..served.clone()
        };
        assert!(
            !parameters.meets(&request(&["*", "*", "users"])),
            "the one place both write alike is a parameter in each"
        );
    }

    #[test]
    fn two_routes_meet_only_where_their_methods_agree_or_either_is_any() {
        let route = |method: Option<&str>| Endpoint {
            from: None,
            role: Role::Serves,
            line: 1,
            method: method.map(str::to_owned),
            path: path(&["api", "users"]),
        };
        assert!(route(Some("GET")).meets(&route(Some("GET"))));
        assert!(!route(Some("GET")).meets(&route(Some("DELETE"))));
        assert!(route(None).meets(&route(Some("DELETE"))));
        assert!(route(Some("GET")).meets(&route(None)));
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
