// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! PHP files, `.php`, read with tree-sitter-php's grammar. A Blade
//! template, `.blade.php`, is no PHP but a template its engine compiles to
//! PHP, so it is left to the code no language reads.
//!
//! scip-php, the SCIP indexer for PHP, reads the project's Composer
//! autoloader from `vendor/`, which only `composer install` writes, and
//! asks PHP whether each class it meets exists, which loads and so runs the
//! file declaring it. Logos runs no repository's code, so PHP is read on the
//! syntax tier alone. Its parts are named as scip-php names them, so that
//! the two would agree: the manager `composer`, the package the nearest
//! `composer.json` above the file names, `.` where none does, and the
//! namespaces its `namespace` declarations write, one descriptor each. A
//! class, an interface, a trait and an enum are each a type in the
//! namespace it is declared in; a method is `Type#name().` and a function
//! `name().`, with no number, since PHP has no overloads. A function or a
//! type declared inside an `if` at the top of a file, as one is guarded by
//! `function_exists`, is read as declared there; one declared in a
//! function's body, an anonymous class and a closure are no parts. Two
//! declarations of one name in one scope, as two branches of such an `if`
//! may hold, are one part and a duplicate. Properties, constants and enum
//! cases are no parts.
//!
//! A part's span runs from the comments directly above it to its last line.
//! A file's surface is what code outside the file can see: its namespaces,
//! each function and type with its members that are not `private`,
//! functions by their signatures, properties without their default values,
//! constants, cases and the traits a type uses as written.
//!
//! Each parameter of a function or method is a part under it, named as it
//! is written, `$` and all; read whole, its variables in the body are its
//! uses, best effort, but not in a closure, which sees only what its `use`
//! clause names. PHP's other uses are not read, nor its calls: its links
//! are left to a language built in beside it.

use std::collections::{BTreeSet, HashMap};

use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::symbol::{DEEPEST, Descriptor, Name};
use niobe_logos_core::{NodeKind, NonEmpty, RepoPath, Sha256, Symbol};
use tree_sitter::{Node, Parser};

use crate::grammar::PHP;
use crate::language::{Language, Reading};
use crate::parameter::{self, NamePlace, Parameter};
use crate::surroundings::is_field;
use crate::tokens::{comments_above, feed, last_row};
use crate::{FileItems, Item, LARGEST, Manifest, Place, Span, Surroundings, SyntaxError};

/// The version of what [`Php`] reads a file into: an index keys every PHP
/// store by it, so raising it has every PHP file read again.
pub const PHP_PARSER: &str = "php/3";

/// The manager every PHP symbol is named under, as scip-php names it.
const MANAGER: &str = "composer";

/// The package of a file no `composer.json` above it names one for: SCIP's
/// spelling of an empty field.
const NO_PACKAGE: &str = ".";

/// The file a Composer package is named in.
const COMPOSER_JSON: Manifest = Manifest {
    file: "composer.json",
    package: package_name,
};

/// The node kinds that declare a type.
const TYPES: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "trait_declaration",
    "enum_declaration",
];

/// The statements at the top of a file whose blocks a declaration in them
/// is read from, as though written at the top.
const THROUGH: &[&str] = &[
    "if_statement",
    "else_clause",
    "else_if_clause",
    "compound_statement",
    "colon_block",
];

/// How many of those statements deep a declaration is looked for, and the
/// surface read, an `if` and its block being two: past it a declaration is
/// no part, so that blocks nested without end cannot use up the stack.
const DEEPEST_BLOCK: usize = 32;

/// The ending of a Blade template's name, which no PHP reader reads.
const BLADE: &str = ".blade.php";

/// PHP, `.php` but a Blade template, named as scip-php names it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Php;

impl Language for Php {
    fn name(&self) -> &str {
        "PHP"
    }

    fn claims(&self, path: &RepoPath) -> bool {
        let path = path.as_str();
        path.ends_with(".php") && !path.to_ascii_lowercase().ends_with(BLADE)
    }

    fn parser(&self) -> &str {
        PHP_PARSER
    }

    fn manifests(&self) -> &'static [Manifest] {
        &[COMPOSER_JSON]
    }

    /// The package the nearest `composer.json` above the file names; its
    /// namespaces are read from its text.
    fn place(&self, path: &RepoPath, around: &Surroundings) -> Place {
        let package = around
            .nearest(path, COMPOSER_JSON.file)
            .and_then(|(_, package)| package)
            .unwrap_or(NO_PACKAGE);
        Place::new(package, &[])
    }

    fn read(
        &self,
        source: &str,
        place: &Place,
        reading: Reading,
    ) -> Result<FileItems, SyntaxError> {
        read(source, place.package(), reading)
    }
}

/// The package a `composer.json` names: its `name`, where that is a string
/// a symbol's field can hold.
fn package_name(text: &str) -> Option<String> {
    let manifest: serde_json::Value = serde_json::from_str(text).ok()?;
    let name = manifest.get("name")?.as_str()?;
    is_field(name).then(|| name.to_owned())
}

fn read(source: &str, package: &str, reading: Reading) -> Result<FileItems, SyntaxError> {
    if source.len() > LARGEST {
        return Err(SyntaxError::TooLarge);
    }
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_php::LANGUAGE_PHP.into())
        .map_err(|_| SyntaxError::Parser)?;
    let tree = crate::parsing::parsed(&mut parser, source)?;
    let root = tree.root_node();
    let mut reader = Reader {
        source: source.as_bytes(),
        package,
        items: Vec::new(),
        seen: BTreeSet::new(),
        duplicates: Vec::new(),
        unnamed: 0,
        parameters: Vec::new(),
        whole: reading == Reading::Whole,
    };
    let statements = members_of(root);
    reader.top(&statements);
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
        package: package.to_owned(),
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

/// What a function's parameter list holds a parameter as: a plain one, a
/// constructor's promoted to a property, and a variadic one.
const PARAMETERS: &[&str] = &[
    "simple_parameter",
    "property_promotion_parameter",
    "variadic_parameter",
];

/// What a function's body holds that sees none of its variables: a
/// closure, but for what its `use` clause names, a function declared in it,
/// and the members of a class declared in it, an anonymous one's among
/// them, whose arguments are the body's.
const OPAQUE: &[&str] = &[
    "anonymous_function",
    "function_definition",
    "declaration_list",
];

/// The `use` clauses of the closures in `body`, whose names are the
/// variables of the body around each.
fn closures_use(body: Node<'_>) -> Vec<Node<'_>> {
    let mut found = Vec::new();
    let mut stack = vec![body];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "anonymous_function" => {
                found.extend(child_of(node, "anonymous_function_use_clause"));
                continue;
            }
            "function_definition" | "declaration_list" => continue,
            _ => {}
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    found
}

/// Whether the name `node` binds rather than uses a value: an arrow
/// function's parameter.
fn binds((_, parent, grandparent): parameter::Placed<'_>) -> bool {
    parent.is_some_and(|parent| PARAMETERS.contains(&parent.kind()))
        && grandparent.is_some_and(|above| above.kind() == "formal_parameters")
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

/// Whether a member is `private`, seen in its own class alone.
fn private(member: Node<'_>) -> bool {
    let mut cursor = member.walk();
    member
        .children(&mut cursor)
        .filter(|child| child.kind() == "visibility_modifier")
        .any(|modifier| child_of(modifier, "private").is_some())
}

struct Reader<'a> {
    source: &'a [u8],
    package: &'a str,
    items: Vec<Item>,
    seen: BTreeSet<Symbol>,
    duplicates: Vec<Symbol>,
    unnamed: usize,
    parameters: Vec<Parameter>,
    /// Whether the uses of each parameter in its function are read.
    whole: bool,
}

impl Reader<'_> {
    /// Reads the statements at the top of a file, each declaration in the
    /// namespace the last `namespace` before it opened, or the one whose
    /// block holds it.
    fn top(&mut self, statements: &[Node<'_>]) {
        let mut namespace: Vec<Descriptor> = Vec::new();
        for (at, &node) in statements.iter().enumerate() {
            if node.kind() == "namespace_definition" {
                let named = self.namespace(node);
                match node.child_by_field_name("body") {
                    Some(body) => self.statements(&members_of(body), &named, 0),
                    None => namespace = named,
                }
                continue;
            }
            self.statement(statements, at, &namespace, 0);
        }
    }

    /// The namespaces a `namespace` declaration names, one descriptor each,
    /// none for the global namespace's block.
    fn namespace(&mut self, node: Node<'_>) -> Vec<Descriptor> {
        let Some(name) = node.child_by_field_name("name") else {
            return Vec::new();
        };
        let mut cursor = name.walk();
        let parts: Option<Vec<Descriptor>> = name
            .children(&mut cursor)
            .filter(|part| part.kind() == "name")
            .map(|part| self.name(part).map(Descriptor::Namespace))
            .collect();
        parts.unwrap_or_else(|| {
            self.unnamed = self.unnamed.saturating_add(1);
            Vec::new()
        })
    }

    /// Reads the declarations among `statements`, `depth` blocks below the
    /// top of the file or of a namespace's block.
    fn statements(&mut self, statements: &[Node<'_>], namespace: &[Descriptor], depth: usize) {
        for at in 0..statements.len() {
            self.statement(statements, at, namespace, depth);
        }
    }

    /// Reads the declaration the statement `at` among `siblings` is, or
    /// those the blocks of an `if` hold.
    fn statement(
        &mut self,
        siblings: &[Node<'_>],
        at: usize,
        namespace: &[Descriptor],
        depth: usize,
    ) {
        let Some(&node) = siblings.get(at) else {
            return;
        };
        match node.kind() {
            "function_definition" => self.function(siblings, at, namespace, None),
            kind if TYPES.contains(&kind) => self.declaration(siblings, at, namespace),
            kind if THROUGH.contains(&kind) && depth < DEEPEST_BLOCK => {
                self.statements(&members_of(node), namespace, depth.saturating_add(1));
            }
            _ => {}
        }
    }

    /// Reads the type the node `at` among `siblings` declares, and its
    /// methods.
    fn declaration(&mut self, siblings: &[Node<'_>], at: usize, namespace: &[Descriptor]) {
        let Some(&node) = siblings.get(at) else {
            return;
        };
        let Some(name) = node
            .child_by_field_name("name")
            .and_then(|named| self.name(named))
        else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let mut descriptors = namespace.to_vec();
        descriptors.push(Descriptor::Type(name));
        let body = node.child_by_field_name("body");
        let first = comments_above(&PHP, siblings, at).unwrap_or(node);
        let Some(symbol) = self.add(&descriptors, node, first, body, NodeKind::Type, None) else {
            return;
        };
        let Some(body) = body else {
            return;
        };
        let members = members_of(body);
        for at in 0..members.len() {
            if members
                .get(at)
                .is_some_and(|member| member.kind() == "method_declaration")
            {
                self.function(&members, at, &descriptors, Some(&symbol));
            }
        }
    }

    /// Reads the function or method the node `at` among `siblings` declares
    /// under `owner`, held by `parent`.
    fn function(
        &mut self,
        siblings: &[Node<'_>],
        at: usize,
        owner: &[Descriptor],
        parent: Option<&Symbol>,
    ) {
        let Some(&node) = siblings.get(at) else {
            return;
        };
        let Some(name) = node
            .child_by_field_name("name")
            .and_then(|named| self.name(named))
        else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let mut descriptors = owner.to_vec();
        descriptors.push(Descriptor::Method {
            name,
            disambiguator: None,
        });
        let first = comments_above(&PHP, siblings, at).unwrap_or(node);
        let body = node.child_by_field_name("body");
        let added = self.add(&descriptors, node, first, body, NodeKind::Function, parent);
        if let Some(symbol) = added {
            self.read_parameters(node, &symbol);
        }
    }

    /// Each parameter of the function `node`, named as it is written, its
    /// `$` and all, and written from its modifiers to its default value, a
    /// variadic one every argument from its place on. Where the file is read
    /// whole, each name in the function's body one of them binds is a use of
    /// it: not inside a closure, which sees only what its `use` clause
    /// names, nor inside a function or class declared in the body.
    fn read_parameters(&mut self, node: Node<'_>, function: &Symbol) {
        let Some(list) = node.child_by_field_name("parameters") else {
            return;
        };
        let first = self.parameters.len();
        let mut cursor = list.walk();
        let declared: Vec<Node<'_>> = list
            .named_children(&mut cursor)
            .filter(|child| PARAMETERS.contains(&child.kind()))
            .collect();
        for (position, declared) in declared.into_iter().enumerate() {
            self.read_parameter(declared, function, position);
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
        let Some(body) = node
            .child_by_field_name("body")
            .filter(|_| !named.is_empty())
        else {
            return;
        };
        let read = std::iter::once(body).chain(closures_use(body));
        let found: Vec<(usize, usize)> = read
            .flat_map(|part| {
                parameter::uses_in(
                    part,
                    self.source,
                    &named,
                    (&["variable_name"], OPAQUE),
                    binds,
                )
            })
            .collect();
        for (at, line) in found {
            if let Some(one) = self.parameters.get_mut(at) {
                one.uses.push(line);
            }
        }
    }

    /// The parameter `declared` declares, in `position`.
    fn read_parameter(&mut self, declared: Node<'_>, function: &Symbol, position: usize) {
        let Some(name) = declared.child_by_field_name("name") else {
            return;
        };
        let Some(symbol) = self
            .name(name)
            .and_then(|name| function.child(Descriptor::Parameter(name)).ok())
        else {
            return;
        };
        let written = self
            .source
            .get(declared.byte_range())
            .map(String::from_utf8_lossy)
            .unwrap_or_default();
        self.parameters.push(Parameter {
            symbol,
            function: function.clone(),
            position,
            receiver: false,
            rest: declared.kind() == "variadic_parameter",
            span: Span {
                first_line: declared.start_position().row.saturating_add(1),
                last_line: last_row(declared).saturating_add(1),
                bytes: declared.byte_range(),
            },
            written: parameter::bounded(&written.split_whitespace().collect::<Vec<_>>().join(" ")),
            name: NamePlace::of(name, self.source),
            uses: Vec::new(),
        });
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
        if descriptors.len() > DEEPEST {
            self.unnamed = self.unnamed.saturating_add(1);
            return None;
        }
        let Some(symbol) = NonEmpty::from_vec(descriptors.to_vec())
            .and_then(|all| Symbol::new(MANAGER, self.package, all).ok())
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
        let unhashed: Vec<Node<'_>> = node
            .child_by_field_name("name")
            .into_iter()
            .chain(body)
            .collect();
        feed(&mut hasher, &PHP, self.source, node, &unhashed);
        let body_hash = body.map(|body| {
            let mut hasher = Hasher::new();
            feed(&mut hasher, &PHP, self.source, body, &[]);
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

    /// The hash of what code outside the file can see: each namespace
    /// declared, and each function and type at the top or in an `if` there,
    /// in the order written, each ended by a mark.
    fn surface(&self, statements: &[Node<'_>]) -> Sha256 {
        let mut hasher = Hasher::new();
        self.feed_statements(&mut hasher, statements, 0);
        hasher.finish()
    }

    fn feed_statements(&self, hasher: &mut Hasher, statements: &[Node<'_>], depth: usize) {
        for &node in statements {
            match node.kind() {
                "namespace_definition" => {
                    if let Some(name) = node.child_by_field_name("name") {
                        feed(hasher, &PHP, self.source, name, &[]);
                    }
                    hasher.update(&[1]);
                    if let Some(body) = node.child_by_field_name("body") {
                        self.feed_statements(hasher, &members_of(body), 0);
                        hasher.update(&[1]);
                    }
                }
                "function_definition" => {
                    let body: Vec<Node<'_>> =
                        node.child_by_field_name("body").into_iter().collect();
                    feed(hasher, &PHP, self.source, node, &body);
                    hasher.update(&[1]);
                }
                kind if TYPES.contains(&kind) => {
                    let body = node.child_by_field_name("body");
                    let skipped: Vec<Node<'_>> = body.into_iter().collect();
                    feed(hasher, &PHP, self.source, node, &skipped);
                    hasher.update(&[1]);
                    if let Some(body) = body {
                        self.feed_members(hasher, &members_of(body));
                    }
                }
                kind if THROUGH.contains(&kind) && depth < DEEPEST_BLOCK => {
                    self.feed_statements(hasher, &members_of(node), depth.saturating_add(1));
                }
                _ => {}
            }
        }
    }

    /// Feeds each member of a type that is not `private`: a method without
    /// its body, a property without its default values, a constant, a case
    /// and a trait used as written.
    fn feed_members(&self, hasher: &mut Hasher, members: &[Node<'_>]) {
        for &member in members {
            if private(member) {
                continue;
            }
            let skipped: Vec<Node<'_>> = match member.kind() {
                "method_declaration" => member.child_by_field_name("body").into_iter().collect(),
                "property_declaration" => default_values(member),
                "const_declaration" | "enum_case" | "use_declaration" => Vec::new(),
                _ => continue,
            };
            feed(hasher, &PHP, self.source, member, &skipped);
            hasher.update(&[1]);
        }
    }
}

/// The default values of a property declaration's elements, which its
/// surface leaves out.
fn default_values(property: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = property.walk();
    property
        .children(&mut cursor)
        .filter(|child| child.kind() == "property_element")
        .filter_map(|element| element.child_by_field_name("default_value"))
        .collect()
}
