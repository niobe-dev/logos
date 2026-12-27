// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A language Logos was not built with, read from a file that describes it
//! and the WebAssembly build of its tree-sitter grammar beside that file.
//!
//! The grammar runs in tree-sitter's WebAssembly runtime: it reaches no file,
//! process or network, and is called through tree-sitter's safe API, so
//! adding a language runs no native code from outside this binary. It is
//! compiled the first time a file of the language is read, once a process,
//! and each thread parsing with it holds a store of its own, kept for the
//! next file.
//!
//! The description ([`Description`]) says which files are the language's,
//! which of the grammar's nodes are which parts, and what the hashes leave
//! out. A part is named under its file's module — the file's path without
//! its extension, one namespace, or none — and under the parts holding it,
//! a namespace as a namespace, a type as a type and a function as a method,
//! by the text of the node's name field. A part's span runs from the
//! comments directly above it to its last line; its signature is what is
//! written before its body field. Where the description says where a
//! function's parameters are written, each is a part under it, named by
//! its name and written whole; their uses are not read, the description
//! saying nothing of the language's scopes. Such a language reads no uses of names
//! from its text; what it links is what the compiler-grade indexer its
//! description names writes, where it names one, run as a language built in
//! runs its own, and otherwise left to a language built in.

mod description;

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::{Mutex, OnceLock};

use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::symbol::{Descriptor, Name};
use niobe_logos_core::{NodeKind, NonEmpty, RepoPath, Sha256, Symbol};
use tree_sitter::wasmtime::Engine;
use tree_sitter::{Node, Parser, WasmStore};

pub use description::{Description, DescriptionError, Indexing, Joins, Module, ParameterKinds};

use crate::grammar::{Grammar, Shape};
use crate::language::{Arguments, Indexer, Language, Reading};
use crate::parameter::{self, NamePlace, Parameter};
use crate::tokens::{comments_above, feed, last_row};
use crate::{FileItems, Item, LARGEST, Place, Span, Surroundings, SyntaxError};

/// The version of the reader below, part of every described language's
/// parser, so that a change to how it reads has every such file read again.
const READER: &str = "wasm/1";

/// A language read from its [`Description`] and its grammar's WebAssembly.
pub struct Described {
    description: Description,
    parser: String,
    grammar: Vec<u8>,
    loaded: OnceLock<Result<Loaded, String>>,
    idle: Mutex<Vec<Parser>>,
}

/// The grammar compiled, and the engine every store parsing with it is
/// made from.
struct Loaded {
    engine: Engine,
    language: tree_sitter::Language,
}

impl Described {
    /// The language `description` describes, its grammar being `grammar`,
    /// the bytes of the WebAssembly file it names. Nothing is compiled
    /// until a file of it is read, or [`Described::load`] is asked.
    #[must_use]
    pub fn new(description: Description, grammar: Vec<u8>) -> Self {
        let mut hasher = Hasher::new();
        hasher.update(description.digest().bytes());
        hasher.update(&grammar);
        let parser = format!("{READER}/{}", short(&hasher.finish()));
        Self {
            description,
            parser,
            grammar,
            loaded: OnceLock::new(),
            idle: Mutex::new(Vec::new()),
        }
    }

    /// Its description.
    #[must_use]
    pub const fn description(&self) -> &Description {
        &self.description
    }

    /// Compiles its grammar, where that was not done yet.
    ///
    /// # Errors
    ///
    /// Where the WebAssembly cannot be compiled or is not a tree-sitter
    /// grammar of the name the description gives, with the runtime's
    /// words.
    pub fn load(&self) -> Result<(), String> {
        self.loaded().map(|_| ())
    }

    fn loaded(&self) -> Result<&Loaded, String> {
        self.loaded
            .get_or_init(|| {
                let engine = Engine::default();
                let mut store = WasmStore::new(&engine).map_err(|error| error.to_string())?;
                let language = store
                    .load_language(self.description.grammar_name(), &self.grammar)
                    .map_err(|error| error.to_string())?;
                Ok(Loaded { engine, language })
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// A parser of the language: one a thread put back, or a new one with a
    /// store of its own.
    fn take(&self) -> Result<Parser, SyntaxError> {
        let loaded = self.loaded().map_err(|_| SyntaxError::Grammar)?;
        if let Some(parser) = self.idle.lock().ok().and_then(|mut idle| idle.pop()) {
            return Ok(parser);
        }
        let store = WasmStore::new(&loaded.engine).map_err(|_| SyntaxError::Grammar)?;
        let mut parser = Parser::new();
        parser
            .set_wasm_store(store)
            .map_err(|_| SyntaxError::Grammar)?;
        parser
            .set_language(&loaded.language)
            .map_err(|_| SyntaxError::Grammar)?;
        Ok(parser)
    }

    /// Puts `parser` back for the next file, unless a thread panicked
    /// holding the others, in which case it is dropped.
    fn give_back(&self, parser: Parser) {
        if let Ok(mut idle) = self.idle.lock() {
            idle.push(parser);
        }
    }
}

impl std::fmt::Debug for Described {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Described")
            .field("name", &self.description.name())
            .field("parser", &self.parser)
            .finish_non_exhaustive()
    }
}

/// The first sixteen hexadecimal digits of `digest`: enough to tell two
/// versions of a description apart, short enough to read in a listing.
fn short(digest: &Sha256) -> String {
    digest
        .bytes()
        .iter()
        .take(8)
        .fold(String::new(), |mut written, byte| {
            use std::fmt::Write as _;
            let _ = write!(written, "{byte:02x}");
            written
        })
}

impl Language for Described {
    fn name(&self) -> &str {
        self.description.name()
    }

    fn claims(&self, path: &RepoPath) -> bool {
        let file = path.as_str().rsplit('/').next().unwrap_or_default();
        file.rsplit_once('.').is_some_and(|(stem, extension)| {
            !stem.is_empty()
                && self
                    .description
                    .extensions()
                    .iter()
                    .any(|claimed| claimed.eq_ignore_ascii_case(extension))
        })
    }

    fn parser(&self) -> &str {
        &self.parser
    }

    fn place(&self, path: &RepoPath, around: &Surroundings) -> Place {
        let package = self
            .description
            .package()
            .unwrap_or_else(|| around.root_package());
        match self.description.module() {
            Module::Path => {
                let text = path.as_str();
                let module = text.rsplit_once('.').map_or(text, |(stem, _)| stem);
                Place::new(package, &[module])
            }
            Module::None => Place::new(package, &[]),
        }
    }

    /// Named for the language as well as its program, so that no added
    /// language's indexer shares a run with a built-in one's, or another
    /// added one's, whose arguments are not its own.
    fn indexer(&self) -> Option<Indexer> {
        let indexing = self.description.indexer()?;
        Some(Indexer {
            name: Cow::Owned(format!(
                "{} for {}",
                indexing.program(),
                self.description.name()
            )),
            program: Cow::Owned(indexing.program().to_owned()),
            directory: indexing.directory(),
            arguments: Arguments::Written(indexing.arguments().to_vec()),
            environment: |_| Vec::new(),
            files: |_| Vec::new(),
            before: None,
        })
    }

    fn joins_by_place(&self) -> bool {
        self.description
            .indexer()
            .is_some_and(|indexing| indexing.joins() == Joins::Place)
    }

    /// The name a part takes is the text of its name field, which is what
    /// an indexer's type or function is called where it defines it.
    fn defined_as(&self, symbol: &Symbol) -> Option<String> {
        match symbol.descriptors().last() {
            Descriptor::Type(name) | Descriptor::Method { name, .. } => {
                Some(name.as_str().to_owned())
            }
            _ => None,
        }
    }

    fn read(
        &self,
        source: &str,
        place: &Place,
        reading: Reading,
    ) -> Result<FileItems, SyntaxError> {
        let _ = reading;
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
            self.description.manager(),
            place.package(),
            NonEmpty::one(Descriptor::Namespace(probe)),
        )
        .map_err(SyntaxError::Name)?;
        let mut parser = self.take()?;
        let tree = crate::parsing::parsed(&mut parser, source);
        self.give_back(parser);
        let tree = tree?;
        let table = self.description.table();
        let grammar = table.grammar();
        let mut reader = Reader {
            grammar: &grammar,
            description: &self.description,
            source: source.as_bytes(),
            package: place.package(),
            items: Vec::new(),
            seen: BTreeSet::new(),
            duplicates: Vec::new(),
            unnamed: 0,
            parameters: Vec::new(),
        };
        let root = tree.root_node();
        let surface = reader.walk(root, prefix);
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
            package: place.package().to_owned(),
            module: place.module().to_vec(),
            items,
            references: Vec::new(),
            surface,
            duplicates,
            unnamed,
            endpoints: Vec::new(),
            parameters: self.description.parameters().map(|_| parameters),
            calls: Vec::new(),
        })
    }
}

/// Where the parts of one container are named, and what holds them.
#[derive(Clone)]
struct Scope {
    prefix: Vec<Descriptor>,
    parent: Option<Symbol>,
}

struct Reader<'a> {
    grammar: &'a Grammar<'a>,
    description: &'a Description,
    source: &'a [u8],
    package: &'a str,
    items: Vec<Item>,
    seen: BTreeSet<Symbol>,
    duplicates: Vec<Symbol>,
    unnamed: usize,
    parameters: Vec<Parameter>,
}

/// A node to read, the first of the comments directly above it where it is
/// a part, and the scope it is read in.
type Pending<'t> = (Node<'t>, Node<'t>, Scope);

impl Reader<'_> {
    /// Reads every part under `root` in the order they are written, so the
    /// first of two sharing a name is the part, with a stack of its own so
    /// a file of deeply nested blocks is read rather than recursed into;
    /// and hands back the hash of what the file offers: the signature of
    /// each part directly in it.
    fn walk(&mut self, root: Node<'_>, prefix: Vec<Descriptor>) -> Sha256 {
        let file = Scope {
            prefix,
            parent: None,
        };
        let mut surface = Hasher::new();
        let mut stack = Vec::new();
        self.push_children(&mut stack, root, &file);
        while let Some((node, first, scope)) = stack.pop() {
            match self.grammar.shape(node.kind()) {
                Some(shape) => {
                    if scope.parent.is_none() {
                        self.feed_signature(&mut surface, node);
                    }
                    let inner = self.part(node, shape, first, &scope);
                    self.push_children(&mut stack, node, inner.as_ref().unwrap_or(&scope));
                }
                None => self.push_children(&mut stack, node, &scope),
            }
        }
        surface.finish()
    }

    /// Puts `node`'s children on `stack` in `scope`, the last first, so the
    /// first is read first, each part beside the first of the comments
    /// directly above it.
    fn push_children<'t>(&self, stack: &mut Vec<Pending<'t>>, node: Node<'t>, scope: &Scope) {
        let mut cursor = node.walk();
        let children: Vec<Node<'t>> = node.children(&mut cursor).collect();
        for (at, &child) in children.iter().enumerate().rev() {
            let first = match self.grammar.shape(child.kind()) {
                Some(_) => comments_above(self.grammar, &children, at).unwrap_or(child),
                None => child,
            };
            stack.push((child, first, scope.clone()));
        }
    }

    /// Makes a part of `node`, its span starting at `first`, and hands back
    /// the scope its children are read in; `None` where it has no name it
    /// can be called by, or shares one with a part read before it, and its
    /// children are read where it is.
    fn part(
        &mut self,
        node: Node<'_>,
        shape: Shape,
        first: Node<'_>,
        scope: &Scope,
    ) -> Option<Scope> {
        let Some(name) = self.name(node) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return None;
        };
        let (descriptor, kind) = match shape {
            Shape::Namespace => (Descriptor::Namespace(name), NodeKind::Namespace),
            Shape::Type | Shape::Trait => (Descriptor::Type(name), NodeKind::Type),
            // A description names no impl, which is no part of its own.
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
            .and_then(|all| Symbol::new(self.description.manager(), self.package, all).ok());
        let Some(symbol) = symbol else {
            self.unnamed = self.unnamed.saturating_add(1);
            return None;
        };
        if !self.seen.insert(symbol.clone()) {
            self.duplicates.push(symbol);
            return None;
        }
        let item = self.item(node, first, symbol.clone(), kind, scope.parent.clone());
        self.items.push(item);
        if kind == NodeKind::Function {
            self.read_parameters(node, &symbol);
        }
        Some(Scope {
            prefix: descriptors,
            parent: Some(symbol),
        })
    }

    /// A part's item: its span from `first`, its signature as written
    /// before its body, and its hashes, its name left out of the
    /// signature's.
    fn item(
        &self,
        node: Node<'_>,
        first: Node<'_>,
        symbol: Symbol,
        kind: NodeKind,
        parent: Option<Symbol>,
    ) -> Item {
        let body = node.child_by_field_name(self.description.body_field());
        let signature_end = body.map_or(node.end_byte(), |body| body.start_byte());
        let signature = self
            .source
            .get(node.start_byte()..signature_end)
            .map(|text| String::from_utf8_lossy(text).trim().to_owned())
            .unwrap_or_default();
        let mut hasher = Hasher::new();
        let unhashed: Vec<Node<'_>> = node
            .child_by_field_name(self.description.name_field())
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

    /// Each parameter of the function `node`, where the description says
    /// where they are written: every node of one of its kinds directly in
    /// the list its field holds, in its place.
    fn read_parameters(&mut self, node: Node<'_>, function: &Symbol) {
        let Some(kinds) = self.description.parameters() else {
            return;
        };
        let Some(list) = node.child_by_field_name(kinds.field()) else {
            return;
        };
        let mut cursor = list.walk();
        let declared: Vec<Node<'_>> = list
            .named_children(&mut cursor)
            .filter(|child| kinds.is_parameter(child.kind()))
            .collect();
        for (position, declared) in declared.into_iter().enumerate() {
            let name = declared
                .child_by_field_name(kinds.name_field())
                .unwrap_or(declared);
            let Some(symbol) = self
                .source
                .get(name.byte_range())
                .and_then(|text| std::str::from_utf8(text).ok())
                .and_then(|text| Name::new(text).ok())
                .and_then(|name| function.child(Descriptor::Parameter(name)).ok())
            else {
                continue;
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
                rest: kinds.is_rest(declared.kind()),
                span: Span {
                    first_line: declared.start_position().row.saturating_add(1),
                    last_line: last_row(declared).saturating_add(1),
                    bytes: declared.byte_range(),
                },
                written: parameter::bounded(
                    &written.split_whitespace().collect::<Vec<_>>().join(" "),
                ),
                name: NamePlace::of(name, self.source),
                uses: Vec::new(),
            });
        }
    }

    /// Feeds what `node` says before its body, then a mark that ends it.
    fn feed_signature(&self, hasher: &mut Hasher, node: Node<'_>) {
        let body: Vec<Node<'_>> = node
            .child_by_field_name(self.description.body_field())
            .into_iter()
            .collect();
        feed(hasher, self.grammar, self.source, node, &body);
        hasher.update(&[1]);
    }

    /// A part's name: the text of its name field.
    fn name(&self, node: Node<'_>) -> Option<Name> {
        let name = node.child_by_field_name(self.description.name_field())?;
        let text = std::str::from_utf8(self.source.get(name.byte_range())?).ok()?;
        Name::new(text).ok()
    }
}
