// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Rust files, read with tree-sitter's Rust grammar.
//!
//! A part is named as rust-analyzer names it, so that the compiler tier's
//! answer joins it: a method by the impl block it is written in,
//! `impl#[<self type>]`, in the module that holds the impl. The self type is
//! written from the text, where rust-analyzer writes the shortest path to the
//! type from that module, so the two agree where the type is written as it
//! is in scope and may differ where it is not; a record anchored on a name
//! that differs is found again by its hash.
//!
//! A part sits in the tree where it is written: a method under the file or
//! namespace holding its impl block, a trait's own method declarations under
//! the trait. Items inside a function's body, constants, statics, macros and
//! associated items are no part: their lines belong to the part around them.
//!
//! A file's uses of names are what its `use` declarations import, the
//! functions it calls by a name or a path and the types it names.

mod uses;

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};
use std::ffi::OsString;

use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::symbol::{Descriptor, Name};
use niobe_logos_core::{NodeKind, NonEmpty, RepoPath, Sha256, Symbol};
use tree_sitter::{Node, Parser};

use crate::grammar::{Grammar, RUST, Shape};
use crate::language::{Arguments, Directory, Indexer, Language, Reading};
use crate::parameter::{self, NamePlace, Parameter};
use crate::tokens::{feed, last_row, written};
use crate::{
    FileItems, Item, LARGEST, PARSER, Place, ReadFile, Resolution, Span, Surroundings, SyntaxError,
    place,
};

/// The package manager a Rust symbol names.
const MANAGER: &str = "cargo";

/// The parts of `source`, a Rust file of `package` whose module is `module`
/// — empty for the crate root, `["read"]` for `src/read.rs` — and the uses of
/// names it makes. Which package and module a file is, the caller says: an
/// integration test under `tests/` is a crate of its own, and named as the
/// package's root its names would meet the library's.
pub fn read_rust(source: &str, package: &str, module: &[&str]) -> Result<FileItems, SyntaxError> {
    read(source, package, module, Reading::Whole)
}

/// The parts of `source` as [`read_rust`] reads them, without the uses of
/// names it makes: what a commit changed is placed by the parts alone, and
/// the uses are most of the time and the memory a reading takes.
pub fn read_rust_parts(
    source: &str,
    package: &str,
    module: &[&str],
) -> Result<FileItems, SyntaxError> {
    read(source, package, module, Reading::Parts)
}

/// Rust, as Cargo lays a package out and rust-analyzer names its parts.
#[derive(Debug, Clone, Copy, Default)]
pub struct Rust;

impl Language for Rust {
    fn name(&self) -> &str {
        "Rust"
    }

    fn claims(&self, path: &RepoPath) -> bool {
        path.as_str().ends_with(".rs")
    }

    fn parser(&self) -> &str {
        PARSER
    }

    fn place(&self, path: &RepoPath, around: &Surroundings) -> Place {
        place(path, around.root_package())
    }

    fn read(
        &self,
        source: &str,
        place: &Place,
        reading: Reading,
    ) -> Result<FileItems, SyntaxError> {
        let module: Vec<&str> = place.module().iter().map(String::as_str).collect();
        read(source, place.package(), &module, reading)
    }

    fn indexer(&self) -> Option<Indexer> {
        Some(Indexer {
            name: Cow::Borrowed("rust-analyzer"),
            program: Cow::Borrowed("rust-analyzer"),
            directory: Directory::Root,
            arguments: Arguments::Made(|invocation| {
                vec![
                    OsString::from("scip"),
                    OsString::from("."),
                    OsString::from("--output"),
                    invocation.written.as_os_str().to_owned(),
                ]
            }),
            // Its build goes where it is told rather than to the
            // repository's own `target`.
            environment: |invocation| {
                vec![(
                    "CARGO_TARGET_DIR",
                    invocation.work.join("target").into_os_string(),
                )]
            },
            files: |_| Vec::new(),
            before: None,
        })
    }

    fn resolve(&self, files: &[ReadFile<'_>]) -> Resolution {
        crate::resolve::resolve(files)
    }
}

fn read(
    source: &str,
    package: &str,
    module: &[&str],
    reading: Reading,
) -> Result<FileItems, SyntaxError> {
    if source.len() > LARGEST {
        return Err(SyntaxError::TooLarge);
    }
    let prefix = module
        .iter()
        .map(|part| Name::new(part).map(Descriptor::Namespace))
        .collect::<Result<Vec<_>, _>>()
        .map_err(SyntaxError::Name)?;
    let probe = Name::new("probe").map_err(SyntaxError::Name)?;
    Symbol::new(
        MANAGER,
        package,
        NonEmpty::one(Descriptor::Namespace(probe)),
    )
    .map_err(SyntaxError::Name)?;
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .map_err(|_| SyntaxError::Parser)?;
    let tree = crate::parsing::parsed(&mut parser, source)?;
    let mut reader = Reader {
        grammar: &RUST,
        source: source.as_bytes(),
        package,
        module,
        items: Vec::new(),
        seen: BTreeSet::new(),
        duplicates: Vec::new(),
        unnamed: 0,
        surfaces: HashMap::new(),
        owners: HashMap::new(),
        parameters: Vec::new(),
    };
    let root = tree.root_node();
    let surface = reader.surfaces(root);
    reader.walk(root, prefix);
    let (references, calls) = match reading {
        Reading::Whole => uses::read(
            reader.grammar,
            reader.source,
            root,
            module,
            &reader.owners,
            &mut reader.parameters,
        ),
        Reading::Parts => (Vec::new(), Vec::new()),
    };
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
        package: package.to_owned(),
        module: module.iter().map(|part| (*part).to_owned()).collect(),
        items,
        references,
        surface,
        duplicates,
        unnamed,
        endpoints: Vec::new(),
        parameters: Some(parameters),
        calls,
    };
    if reading == Reading::Whole {
        file.endpoints = crate::routes::rust(root, source.as_bytes(), &file);
    }
    Ok(file)
}

/// Where the items of one container are named, and what holds them.
struct Scope {
    prefix: Vec<Descriptor>,
    parent: Option<Symbol>,
    only_functions: bool,
}

struct Reader<'a> {
    grammar: &'a Grammar<'a>,
    source: &'a [u8],
    package: &'a str,
    module: &'a [&'a str],
    items: Vec<Item>,
    seen: BTreeSet<Symbol>,
    duplicates: Vec<Symbol>,
    unnamed: usize,
    /// Each namespace body's surface, by its node's id.
    surfaces: HashMap<usize, Sha256>,
    /// The part each item's node is, by the node's id.
    owners: HashMap<usize, Symbol>,
    /// The parameters of the functions read, in the order read.
    parameters: Vec<Parameter>,
}

impl Reader<'_> {
    /// Reads every item under `root`, with a stack of its own so a file
    /// of deeply nested modules is read rather than recursed into.
    fn walk(&mut self, root: Node<'_>, prefix: Vec<Descriptor>) {
        let file = Scope {
            prefix,
            parent: None,
            only_functions: false,
        };
        let mut stack = vec![(root, file)];
        while let Some((container, scope)) = stack.pop() {
            let mut cursor = container.walk();
            let children: Vec<Node<'_>> = container.children(&mut cursor).collect();
            for at in 0..children.len() {
                if let Some(next) = self.item(&children, at, &scope) {
                    stack.push(next);
                }
            }
        }
    }

    /// Reads the child `at` of a container, among its `siblings`: an item
    /// becomes a part, and a container's body is handed back to be read in
    /// its own scope.
    fn item<'t>(
        &mut self,
        siblings: &[Node<'t>],
        at: usize,
        scope: &Scope,
    ) -> Option<(Node<'t>, Scope)> {
        let node = *siblings.get(at)?;
        let shape = self.grammar.shape(node.kind())?;
        if scope.only_functions && shape != Shape::Function {
            return None;
        }
        let body = node.child_by_field_name("body");
        if shape == Shape::Namespace && body.is_none() {
            // `mod read;` names a file, which is a node of its own.
            return None;
        }
        if shape == Shape::Impl {
            let Some(prefix) = self.impl_prefix(node, &scope.prefix) else {
                self.unnamed = self.unnamed.saturating_add(1);
                return None;
            };
            let inner = Scope {
                prefix,
                parent: scope.parent.clone(),
                only_functions: true,
            };
            return body.map(|body| (body, inner));
        }
        let Some(name) = self.name(node) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return None;
        };
        let (descriptor, kind) = match shape {
            Shape::Namespace => (Descriptor::Namespace(name), NodeKind::Namespace),
            Shape::Type | Shape::Trait => (Descriptor::Type(name), NodeKind::Type),
            Shape::Function | Shape::Impl => (
                Descriptor::Method {
                    name,
                    disambiguator: None,
                },
                NodeKind::Function,
            ),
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
        let above = self.above(siblings, at);
        let item = self.part(
            node,
            &above,
            body,
            symbol.clone(),
            kind,
            scope.parent.clone(),
        );
        self.items.push(item);
        if kind == NodeKind::Function {
            self.read_parameters(node, &symbol);
        }
        self.owners.insert(node.id(), symbol.clone());
        let inner = Scope {
            prefix: descriptors,
            parent: Some(symbol),
            only_functions: shape == Shape::Trait,
        };
        match shape {
            Shape::Namespace | Shape::Trait => body.map(|body| (body, inner)),
            Shape::Type | Shape::Function | Shape::Impl => None,
        }
    }

    /// The parameters of the function `node`, named under `function`: each
    /// written as a pattern naming one value, `self` among them, is a part,
    /// and every one keeps its place, so the arguments after a pattern
    /// naming several values still bind where Rust binds them.
    fn read_parameters(&mut self, node: Node<'_>, function: &Symbol) {
        let Some(list) = node.child_by_field_name("parameters") else {
            return;
        };
        let mut cursor = list.walk();
        let declared = list.named_children(&mut cursor).filter(|child| {
            matches!(
                child.kind(),
                "self_parameter" | "parameter" | "variadic_parameter"
            )
        });
        for (position, declared) in declared.enumerate() {
            let (name, receiver, rest) = match declared.kind() {
                "self_parameter" => (named_child(declared, "self"), true, false),
                "variadic_parameter" => (declared.child_by_field_name("pattern"), false, true),
                _ => (
                    declared.child_by_field_name("pattern").and_then(one_name),
                    false,
                    false,
                ),
            };
            let Some(name) = name else {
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
                receiver,
                rest,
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

    /// An item's part: its span from the doc comments and attributes
    /// `above` it, its signature as written, and its hashes.
    fn part(
        &self,
        node: Node<'_>,
        above: &[Node<'_>],
        body: Option<Node<'_>>,
        symbol: Symbol,
        kind: NodeKind,
        parent: Option<Symbol>,
    ) -> Item {
        let first = above.first().copied().unwrap_or(node);
        let signature_end = body.map_or(node.end_byte(), |body| body.start_byte());
        let signature = self
            .source
            .get(node.start_byte()..signature_end)
            .map(|text| String::from_utf8_lossy(text).trim().to_owned())
            .unwrap_or_default();
        let mut hasher = Hasher::new();
        for attribute in above
            .iter()
            .filter(|node| node.kind() == self.grammar.attribute)
        {
            feed(&mut hasher, self.grammar, self.source, *attribute, &[]);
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
        let surface_hash = match kind {
            NodeKind::Namespace => body.and_then(|body| self.surfaces.get(&body.id()).copied()),
            NodeKind::Folder
            | NodeKind::File
            | NodeKind::Type
            | NodeKind::Function
            | NodeKind::Parameter => None,
        };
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
            surface_hash,
        }
    }

    /// The attributes and outer comments above the sibling `at`, first
    /// first: every attribute up to the first thing that is neither, since
    /// an attribute is the item's however far above it is written, and the
    /// comments between and directly above them, with no blank line
    /// between. The siblings are walked back by their index, as
    /// [`crate::tokens::comments_above`] says why.
    fn above<'t>(&self, siblings: &[Node<'t>], at: usize) -> Vec<Node<'t>> {
        let Some(&node) = siblings.get(at) else {
            return Vec::new();
        };
        let mut run = Vec::new();
        for &sibling in siblings.get(..at).unwrap_or_default().iter().rev() {
            let kind = sibling.kind();
            let belongs = kind == self.grammar.attribute
                || (self.grammar.is_comment(kind) && !self.inner_doc(sibling));
            if !belongs {
                break;
            }
            run.push(sibling);
        }
        let mut kept = run
            .iter()
            .rposition(|sibling| sibling.kind() == self.grammar.attribute)
            .map_or(0, |farthest| farthest.saturating_add(1));
        let mut start = kept
            .checked_sub(1)
            .and_then(|last| run.get(last))
            .unwrap_or(&node)
            .start_position()
            .row;
        while let Some(comment) = run.get(kept) {
            if last_row(*comment).saturating_add(1) < start {
                break;
            }
            start = comment.start_position().row;
            kept = kept.saturating_add(1);
        }
        run.truncate(kept);
        run.reverse();
        run
    }

    /// Whether a comment documents what holds it, `//!` or `/*!`, rather
    /// than what follows it.
    fn inner_doc(&self, comment: Node<'_>) -> bool {
        self.source
            .get(comment.byte_range())
            .is_some_and(|text| text.starts_with(b"//!") || text.starts_with(b"/*!"))
    }

    /// An item's name, a raw identifier's `r#` left off.
    fn name(&self, node: Node<'_>) -> Option<Name> {
        let name = node.child_by_field_name("name")?;
        let text = std::str::from_utf8(self.source.get(name.byte_range())?).ok()?;
        Name::new(text.strip_prefix("r#").unwrap_or(text)).ok()
    }

    /// The descriptors an impl block's methods are named under:
    /// `impl#[<self type>]`, and `[<trait>]` after it for a trait impl.
    fn impl_prefix(&self, node: Node<'_>, prefix: &[Descriptor]) -> Option<Vec<Descriptor>> {
        let self_type = self.self_type(node.child_by_field_name("type")?);
        let mut descriptors = prefix.to_vec();
        descriptors.push(Descriptor::Type(Name::new("impl").ok()?));
        descriptors.push(Descriptor::TypeParameter(Name::new(&self_type).ok()?));
        if let Some(trait_node) = node.child_by_field_name("trait") {
            let trait_name = self.trait_name(trait_node)?;
            descriptors.push(Descriptor::TypeParameter(Name::new(&trait_name).ok()?));
        }
        Some(descriptors)
    }

    /// An impl's self type as written, spaced as rust-analyzer spaces it,
    /// with a leading `self::` left off and a leading `super::` written as
    /// the path from the crate.
    fn self_type(&self, node: Node<'_>) -> String {
        let text = written(self.grammar, self.source, node);
        if let Some(rest) = text.strip_prefix("self::") {
            return rest.to_owned();
        }
        let mut rest = text.as_str();
        let mut up = 0_usize;
        while let Some(after) = rest.strip_prefix("super::") {
            up = up.saturating_add(1);
            rest = after;
        }
        if up == 0 {
            return text;
        }
        let kept = self.module.len().saturating_sub(up);
        let mut path = vec!["crate"];
        path.extend(self.module.iter().take(kept));
        path.push(rest);
        path.join("::")
    }

    /// A trait as rust-analyzer writes it in an impl: its last path segment
    /// and its generic arguments.
    fn trait_name(&self, node: Node<'_>) -> Option<String> {
        match node.kind() {
            "generic_type" => {
                let base = node.child_by_field_name("type")?;
                let arguments = node.child_by_field_name("type_arguments")?;
                let name = self.trait_name(base)?;
                Some(format!(
                    "{name}{}",
                    written(self.grammar, self.source, arguments)
                ))
            }
            "scoped_type_identifier" => self.trait_name(node.child_by_field_name("name")?),
            _ => Some(written(self.grammar, self.source, node)),
        }
    }

    /// Works out the surface of every namespace body in the file, the
    /// innermost first so each holds the surfaces of those inside it, and
    /// gives back the file's own.
    fn surfaces(&mut self, root: Node<'_>) -> Sha256 {
        let mut order = Vec::new();
        let mut pending = vec![root];
        while let Some(container) = pending.pop() {
            let mut cursor = container.walk();
            for child in container.children(&mut cursor) {
                if self.grammar.shape(child.kind()) == Some(Shape::Namespace) {
                    pending.extend(child.child_by_field_name("body"));
                }
            }
            order.push(container);
        }
        for body in order.iter().skip(1).rev() {
            let surface = self.surface(*body);
            self.surfaces.insert(body.id(), surface);
        }
        self.surface(root)
    }

    /// The hash of the signatures of the public items directly in
    /// `container`, each with its attributes — each impl block's public
    /// methods among them, after what the block implements and for which
    /// type — and of the surfaces of the public namespaces in it.
    fn surface(&self, container: Node<'_>) -> Sha256 {
        let mut hasher = Hasher::new();
        for (attributes, child) in self.declared(container) {
            let hasher = &mut hasher;
            match self.grammar.shape(child.kind()) {
                Some(Shape::Impl) => self.feed_impl(hasher, &attributes, child),
                Some(Shape::Namespace) => {
                    let body = child.child_by_field_name("body");
                    if self.feed_public(hasher, &attributes, child, body.as_slice()) {
                        let inner = body.and_then(|body| self.surfaces.get(&body.id()));
                        hasher.update(inner.map_or(&[0; 32], |surface| surface.bytes()));
                    }
                }
                Some(Shape::Trait) => {
                    let mut skip = Vec::new();
                    if let Some(body) = child.child_by_field_name("body") {
                        let mut inner = body.walk();
                        for function in body.children(&mut inner) {
                            skip.extend(self.bodies(function));
                        }
                    }
                    self.feed_public(hasher, &attributes, child, &skip);
                }
                Some(Shape::Function) => {
                    self.feed_public(hasher, &attributes, child, &self.bodies(child));
                }
                Some(Shape::Type) => {
                    self.feed_public(hasher, &attributes, child, &[]);
                }
                None => {
                    let value = child.child_by_field_name("value");
                    self.feed_public(hasher, &attributes, child, value.as_slice());
                }
            }
        }
        hasher.finish()
    }

    /// Each child of `container` that is neither an attribute nor a
    /// comment, with the attributes written above it — every one since the
    /// last child that is neither, as [`Reader::above`] reads them — read
    /// in one walk, since finding a node's siblings from the node walks
    /// down from the root each time.
    fn declared<'t>(&self, container: Node<'t>) -> Vec<(Vec<Node<'t>>, Node<'t>)> {
        let mut out = Vec::new();
        let mut attributes = Vec::new();
        let mut cursor = container.walk();
        for child in container.children(&mut cursor) {
            let kind = child.kind();
            if kind == self.grammar.attribute {
                attributes.push(child);
            } else if self.grammar.is_comment(kind) {
                if self.inner_doc(child) {
                    attributes.clear();
                }
            } else {
                out.push((std::mem::take(&mut attributes), child));
            }
        }
        out
    }

    /// Feeds an impl block's public methods' signatures, after the block's
    /// own — what it implements and for which type — where it has any: a
    /// trait's methods are public as the trait is, and an inherent method
    /// where it is marked so.
    fn feed_impl(&self, hasher: &mut Hasher, attributes: &[Node<'_>], block: Node<'_>) {
        let Some(body) = block.child_by_field_name("body") else {
            return;
        };
        let of_trait = block.child_by_field_name("trait").is_some();
        let methods: Vec<(Vec<Node<'_>>, Node<'_>)> = self
            .declared(body)
            .into_iter()
            .filter(|(_, method)| self.grammar.shape(method.kind()) == Some(Shape::Function))
            .filter(|(_, method)| of_trait || self.is_public(*method))
            .collect();
        if methods.is_empty() {
            return;
        }
        self.feed_declared(hasher, attributes, block, &[body]);
        for (attributes, method) in methods {
            self.feed_declared(hasher, &attributes, method, &self.bodies(method));
        }
    }

    /// Feeds `item`, its `attributes` first and without the subtrees in
    /// `skip`, where it is marked with a visibility, and says whether it
    /// was.
    fn feed_public(
        &self,
        hasher: &mut Hasher,
        attributes: &[Node<'_>],
        item: Node<'_>,
        skip: &[Node<'_>],
    ) -> bool {
        let public = self.is_public(item);
        if public {
            self.feed_declared(hasher, attributes, item, skip);
        }
        public
    }

    /// Whether `item` is marked with a visibility.
    fn is_public(&self, item: Node<'_>) -> bool {
        let mut cursor = item.walk();
        item.children(&mut cursor)
            .any(|child| child.kind() == self.grammar.visibility)
    }

    /// Feeds `attributes`, then `item` without the subtrees in `skip`,
    /// then a mark that ends it.
    fn feed_declared(
        &self,
        hasher: &mut Hasher,
        attributes: &[Node<'_>],
        item: Node<'_>,
        skip: &[Node<'_>],
    ) {
        for attribute in attributes {
            feed(hasher, self.grammar, self.source, *attribute, &[]);
        }
        feed(hasher, self.grammar, self.source, item, skip);
        hasher.update(&[1]);
    }

    /// A function's body, where `node` is a function that has one.
    fn bodies<'t>(&self, node: Node<'t>) -> Vec<Node<'t>> {
        if self.grammar.shape(node.kind()) == Some(Shape::Function) {
            node.child_by_field_name("body").into_iter().collect()
        } else {
            Vec::new()
        }
    }
}

/// The child of `node` of `kind`, where it has one.
fn named_child<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .find(|child| child.kind() == kind)
}

/// The name a parameter's pattern binds, where it binds one: `x`, `mut x`,
/// `ref x`; `None` for `_` or a pattern naming several values.
fn one_name(pattern: Node<'_>) -> Option<Node<'_>> {
    match pattern.kind() {
        "identifier" => Some(pattern),
        "ref_pattern" | "mut_pattern" => named_child(pattern, "identifier"),
        _ => None,
    }
}
