// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Swift files, read with tree-sitter-swift's grammar.
//!
//! No SCIP indexer for Swift runs without Xcode and the repository's own
//! build, so Swift is read on the syntax tier alone, and its parts are
//! named by Logos's own rule. Every file is in the one package `.`, under
//! the manager `swift`, so a Swift type is never taken for an Objective-C
//! one of the same name. A file's namespace is its Swift Package Manager
//! target, the folder under `Sources` or `Tests` it is in, and none where
//! it is in neither, as in an Xcode project, whose targets its folders do
//! not say. A class, a struct, an enum, an actor, a protocol and a type
//! alias are each a type, under the type it is written in. A function is a
//! method told from another of its name by its argument labels, as Swift
//! tells them: `move(to:by:)` is `move(to-by).`, the labels joined by `-`
//! since a SCIP method's disambiguator holds no `:`, a parameter with no
//! label `_`, and a function of no parameters `area().`. A label a SCIP name
//! cannot hold as it is, one of letters outside ASCII, leaves the function
//! unnamed. An initializer is `init`, a deinitializer `deinit` and a
//! subscript `subscript`, each with its labels, a subscript's parameter
//! unlabelled unless it says otherwise. An extension is no part: what it
//! declares is named under the type it extends, by that type's names as
//! written (`extension Outer.Inner` adds to `Outer#Inner#`), and held by
//! the file. A property, an enum case and every declaration in a
//! function's body are no parts, so a use of one would join to what holds
//! it. Two declarations of one name and labels in one scope, as two
//! overloads that differ in their types alone, are one part and a
//! duplicate.
//!
//! A part's span runs from the comments directly above it to its last line;
//! its attributes are written in it. A file's surface is what code outside
//! the file can see: each declaration that is not `private` or
//! `fileprivate`, a type without its body and then its members, functions
//! by their signatures, properties by their names and types and not their
//! values, enum cases by what they are written as. A line break ends a
//! Swift statement as a `;` does, and the grammar keeps neither, so every
//! statement and member is marked where it starts and ends.
//!
//! Each parameter of a function is a part under it, named by the name its
//! body knows it by rather than its label, and written from its label to
//! its default value; read whole, the names in the body it binds are its
//! uses, best effort.
//!
//! Each call written by a name, `area()` or `shape.move(to: p, by: 2)`, is
//! read by its name and argument labels, `move(to:by:)`, and joined, best
//! effort, to the one function of the repository's Swift files it can name
//! as `called.rs` finds it, a bare call inside a type to that type's own
//! method first, as Swift looks it up; its arguments bind by their places,
//! as Swift writes them in the order of the parameters. An initializer
//! called by its type's name, `Square(side: 2)`, is not joined: the syntax
//! does not tell a type's name from a function's. Swift's other uses are
//! not read: its other links are left to a language built in beside it.

use std::collections::{BTreeSet, HashMap};

use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::symbol::{DEEPEST, Descriptor, Name};
use niobe_logos_core::{NodeKind, NonEmpty, RepoPath, Sha256, Symbol};
use tree_sitter::{Node, Parser};

use crate::called::{self, Called, Naming, On};
use crate::grammar::SWIFT;
use crate::language::{Language, Reading};
use crate::parameter::{self, Argument, Call, NamePlace, Parameter};
use crate::tokens::{comments_above, feed, last_row};
use crate::{
    FileItems, Item, LARGEST, Manifest, Place, ReadFile, Resolution, Span, Surroundings,
    SyntaxError,
};

/// The version of what [`Swift`] reads a file into: an index keys every
/// Swift store by it, so raising it has every Swift file read again.
pub const SWIFT_PARSER: &str = "swift/4";

/// The manager every Swift symbol is named under.
const MANAGER: &str = "swift";

/// The one package every Swift file is in.
const PACKAGE: &str = ".";

/// The folders a Swift Package Manager package keeps its targets in, each
/// target a folder of its own under one of them.
const TARGET_FOLDERS: [&str; 2] = ["Sources", "Tests"];

/// The node kinds that declare a type, an extension among them.
const TYPES: &[&str] = &[
    "class_declaration",
    "protocol_declaration",
    "typealias_declaration",
];

/// The node kinds that declare a function of some kind.
const FUNCTIONS: &[&str] = &[
    "function_declaration",
    "protocol_function_declaration",
    "init_declaration",
    "deinit_declaration",
    "subscript_declaration",
];

/// Swift, `.swift`, named by its SwiftPM target and its functions' labels.
#[derive(Debug, Clone, Copy, Default)]
pub struct Swift;

impl Language for Swift {
    fn name(&self) -> &str {
        "Swift"
    }

    fn claims(&self, path: &RepoPath) -> bool {
        path.as_str().ends_with(".swift")
    }

    fn parser(&self) -> &str {
        SWIFT_PARSER
    }

    fn manifests(&self) -> &'static [Manifest] {
        &[]
    }

    fn place(&self, path: &RepoPath, around: &Surroundings) -> Place {
        let _ = around;
        match target(path) {
            Some(target) => Place::new(PACKAGE, &[target]),
            None => Place::new(PACKAGE, &[]),
        }
    }

    fn read(
        &self,
        source: &str,
        place: &Place,
        reading: Reading,
    ) -> Result<FileItems, SyntaxError> {
        read(source, place, reading)
    }

    /// Each call joined to the one function of `files` its name and labels
    /// reach.
    fn resolve(&self, files: &[ReadFile<'_>]) -> Resolution {
        called::resolve(files, NAMING)
    }
}

/// How Swift calls a function: by its name and labels, `move(to:by:)`.
const NAMING: Naming = Naming {
    key: function_key,
    bucket: |key| format!("{}/{}", key_base(key), key_labels(key).len()),
    loose: loosely,
};

/// A function's name and labels as a call writes them, `move(to:by:)` of
/// `move(to-by).`, `area()` of `area().`.
fn function_key(descriptor: &Descriptor) -> Option<String> {
    let Descriptor::Method {
        name,
        disambiguator,
    } = descriptor
    else {
        return None;
    };
    let labels: String = disambiguator
        .iter()
        .flat_map(|labels| labels.as_str().split('-'))
        .map(|label| format!("{label}:"))
        .collect();
    Some(format!("{}({labels})", name.as_str()))
}

/// A key's name without its labels.
fn key_base(key: &str) -> &str {
    key.split('(').next().unwrap_or(key)
}

/// The labels of a key, in order: `["to", "by"]` of `move(to:by:)`.
fn key_labels(key: &str) -> Vec<&str> {
    key.split_once('(')
        .map(|(_, labels)| labels.trim_end_matches(')'))
        .unwrap_or_default()
        .split(':')
        .filter(|label| !label.is_empty())
        .collect()
}

/// Whether a call written as `call` may reach the function `function` of
/// its name: as many labels, each written one the function's or none, as
/// a trailing closure is written without its parameter's label.
fn loosely(call: &str, function: &str) -> bool {
    let (written, declared) = (key_labels(call), key_labels(function));
    key_base(call) == key_base(function)
        && written.len() == declared.len()
        && written
            .iter()
            .zip(&declared)
            .all(|(written, declared)| *written == "_" || written == declared)
}

/// The Swift Package Manager target a file is in: the folder directly under
/// the first `Sources` or `Tests` folder on its path, where the file is
/// below that folder rather than in it.
fn target(path: &RepoPath) -> Option<&str> {
    let segments: Vec<&str> = path.as_str().split('/').collect();
    let at = segments
        .iter()
        .position(|segment| TARGET_FOLDERS.contains(segment))?;
    // The target's folder, and the file or a folder below it.
    let rest = segments.get(at.saturating_add(1)..)?;
    match rest {
        [target, _, ..] if Name::new(target).is_ok() => Some(target),
        _ => None,
    }
}

fn read(source: &str, place: &Place, reading: Reading) -> Result<FileItems, SyntaxError> {
    if source.len() > LARGEST {
        return Err(SyntaxError::TooLarge);
    }
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .map_err(|_| SyntaxError::Parser)?;
    let tree = crate::parsing::parsed(&mut parser, source)?;
    let root = tree.root_node();
    let module = place.module().to_vec();
    let prefix = module
        .iter()
        .map(|part| Name::new(part).map(Descriptor::Namespace))
        .collect::<Result<Vec<_>, _>>()
        .map_err(SyntaxError::Name)?;
    let mut reader = Reader {
        source: source.as_bytes(),
        items: Vec::new(),
        seen: BTreeSet::new(),
        duplicates: Vec::new(),
        unnamed: 0,
        parameters: Vec::new(),
        whole: reading == Reading::Whole,
    };
    let declarations = members_of(root);
    reader.members(
        &declarations,
        &Owner {
            descriptors: &prefix,
            symbol: None,
        },
    );
    let surface = reader.surface(&declarations);
    let Reader {
        mut items,
        duplicates,
        unnamed,
        mut parameters,
        ..
    } = reader;
    items.sort_by_key(|item| item.span.bytes.start);
    parameters.sort_by_key(|parameter| parameter.span.bytes.start);
    let mut file = FileItems {
        package: PACKAGE.to_owned(),
        module,
        items,
        references: Vec::new(),
        surface,
        duplicates,
        unnamed,
        endpoints: Vec::new(),
        parameters: Some(parameters),
        calls: Vec::new(),
    };
    if reading == Reading::Whole {
        let found = parameter::calls_in(root, source.as_bytes(), call);
        (file.references, file.calls) = called::split(&file, found, true);
    }
    Ok(file)
}

/// The call `node` makes, where it is one written by a name: `f(…)`,
/// `value.f(…)`, with what it is written on and the name and labels it
/// calls by, `move(to:by:)`, an argument without a label `_`, a trailing
/// closure's among them. Every argument binds by its place, since Swift
/// writes them in the order of the parameters whatever their labels.
fn call(node: Node<'_>, source: &[u8]) -> Option<(usize, Called)> {
    if node.kind() != "call_expression" {
        return None;
    }
    let callee = node.named_child(0)?;
    let suffix = child_of(node, "call_suffix")?;
    let text = |node: Node<'_>| {
        std::str::from_utf8(source.get(node.byte_range())?)
            .ok()
            .map(|text| unquoted(text).to_owned())
    };
    let (name, on) = match callee.kind() {
        "simple_identifier" => (callee, On::Nothing),
        "navigation_expression" => {
            let name = callee
                .child_by_field_name("suffix")?
                .child_by_field_name("suffix")
                .filter(|name| name.kind() == "simple_identifier")?;
            let on = match callee.child_by_field_name("target") {
                Some(target) if target.kind() == "self_expression" => On::Myself,
                Some(target) if target.kind() == "simple_identifier" => {
                    text(target).map_or(On::Value, On::Named)
                }
                _ => On::Value,
            };
            (name, on)
        }
        _ => return None,
    };
    let mut labels = Vec::new();
    let mut cursor = suffix.walk();
    for part in suffix.named_children(&mut cursor) {
        match part.kind() {
            "value_arguments" => {
                let mut inner = part.walk();
                labels.extend(
                    part.named_children(&mut inner)
                        .filter(|argument| argument.kind() == "value_argument")
                        .map(|argument| {
                            argument
                                .child_by_field_name("name")
                                .and_then(text)
                                .unwrap_or_else(|| "_".to_owned())
                        }),
                );
            }
            "lambda_literal" => labels.push("_".to_owned()),
            _ => {}
        }
    }
    let name_text = text(name)?;
    let key = format!(
        "{name_text}({})",
        labels
            .iter()
            .map(|label| format!("{label}:"))
            .collect::<String>()
    );
    Some((
        name.start_byte(),
        Called {
            call: Call {
                line: name.start_position().row.saturating_add(1),
                name: name_text,
                receiver: !matches!(on, On::Nothing),
                arguments: vec![Argument::Positional; labels.len()],
            },
            on,
            key,
        },
    ))
}

/// The declarations written directly in `node`, the top of a file or a
/// type's body, with those the grammar wrapped in an error taken out of
/// it, as it wraps what follows a `;` between two members.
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

/// The body of a declaration: a type's members, or a function's statements
/// or a subscript's accessors.
fn body_of(node: Node<'_>) -> Option<Node<'_>> {
    node.child_by_field_name("body")
        .or_else(|| child_of(node, "computed_property"))
}

/// The parameters a function declares, in the order written, each with
/// the default value the grammar writes beside it rather than in it.
fn declared_parameters(node: Node<'_>) -> Vec<(Node<'_>, Option<Node<'_>>)> {
    let mut found: Vec<(Node<'_>, Option<Node<'_>>)> = Vec::new();
    let mut cursor = node.walk();
    if !cursor.goto_first_child() {
        return found;
    }
    loop {
        let child = cursor.node();
        if child.kind() == "parameter" {
            found.push((child, None));
        } else if cursor.field_name() == Some("default_value")
            && let Some((_, default)) = found.last_mut()
        {
            *default = Some(child);
        }
        if !cursor.goto_next_sibling() {
            return found;
        }
    }
}

/// The name a parameter is known by in its function's body: the name the
/// grammar writes after its label, its type being written under the same
/// field.
fn parameter_name(declared: Node<'_>) -> Option<Node<'_>> {
    let mut cursor = declared.walk();
    declared
        .children_by_field_name("name", &mut cursor)
        .find(|child| child.kind() == "simple_identifier")
}

/// Whether the name `node` binds or labels rather than uses a value: a
/// name a pattern binds, a closure's or an inner function's parameter or
/// name, an argument's label, or a member reached on a value.
fn binds((node, parent, _): parameter::Placed<'_>) -> bool {
    let Some(parent) = parent else {
        return false;
    };
    match parent.kind() {
        "pattern" => parent.child_by_field_name("bound_identifier") == Some(node),
        "lambda_parameter"
        | "parameter"
        | "value_argument_label"
        | "navigation_suffix"
        | "function_declaration" => true,
        _ => false,
    }
}

/// Whether a type declaration is an extension of a type declared
/// elsewhere.
fn extension(node: Node<'_>) -> bool {
    node.child_by_field_name("declaration_kind")
        .is_some_and(|kind| kind.kind() == "extension")
}

struct Reader<'a> {
    source: &'a [u8],
    items: Vec<Item>,
    seen: BTreeSet<Symbol>,
    duplicates: Vec<Symbol>,
    unnamed: usize,
    parameters: Vec<Parameter>,
    /// Whether the uses of each parameter in its function are read.
    whole: bool,
}

/// Where a declaration is written: the descriptors of what holds it, and
/// the part that does, if a part does.
struct Owner<'o> {
    descriptors: &'o [Descriptor],
    symbol: Option<&'o Symbol>,
}

impl Reader<'_> {
    /// Reads the declarations among `members`, the top of a file or a
    /// type's body.
    fn members(&mut self, members: &[Node<'_>], owner: &Owner<'_>) {
        if owner.descriptors.len() >= DEEPEST {
            self.unnamed = self.unnamed.saturating_add(
                members
                    .iter()
                    .filter(|member| {
                        TYPES.contains(&member.kind()) || FUNCTIONS.contains(&member.kind())
                    })
                    .count(),
            );
            return;
        }
        for (at, &member) in members.iter().enumerate() {
            match member.kind() {
                kind if TYPES.contains(&kind) => self.declaration(members, at, owner),
                kind if FUNCTIONS.contains(&kind) => self.function(members, at, owner),
                _ => {}
            }
        }
    }

    /// Reads the type the node `at` among `siblings` declares, and its
    /// members; or, for an extension, the members it adds to the type it
    /// names.
    fn declaration(&mut self, siblings: &[Node<'_>], at: usize, owner: &Owner<'_>) {
        let Some(&node) = siblings.get(at) else {
            return;
        };
        if extension(node) {
            self.extension(node, owner);
            return;
        }
        let name = node
            .child_by_field_name("name")
            .filter(|name| name.kind() == "type_identifier")
            .and_then(|name| self.text(Some(name)))
            .and_then(|text| identifier(&text));
        let Some(name) = name else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let mut descriptors = owner.descriptors.to_vec();
        descriptors.push(Descriptor::Type(name));
        let body = body_of(node);
        let first = comments_above(&SWIFT, siblings, at).unwrap_or(node);
        let Some(symbol) = self.add(
            &descriptors,
            node,
            first,
            body,
            NodeKind::Type,
            owner.symbol,
        ) else {
            return;
        };
        let Some(body) = body else {
            return;
        };
        self.members(
            &members_of(body),
            &Owner {
                descriptors: &descriptors,
                symbol: Some(&symbol),
            },
        );
    }

    /// Reads what an extension declares, under the type it extends and held
    /// by the file, the one place Swift lets an extension be written.
    fn extension(&mut self, node: Node<'_>, owner: &Owner<'_>) {
        let names = node
            .child_by_field_name("name")
            .map(|extended| self.extended(extended))
            .unwrap_or_default();
        let Some(body) = body_of(node) else {
            return;
        };
        if names.is_empty() {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        }
        let mut descriptors = owner.descriptors.to_vec();
        descriptors.extend(names.into_iter().map(Descriptor::Type));
        self.members(
            &members_of(body),
            &Owner {
                descriptors: &descriptors,
                symbol: None,
            },
        );
    }

    /// The names of the type an extension extends, in order: `Outer`,
    /// `Inner` for `Outer.Inner`, without any generic arguments.
    fn extended(&self, extended: Node<'_>) -> Vec<Name> {
        let mut cursor = extended.walk();
        extended
            .children(&mut cursor)
            .filter(|child| child.kind() == "type_identifier")
            .filter_map(|child| self.text(Some(child)))
            .filter_map(|text| identifier(&text))
            .collect()
    }

    /// Reads the function of any kind the node `at` among `siblings`
    /// declares.
    fn function(&mut self, siblings: &[Node<'_>], at: usize, owner: &Owner<'_>) {
        let Some(&node) = siblings.get(at) else {
            return;
        };
        let called = match node.kind() {
            "init_declaration" => Some("init".to_owned()),
            "deinit_declaration" => Some("deinit".to_owned()),
            "subscript_declaration" => Some("subscript".to_owned()),
            _ => self.text(node.child_by_field_name("name")),
        };
        let Some(name) = called.and_then(|called| identifier(&called)) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let mut descriptors = owner.descriptors.to_vec();
        descriptors.push(Descriptor::Method {
            name,
            disambiguator: self.labels(node),
        });
        let body = body_of(node);
        let first = comments_above(&SWIFT, siblings, at).unwrap_or(node);
        let added = self.add(
            &descriptors,
            node,
            first,
            body,
            NodeKind::Function,
            owner.symbol,
        );
        if let Some(symbol) = added {
            self.read_parameters(node, &symbol);
        }
    }

    /// Each parameter of the function `node`, named by the name its body
    /// knows it by rather than its label, written from its label to its
    /// default value, a variadic one every argument from its place on.
    /// Where the file is read whole, each name in the function's body one
    /// of them binds is a use of it.
    fn read_parameters(&mut self, node: Node<'_>, function: &Symbol) {
        let first = self.parameters.len();
        for (position, (declared, default)) in declared_parameters(node).into_iter().enumerate() {
            self.read_parameter(declared, default, function, position);
        }
        if !self.whole {
            return;
        }
        let named: HashMap<&str, usize> = self
            .parameters
            .iter()
            .enumerate()
            .skip(first)
            .map(|(at, one)| (one.symbol.name().as_str(), at))
            .collect();
        let Some(body) = body_of(node).filter(|_| !named.is_empty()) else {
            return;
        };
        let found = parameter::uses_in(
            body,
            self.source,
            &named,
            (&["simple_identifier"], &[]),
            binds,
        );
        for (at, line) in found {
            if let Some(one) = self.parameters.get_mut(at) {
                one.uses.push(line);
            }
        }
    }

    /// The parameter `declared` declares, its default value `default`.
    fn read_parameter(
        &mut self,
        declared: Node<'_>,
        default: Option<Node<'_>>,
        function: &Symbol,
        position: usize,
    ) {
        let Some(name) = parameter_name(declared) else {
            return;
        };
        let Some(symbol) = self
            .text(Some(name))
            .and_then(|text| identifier(&text))
            .and_then(|name| function.child(Descriptor::Parameter(name)).ok())
        else {
            return;
        };
        let last = default.unwrap_or(declared);
        let written = self
            .source
            .get(declared.start_byte()..last.end_byte())
            .map(String::from_utf8_lossy)
            .unwrap_or_default();
        let rest = child_of(declared, "...").is_some();
        self.parameters.push(Parameter {
            symbol,
            function: function.clone(),
            position,
            receiver: false,
            rest,
            span: Span {
                first_line: declared.start_position().row.saturating_add(1),
                last_line: last_row(last).saturating_add(1),
                bytes: declared.start_byte()..last.end_byte(),
            },
            written: parameter::bounded(&written.split_whitespace().collect::<Vec<_>>().join(" ")),
            name: NamePlace::of(name, self.source),
            uses: Vec::new(),
        });
    }

    /// A function's argument labels joined by `-`, `to-by` for Swift's
    /// `move(to:by:)`; `_` for a parameter with no label; none for a
    /// function of no parameters.
    fn labels(&self, node: Node<'_>) -> Option<Name> {
        let subscript = node.kind() == "subscript_declaration";
        let mut cursor = node.walk();
        let labels: Vec<String> = node
            .children(&mut cursor)
            .filter(|child| child.kind() == "parameter")
            .map(|parameter| {
                let label = match parameter.child_by_field_name("external_name") {
                    Some(external) => self.text(Some(external)),
                    None if subscript => None,
                    None => self.text(parameter.child_by_field_name("name")),
                };
                label.map_or_else(|| "_".to_owned(), |text| unquoted(&text).to_owned())
            })
            .collect();
        let labels = labels.join("-");
        match labels.is_empty() {
            true => None,
            false => Name::new(&labels).ok(),
        }
    }

    /// Keeps the part `descriptors` name, written as `node` from `first`,
    /// where no part of the file has that name already; its symbol, where
    /// it was kept.
    fn add(
        &mut self,
        descriptors: &[Descriptor],
        node: Node<'_>,
        first: Node<'_>,
        body: Option<Node<'_>>,
        kind: NodeKind,
        parent: Option<&Symbol>,
    ) -> Option<Symbol> {
        let Some(symbol) = NonEmpty::from_vec(descriptors.to_vec())
            .and_then(|all| Symbol::new(MANAGER, PACKAGE, all).ok())
        else {
            self.unnamed = self.unnamed.saturating_add(1);
            return None;
        };
        if !self.seen.insert(symbol.clone()) {
            self.duplicates.push(symbol);
            return None;
        }
        let item = self.part(node, first, body, kind, parent.cloned(), symbol.clone());
        self.items.push(item);
        Some(symbol)
    }

    /// A part: its span from the comments directly above it, its signature
    /// as written, and its hashes.
    fn part(
        &self,
        node: Node<'_>,
        first: Node<'_>,
        body: Option<Node<'_>>,
        kind: NodeKind,
        parent: Option<Symbol>,
        symbol: Symbol,
    ) -> Item {
        let signature_end = body.map_or(node.end_byte(), |body| body.start_byte());
        let signature = self
            .source
            .get(node.start_byte()..signature_end)
            .map(|text| String::from_utf8_lossy(text).trim().to_owned())
            .unwrap_or_default();
        let mut hasher = Hasher::new();
        let unhashed: Vec<Node<'_>> = name_of(node).into_iter().chain(body).collect();
        feed(&mut hasher, &SWIFT, self.source, node, &unhashed);
        let body_hash = body.map(|body| {
            let mut hasher = Hasher::new();
            feed(&mut hasher, &SWIFT, self.source, body, &[]);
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

    fn text(&self, node: Option<Node<'_>>) -> Option<String> {
        let node = node?;
        let text = std::str::from_utf8(self.source.get(node.byte_range())?).ok()?;
        Some(text.to_owned())
    }

    /// The hash of what code outside the file can see: each declaration at
    /// its top that is not private, in the order written, each ended by a
    /// mark.
    fn surface(&self, declarations: &[Node<'_>]) -> Sha256 {
        let mut hasher = Hasher::new();
        self.feed_members(&mut hasher, declarations);
        hasher.finish()
    }

    /// Feeds each of `members` that is seen from outside the file: a type
    /// or an extension without its body and then its members, a function
    /// without its body, a property without its value or accessors, an enum
    /// case as written.
    fn feed_members(&self, hasher: &mut Hasher, members: &[Node<'_>]) {
        for &member in members {
            if private(member) {
                continue;
            }
            match member.kind() {
                kind if TYPES.contains(&kind) => {
                    let body = body_of(member);
                    let skipped: Vec<Node<'_>> = body.into_iter().collect();
                    feed(hasher, &SWIFT, self.source, member, &skipped);
                    hasher.update(&[1]);
                    if let Some(body) = body {
                        self.feed_members(hasher, &members_of(body));
                    }
                }
                kind if FUNCTIONS.contains(&kind) => {
                    let body: Vec<Node<'_>> = body_of(member).into_iter().collect();
                    feed(hasher, &SWIFT, self.source, member, &body);
                    hasher.update(&[1]);
                }
                "property_declaration" | "protocol_property_declaration" => {
                    let values = values(member);
                    feed(hasher, &SWIFT, self.source, member, &values);
                    hasher.update(&[1]);
                }
                "enum_entry" => {
                    feed(hasher, &SWIFT, self.source, member, &[]);
                    hasher.update(&[1]);
                }
                _ => {}
            }
        }
    }
}

/// The node that names a declaration, which its signature's hash leaves
/// out: none for an initializer, a deinitializer or a subscript, whose name
/// is the keyword that declares them.
fn name_of(node: Node<'_>) -> Option<Node<'_>> {
    match node.kind() {
        "init_declaration" | "deinit_declaration" | "subscript_declaration" => None,
        _ => node.child_by_field_name("name"),
    }
}

/// Whether a declaration says it is seen in its own file at most: `private`
/// or `fileprivate`, but not `private(set)`, which hides its setter alone.
fn private(node: Node<'_>) -> bool {
    let Some(modifiers) = child_of(node, "modifiers") else {
        return false;
    };
    let mut cursor = modifiers.walk();
    modifiers
        .children(&mut cursor)
        .filter(|modifier| modifier.kind() == "visibility_modifier")
        .filter(|modifier| child_of(*modifier, "set").is_none())
        .any(|modifier| {
            child_of(modifier, "private").is_some() || child_of(modifier, "fileprivate").is_some()
        })
}

/// What a property's surface leaves out: each value and accessor, as
/// `let a = 1, b = 2` has two.
fn values(property: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = property.walk();
    ["value", "computed_value"]
        .into_iter()
        .flat_map(|field| {
            property
                .children_by_field_name(field, &mut cursor)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A name as written, without the backticks Swift lets a keyword be used
/// as a name in.
fn identifier(text: &str) -> Option<Name> {
    Name::new(unquoted(text)).ok()
}

fn unquoted(text: &str) -> &str {
    text.trim_matches('`')
}
