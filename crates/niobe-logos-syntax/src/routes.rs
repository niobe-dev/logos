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

mod go;
mod java;
mod jvm;
mod kotlin;
mod python;
mod rust;
mod script;

pub(crate) use go::read as go;
pub(crate) use java::read as java;
pub(crate) use kotlin::read as kotlin;
pub(crate) use python::read as python;
pub(crate) use rust::read as rust;
pub(crate) use script::read as script;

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

/// The most nodes looked through above a route, or along the calls its
/// router is built by, for the prefixes around it, so that a route nested
/// or chained ever deeper costs no more: a few dozen levels of routers,
/// as deep as any written by hand.
const ABOVE: usize = 256;

/// The line a call's path is written on, counted from 1: its first
/// argument's, since a chained call starts where its receiver does.
fn written_on(call: Node<'_>) -> usize {
    first_argument(call)
        .unwrap_or(call)
        .start_position()
        .row
        .saturating_add(1)
}

fn first_argument(call: Node<'_>) -> Option<Node<'_>> {
    let arguments = call.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    let first = arguments.named_children(&mut cursor).next();
    first.filter(|first| first.kind() != "comment")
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
/// `:id`, `*rest`, `{id}`, `<int:id>`, `[id]`, `${id}` or an f-string's
/// `{id}` anywhere in it; Go's `{$}`, which only ends a pattern, is no
/// segment.
fn segments(path: &str) -> Vec<String> {
    let end = path.find(['?', '#']).unwrap_or(path.len());
    path[..end]
        .split('/')
        .filter(|segment| !segment.is_empty() && *segment != "{$}")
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
    segment.starts_with('*')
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
    walk_under(root, |node, _| visit(node));
}

/// Calls `visit` on every node under `root` with the nodes above it, from
/// `root` down to its parent: a syntax tree keeps no node's parent, so
/// asking a node for one walks down from the root again.
fn walk_under<'t>(root: Node<'t>, mut visit: impl FnMut(Node<'t>, &[Node<'t>])) {
    let mut cursor = root.walk();
    let mut above: Vec<Node<'t>> = Vec::new();
    loop {
        let node = cursor.node();
        visit(node, &above);
        if cursor.goto_first_child() {
            above.push(node);
            continue;
        }
        loop {
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return;
            }
            above.pop();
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
}
