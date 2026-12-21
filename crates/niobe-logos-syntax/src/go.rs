// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Go files, read with tree-sitter's Go grammar.
//!
//! A part is named as scip-go 0.2.10 names it: the package is the module
//! the nearest `go.mod` above the file names (`GO_MOD`, its manifest), and
//! the one namespace the import path of the file's folder — the module's
//! path, then each folder below the `go.mod`'s — with `_test` after it for
//! a file of an external test package. A type is a type, a function a
//! method, a method a method under its receiver's type whichever file the
//! type is written in, and an interface's method a term under the
//! interface. Go declares nothing named inside a function, so only what is
//! written at a file's top is a part. A method's parent is the file, since
//! it is not written inside its type; an interface's method's is the
//! interface. A declaration whose name is `_` names nothing, and is counted.
//!
//! A part's span runs from the comments directly above it to its last line:
//! above the `type` for a declaration of one type, above the type's own line
//! in a grouped `type ( … )`. A `;` is no part of a hash, the bounds of each
//! statement and declaration being marked instead
//! ([`crate::grammar::GO`]), so a `;` written where a line break would end
//! the statement hashes as the line break does. A file's surface is what it
//! exports: the signatures of its exported functions and methods, its
//! exported types with their exported fields, and the names and types of
//! its exported constants and variables, without their values.
//!
//! Its uses are not read from the text, so its links come from the compiler
//! tier alone: scip-go, run at the repository's root as [`Go::indexer`]
//! runs it, over the packages `./...` finds there — the module whose
//! `go.mod` is at the root, a module nested below it left out, as Go leaves
//! it out; with no `go.mod` at the root, it fails and says so, and the
//! syntax tier answers alone. It loads the packages with `go list`, which
//! reads the code, compiles none of it but a cgo file's C, runs none of it,
//! and may download the modules the `go.mod` requires, as any `go` command
//! does — but never the toolchain a `go.mod` asks for, `GOTOOLCHAIN` being
//! `local`, so a module that needs a newer Go than the one installed fails
//! rather than have a program fetched and run because a repository says so.
//! Its version and its repository's remote are given, so it asks git for
//! neither.

use std::collections::BTreeSet;
use std::ffi::OsString;

use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::symbol::{Descriptor, Name};
use niobe_logos_core::{NodeKind, NonEmpty, RepoPath, Sha256, Symbol};
use tree_sitter::{Node, Parser};

use crate::grammar::{GO, Grammar};
use crate::language::{Indexer, Invocation, Language, Reading};
use crate::surroundings::is_field;
use crate::tokens::{feed, last_row};
use crate::{FileItems, Item, LARGEST, Manifest, Place, Span, Surroundings, SyntaxError};

/// The version of what [`Go`] reads a file into: an index keys every Go
/// store by it, so raising it has every Go file read again.
pub const GO_PARSER: &str = "go/1";

/// The package manager a Go symbol names.
const MANAGER: &str = "gomod";

/// The file a Go module is named in.
const GO_MOD: Manifest = Manifest {
    file: "go.mod",
    package: module_path,
};

/// The files a Go file is placed by.
const MANIFESTS: &[Manifest] = &[GO_MOD];

/// What an external test package's import path ends with.
const TEST_PACKAGE: &str = "_test";

/// scip-go, run over the module at the repository's root with the Go
/// installed and no other.
const SCIP_GO: Indexer = Indexer {
    program: "scip-go",
    arguments: scip_go_arguments,
    environment: |_| vec![("GOTOOLCHAIN", OsString::from("local"))],
    files: &[],
};

/// Go, named as scip-go names its parts.
#[derive(Debug, Clone, Copy, Default)]
pub struct Go;

impl Language for Go {
    fn name(&self) -> &str {
        "Go"
    }

    fn claims(&self, path: &RepoPath) -> bool {
        path.as_str().ends_with(".go")
    }

    fn parser(&self) -> &str {
        GO_PARSER
    }

    fn manifests(&self) -> &'static [Manifest] {
        MANIFESTS
    }

    fn place(&self, path: &RepoPath, around: &Surroundings) -> Place {
        place(path, around)
    }

    fn read(
        &self,
        source: &str,
        place: &Place,
        reading: Reading,
    ) -> Result<FileItems, SyntaxError> {
        let _ = reading;
        read(source, place)
    }

    fn indexer(&self) -> Option<Indexer> {
        Some(SCIP_GO)
    }
}

/// The module a `go.mod` names: the path after its `module` directive,
/// quoted or not, where a symbol can hold it.
fn module_path(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let line = line.split("//").next().unwrap_or_default().trim();
        let rest = line.strip_prefix("module")?;
        if !rest.starts_with(|c: char| c.is_whitespace() || c == '"' || c == '`') {
            return None;
        }
        let path = rest.trim().trim_matches(|c| c == '"' || c == '`');
        is_field(path).then(|| path.to_owned())
    })
}

/// Where the file at `path` is read as lying: in the module the nearest
/// `go.mod` above it names, as the import path of its folder; where none
/// names one, in the root package, as its folder's path, or the root
/// package's name for a file at the root.
fn place(path: &RepoPath, around: &Surroundings) -> Place {
    let folder = path
        .as_str()
        .rsplit_once('/')
        .map_or("", |(folder, _)| folder);
    if let Some((at, Some(module))) = around.nearest(path, GO_MOD.file) {
        let below = match at {
            "" => folder,
            at => folder
                .strip_prefix(at)
                .and_then(|rest| rest.strip_prefix('/'))
                .unwrap_or(""),
        };
        let import = match below {
            "" => module.to_owned(),
            below => format!("{module}/{below}"),
        };
        return Place::new(module, &[&import]);
    }
    let namespace = match folder {
        "" => around.root_package(),
        folder => folder,
    };
    Place::new(around.root_package(), &[namespace])
}

/// scip-go's arguments: its index written where `invocation` says, its
/// version and remote given so it asks git for neither, and no progress
/// printed.
fn scip_go_arguments(invocation: &Invocation<'_>) -> Vec<OsString> {
    vec![
        OsString::from("index"),
        OsString::from("--module-version=."),
        OsString::from("--repository-remote=."),
        OsString::from("--output"),
        invocation.written.as_os_str().to_owned(),
        OsString::from("--quiet"),
    ]
}

fn read(source: &str, place: &Place) -> Result<FileItems, SyntaxError> {
    if source.len() > LARGEST {
        return Err(SyntaxError::TooLarge);
    }
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_go::LANGUAGE.into())
        .map_err(|_| SyntaxError::Parser)?;
    let tree = parser.parse(source, None).ok_or(SyntaxError::Parser)?;
    let root = tree.root_node();
    let mut module = place.module().to_vec();
    if is_external_test(root, source.as_bytes())
        && let Some(namespace) = module.last_mut()
    {
        namespace.push_str(TEST_PACKAGE);
    }
    let prefix = module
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
    let mut reader = Reader {
        grammar: &GO,
        source: source.as_bytes(),
        package: place.package(),
        prefix,
        items: Vec::new(),
        seen: BTreeSet::new(),
        duplicates: Vec::new(),
        unnamed: 0,
    };
    let mut cursor = root.walk();
    let declarations: Vec<Node<'_>> = root.children(&mut cursor).collect();
    for at in 0..declarations.len() {
        reader.declaration(&declarations, at);
    }
    let surface = reader.surface(root);
    let Reader {
        mut items,
        duplicates,
        unnamed,
        ..
    } = reader;
    items.sort_by_key(|item| item.span.bytes.start);
    Ok(FileItems {
        package: place.package().to_owned(),
        module,
        items,
        references: Vec::new(),
        surface,
        duplicates,
        unnamed,
    })
}

/// Whether the file is of an external test package: its `package` clause
/// names one ending `_test`, which Go allows only in a `_test.go` file.
fn is_external_test(root: Node<'_>, source: &[u8]) -> bool {
    let mut cursor = root.walk();
    let clause = root
        .children(&mut cursor)
        .find(|child| child.kind() == "package_clause");
    clause
        .and_then(|clause| clause.named_child(0))
        .and_then(|name| source.get(name.byte_range()))
        .is_some_and(|name| name.len() > TEST_PACKAGE.len() && name.ends_with(b"_test"))
}

struct Reader<'a> {
    grammar: &'a Grammar,
    source: &'a [u8],
    package: &'a str,
    prefix: Vec<Descriptor>,
    items: Vec<Item>,
    seen: BTreeSet<Symbol>,
    duplicates: Vec<Symbol>,
    unnamed: usize,
}

/// A declaration's part, as found before it is named.
struct Found<'t> {
    /// The node named and hashed.
    node: Node<'t>,
    /// The node its span ends with and its signature starts at.
    outer: Node<'t>,
    /// The node its span starts at: the first of the comments directly
    /// above `outer`, or `outer`.
    first: Node<'t>,
    /// What is hashed apart from the signature, where anything is.
    body: Option<Node<'t>>,
    kind: NodeKind,
    parent: Option<Symbol>,
}

impl Reader<'_> {
    /// Reads the parts the declaration `at` among a file's `declarations`
    /// makes.
    fn declaration(&mut self, declarations: &[Node<'_>], at: usize) {
        let Some(&node) = declarations.get(at) else {
            return;
        };
        let kind = node.kind();
        if !matches!(
            kind,
            "function_declaration" | "method_declaration" | "type_declaration"
        ) {
            return;
        }
        // Only for a declaration, or a file of comments walks back over all
        // of them from each.
        let first = self.comments_above(declarations, at).unwrap_or(node);
        match kind {
            "function_declaration" => {
                let name = self.name(node);
                let symbol = name.and_then(|name| self.symbol(&[method(name)]));
                self.add(symbol, function(node, first));
            }
            "method_declaration" => {
                let symbol =
                    self.receiver(node)
                        .zip(self.name(node))
                        .and_then(|(receiver, name)| {
                            self.symbol(&[Descriptor::Type(receiver), method(name)])
                        });
                self.add(symbol, function(node, first));
            }
            "type_declaration" => self.types(node, first),
            _ => {}
        }
    }

    /// Reads each type a `type` declaration declares, and the methods of an
    /// interface among them; `first` starts the comments above the
    /// declaration.
    fn types<'t>(&mut self, declaration: Node<'t>, first: Node<'t>) {
        let mut cursor = declaration.walk();
        let members: Vec<Node<'t>> = declaration.children(&mut cursor).collect();
        let grouped = members.iter().any(|member| member.kind() == "(");
        for (at, &spec) in members.iter().enumerate() {
            if !matches!(spec.kind(), "type_spec" | "type_alias") {
                continue;
            }
            let (outer, first) = match grouped {
                true => (spec, self.comments_above(&members, at).unwrap_or(spec)),
                false => (declaration, first),
            };
            let Some((name, symbol)) = self
                .name(spec)
                .and_then(|name| Some((name.clone(), self.symbol(&[Descriptor::Type(name)])?)))
            else {
                self.unnamed = self.unnamed.saturating_add(1);
                continue;
            };
            let body = spec.child_by_field_name("type");
            let found = Found {
                node: spec,
                outer,
                first,
                body,
                kind: NodeKind::Type,
                parent: None,
            };
            if !self.add(Some(symbol.clone()), found) {
                continue;
            }
            if let Some(interface) = body.filter(|body| body.kind() == "interface_type") {
                self.interface_methods(interface, &name, &symbol);
            }
        }
    }

    /// Reads an interface's methods, each a term under it.
    fn interface_methods(&mut self, interface: Node<'_>, type_name: &Name, parent: &Symbol) {
        let mut cursor = interface.walk();
        let members: Vec<Node<'_>> = interface.children(&mut cursor).collect();
        for (at, &element) in members.iter().enumerate() {
            if element.kind() != "method_elem" {
                continue;
            }
            let symbol = self.name(element).and_then(|name| {
                self.symbol(&[Descriptor::Type(type_name.clone()), Descriptor::Term(name)])
            });
            self.add(
                symbol,
                Found {
                    node: element,
                    outer: element,
                    first: self.comments_above(&members, at).unwrap_or(element),
                    body: None,
                    kind: NodeKind::Function,
                    parent: Some(parent.clone()),
                },
            );
        }
    }

    /// Keeps `found` as `symbol`'s part, where it is named and no part of
    /// the file has that name already; whether it was kept.
    fn add(&mut self, symbol: Option<Symbol>, found: Found<'_>) -> bool {
        let Some(symbol) = symbol else {
            self.unnamed = self.unnamed.saturating_add(1);
            return false;
        };
        if !self.seen.insert(symbol.clone()) {
            self.duplicates.push(symbol);
            return false;
        }
        let item = self.part(found, symbol);
        self.items.push(item);
        true
    }

    /// The symbol of a part at the file's top, named by `descriptors`
    /// after the file's namespace.
    fn symbol(&self, descriptors: &[Descriptor]) -> Option<Symbol> {
        let mut all = self.prefix.clone();
        all.extend_from_slice(descriptors);
        NonEmpty::from_vec(all).and_then(|all| Symbol::new(MANAGER, self.package, all).ok())
    }

    /// A part: its span from the comments directly above it, its signature
    /// as written, and its hashes.
    fn part(&self, found: Found<'_>, symbol: Symbol) -> Item {
        let Found {
            node,
            outer,
            first,
            body,
            kind,
            parent,
        } = found;
        let signature_end = body.map_or(node.end_byte(), |body| body.start_byte());
        let signature = self
            .source
            .get(outer.start_byte()..signature_end)
            .map(|text| String::from_utf8_lossy(text).trim().to_owned())
            .unwrap_or_default();
        let mut hasher = Hasher::new();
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
                last_line: last_row(outer).saturating_add(1),
                bytes: first.start_byte()..outer.end_byte(),
            },
            signature,
            signature_hash: hasher.finish(),
            body_hash,
            surface_hash: None,
        }
    }

    /// The first of the comments directly above the sibling `at`, no blank
    /// line between them and it, or that sibling where there is none; none
    /// where there is no sibling `at`. The
    /// siblings are walked back by their index: tree-sitter finds a node's
    /// previous sibling from its parent's first child, which for each of
    /// thousands of comments is a walk over all of them.
    fn comments_above<'t>(&self, siblings: &[Node<'t>], at: usize) -> Option<Node<'t>> {
        let mut first = *siblings.get(at)?;
        for &comment in siblings.get(..at)?.iter().rev() {
            if !self.grammar.is_comment(comment.kind())
                || last_row(comment).saturating_add(1) < first.start_position().row
            {
                break;
            }
            first = comment;
        }
        Some(first)
    }

    /// A declaration's name, where it names something: `_` names nothing.
    fn name(&self, node: Node<'_>) -> Option<Name> {
        let name = node.child_by_field_name("name")?;
        let text = std::str::from_utf8(self.source.get(name.byte_range())?).ok()?;
        (text != "_").then(|| Name::new(text).ok()).flatten()
    }

    /// The type a method's receiver is of, without the pointer and the type
    /// arguments written on it.
    fn receiver(&self, method: Node<'_>) -> Option<Name> {
        let receiver = method.child_by_field_name("receiver")?;
        let parameter = receiver.named_child(0)?;
        let mut written = parameter.child_by_field_name("type")?;
        loop {
            written = match written.kind() {
                "pointer_type" | "parenthesized_type" => written.named_child(0)?,
                "generic_type" => written.child_by_field_name("type")?,
                "type_identifier" => break,
                _ => return None,
            };
        }
        let text = std::str::from_utf8(self.source.get(written.byte_range())?).ok()?;
        Name::new(text).ok()
    }

    /// The hash of what the file exports: each exported function, method,
    /// type, constant and variable at its top, in the order written, each
    /// ended by a mark.
    fn surface(&self, root: Node<'_>) -> Sha256 {
        let mut hasher = Hasher::new();
        let mut cursor = root.walk();
        for child in root.children(&mut cursor) {
            match child.kind() {
                "function_declaration" => self.feed_function(&mut hasher, child, None),
                "method_declaration" => {
                    let receiver = child.child_by_field_name("receiver");
                    if self.receiver(child).is_some_and(|name| exported(&name)) {
                        self.feed_function(&mut hasher, child, receiver);
                    }
                }
                "type_declaration" => self.feed_types(&mut hasher, child),
                "const_declaration" | "var_declaration" => self.feed_values(&mut hasher, child),
                _ => {}
            }
        }
        hasher.finish()
    }

    /// Feeds an exported function's or method's signature.
    fn feed_function(&self, hasher: &mut Hasher, node: Node<'_>, _receiver: Option<Node<'_>>) {
        if !self.name(node).is_some_and(|name| exported(&name)) {
            return;
        }
        let body: Vec<Node<'_>> = node.child_by_field_name("body").into_iter().collect();
        feed(hasher, self.grammar, self.source, node, &body);
        hasher.update(&[1]);
    }

    /// Feeds each exported type a declaration declares, a struct without
    /// the fields it does not export.
    fn feed_types(&self, hasher: &mut Hasher, declaration: Node<'_>) {
        let mut cursor = declaration.walk();
        let specs: Vec<Node<'_>> = declaration
            .children(&mut cursor)
            .filter(|child| matches!(child.kind(), "type_spec" | "type_alias"))
            .collect();
        for spec in specs {
            if !self.name(spec).is_some_and(|name| exported(&name)) {
                continue;
            }
            let hidden = self.unexported_fields(spec);
            feed(hasher, self.grammar, self.source, spec, &hidden);
            hasher.update(&[1]);
        }
    }

    /// The field declarations of a struct type that export none of their
    /// names, an embedded field by its type's name.
    fn unexported_fields<'t>(&self, spec: Node<'t>) -> Vec<Node<'t>> {
        let Some(fields) = spec
            .child_by_field_name("type")
            .filter(|body| body.kind() == "struct_type")
            .and_then(|body| body.named_child(0))
        else {
            return Vec::new();
        };
        let mut cursor = fields.walk();
        let declarations: Vec<Node<'t>> = fields
            .children(&mut cursor)
            .filter(|child| child.kind() == "field_declaration")
            .collect();
        declarations
            .into_iter()
            .filter(|field| !self.exports_a_field(*field))
            .collect()
    }

    fn exports_a_field(&self, field: Node<'_>) -> bool {
        let mut cursor = field.walk();
        let names: Vec<Node<'_>> = field.children_by_field_name("name", &mut cursor).collect();
        if names.is_empty() {
            let mut embedded = field.child_by_field_name("type");
            while let Some(node) = embedded {
                if node.kind() == "type_identifier" {
                    return self.text_exported(node);
                }
                embedded = match node.kind() {
                    "pointer_type" => node.named_child(0),
                    "generic_type" => node.child_by_field_name("type"),
                    "qualified_type" => node.child_by_field_name("name"),
                    _ => None,
                };
            }
            return false;
        }
        names.into_iter().any(|name| self.text_exported(name))
    }

    /// Feeds each exported constant or variable a declaration declares, by
    /// its names and type and not its value.
    fn feed_values(&self, hasher: &mut Hasher, declaration: Node<'_>) {
        let mut specs = Vec::new();
        let mut stack = vec![declaration];
        while let Some(node) = stack.pop() {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                match child.kind() {
                    "const_spec" | "var_spec" => specs.push(child),
                    "var_spec_list" | "const_spec_list" => stack.push(child),
                    _ => {}
                }
            }
        }
        specs.sort_by_key(Node::start_byte);
        for spec in specs {
            let mut cursor = spec.walk();
            let exports = spec
                .children_by_field_name("name", &mut cursor)
                .any(|name| self.text_exported(name));
            if !exports {
                continue;
            }
            let value: Vec<Node<'_>> = spec.child_by_field_name("value").into_iter().collect();
            feed(hasher, self.grammar, self.source, spec, &value);
            hasher.update(&[1]);
        }
    }

    fn text_exported(&self, node: Node<'_>) -> bool {
        self.source
            .get(node.byte_range())
            .and_then(|text| std::str::from_utf8(text).ok())
            .and_then(|text| text.chars().next())
            .is_some_and(char::is_uppercase)
    }
}

/// A function's or method's part, before it is named, the comments above
/// it starting at `first`.
fn function<'t>(node: Node<'t>, first: Node<'t>) -> Found<'t> {
    Found {
        node,
        outer: node,
        first,
        body: node.child_by_field_name("body"),
        kind: NodeKind::Function,
        parent: None,
    }
}

fn method(name: Name) -> Descriptor {
    Descriptor::Method {
        name,
        disambiguator: None,
    }
}

/// Whether Go exports `name`: it opens with a capital letter.
fn exported(name: &Name) -> bool {
    name.as_str().chars().next().is_some_and(char::is_uppercase)
}
