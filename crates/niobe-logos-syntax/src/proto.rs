// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Protocol Buffers schemas, `.proto`, read with tree-sitter-proto's
//! grammar.
//!
//! A schema is where two services written in different languages both
//! write down what passes between them, so its messages and services are
//! parts of their own. No SCIP indexer reads a schema, so it is read on the
//! syntax tier alone and named by Logos's own rule: the manager `protobuf`,
//! the package `.`, and the namespaces of the file's `package` statement,
//! one descriptor each, wherever in the file it is written, as `protoc`
//! applies it to the whole file — `package acme.shapes.v1;` is
//! `acme/shapes/v1/`. A message and an enum are each a type, under the
//! message it is written in; a service is a type and each of its RPCs a
//! method, `Shapes#Area().`. Fields, enum values, `oneof`s, options,
//! `extend` blocks and a proto2 `group` are no parts, so a change to one is
//! a change to the message holding it. Two declarations of one name in one
//! scope are one part and a duplicate.
//!
//! A part's span runs from the comments directly above it to its last line.
//! Every declaration in a schema is public, so a file's surface is the whole
//! file but its comments and its `import`s, which change nothing the file
//! declares.
//!
//! An RPC takes one parameter, the message it is sent, which the schema
//! writes no name for: it is named `request`, as gRPC's generated code
//! names it, `Shapes#Area().(request)`, and written as the parentheses hold
//! it, `stream` and all. A schema has no bodies, so it has no use, and calls
//! are made by the services' own code, so none is read.
//!
//! A schema's uses are not read: the types its fields and RPCs name are
//! left to a later reading.

use std::collections::BTreeSet;

use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::symbol::{Descriptor, Name};
use niobe_logos_core::{NodeKind, NonEmpty, RepoPath, Sha256, Symbol};
use tree_sitter::{Node, Parser};

use crate::grammar::PROTO;
use crate::language::{Language, Reading};
use crate::parameter::{self, NamePlace, Parameter};
use crate::tokens::{comments_above, feed, last_row};
use crate::{FileItems, Item, LARGEST, Manifest, Place, Span, Surroundings, SyntaxError};

/// The version of what [`Protobuf`] reads a file into: an index keys every
/// Protobuf store by it, so raising it has every schema read again.
pub const PROTO_PARSER: &str = "proto/3";

/// The manager every Protobuf symbol is named under.
const MANAGER: &str = "protobuf";

/// The one package every schema is in; its namespaces are its own.
const PACKAGE: &str = ".";

/// Protocol Buffers, `.proto`, named by the file's `package`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Protobuf;

impl Language for Protobuf {
    fn name(&self) -> &str {
        "Protobuf"
    }

    fn claims(&self, path: &RepoPath) -> bool {
        path.as_str().ends_with(".proto")
    }

    fn parser(&self) -> &str {
        PROTO_PARSER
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
        .set_language(&tree_sitter_proto::LANGUAGE.into())
        .map_err(|_| SyntaxError::Parser)?;
    let tree = crate::parsing::parsed(&mut parser, source)?;
    let statements = members_of(tree.root_node());
    let mut reader = Reader {
        source: source.as_bytes(),
        items: Vec::new(),
        seen: BTreeSet::new(),
        duplicates: Vec::new(),
        unnamed: 0,
        parameters: Vec::new(),
    };
    let namespace = reader.namespace(&statements);
    reader.declarations(&statements, &namespace, None);
    let surface = reader.surface(&statements);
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

/// The children of a service or an RPC from its `{` to its `}`, which are
/// its body; none where it has no `{`, as an RPC ended by `;` has not.
fn braced(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .skip_while(|child| child.kind() != "{")
        .collect()
}

/// A part as it is written: the node, the first of the comments above it,
/// the node its name is written in, which its signature's hash leaves out,
/// and the nodes of its body, in order.
struct Written<'t> {
    node: Node<'t>,
    first: Node<'t>,
    name: Node<'t>,
    body: Vec<Node<'t>>,
}

struct Reader<'a> {
    source: &'a [u8],
    items: Vec<Item>,
    seen: BTreeSet<Symbol>,
    duplicates: Vec<Symbol>,
    unnamed: usize,
    parameters: Vec<Parameter>,
}

/// The name an RPC's one parameter is given, the schema writing none.
const REQUEST: &str = "request";

impl Reader<'_> {
    /// The namespaces the file's first `package` statement names, one
    /// descriptor each; none where it has none or one cannot be a name.
    fn namespace(&mut self, statements: &[Node<'_>]) -> Vec<Descriptor> {
        let Some(name) = statements
            .iter()
            .find(|statement| statement.kind() == "package")
            .and_then(|package| child_of(*package, "full_ident"))
        else {
            return Vec::new();
        };
        let mut cursor = name.walk();
        let parts: Option<Vec<Descriptor>> = name
            .children(&mut cursor)
            .filter(|part| part.kind() == "identifier")
            .map(|part| self.name(part).map(Descriptor::Namespace))
            .collect();
        parts.unwrap_or_else(|| {
            self.unnamed = self.unnamed.saturating_add(1);
            Vec::new()
        })
    }

    /// Reads the messages, enums and services among `statements`, the top
    /// of a file or a message's body, under `owner`, held by `parent`.
    fn declarations(
        &mut self,
        statements: &[Node<'_>],
        owner: &[Descriptor],
        parent: Option<&Symbol>,
    ) {
        for at in 0..statements.len() {
            let Some(&node) = statements.get(at) else {
                continue;
            };
            let (name, body) = match node.kind() {
                "message" => ("message_name", "message_body"),
                "enum" => ("enum_name", "enum_body"),
                "service" => ("service_name", ""),
                _ => continue,
            };
            let Some(name) = child_of(node, name) else {
                self.unnamed = self.unnamed.saturating_add(1);
                continue;
            };
            let body: Vec<Node<'_>> = if body.is_empty() {
                braced(node)
            } else {
                child_of(node, body).into_iter().collect()
            };
            let written = Written {
                node,
                first: comments_above(&PROTO, statements, at).unwrap_or(node),
                name,
                body,
            };
            let Some((symbol, descriptors)) =
                self.add(owner, &written, Descriptor::Type, NodeKind::Type, parent)
            else {
                continue;
            };
            match node.kind() {
                "message" => {
                    if let Some(body) = child_of(node, "message_body") {
                        self.declarations(&members_of(body), &descriptors, Some(&symbol));
                    }
                }
                "service" => self.rpcs(&members_of(node), &descriptors, &symbol),
                _ => {}
            }
        }
    }

    /// Reads the RPCs among a service's children.
    fn rpcs(&mut self, children: &[Node<'_>], owner: &[Descriptor], service: &Symbol) {
        for at in 0..children.len() {
            let Some(&node) = children.get(at).filter(|child| child.kind() == "rpc") else {
                continue;
            };
            let Some(name) = child_of(node, "rpc_name") else {
                self.unnamed = self.unnamed.saturating_add(1);
                continue;
            };
            let written = Written {
                node,
                first: comments_above(&PROTO, children, at).unwrap_or(node),
                name,
                body: braced(node),
            };
            let method = |name| Descriptor::Method {
                name,
                disambiguator: None,
            };
            if let Some((symbol, _)) =
                self.add(owner, &written, method, NodeKind::Function, Some(service))
            {
                self.request(node, &symbol);
            }
        }
    }

    /// The parameter of the RPC `node`: what its first parentheses hold,
    /// where they hold a message.
    fn request(&mut self, node: Node<'_>, rpc: &Symbol) {
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
        let Some(open) = children.iter().position(|child| child.kind() == "(") else {
            return;
        };
        let held: Vec<Node<'_>> = children
            .iter()
            .skip(open.saturating_add(1))
            .take_while(|child| child.kind() != ")")
            .copied()
            .collect();
        let (Some(first), Some(last), Some(message)) = (
            held.first(),
            held.last(),
            held.iter()
                .find(|child| child.kind() == "message_or_enum_type"),
        ) else {
            return;
        };
        let Some(symbol) = Name::new(REQUEST)
            .ok()
            .and_then(|name| rpc.child(Descriptor::Parameter(name)).ok())
        else {
            return;
        };
        let written = self
            .source
            .get(first.start_byte()..last.end_byte())
            .map(String::from_utf8_lossy)
            .unwrap_or_default();
        self.parameters.push(Parameter {
            symbol,
            function: rpc.clone(),
            position: 0,
            receiver: false,
            rest: false,
            span: Span {
                first_line: first.start_position().row.saturating_add(1),
                last_line: last_row(*last).saturating_add(1),
                bytes: first.start_byte()..last.end_byte(),
            },
            written: parameter::bounded(&written.split_whitespace().collect::<Vec<_>>().join(" ")),
            name: NamePlace::of(*message, self.source),
            uses: Vec::new(),
        });
    }

    /// Keeps the part `written` declares under `owner`, its name made a
    /// descriptor by `descriptor`, where no part of the file has that name
    /// already: its symbol and descriptors, where it was kept. A symbol
    /// deeper than one can be is unnamed and not kept, so nothing nested in
    /// it is looked at and messages nested without end cannot use up the
    /// stack.
    fn add(
        &mut self,
        owner: &[Descriptor],
        written: &Written<'_>,
        descriptor: impl Fn(Name) -> Descriptor,
        kind: NodeKind,
        parent: Option<&Symbol>,
    ) -> Option<(Symbol, Vec<Descriptor>)> {
        let Some(name) = child_of(written.name, "identifier").and_then(|name| self.name(name))
        else {
            self.unnamed = self.unnamed.saturating_add(1);
            return None;
        };
        let mut descriptors = owner.to_vec();
        descriptors.push(descriptor(name));
        let Some(symbol) = NonEmpty::from_vec(descriptors.clone())
            .and_then(|all| Symbol::new(MANAGER, PACKAGE, all).ok())
        else {
            self.unnamed = self.unnamed.saturating_add(1);
            return None;
        };
        if !self.seen.insert(symbol.clone()) {
            self.duplicates.push(symbol);
            return None;
        }
        let item = self.part(written, kind, parent.cloned(), symbol.clone());
        self.items.push(item);
        Some((symbol, descriptors))
    }

    /// A part: its span from the comments directly above it, its signature
    /// as written, and its hashes.
    fn part(
        &self,
        written: &Written<'_>,
        kind: NodeKind,
        parent: Option<Symbol>,
        symbol: Symbol,
    ) -> Item {
        let Written {
            node,
            first,
            name,
            ref body,
        } = *written;
        let signature_end = body.first().map_or(node.end_byte(), Node::start_byte);
        let signature = self
            .source
            .get(node.start_byte()..signature_end)
            .map(|text| String::from_utf8_lossy(text).trim().to_owned())
            .unwrap_or_default();
        let mut hasher = Hasher::new();
        let unhashed: Vec<Node<'_>> = std::iter::once(name).chain(body.iter().copied()).collect();
        feed(&mut hasher, &PROTO, self.source, node, &unhashed);
        let body_hash = (!body.is_empty()).then(|| {
            let mut hasher = Hasher::new();
            for &part in body {
                feed(&mut hasher, &PROTO, self.source, part, &[]);
            }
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

    /// The hash of what code outside the file can see: every statement at
    /// its top but its imports, in the order written, each ended by a mark.
    fn surface(&self, statements: &[Node<'_>]) -> Sha256 {
        let mut hasher = Hasher::new();
        for &statement in statements {
            if statement.kind() == "import" || PROTO.is_comment(statement.kind()) {
                continue;
            }
            feed(&mut hasher, &PROTO, self.source, statement, &[]);
            hasher.update(&[1]);
        }
        hasher.finish()
    }
}
