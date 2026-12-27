// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Objective-C files, `.m`, read with tree-sitter-objc's grammar.
//!
//! `.m` is MATLAB's extension too. A path cannot tell the two apart, so a
//! `.m` file is claimed here and its text decides: a file with no line that
//! opens with a preprocessor directive or an Objective-C keyword — `#import`,
//! `#include`, `@interface`, `@implementation` and the like — which MATLAB
//! writes nowhere, is refused as MATLAB, and the index counts it among the
//! code no language reads.
//!
//! No SCIP indexer for Objective-C runs without Xcode and the repository's
//! own build, so it is read on the syntax tier alone, and its parts are named
//! by Logos's own rule. Every file is in the one package `.`, under the
//! manager `objc`, so an Objective-C class is never taken for a Swift one of
//! the same name, and under no namespace, since a class's name is the whole
//! program's. A class is a type where it is implemented, and a protocol a
//! type where it is declared; a method is named by its selector, as
//! Objective-C names it: `moveTo:by:` is `` `moveTo:by:`(). ``, `area` is
//! `area().`, and a class method and an instance method of one selector are
//! one part and a duplicate. A protocol's methods are parts where they are
//! declared, since they are defined nowhere else. An `@interface` is no part,
//! nor what it declares: a class's methods are parts where they are
//! implemented. A category's implementation is no part either: its methods
//! are named under the class it adds to and held by the file. A C function
//! is named by its name, a `static` one under the file's anonymous
//! namespace, as the C and C++ reader names it, since two files may each
//! have one of a name. Properties, instance variables, C types and every
//! declaration in a body are no parts.
//!
//! A header, `.h`, is read by the C and C++ reader, which does not read an
//! `@interface`; an Objective-C++ file, `.mm`, is read by none.
//!
//! A part's span runs from the comments directly above it to its last line.
//! A file's surface is what code outside the file can see: each function
//! that is not `static`, each interface, implementation and protocol, all
//! without their bodies.
//!
//! Each parameter of a method is a part under it, written from the keyword
//! before it, and a C function's as C's are read; read whole, the names in
//! the body it binds are its uses, best effort.
//!
//! Each message send, `[shape moveTo:p by:2]`, is read by its selector,
//! `moveTo:by:`, and each call of a C function by the function's name, and
//! joined, best effort, to the one method or function of the repository's
//! Objective-C files it can name as `called.rs` finds it, a message to
//! `self` to its own class's method first; its arguments bind by their
//! places. Objective-C's other uses are not read: its other links are left
//! to a language built in beside it.

use std::collections::{BTreeSet, HashMap};

use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::symbol::{DEEPEST, Descriptor, Name};
use niobe_logos_core::{NodeKind, NonEmpty, RepoPath, Sha256, Symbol};
use tree_sitter::{Node, Parser};

use crate::called::{self, Called, Naming, On};
use crate::cpp::{self, function_name};
use crate::grammar::OBJC;
use crate::language::{Language, Reading};
use crate::parameter::{self, Argument, Call, NamePlace, Parameter};
use crate::tokens::{comments_above, feed, last_row};
use crate::{
    FileItems, Item, LARGEST, Manifest, Place, ReadFile, Resolution, Span, Surroundings,
    SyntaxError,
};

/// The version of what [`ObjectiveC`] reads a file into: an index keys
/// every Objective-C store by it, so raising it has every such file read
/// again.
pub const OBJC_PARSER: &str = "objc/4";

/// The kind of code a `.m` file holds where it is not Objective-C.
pub const MATLAB: &str = "MATLAB";

/// The manager every Objective-C symbol is named under.
const MANAGER: &str = "objc";

/// The one package every Objective-C file is in.
const PACKAGE: &str = ".";

/// What a line of an Objective-C file may open with, after any spacing,
/// and a line of MATLAB never does: a preprocessor directive or a keyword
/// only Objective-C has.
const OPENINGS: &[&str] = &[
    "#import",
    "#include",
    "#if",
    "#define",
    "#pragma",
    "@import",
    "@interface",
    "@implementation",
    "@protocol",
    "@class",
    "@end",
];

/// What a class's implementation or a protocol holds that opens its members:
/// whatever comes before the first is the line that declares it.
const MEMBERS: &[&str] = &[
    "implementation_definition",
    "method_declaration",
    "qualified_protocol_interface_declaration",
    "property_declaration",
    "instance_variables",
    "comment",
];

/// Objective-C, `.m`, its parts named by their selectors.
#[derive(Debug, Clone, Copy, Default)]
pub struct ObjectiveC;

impl Language for ObjectiveC {
    fn name(&self) -> &str {
        "Objective-C"
    }

    fn claims(&self, path: &RepoPath) -> bool {
        path.as_str().ends_with(".m")
    }

    fn parser(&self) -> &str {
        OBJC_PARSER
    }

    fn manifests(&self) -> &'static [Manifest] {
        &[]
    }

    /// The file's path is its module, as a C file's is: a `static`
    /// function is named under it.
    fn place(&self, path: &RepoPath, around: &Surroundings) -> Place {
        let _ = around;
        Place::new(PACKAGE, &[path.as_str()])
    }

    fn read(
        &self,
        source: &str,
        place: &Place,
        reading: Reading,
    ) -> Result<FileItems, SyntaxError> {
        let path = place.module().first().map_or("", String::as_str);
        read(source, path, reading)
    }

    /// Each message and call joined to the one method or function of
    /// `files` its selector or name reaches.
    fn resolve(&self, files: &[ReadFile<'_>]) -> Resolution {
        called::resolve(files, NAMING)
    }
}

/// How Objective-C calls a method or a function: by its selector or name,
/// which is the whole of what its symbol's last descriptor is called.
const NAMING: Naming = Naming {
    key: |descriptor| match descriptor {
        Descriptor::Method { name, .. } => Some(name.as_str().to_owned()),
        _ => None,
    },
    bucket: str::to_owned,
    loose: |_, _| false,
};

/// Whether `source` is Objective-C rather than MATLAB: whether a line of it
/// opens, after any spacing, with what [`OPENINGS`] names, followed by no
/// more of a word.
#[must_use]
pub fn objective_c(source: &str) -> bool {
    source.lines().any(|line| {
        let line = line.trim_start();
        OPENINGS.iter().any(|opening| {
            line.strip_prefix(opening)
                .is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
        })
    })
}

fn read(source: &str, path: &str, reading: Reading) -> Result<FileItems, SyntaxError> {
    if source.len() > LARGEST {
        return Err(SyntaxError::TooLarge);
    }
    if !objective_c(source) {
        return Err(SyntaxError::Holds(MATLAB));
    }
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_objc::LANGUAGE.into())
        .map_err(|_| SyntaxError::Parser)?;
    let tree = crate::parsing::parsed(&mut parser, source)?;
    let root = tree.root_node();
    let mut reader = Reader {
        source: source.as_bytes(),
        anonymous: Name::new(&format!("$anonymous_namespace_{path}")).ok(),
        items: Vec::new(),
        seen: BTreeSet::new(),
        duplicates: Vec::new(),
        unnamed: 0,
        parameters: Vec::new(),
        whole: reading == Reading::Whole,
    };
    let declarations = members_of(root);
    reader.top(&declarations);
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
        module: vec![path.to_owned()],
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
        (file.references, file.calls) = called::split(&file, found, false);
    }
    Ok(file)
}

/// The call `node` makes, where it calls by a name: a message send,
/// `[value moveTo:p by:2]`, by its selector, `moveTo:by:`, each value after
/// a keyword or a comma an argument in its place, and a C function's call,
/// `area(s)`, by the function's name, with what each is written on.
fn call(node: Node<'_>, source: &[u8]) -> Option<(usize, Called)> {
    let text = |node: Node<'_>| {
        std::str::from_utf8(source.get(node.byte_range())?)
            .ok()
            .map(str::to_owned)
    };
    match node.kind() {
        "message_expression" => {
            let mut keywords = Vec::new();
            let mut receiver = None;
            let mut arguments = 0_usize;
            let mut cursor = node.walk();
            if cursor.goto_first_child() {
                loop {
                    let child = cursor.node();
                    match cursor.field_name() {
                        Some("receiver") => receiver = Some(child),
                        Some("method") => keywords.push(child),
                        _ if child.is_named() && !OBJC.comments.contains(&child.kind()) => {
                            arguments = arguments.saturating_add(1);
                        }
                        _ => {}
                    }
                    if !cursor.goto_next_sibling() {
                        break;
                    }
                }
            }
            let first = *keywords.first()?;
            let words: Vec<String> = keywords.iter().filter_map(|word| text(*word)).collect();
            let selector = match arguments {
                0 => words.concat(),
                _ => words.iter().map(|word| format!("{word}:")).collect(),
            };
            let on = match receiver {
                Some(receiver) if receiver.kind() == "identifier" => {
                    match text(receiver).as_deref() {
                        Some("self") => On::Myself,
                        Some("super") | None => On::Value,
                        Some(name) => On::Named(name.to_owned()),
                    }
                }
                _ => On::Value,
            };
            Some((
                first.start_byte(),
                Called {
                    call: Call {
                        line: first.start_position().row.saturating_add(1),
                        name: selector.clone(),
                        receiver: true,
                        arguments: vec![Argument::Positional; arguments],
                    },
                    on,
                    key: selector,
                },
            ))
        }
        "call_expression" => {
            let function = node
                .child_by_field_name("function")
                .filter(|function| function.kind() == "identifier")?;
            let list = node.child_by_field_name("arguments")?;
            let arguments = parameter::arguments_in(
                list,
                |kind| OBJC.comments.contains(&kind),
                |_| Argument::Positional,
            );
            let name = text(function)?;
            Some((
                function.start_byte(),
                Called {
                    call: Call {
                        line: function.start_position().row.saturating_add(1),
                        name: name.clone(),
                        receiver: false,
                        arguments,
                    },
                    on: On::Nothing,
                    key: name,
                },
            ))
        }
        _ => None,
    }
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

/// The method a member of an implementation or a protocol is: a method's
/// definition, wrapped in an `implementation_definition`, or a protocol's
/// declaration, under an `@optional` or `@required` or not.
fn method_in(member: Node<'_>) -> Option<Node<'_>> {
    match member.kind() {
        "method_definition" | "method_declaration" => Some(member),
        "implementation_definition" => child_of(member, "method_definition"),
        _ => None,
    }
}

struct Reader<'a> {
    source: &'a [u8],
    /// The namespace a `static` function is named under, where the file's
    /// path can be written in a name.
    anonymous: Option<Name>,
    items: Vec<Item>,
    seen: BTreeSet<Symbol>,
    duplicates: Vec<Symbol>,
    unnamed: usize,
    parameters: Vec<Parameter>,
    /// Whether the uses of each parameter in its function are read.
    whole: bool,
}

impl Reader<'_> {
    /// Reads the declarations at the top of the file.
    fn top(&mut self, declarations: &[Node<'_>]) {
        for (at, &node) in declarations.iter().enumerate() {
            match node.kind() {
                "function_definition" => self.function(declarations, at),
                "class_implementation" => self.implementation(declarations, at),
                "protocol_declaration" => self.protocol(declarations, at),
                _ => {}
            }
        }
    }

    /// Reads a C function's definition.
    fn function(&mut self, siblings: &[Node<'_>], at: usize) {
        let Some(&node) = siblings.get(at) else {
            return;
        };
        let named = function_name(node).filter(|named| named.kind() == "identifier");
        let Some(name) = named.and_then(|named| self.name(named)) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let mut descriptors = Vec::new();
        if self.is_static(node) {
            match self.anonymous.clone() {
                Some(anonymous) => descriptors.push(Descriptor::Namespace(anonymous)),
                None => {
                    self.unnamed = self.unnamed.saturating_add(1);
                    return;
                }
            }
        }
        descriptors.push(Descriptor::Method {
            name,
            disambiguator: None,
        });
        let first = comments_above(&OBJC, siblings, at).unwrap_or(node);
        let written = Written {
            node,
            first,
            names: named.into_iter().collect(),
            body: Body::of(node.child_by_field_name("body")),
        };
        if let Some(symbol) = self.add(&descriptors, &written, NodeKind::Function, None) {
            let declared = cpp::parameter_list(node).map_or_else(Vec::new, |list| {
                let mut cursor = list.walk();
                list.named_children(&mut cursor)
                    .filter(|child| cpp::PARAMETERS.contains(&child.kind()))
                    .map(|child| {
                        let name = child
                            .child_by_field_name("declarator")
                            .and_then(cpp::declared_name);
                        (child, child, name)
                    })
                    .collect()
            });
            self.read_parameters(&symbol, &declared, node.child_by_field_name("body"));
        }
    }

    /// Whether a C function is `static`, which gives it the file's linkage
    /// alone.
    fn is_static(&self, node: Node<'_>) -> bool {
        let mut cursor = node.walk();
        node.children(&mut cursor).any(|child| {
            child.kind() == "storage_class_specifier" && self.text(child) == Some("static")
        })
    }

    /// Reads a class's implementation, a type with its methods; or a
    /// category's, whose methods are named under the class it adds to and
    /// held by the file.
    fn implementation(&mut self, siblings: &[Node<'_>], at: usize) {
        let Some(&node) = siblings.get(at) else {
            return;
        };
        let Some(name) = child_of(node, "identifier").and_then(|named| self.name(named)) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let descriptors = vec![Descriptor::Type(name)];
        let members = members_of(node);
        if node.child_by_field_name("category").is_some() {
            self.methods(&members, &descriptors, None);
            return;
        }
        let first = comments_above(&OBJC, siblings, at).unwrap_or(node);
        let written = Written {
            node,
            first,
            names: child_of(node, "identifier").into_iter().collect(),
            body: Body::Members(type_members(node)),
        };
        if let Some(symbol) = self.add(&descriptors, &written, NodeKind::Type, None) {
            self.methods(&members, &descriptors, Some(&symbol));
        }
    }

    /// Reads a protocol, a type with the methods it declares.
    fn protocol(&mut self, siblings: &[Node<'_>], at: usize) {
        let Some(&node) = siblings.get(at) else {
            return;
        };
        let Some(name) = child_of(node, "identifier").and_then(|named| self.name(named)) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let descriptors = vec![Descriptor::Type(name)];
        let first = comments_above(&OBJC, siblings, at).unwrap_or(node);
        let written = Written {
            node,
            first,
            names: child_of(node, "identifier").into_iter().collect(),
            body: Body::Members(type_members(node)),
        };
        let Some(symbol) = self.add(&descriptors, &written, NodeKind::Type, None) else {
            return;
        };
        // The methods under an `@optional` or a `@required` are read as
        // the protocol's own, the comments above each among its siblings.
        let mut members = Vec::new();
        for member in members_of(node) {
            match member.kind() {
                "qualified_protocol_interface_declaration" => members.extend(members_of(member)),
                _ => members.push(member),
            }
        }
        self.methods(&members, &descriptors, Some(&symbol));
    }

    /// Reads the methods among `members`, each named under `owner` and held
    /// by `parent`.
    fn methods(&mut self, members: &[Node<'_>], owner: &[Descriptor], parent: Option<&Symbol>) {
        if owner.len() >= DEEPEST {
            return;
        }
        for at in 0..members.len() {
            let Some(method) = members.get(at).and_then(|member| method_in(*member)) else {
                continue;
            };
            let Some(selector) = self.selector(method) else {
                self.unnamed = self.unnamed.saturating_add(1);
                continue;
            };
            let mut descriptors = owner.to_vec();
            descriptors.push(Descriptor::Method {
                name: selector,
                disambiguator: None,
            });
            let first = comments_above(&OBJC, members, at).unwrap_or(method);
            let written = Written {
                node: method,
                first,
                names: selector_names(method),
                body: Body::of(child_of(method, "compound_statement")),
            };
            if let Some(symbol) = self.add(&descriptors, &written, NodeKind::Function, parent) {
                let declared = method_parameters(method);
                self.read_parameters(&symbol, &declared, child_of(method, "compound_statement"));
            }
        }
    }

    /// Each of `declared`, a parameter's first and last node and its name,
    /// as a parameter of `function`, an unnamed one keeping its place. Where
    /// the file is read whole, each name in `body` one of them binds is a
    /// use of it.
    fn read_parameters(
        &mut self,
        function: &Symbol,
        declared: &[(Node<'_>, Node<'_>, Option<Node<'_>>)],
        body: Option<Node<'_>>,
    ) {
        let first = self.parameters.len();
        for (position, &(from, to, name)) in declared.iter().enumerate() {
            let Some(name) = name else {
                continue;
            };
            self.read_parameter(function, (from, to, name), position);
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
        let Some(body) = body.filter(|_| !named.is_empty()) else {
            return;
        };
        let found = parameter::uses_in(body, self.source, &named, (&["identifier"], &[]), binds);
        for (at, line) in found {
            if let Some(one) = self.parameters.get_mut(at) {
                one.uses.push(line);
            }
        }
    }

    /// The parameter written from `from` to `to`, named `name`.
    fn read_parameter(
        &mut self,
        function: &Symbol,
        (from, to, name): (Node<'_>, Node<'_>, Node<'_>),
        position: usize,
    ) {
        let Some(symbol) = self
            .name(name)
            .and_then(|name| function.child(Descriptor::Parameter(name)).ok())
        else {
            return;
        };
        let written = self
            .source
            .get(from.start_byte()..to.end_byte())
            .map(String::from_utf8_lossy)
            .unwrap_or_default();
        self.parameters.push(Parameter {
            symbol,
            function: function.clone(),
            position,
            receiver: false,
            rest: to.kind() == "variadic_parameter_declaration",
            span: Span {
                first_line: from.start_position().row.saturating_add(1),
                last_line: last_row(to).saturating_add(1),
                bytes: from.start_byte()..to.end_byte(),
            },
            written: parameter::bounded(&written.split_whitespace().collect::<Vec<_>>().join(" ")),
            name: NamePlace::of(name, self.source),
            uses: Vec::new(),
        });
    }

    /// A method's selector, as Objective-C writes it: each keyword followed
    /// by a `:` for the argument it takes, `moveTo:by:`, a keyword alone for
    /// a method of no arguments, `area`, and a bare `:` for an argument with
    /// no keyword.
    fn selector(&self, method: Node<'_>) -> Option<Name> {
        let mut selector = String::new();
        let mut cursor = method.walk();
        for child in method.children(&mut cursor) {
            match child.kind() {
                "identifier" => selector.push_str(self.text(child)?),
                "method_parameter" => selector.push(':'),
                _ => {}
            }
        }
        Name::new(&selector).ok()
    }

    /// Keeps the part `descriptors` name, written as `written`, where no
    /// part of the file has that name already; its symbol, where it was
    /// kept.
    fn add(
        &mut self,
        descriptors: &[Descriptor],
        written: &Written<'_>,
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
        let item = self.part(written, kind, parent.cloned(), symbol.clone());
        self.items.push(item);
        Some(symbol)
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
            ref names,
            ref body,
        } = *written;
        let body = body.nodes();
        let signature_end = body.first().map_or(node.end_byte(), Node::start_byte);
        let signature = self
            .source
            .get(node.start_byte()..signature_end)
            .map(|text| String::from_utf8_lossy(text).trim().to_owned())
            .unwrap_or_default();
        let mut hasher = Hasher::new();
        let unhashed: Vec<Node<'_>> = names.iter().copied().chain(body.iter().copied()).collect();
        feed(&mut hasher, &OBJC, self.source, node, &unhashed);
        let body_hash = (!body.is_empty()).then(|| {
            let mut hasher = Hasher::new();
            for &part in &body {
                feed(&mut hasher, &OBJC, self.source, part, &[]);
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
        Name::new(self.text(node)?).ok()
    }

    fn text(&self, node: Node<'_>) -> Option<&str> {
        std::str::from_utf8(self.source.get(node.byte_range())?).ok()
    }

    /// The hash of what code outside the file can see: each function that
    /// is not `static`, and each interface, implementation and protocol, in
    /// the order written and each without the bodies of what it defines,
    /// each ended by a mark.
    fn surface(&self, declarations: &[Node<'_>]) -> Sha256 {
        let mut hasher = Hasher::new();
        for &node in declarations {
            let seen = match node.kind() {
                "function_definition" => !self.is_static(node),
                "class_interface" | "class_implementation" | "protocol_declaration" => true,
                _ => false,
            };
            if seen {
                feed(&mut hasher, &OBJC, self.source, node, &bodies(node));
                hasher.update(&[1]);
            }
        }
        hasher.finish()
    }
}

/// A part as it is written: the node, the first of the comments above it,
/// the nodes its name is written in, which its signature's hash leaves out,
/// and its body.
struct Written<'t> {
    node: Node<'t>,
    first: Node<'t>,
    names: Vec<Node<'t>>,
    body: Body<'t>,
}

/// What a part's body hash takes in, and its signature's leaves out.
enum Body<'t> {
    /// A protocol's method, which has none.
    None,
    /// A function's or a method's block.
    Block(Node<'t>),
    /// A type's members, from the first to the `@end`.
    Members(Vec<Node<'t>>),
}

impl<'t> Body<'t> {
    fn of(block: Option<Node<'t>>) -> Self {
        block.map_or(Self::None, Self::Block)
    }

    fn nodes(&self) -> Vec<Node<'t>> {
        match self {
            Self::None => Vec::new(),
            Self::Block(block) => vec![*block],
            Self::Members(members) => members.clone(),
        }
    }
}

/// A method's parameters, each written from the keyword before it, where
/// it has one, to its name: `moveBy:(int)by`.
fn method_parameters(method: Node<'_>) -> Vec<(Node<'_>, Node<'_>, Option<Node<'_>>)> {
    let mut found = Vec::new();
    let mut keyword = None;
    let mut cursor = method.walk();
    for child in method.children(&mut cursor) {
        match child.kind() {
            "identifier" => keyword = Some(child),
            "method_parameter" => {
                let mut inner = child.walk();
                let name = child
                    .named_children(&mut inner)
                    .filter(|one| one.kind() == "identifier")
                    .last();
                found.push((keyword.take().unwrap_or(child), child, name));
            }
            _ => {}
        }
    }
    found
}

/// Whether the name `node` binds or names something other than a value in
/// scope, as C's [`cpp::binds`] says, or as a message's keyword or a
/// method's parameter.
fn binds(placed: parameter::Placed<'_>) -> bool {
    let (node, parent, _) = placed;
    cpp::binds(placed)
        || parent.is_some_and(|parent| match parent.kind() {
            "message_expression" => {
                let mut cursor = parent.walk();
                parent
                    .children_by_field_name("method", &mut cursor)
                    .any(|one| one == node)
            }
            "method_parameter" => true,
            _ => false,
        })
}

/// The keywords of a method's selector, which its signature's hash leaves
/// out, so a method renamed hashes as it did.
fn selector_names(method: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = method.walk();
    method
        .children(&mut cursor)
        .filter(|child| child.kind() == "identifier")
        .collect()
}

/// What a class's implementation or a protocol holds after the line that
/// declares it, up to its `@end`: its methods, properties, instance
/// variables and the comments among them.
fn type_members(node: Node<'_>) -> Vec<Node<'_>> {
    members_of(node)
        .into_iter()
        .skip_while(|child| !MEMBERS.contains(&child.kind()))
        .take_while(|child| child.kind() != "@end")
        .collect()
}

/// The bodies of the functions and methods `node` defines, none inside
/// another, which a surface leaves out.
fn bodies(node: Node<'_>) -> Vec<Node<'_>> {
    let mut found = Vec::new();
    let mut stack = vec![node];
    while let Some(at) = stack.pop() {
        match at.kind() {
            "function_definition" => found.extend(at.child_by_field_name("body")),
            "method_definition" => found.extend(child_of(at, "compound_statement")),
            _ => stack.extend(children_reversed(at)),
        }
    }
    found
}
