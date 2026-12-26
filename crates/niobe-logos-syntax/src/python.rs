// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Python files, read with tree-sitter's Python grammar.
//!
//! A part is named as scip-python names it when run at the repository's
//! root with the root folder's name as the project's: the module is one
//! namespace, the file's path from the root written with dots and an
//! `__init__` naming its folder (`` `src.shapes.read`/ ``), a class is a type
//! and a function or method a method under what holds it, a class or a
//! function nested in a function among them (`parse().helper().`). A class
//! or function defined inside an `if`, `try`, `with` or loop is named where
//! the statement is, as scip-python names it.
//!
//! A part's span runs from the comments directly above it, or its
//! decorators, to its last line. Python's blocks are written with
//! indentation, which no token carries, so the hashes take in where each
//! block and statement starts and ends ([`crate::grammar::PYTHON`]): a
//! statement moved out of a block changes the body's hash, a comment, a
//! blank line or a line broken inside brackets does not.
//!
//! What a file uses is read from its text by Python's rules (`uses`) and
//! resolved by them (`resolve`), never by Rust's: an import, a call to a
//! name the module defines or imports, a dotted name through an imported
//! module and `self.m()` to the method's class, each the best effort its
//! rule says, and nothing a parameter or a variable names. What a name
//! holds at run time — an object's class, a method inherited — is left to
//! the compiler tier, scip-python, which reads
//! the files and runs none of them. Run as [`Python::indexer`] runs it — a
//! version given, so it asks git for none, and an empty environment file,
//! so it asks pip for no installed packages — the one program it starts is
//! the `python3` an absolute entry of `PATH` finds, asked for its search
//! paths, which starts without the repository's directory on its own.

mod resolve;
mod uses;

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::ffi::OsString;

use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::symbol::{Descriptor, Name};
use niobe_logos_core::{NodeKind, NonEmpty, RepoPath, Sha256, Symbol};
use tree_sitter::{Node, Parser};

use crate::grammar::{Grammar, PYTHON, Shape};
use crate::language::{Arguments, Directory, Indexer, Language, Reading};
use crate::parameter::{self, NamePlace, Parameter};
use crate::tokens::{comments_above, feed, last_row};
use crate::{
    FileItems, Item, LARGEST, Place, ReadFile, Resolution, Span, Surroundings, SyntaxError,
};

/// The version of what [`Python`] reads a file into, in the stored form
/// [`crate::PARSER`] versions for Rust: an index keys every Python store by
/// it, so raising it has every Python file read again.
pub const PYTHON_PARSER: &str = "python/6";

/// The package manager a Python symbol names.
const MANAGER: &str = "python";

/// The statements a class or function defined inside is named as though
/// it were written where the statement is.
const AROUND: &[&str] = &[
    "block",
    "if_statement",
    "elif_clause",
    "else_clause",
    "try_statement",
    "except_clause",
    "except_group_clause",
    "finally_clause",
    "with_statement",
    "for_statement",
    "while_statement",
    "match_statement",
    "case_clause",
];

/// Python, named as scip-python names its parts.
#[derive(Debug, Clone, Copy, Default)]
pub struct Python;

impl Language for Python {
    fn name(&self) -> &str {
        "Python"
    }

    fn claims(&self, path: &RepoPath) -> bool {
        let path = path.as_str();
        path.ends_with(".py") || path.ends_with(".pyi")
    }

    fn parser(&self) -> &str {
        PYTHON_PARSER
    }

    fn place(&self, path: &RepoPath, around: &Surroundings) -> Place {
        Place::new(around.root_package(), &[&module_name(path)])
    }

    fn read(
        &self,
        source: &str,
        place: &Place,
        reading: Reading,
    ) -> Result<FileItems, SyntaxError> {
        read(source, place, reading)
    }

    fn indexer(&self) -> Option<Indexer> {
        Some(Indexer {
            name: Cow::Borrowed("scip-python"),
            program: Cow::Borrowed("scip-python"),
            directory: Directory::Root,
            arguments: Arguments::Made(|invocation| {
                vec![
                    OsString::from("index"),
                    OsString::from("."),
                    OsString::from("--project-name"),
                    OsString::from(invocation.around.root_package()),
                    OsString::from("--project-version"),
                    OsString::from("."),
                    OsString::from("--environment"),
                    invocation.work.join(ENVIRONMENT).into_os_string(),
                    OsString::from("--output"),
                    invocation.written.as_os_str().to_owned(),
                    OsString::from("--quiet"),
                ]
            }),
            // It runs at the root, where Python puts the directory it runs
            // in first on the path it imports from, so a module the
            // repository holds could stand in for one of the standard
            // library's in any Python it starts; this keeps that directory
            // off the path (Python 3.11 and later).
            environment: |_| vec![("PYTHONSAFEPATH", OsString::from("1"))],
            files: |_| vec![(ENVIRONMENT, "[]\n".to_owned())],
            before: None,
        })
    }

    fn resolve(&self, files: &[ReadFile<'_>]) -> Resolution {
        resolve::resolve(files)
    }
}

/// The file naming the packages installed beside the project, which
/// scip-python otherwise asks pip for; none are named, so a use of one is
/// left unresolved rather than read from a program the repository can put
/// on the way.
const ENVIRONMENT: &str = "scip-python-environment.json";

/// The module a Python file is, as scip-python writes it: its path from
/// the root with dots, without its extension, an `__init__` file naming its
/// folder. The root's own `__init__.py` keeps its name, there being no
/// folder to name.
#[must_use]
pub fn module_name(path: &RepoPath) -> String {
    let text = path.as_str();
    let stem = text
        .strip_suffix(".pyi")
        .or_else(|| text.strip_suffix(".py"))
        .unwrap_or(text);
    let mut parts: Vec<&str> = stem.split('/').collect();
    if parts.len() > 1 && parts.last() == Some(&"__init__") {
        parts.pop();
    }
    parts.join(".")
}

fn read(source: &str, place: &Place, reading: Reading) -> Result<FileItems, SyntaxError> {
    if source.len() > LARGEST {
        return Err(SyntaxError::TooLarge);
    }
    let prefix = place
        .module()
        .iter()
        .map(|part| Name::new(part).map(Descriptor::Namespace))
        .collect::<Result<Vec<_>, _>>()
        .map_err(SyntaxError::Name)?;
    let probe = Name::new("probe").map_err(SyntaxError::Name)?;
    Symbol::new(
        MANAGER,
        place.package(),
        NonEmpty::one(Descriptor::Namespace(probe)),
    )
    .map_err(SyntaxError::Name)?;
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_python::LANGUAGE.into())
        .map_err(|_| SyntaxError::Parser)?;
    let tree = crate::parsing::parsed(&mut parser, source)?;
    let mut reader = Reader {
        grammar: &PYTHON,
        source: source.as_bytes(),
        package: place.package(),
        items: Vec::new(),
        seen: BTreeSet::new(),
        duplicates: Vec::new(),
        unnamed: 0,
        parameters: Vec::new(),
    };
    let root = tree.root_node();
    reader.walk(root, prefix);
    let surface = reader.surface(root);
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
        package: place.package().to_owned(),
        module: place.module().to_vec(),
        items,
        references: Vec::new(),
        surface,
        duplicates,
        unnamed,
        endpoints: Vec::new(),
        parameters: None,
        calls: Vec::new(),
    };
    if reading == Reading::Whole {
        let read = uses::read(root, source.as_bytes(), &place.module().join("."));
        for (at, line) in read.parameter_uses {
            if let Some(parameter) = parameter_at(&mut parameters, at) {
                parameter.uses.push(line);
            }
        }
        file.calls = read.calls;
        let mut references = read.references;
        for reference in &mut references {
            reference.from = file
                .narrowest(reference.line, reference.line)
                .map(|item| item.symbol().clone());
        }
        file.references = references;
        file.endpoints = crate::routes::python(root, source.as_bytes(), &file);
    }
    file.parameters = Some(parameters);
    Ok(file)
}

/// The parameter whose span holds the byte `at`, of `parameters` sorted by
/// where each starts.
fn parameter_at(parameters: &mut [Parameter], at: usize) -> Option<&mut Parameter> {
    let after = parameters.partition_point(|parameter| parameter.span.bytes.start <= at);
    let parameter = parameters.get_mut(after.checked_sub(1)?)?;
    parameter.span.bytes.contains(&at).then_some(parameter)
}

/// Where the definitions of one container are named, and what holds them.
#[derive(Clone)]
struct Scope {
    prefix: Vec<Descriptor>,
    parent: Option<Symbol>,
}

struct Reader<'a> {
    grammar: &'a Grammar<'a>,
    source: &'a [u8],
    package: &'a str,
    items: Vec<Item>,
    seen: BTreeSet<Symbol>,
    duplicates: Vec<Symbol>,
    unnamed: usize,
    parameters: Vec<Parameter>,
}

/// A node to read, the first of the comments directly above it where it is
/// a definition, and the scope it is read in.
type Pending<'t> = (Node<'t>, Node<'t>, Scope);

/// Puts `node`'s children on `stack` in `scope`, the last first, so the
/// first is read first, each definition beside the first of the comments
/// directly above it, found among the children held here.
fn push_children<'t>(
    stack: &mut Vec<Pending<'t>>,
    grammar: &Grammar,
    node: Node<'t>,
    scope: &Scope,
) {
    let mut cursor = node.walk();
    let children: Vec<Node<'t>> = node.children(&mut cursor).collect();
    for (at, &child) in children.iter().enumerate().rev() {
        let first = match Definition::of(grammar, child) {
            Some(_) => comments_above(grammar, &children, at).unwrap_or(child),
            None => child,
        };
        stack.push((child, first, scope.clone()));
    }
}

/// A class or function, and the decorated definition wrapping it where it
/// has decorators.
#[derive(Clone, Copy)]
struct Definition<'t> {
    node: Node<'t>,
    outer: Node<'t>,
}

impl<'t> Definition<'t> {
    /// The definition `node` is, where it is one: a class, a function, or
    /// either decorated.
    fn of(grammar: &Grammar, node: Node<'t>) -> Option<Self> {
        if node.kind() == "decorated_definition" {
            let inner = node.child_by_field_name("definition")?;
            grammar.shape(inner.kind())?;
            return Some(Self {
                node: inner,
                outer: node,
            });
        }
        grammar.shape(node.kind())?;
        Some(Self { node, outer: node })
    }

    fn shape(self, grammar: &Grammar) -> Option<Shape> {
        grammar.shape(self.node.kind())
    }

    fn body(self) -> Option<Node<'t>> {
        self.node.child_by_field_name("body")
    }

    /// Its decorators, first first.
    fn decorators(self) -> Vec<Node<'t>> {
        if self.outer == self.node {
            return Vec::new();
        }
        let mut cursor = self.outer.walk();
        self.outer
            .children(&mut cursor)
            .filter(|child| child.kind() == "decorator")
            .collect()
    }
}

impl Reader<'_> {
    /// Reads every definition under `root` in the order they are written,
    /// so the first of two sharing a name is the part, with a stack of its
    /// own so a file of deeply nested blocks is read rather than recursed
    /// into.
    fn walk(&mut self, root: Node<'_>, prefix: Vec<Descriptor>) {
        let file = Scope {
            prefix,
            parent: None,
        };
        let mut stack = Vec::new();
        push_children(&mut stack, self.grammar, root, &file);
        while let Some((node, first, scope)) = stack.pop() {
            if let Some(definition) = Definition::of(self.grammar, node) {
                if let Some((body, inner)) = self.definition(definition, first, &scope) {
                    push_children(&mut stack, self.grammar, body, &inner);
                }
            } else if AROUND.contains(&node.kind()) {
                push_children(&mut stack, self.grammar, node, &scope);
            }
        }
    }

    /// Makes a part of `definition`, its span starting at `first`, and
    /// hands back its body to be read in its own scope.
    fn definition<'t>(
        &mut self,
        definition: Definition<'t>,
        first: Node<'t>,
        scope: &Scope,
    ) -> Option<(Node<'t>, Scope)> {
        let shape = definition.shape(self.grammar)?;
        let Some(name) = self.name(definition.node) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return None;
        };
        let (descriptor, kind) = match shape {
            Shape::Type => (Descriptor::Type(name), NodeKind::Type),
            Shape::Function => (
                Descriptor::Method {
                    name,
                    disambiguator: None,
                },
                NodeKind::Function,
            ),
            Shape::Namespace | Shape::Trait | Shape::Impl => return None,
        };
        let mut descriptors = scope.prefix.clone();
        descriptors.push(descriptor);
        let symbol = NonEmpty::from_vec(descriptors.clone())
            .and_then(|all| Symbol::new(MANAGER, self.package, all).ok());
        let Some(symbol) = symbol else {
            self.unnamed = self.unnamed.saturating_add(1);
            return None;
        };
        if !self.seen.insert(symbol.clone()) {
            self.duplicates.push(symbol);
            return None;
        }
        let item = self.part(
            definition,
            first,
            symbol.clone(),
            kind,
            scope.parent.clone(),
        );
        self.items.push(item);
        if kind == NodeKind::Function {
            let method =
                scope.parent.as_ref().is_some_and(|parent| {
                    matches!(parent.descriptors().last(), Descriptor::Type(_))
                }) && !self.is_static(definition);
            self.read_parameters(definition.node, &symbol, method);
        }
        let inner = Scope {
            prefix: descriptors,
            parent: Some(symbol),
        };
        definition.body().map(|body| (body, inner))
    }

    /// A definition's part: its span from `first`, the first of the
    /// comments directly above it or its decorators, its signature as
    /// written, and its hashes.
    fn part(
        &self,
        definition: Definition<'_>,
        first: Node<'_>,
        symbol: Symbol,
        kind: NodeKind,
        parent: Option<Symbol>,
    ) -> Item {
        let node = definition.node;
        let body = definition.body();
        let signature_end = body.map_or(node.end_byte(), |body| body.start_byte());
        let signature = self
            .source
            .get(node.start_byte()..signature_end)
            .map(|text| String::from_utf8_lossy(text).trim().to_owned())
            .unwrap_or_default();
        let mut hasher = Hasher::new();
        for decorator in definition.decorators() {
            feed(&mut hasher, self.grammar, self.source, decorator, &[]);
        }
        let unhashed: Vec<Node<'_>> = node
            .child_by_field_name("name")
            .into_iter()
            .chain(body)
            .collect();
        feed(&mut hasher, self.grammar, self.source, node, &unhashed);
        let body_hash = body.map(|body| {
            let mut hasher = Hasher::new();
            feed(&mut hasher, self.grammar, self.source, body, &[]);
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

    /// Whether `definition` is decorated `@staticmethod`, which takes no
    /// instance.
    fn is_static(&self, definition: Definition<'_>) -> bool {
        definition.decorators().iter().any(|decorator| {
            self.source
                .get(decorator.byte_range())
                .is_some_and(|text| text.trim_ascii() == b"@staticmethod")
        })
    }

    /// Each parameter of the function `node` that is one name, `function`
    /// its symbol, the first the receiver where it is a `method`; `*args`
    /// takes every argument from its place on, and a bare `*` or `/` is no
    /// parameter.
    fn read_parameters(&mut self, node: Node<'_>, function: &Symbol, method: bool) {
        let Some(list) = node.child_by_field_name("parameters") else {
            return;
        };
        let mut cursor = list.walk();
        let declared = list.named_children(&mut cursor).filter(|child| {
            matches!(
                child.kind(),
                "identifier"
                    | "typed_parameter"
                    | "default_parameter"
                    | "typed_default_parameter"
                    | "list_splat_pattern"
                    | "dictionary_splat_pattern"
            )
        });
        for (position, declared) in declared.enumerate() {
            let name = match declared.kind() {
                "identifier" => Some(declared),
                "default_parameter" | "typed_default_parameter" => {
                    declared.child_by_field_name("name")
                }
                _ => declared.named_child(0),
            };
            let Some(name) = name.filter(|name| name.kind() == "identifier") else {
                continue;
            };
            let text =
                String::from_utf8_lossy(self.source.get(name.byte_range()).unwrap_or_default());
            let Some(symbol) = Name::new(&text)
                .ok()
                .and_then(|name| function.child(Descriptor::Parameter(name)).ok())
            else {
                continue;
            };
            let written =
                String::from_utf8_lossy(self.source.get(declared.byte_range()).unwrap_or_default());
            self.parameters.push(Parameter {
                symbol,
                function: function.clone(),
                position,
                receiver: method && position == 0,
                rest: declared.kind() == "list_splat_pattern",
                span: Span {
                    first_line: declared.start_position().row.saturating_add(1),
                    last_line: last_row(declared).saturating_add(1),
                    bytes: declared.byte_range(),
                },
                written: parameter::bounded(written.trim()),
                name: NamePlace::of(name, self.source),
                uses: Vec::new(),
            });
        }
    }

    /// A definition's name.
    fn name(&self, node: Node<'_>) -> Option<Name> {
        let name = node.child_by_field_name("name")?;
        let text = std::str::from_utf8(self.source.get(name.byte_range())?).ok()?;
        Name::new(text).ok()
    }

    /// The hash of what the module offers: the signatures of the public
    /// classes and functions directly in it, each with its decorators and a
    /// class with its public methods' signatures, and the names its public
    /// assignments bind. Public is Python's convention: a name not opening
    /// with `_`, or a special name such as `__init__`.
    fn surface(&self, root: Node<'_>) -> Sha256 {
        let mut hasher = Hasher::new();
        let mut cursor = root.walk();
        for child in root.children(&mut cursor) {
            if let Some(definition) = Definition::of(self.grammar, child) {
                self.feed_public(&mut hasher, definition);
            } else if child.kind() == "expression_statement" {
                self.feed_assignment(&mut hasher, child);
            }
        }
        hasher.finish()
    }

    /// Feeds a public definition's signature, a class's public methods
    /// after it, then a mark that ends it.
    fn feed_public(&self, hasher: &mut Hasher, definition: Definition<'_>) {
        if !self.is_public(definition.node) {
            return;
        }
        for decorator in definition.decorators() {
            feed(hasher, self.grammar, self.source, decorator, &[]);
        }
        let body = definition.body();
        feed(
            hasher,
            self.grammar,
            self.source,
            definition.node,
            body.as_slice(),
        );
        if definition.shape(self.grammar) == Some(Shape::Type)
            && let Some(body) = body
        {
            let mut cursor = body.walk();
            for member in body.children(&mut cursor) {
                if let Some(method) = Definition::of(self.grammar, member)
                    && method.shape(self.grammar) == Some(Shape::Function)
                {
                    self.feed_public(hasher, method);
                }
            }
        }
        hasher.update(&[1]);
    }

    /// Feeds the names a public assignment at the module's top binds and
    /// their annotation, without the value.
    fn feed_assignment(&self, hasher: &mut Hasher, statement: Node<'_>) {
        let Some(assignment) = statement
            .named_child(0)
            .filter(|child| child.kind() == "assignment")
        else {
            return;
        };
        let Some(left) = assignment.child_by_field_name("left") else {
            return;
        };
        if left.kind() == "identifier" && !self.is_named_public(left) {
            return;
        }
        let value: Vec<Node<'_>> = assignment
            .child_by_field_name("right")
            .into_iter()
            .collect();
        feed(hasher, self.grammar, self.source, assignment, &value);
        hasher.update(&[1]);
    }

    fn is_public(&self, node: Node<'_>) -> bool {
        node.child_by_field_name("name")
            .is_some_and(|name| self.is_named_public(name))
    }

    fn is_named_public(&self, name: Node<'_>) -> bool {
        self.source.get(name.byte_range()).is_some_and(|text| {
            !text.starts_with(b"_") || (text.starts_with(b"__") && text.ends_with(b"__"))
        })
    }
}
