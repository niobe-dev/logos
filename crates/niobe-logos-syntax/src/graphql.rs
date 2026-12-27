// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! GraphQL schemas, `.graphql` and `.gql`, read with tree-sitter-graphql's
//! grammar.
//!
//! A schema is where a server and the clients written against it, in
//! whatever language, both write down what passes between them, so its
//! types and fields are parts of their own. No SCIP indexer reads a schema,
//! so it is read on the syntax tier alone and named by Logos's own rule: the
//! manager `graphql`, the package `.`, and no namespace, a GraphQL schema
//! having one space of names. An object type, an interface, a union, an
//! enum, an input type and a scalar are each a type; a field of an object
//! type or an interface is a method, `Query#shape().`, since a resolver is
//! what answers it, whether it takes arguments or not. An `extend type` or
//! `extend interface` is no part: the fields it adds are named under the
//! type it extends and held by the file. An input type's fields, enum
//! values, directives, the schema definition, and a client's operations and
//! fragments are no parts. Two declarations of one name in one scope are one
//! part and a duplicate.
//!
//! A part's span runs from the comments directly above it to its last line,
//! its description, the string written first in it, among its lines. A
//! description is documentation, so every hash leaves it out as it leaves
//! out a comment, and every comma, which GraphQL reads as spacing. Every
//! declaration in a schema is public, so a file's surface is the whole file
//! but its comments and descriptions.
//!
//! A field's arguments are its parameters, each a part under it named as
//! written, `Query#shape().(id)`, and written from its name to its default
//! value and directives, its description left out; a field that takes none
//! has none. A schema has no bodies, so no parameter has a use, and calls
//! are written by clients, in their own languages, so none is read.
//!
//! A schema's uses are not read: the types its fields name are left to a
//! later reading.

use std::collections::BTreeSet;

use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::symbol::{Descriptor, Name};
use niobe_logos_core::{NodeKind, NonEmpty, RepoPath, Sha256, Symbol};
use tree_sitter::{Node, Parser};

use crate::grammar::GRAPHQL;
use crate::language::{Language, Reading};
use crate::parameter::{self, NamePlace, Parameter};
use crate::tokens::{comments_above, feed, last_row};
use crate::{FileItems, Item, LARGEST, Manifest, Place, Span, Surroundings, SyntaxError};

/// The version of what [`GraphQl`] reads a file into: an index keys every
/// GraphQL store by it, so raising it has every schema read again.
pub const GRAPHQL_PARSER: &str = "graphql/3";

/// The manager every GraphQL symbol is named under.
const MANAGER: &str = "graphql";

/// The one package every schema is in.
const PACKAGE: &str = ".";

/// The kinds that declare a type, each with the kind of its body, empty
/// where it has none.
const TYPES: &[(&str, &str)] = &[
    ("object_type_definition", "fields_definition"),
    ("interface_type_definition", "fields_definition"),
    ("union_type_definition", "union_member_types"),
    ("enum_type_definition", "enum_values_definition"),
    ("input_object_type_definition", "input_fields_definition"),
    ("scalar_type_definition", ""),
];

/// The kinds that add fields to a type declared elsewhere.
const EXTENSIONS: &[&str] = &["object_type_extension", "interface_type_extension"];

/// The kinds a definition is wrapped in before the node that declares it.
const WRAPPERS: &[&str] = &[
    "definition",
    "type_system_definition",
    "type_definition",
    "type_system_extension",
    "type_extension",
];

/// GraphQL, `.graphql` and `.gql`, in one space of names.
#[derive(Debug, Clone, Copy, Default)]
pub struct GraphQl;

impl Language for GraphQl {
    fn name(&self) -> &str {
        "GraphQL"
    }

    fn claims(&self, path: &RepoPath) -> bool {
        let path = path.as_str();
        path.ends_with(".graphql") || path.ends_with(".gql")
    }

    fn parser(&self) -> &str {
        GRAPHQL_PARSER
    }

    fn manifests(&self) -> &'static [Manifest] {
        &[]
    }

    fn place(&self, path: &RepoPath, around: &Surroundings) -> Place {
        let _ = (path, around);
        Place::new(PACKAGE, &[])
    }

    fn read(
        &self,
        source: &str,
        place: &Place,
        reading: Reading,
    ) -> Result<FileItems, SyntaxError> {
        let _ = (place, reading);
        read(source)
    }
}

fn read(source: &str) -> Result<FileItems, SyntaxError> {
    if source.len() > LARGEST {
        return Err(SyntaxError::TooLarge);
    }
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_graphql::LANGUAGE.into())
        .map_err(|_| SyntaxError::Parser)?;
    let tree = crate::parsing::parsed(&mut parser, source)?;
    let definitions = top(tree.root_node());
    let mut reader = Reader {
        source: source.as_bytes(),
        items: Vec::new(),
        seen: BTreeSet::new(),
        duplicates: Vec::new(),
        unnamed: 0,
        parameters: Vec::new(),
    };
    reader.definitions(&definitions);
    let surface = reader.surface(&definitions);
    let Reader {
        mut items,
        duplicates,
        unnamed,
        mut parameters,
        ..
    } = reader;
    items.sort_by_key(|item| item.span.bytes.start);
    parameters.sort_by_key(|parameter| parameter.span.bytes.start);
    Ok(FileItems {
        package: PACKAGE.to_owned(),
        module: Vec::new(),
        items,
        references: Vec::new(),
        surface,
        duplicates,
        unnamed,
        endpoints: Vec::new(),
        parameters: Some(parameters),
        calls: Vec::new(),
    })
}

/// The definitions of a file and the comments among them, in order: the
/// grammar keeps a comment above the first definition beside the document
/// rather than in it.
fn top(root: Node<'_>) -> Vec<Node<'_>> {
    members_of(root)
        .into_iter()
        .flat_map(|child| {
            if child.kind() == "document" {
                members_of(child)
            } else {
                vec![child]
            }
        })
        .collect()
}

/// The children of `node`, with those the grammar wrapped in an error
/// taken out of it, as it wraps what follows a line it cannot read.
fn members_of(node: Node<'_>) -> Vec<Node<'_>> {
    let mut members = Vec::new();
    // What is left to look at, the next last.
    let mut stack = children_reversed(node);
    while let Some(child) = stack.pop() {
        if child.is_error() {
            stack.extend(children_reversed(child));
        } else {
            members.push(child);
        }
    }
    members
}

fn children_reversed(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    let mut children: Vec<Node<'_>> = node.children(&mut cursor).collect();
    children.reverse();
    children
}

/// The first child of `node` of `kind`.
fn child_of<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .find(|child| child.kind() == kind)
}

/// The node that declares what `definition` holds, under the nodes the
/// grammar wraps it in.
fn declared(definition: Node<'_>) -> Node<'_> {
    let mut node = definition;
    while WRAPPERS.contains(&node.kind()) {
        match node.named_child(0) {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

/// Where `node` starts once its description and the comments before its
/// first token are passed, which its signature as written starts from.
fn after_description(node: Node<'_>) -> usize {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .find(|child| child.kind() != "description" && !GRAPHQL.is_comment(child.kind()))
        .map_or(node.start_byte(), |child| child.start_byte())
}

struct Reader<'a> {
    source: &'a [u8],
    items: Vec<Item>,
    seen: BTreeSet<Symbol>,
    duplicates: Vec<Symbol>,
    unnamed: usize,
    parameters: Vec<Parameter>,
}

impl Reader<'_> {
    /// Reads the types and extensions among a file's definitions.
    fn definitions(&mut self, definitions: &[Node<'_>]) {
        for at in 0..definitions.len() {
            let Some(&definition) = definitions.get(at) else {
                continue;
            };
            let node = declared(definition);
            if let Some(&(_, body)) = TYPES.iter().find(|(kind, _)| *kind == node.kind()) {
                // Looked for only above a type, since a comment's own would
                // walk back over every comment before it.
                let first = comments_above(&GRAPHQL, definitions, at).unwrap_or(definition);
                self.declaration(node, first, body);
            } else if EXTENSIONS.contains(&node.kind()) {
                self.extension(node);
            }
        }
    }

    /// Reads the type `node` declares, written from `first`, and its fields.
    fn declaration(&mut self, node: Node<'_>, first: Node<'_>, body: &str) {
        let Some(name) = child_of(node, "name") else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let body = (!body.is_empty()).then(|| child_of(node, body)).flatten();
        let Some(type_name) = self.name(name) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let owner = Descriptor::Type(type_name);
        let Some(symbol) = self.add(&owner, None, node, first, name, body, NodeKind::Type, None)
        else {
            return;
        };
        if let Some(fields) = body.filter(|body| body.kind() == "fields_definition") {
            self.fields(fields, &owner, Some(&symbol));
        }
    }

    /// Reads the fields an `extend type` or `extend interface` adds, named
    /// under the type it extends and held by the file.
    fn extension(&mut self, node: Node<'_>) {
        let (Some(name), Some(fields)) =
            (child_of(node, "name"), child_of(node, "fields_definition"))
        else {
            return;
        };
        let Some(type_name) = self.name(name) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        self.fields(fields, &Descriptor::Type(type_name), None);
    }

    /// Reads the fields among a type's `fields_definition`, under `owner`,
    /// held by `parent`.
    fn fields(&mut self, fields: Node<'_>, owner: &Descriptor, parent: Option<&Symbol>) {
        let children = members_of(fields);
        for at in 0..children.len() {
            let Some(&field) = children
                .get(at)
                .filter(|child| child.kind() == "field_definition")
            else {
                continue;
            };
            let Some(name) = child_of(field, "name") else {
                self.unnamed = self.unnamed.saturating_add(1);
                continue;
            };
            let first = comments_above(&GRAPHQL, &children, at).unwrap_or(field);
            let Some(field_name) = self.name(name) else {
                self.unnamed = self.unnamed.saturating_add(1);
                continue;
            };
            let method = Descriptor::Method {
                name: field_name,
                disambiguator: None,
            };
            let added = self.add(
                owner,
                Some(method),
                field,
                first,
                name,
                None,
                NodeKind::Function,
                parent,
            );
            if let (Some(symbol), Some(arguments)) =
                (added, child_of(field, "arguments_definition"))
            {
                self.arguments(arguments, &symbol);
            }
        }
    }

    /// Each argument the field `field` declares in `arguments`, a parameter
    /// in its place, one whose name cannot be read keeping its place.
    fn arguments(&mut self, arguments: Node<'_>, field: &Symbol) {
        let declared: Vec<Node<'_>> = members_of(arguments)
            .into_iter()
            .filter(|child| child.kind() == "input_value_definition")
            .collect();
        for (position, declared) in declared.into_iter().enumerate() {
            let Some(name) = child_of(declared, "name") else {
                continue;
            };
            let Some(symbol) = self
                .name(name)
                .and_then(|name| field.child(Descriptor::Parameter(name)).ok())
            else {
                continue;
            };
            let start = after_description(declared);
            let written = self
                .source
                .get(start..declared.end_byte())
                .map(String::from_utf8_lossy)
                .unwrap_or_default();
            self.parameters.push(Parameter {
                symbol,
                function: field.clone(),
                position,
                receiver: false,
                rest: false,
                span: Span {
                    first_line: name.start_position().row.saturating_add(1),
                    last_line: last_row(declared).saturating_add(1),
                    bytes: start..declared.end_byte(),
                },
                written: parameter::bounded(
                    &written.split_whitespace().collect::<Vec<_>>().join(" "),
                ),
                name: NamePlace::of(name, self.source),
                uses: Vec::new(),
            });
        }
    }

    /// Keeps the part `owner` names, or `member` under it, written as
    /// `node` from `first`, where no part of the file has that name
    /// already; its symbol, where it was kept.
    #[allow(
        clippy::too_many_arguments,
        reason = "each is a different piece of one part as written"
    )]
    fn add(
        &mut self,
        owner: &Descriptor,
        member: Option<Descriptor>,
        node: Node<'_>,
        first: Node<'_>,
        name: Node<'_>,
        body: Option<Node<'_>>,
        kind: NodeKind,
        parent: Option<&Symbol>,
    ) -> Option<Symbol> {
        let descriptors: Vec<Descriptor> = std::iter::once(owner.clone()).chain(member).collect();
        let Some(symbol) =
            NonEmpty::from_vec(descriptors).and_then(|all| Symbol::new(MANAGER, PACKAGE, all).ok())
        else {
            self.unnamed = self.unnamed.saturating_add(1);
            return None;
        };
        if !self.seen.insert(symbol.clone()) {
            self.duplicates.push(symbol);
            return None;
        }
        let item = self.part(
            node,
            first,
            name,
            body,
            kind,
            parent.cloned(),
            symbol.clone(),
        );
        self.items.push(item);
        Some(symbol)
    }

    /// A part: its span from the comments directly above it, its signature
    /// as written, and its hashes.
    #[allow(
        clippy::too_many_arguments,
        reason = "each is a different piece of one part as written"
    )]
    fn part(
        &self,
        node: Node<'_>,
        first: Node<'_>,
        name: Node<'_>,
        body: Option<Node<'_>>,
        kind: NodeKind,
        parent: Option<Symbol>,
        symbol: Symbol,
    ) -> Item {
        let signature_end = body.map_or(node.end_byte(), |body| body.start_byte());
        let signature = self
            .source
            .get(after_description(node)..signature_end)
            .map(|text| String::from_utf8_lossy(text).trim().to_owned())
            .unwrap_or_default();
        let mut hasher = Hasher::new();
        let unhashed: Vec<Node<'_>> = std::iter::once(name).chain(body).collect();
        feed(&mut hasher, &GRAPHQL, self.source, node, &unhashed);
        let body_hash = body.map(|body| {
            let mut hasher = Hasher::new();
            feed(&mut hasher, &GRAPHQL, self.source, body, &[]);
            hasher.finish()
        });
        Item {
            symbol,
            kind,
            parent,
            span: Span {
                first_line: first.start_position().row.saturating_add(1),
                last_line: last_row(node).saturating_add(1),
                bytes: first.start_byte()..node.end_byte(),
            },
            signature,
            signature_hash: hasher.finish(),
            body_hash,
            surface_hash: None,
        }
    }

    fn name(&self, node: Node<'_>) -> Option<Name> {
        let text = std::str::from_utf8(self.source.get(node.byte_range())?).ok()?;
        Name::new(text).ok()
    }

    /// The hash of what code outside the file can see: every definition in
    /// the order written, each ended by a mark.
    fn surface(&self, definitions: &[Node<'_>]) -> Sha256 {
        let mut hasher = Hasher::new();
        for &definition in definitions {
            if GRAPHQL.is_comment(definition.kind()) {
                continue;
            }
            feed(&mut hasher, &GRAPHQL, self.source, definition, &[]);
            hasher.update(&[1]);
        }
        hasher.finish()
    }
}
