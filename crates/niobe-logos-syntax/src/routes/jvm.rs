// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The routes a Java or Kotlin class serves by its annotations, as each
//! language's reader hands them over: Spring's `@GetMapping("/shapes")`,
//! `@PostMapping`, …, and `@RequestMapping`, its method the one its `method`
//! names, and JAX-RS's `@GET` beside a `@Path("/shapes")`, each after the
//! prefix the class's own `@RequestMapping` or `@Path` gives. A Feign
//! client's interface, `@FeignClient`, requests the routes its methods map,
//! after its `path`. A path written without its leading `/` is the same
//! path, as Spring and JAX-RS read it.

use super::{Found, Role, segments, served_path};

/// An annotation as written: its own name, the last of a qualified one,
/// and its arguments, each unnamed or by its name.
pub(super) struct Annotation {
    pub(super) name: String,
    pub(super) line: usize,
    pub(super) unnamed: Vec<Value>,
    pub(super) named: Vec<(String, Value)>,
}

/// What an annotation's argument holds, as far as a route needs it.
pub(super) enum Value {
    /// One string written as a literal, or a list of them.
    Strings(Vec<String>),
    /// A name, `RequestMethod.POST`'s last, or a list of them.
    Names(Vec<String>),
    /// Anything else: a constant, a call, a string built of others.
    Other,
}

/// The most strings or names an argument's list is read for, so that a
/// method's routes, each of the class's paths after each of its own, stay
/// a few hundred however long a list is written.
pub(super) const LISTED: usize = 16;

/// A list's items as one value: its strings, or its names, where every item
/// is one; otherwise none that is read.
pub(super) fn listed(items: Vec<Value>) -> Value {
    let mut strings = Vec::new();
    let mut names = Vec::new();
    for item in items {
        match item {
            Value::Strings(more) => strings.extend(more),
            Value::Names(more) => names.extend(more),
            Value::Other => return Value::Other,
        }
    }
    match (strings.is_empty(), names.is_empty()) {
        (false, true) => Value::Strings(strings),
        (true, false) => Value::Names(names),
        _ => Value::Other,
    }
}

/// What a class gives each route its methods map: the prefixes it maps
/// them under, `None` where one is not written as a literal, and whether
/// they are served or, in a Feign client, requested.
pub(super) struct Owner {
    prefixes: Option<Vec<String>>,
    role: Role,
}

/// What a class's annotations give the routes its methods map.
pub(super) fn owner(annotations: &[Annotation]) -> Owner {
    let feign = annotations
        .iter()
        .find(|annotation| annotation.name == "FeignClient");
    let mapping = annotations
        .iter()
        .find(|annotation| matches!(annotation.name.as_str(), "RequestMapping" | "Path"));
    let prefixes = match (feign, mapping) {
        (Some(feign), _) => written(feign, &["path"], false),
        (None, Some(mapping)) => written(mapping, &["value", "path"], true),
        (None, None) => Some(vec![String::new()]),
    };
    Owner {
        prefixes,
        role: if feign.is_some() {
            Role::Requests
        } else {
            Role::Serves
        },
    }
}

/// The routes a method's annotations map, under what its class gives them,
/// each placed at `handler_line`, the line its name is written on.
pub(super) fn routes(owner: &Owner, annotations: &[Annotation], handler_line: usize) -> Vec<Found> {
    let Some((method, annotation)) = mapped(annotations) else {
        return Vec::new();
    };
    let (Some(prefixes), Some(paths)) = (
        &owner.prefixes,
        written(annotation, &["value", "path"], true),
    ) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for prefix in prefixes {
        let prefix = segments(&rooted(prefix));
        for path in &paths {
            if let Some(path) = served_path(&rooted(path), &prefix) {
                found.push(Found {
                    role: owner.role,
                    line: annotation.line,
                    method: method.clone(),
                    path,
                    handler_line: Some(handler_line),
                    handler_name: None,
                });
            }
        }
    }
    found
}

/// The method a method's annotations map it for, `None` for any, and the
/// annotation its path is written in: a Spring mapping, or JAX-RS's
/// `@GET`, …, beside the `@Path` it has, if any.
fn mapped(annotations: &[Annotation]) -> Option<(Option<String>, &Annotation)> {
    for annotation in annotations {
        let method = match annotation.name.as_str() {
            "GetMapping" => "GET",
            "PostMapping" => "POST",
            "PutMapping" => "PUT",
            "PatchMapping" => "PATCH",
            "DeleteMapping" => "DELETE",
            "RequestMapping" => return Some((requested_method(annotation), annotation)),
            _ => continue,
        };
        return Some((Some(method.to_owned()), annotation));
    }
    let verb = annotations.iter().find(|annotation| {
        matches!(
            annotation.name.as_str(),
            "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS"
        )
    })?;
    let path = annotations
        .iter()
        .find(|annotation| annotation.name == "Path")
        .unwrap_or(verb);
    Some((Some(verb.name.clone()), path))
}

/// The method a `@RequestMapping` names in its `method`, where it names
/// one alone.
fn requested_method(annotation: &Annotation) -> Option<String> {
    match named(annotation, "method") {
        Some(Value::Names(names)) if names.len() == 1 => {
            names.first().map(|name| name.to_ascii_uppercase())
        }
        _ => None,
    }
}

/// The paths an annotation writes, by its unnamed argument where `unnamed`
/// lets it or by the first of `keys` it names; one empty path where it
/// writes none, and `None` where one is not a literal.
fn written(annotation: &Annotation, keys: &[&str], unnamed: bool) -> Option<Vec<String>> {
    let value = unnamed
        .then(|| annotation.unnamed.first())
        .flatten()
        .or_else(|| keys.iter().find_map(|key| named(annotation, key)));
    match value {
        None => Some(vec![String::new()]),
        Some(Value::Strings(paths)) => Some(paths.clone()),
        Some(Value::Names(_) | Value::Other) => None,
    }
}

fn named<'a>(annotation: &'a Annotation, key: &str) -> Option<&'a Value> {
    annotation
        .named
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
}

/// A path from `/`: as written where it opens with one or is empty, else
/// with one put before it.
pub(super) fn rooted(path: &str) -> String {
    if path.is_empty() || path.starts_with('/') {
        path.to_owned()
    } else {
        format!("/{path}")
    }
}
