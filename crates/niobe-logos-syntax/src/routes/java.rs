// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The routes a Java file's classes and interfaces map by their
//! annotations, read into the rules `jvm.rs` holds.

use tree_sitter::Node;

use super::jvm::{self, Annotation, LISTED, Value, listed};
use super::{Endpoint, placed, walk};
use crate::FileItems;

/// The routes a Java file serves or, by a Feign client, requests, each
/// placed in `file`.
pub(crate) fn read(root: Node<'_>, source: &[u8], file: &FileItems) -> Vec<Endpoint> {
    let mut found = Vec::new();
    walk(root, |node| {
        if !matches!(node.kind(), "class_declaration" | "interface_declaration") {
            return;
        }
        let owner = jvm::owner(&annotations(node, source));
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let mut cursor = body.walk();
        for member in body
            .named_children(&mut cursor)
            .filter(|member| member.kind() == "method_declaration")
        {
            if let Some(name) = member.child_by_field_name("name") {
                let line = name.start_position().row.saturating_add(1);
                found.extend(jvm::routes(&owner, &annotations(member, source), line));
            }
        }
    });
    placed(found, file)
}

/// The annotations a declaration's modifiers hold.
fn annotations(declaration: Node<'_>, source: &[u8]) -> Vec<Annotation> {
    let mut cursor = declaration.walk();
    let Some(modifiers) = declaration
        .named_children(&mut cursor)
        .find(|child| child.kind() == "modifiers")
    else {
        return Vec::new();
    };
    let mut cursor = modifiers.walk();
    modifiers
        .named_children(&mut cursor)
        .filter(|child| matches!(child.kind(), "annotation" | "marker_annotation"))
        .filter_map(|annotation| read_annotation(annotation, source))
        .collect()
}

fn read_annotation(annotation: Node<'_>, source: &[u8]) -> Option<Annotation> {
    let name = annotation.child_by_field_name("name")?;
    let name = match name.kind() {
        "scoped_identifier" => name.child_by_field_name("name")?,
        _ => name,
    };
    let mut read = Annotation {
        name: name.utf8_text(source).ok()?.to_owned(),
        line: annotation.start_position().row.saturating_add(1),
        unnamed: Vec::new(),
        named: Vec::new(),
    };
    if let Some(arguments) = annotation.child_by_field_name("arguments") {
        let mut cursor = arguments.walk();
        for argument in arguments.named_children(&mut cursor) {
            if argument.kind() == "element_value_pair" {
                let (Some(key), Some(value)) = (
                    argument.child_by_field_name("key"),
                    argument.child_by_field_name("value"),
                ) else {
                    continue;
                };
                if let Ok(key) = key.utf8_text(source) {
                    read.named.push((key.to_owned(), value_of(value, source)));
                }
            } else if !argument.kind().ends_with("comment") {
                read.unnamed.push(value_of(argument, source));
            }
        }
    }
    Some(read)
}

/// What an argument holds: a string literal, a name — `RequestMethod.POST`
/// or `POST` — or a list of either.
fn value_of(node: Node<'_>, source: &[u8]) -> Value {
    match node.kind() {
        "element_value_array_initializer" => {
            let mut cursor = node.walk();
            let items: Vec<Value> = node
                .named_children(&mut cursor)
                .filter(|item| !item.kind().ends_with("comment"))
                .take(LISTED)
                .map(|item| value_of(item, source))
                .collect();
            listed(items)
        }
        _ => single(node, source),
    }
}

fn single(node: Node<'_>, source: &[u8]) -> Value {
    let text = match node.kind() {
        "string_literal" => {
            return java_string(node, source)
                .map_or(Value::Other, |text| Value::Strings(vec![text]));
        }
        "field_access" => node.child_by_field_name("field"),
        "identifier" => Some(node),
        _ => None,
    };
    text.and_then(|name| name.utf8_text(source).ok())
        .map_or(Value::Other, |name| Value::Names(vec![name.to_owned()]))
}

/// A Java string literal's text, its quotes left out, where it is written
/// with no escape and is not a text block, whose text is no `string_fragment`.
fn java_string(node: Node<'_>, source: &[u8]) -> Option<String> {
    let mut cursor = node.walk();
    let mut text = String::new();
    for part in node.named_children(&mut cursor) {
        if part.kind() != "string_fragment" {
            return None;
        }
        text.push_str(part.utf8_text(source).ok()?);
    }
    Some(text)
}
