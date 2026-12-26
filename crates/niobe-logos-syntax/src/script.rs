// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! TypeScript and JavaScript files, read with tree-sitter's TypeScript,
//! TSX and JavaScript grammars.
//!
//! A part is named as scip-typescript 0.6.2 names it when handed the folder
//! of every `tsconfig.json` the repository lists as a project of its own:
//! walking up from the file, the package is the one the first `package.json`
//! that names one names, a `package.json` naming none passed over, and none
//! — written `.` — where a folder holding a `tsconfig.json` comes first, or
//! the root does; the module is each folder from there down, the file's own
//! name last with its extension (`` src/`index.ts`/ ``).
//! A class, interface, type alias or enum is a type; a function, a method,
//! an interface's method and a constructor (`` `<constructor>` ``), a getter
//! (`` `<get>size` ``) and a setter a method; a `namespace`, a
//! `declare module` and `declare global` a namespace, `namespace A.B` two.
//! A `const` or a class field whose value is an arrow function or a
//! function expression is a part too, named as the term it is (`handler.`),
//! since that is how most of a module's functions are written today. What
//! is written inside a function — another function, a class — is no part,
//! nor is anything inside a block such as an `if`; scip-typescript names
//! those locally. A method named by a number or a computed key is no part
//! either, and counted. Overload signatures directly above the function or
//! method they declare are read as part of it, as decorators are, so the
//! part spans them all and its signature hash takes them in; signatures of
//! one name with no body after them are one part, the last of them.
//!
//! A part's span runs from the comments directly above it, or its
//! decorators, to its last line. A `;` is left out of every hash — a line
//! break stands for it wherever it may be left out — and where each
//! statement and member starts and ends is hashed instead
//! ([`crate::grammar::SCRIPT`]), so a formatter adding or taking away
//! semicolons changes nothing, nor does a trailing comma before `)`, `]`,
//! `}` or `>`, or how JSX text is spaced.
//!
//! Each parameter of a function that is a part, where it is one name, is a
//! part under it, read whole with the names in the function's body it
//! binds, and each call by a name is kept with its arguments, so a call
//! the compiler resolves passes its values to the parameters they bind.
//! What else a file uses is not read, but for the lines its imports and
//! re-exports are written on, each kept as an import, so a compiler's use
//! found on one is read as the import it is, scip-typescript marking none:
//! the compiler tier answers a TypeScript or JavaScript file's uses,
//! scip-typescript run by `index --precise` over every project the
//! repository lists, deepest first, so a file is compiled under the nearest
//! `tsconfig.json` above it. An import — a static `import`, an `export …
//! from`, an `import()` or a `require()` — names what it writes too: a path
//! from the file's folder (`./`, `../`), or a specifier, which an alias or a
//! workspace package's name may make one of the repository's files; the
//! graph joins either to the file it names wherever no compiler can, as for
//! a Vue, Svelte or Astro component, which scip-typescript does not read.

use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};
use std::ffi::OsString;

use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::symbol::{Descriptor, Name};
use niobe_logos_core::{NodeKind, NonEmpty, RepoPath, Sha256, Symbol};
use tree_sitter::{Node, Parser};

use crate::grammar::{Grammar, SCRIPT};
use crate::language::{Arguments, Directory, Indexer, Invocation, Language, Reading};
use crate::parameter::{self, Argument, Call, NamePlace, Parameter};
use crate::reference::{Candidate, Path, Reference, Root, Rule};
use crate::surroundings::is_field;
use crate::tokens::{feed, last_row};
use crate::{FileItems, Item, LARGEST, Manifest, Place, Span, Surroundings, SyntaxError};
use niobe_logos_core::link::LinkKind;

/// The version of what [`TypeScript`] reads a file into: an index keys
/// every TypeScript store by it, so raising it has every TypeScript file
/// read again.
pub const TYPESCRIPT_PARSER: &str = "typescript/7";

/// The version of what [`JavaScript`] reads a file into.
pub const JAVASCRIPT_PARSER: &str = "javascript/7";

/// The package manager a TypeScript or JavaScript symbol names.
const MANAGER: &str = "npm";

/// The file an npm package is named in.
const PACKAGE_JSON: Manifest = Manifest {
    file: "package.json",
    package: package_name,
};

/// The file a TypeScript project is configured in, whose folder
/// scip-typescript is handed as a project: a file it holds that no
/// `package.json` names a package for on the way up is of none, from there.
const TSCONFIG: Manifest = Manifest {
    file: "tsconfig.json",
    package: no_package,
};

/// The files a TypeScript or JavaScript file is placed by.
pub(crate) const MANIFESTS: &[Manifest] = &[PACKAGE_JSON, TSCONFIG];

/// The package scip-typescript writes where no `package.json` names one:
/// SCIP's spelling of an empty field.
const NO_PACKAGE: &str = ".";

/// scip-typescript, run over every project the repository lists, deepest
/// first: the TypeScript compiler reads each and runs none of the
/// repository's code. A workspace's own listing (`--yarn-workspaces`,
/// `--pnpm-workspaces`) is never asked for, since it runs yarn or pnpm,
/// which load plugins and hooks the repository holds.
const SCIP_TYPESCRIPT: Indexer = Indexer {
    name: Cow::Borrowed("scip-typescript"),
    program: Cow::Borrowed("scip-typescript"),
    directory: Directory::Root,
    arguments: Arguments::Made(scip_typescript_arguments),
    environment: |_| Vec::new(),
    files: |_| Vec::new(),
    before: None,
};

/// TypeScript, `.ts`, `.tsx`, `.mts` and `.cts`, named as scip-typescript
/// names its parts.
#[derive(Debug, Clone, Copy, Default)]
pub struct TypeScript;

/// JavaScript, `.js`, `.jsx`, `.mjs` and `.cjs`, named as scip-typescript
/// names its parts.
#[derive(Debug, Clone, Copy, Default)]
pub struct JavaScript;

impl Language for TypeScript {
    fn name(&self) -> &str {
        "TypeScript"
    }

    fn claims(&self, path: &RepoPath) -> bool {
        Dialect::of(path.as_str()).is_some_and(|dialect| dialect != Dialect::JavaScript)
    }

    fn parser(&self) -> &str {
        TYPESCRIPT_PARSER
    }

    fn manifests(&self) -> &'static [Manifest] {
        MANIFESTS
    }

    fn indexer(&self) -> Option<Indexer> {
        Some(SCIP_TYPESCRIPT)
    }

    fn adds_to_another(&self, symbol: &Symbol) -> bool {
        augments(symbol)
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
        read(source, place, reading)
    }
}

impl Language for JavaScript {
    fn name(&self) -> &str {
        "JavaScript"
    }

    fn claims(&self, path: &RepoPath) -> bool {
        Dialect::of(path.as_str()) == Some(Dialect::JavaScript)
    }

    fn parser(&self) -> &str {
        JAVASCRIPT_PARSER
    }

    fn manifests(&self) -> &'static [Manifest] {
        MANIFESTS
    }

    fn indexer(&self) -> Option<Indexer> {
        Some(SCIP_TYPESCRIPT)
    }

    fn adds_to_another(&self, symbol: &Symbol) -> bool {
        augments(symbol)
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
        read(source, place, reading)
    }
}

/// Which grammar a file is read with, by its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dialect {
    TypeScript,
    Tsx,
    JavaScript,
}

impl Dialect {
    fn of(name: &str) -> Option<Self> {
        let (_, extension) = name.rsplit_once('.')?;
        match extension {
            "ts" | "mts" | "cts" => Some(Self::TypeScript),
            "tsx" => Some(Self::Tsx),
            "js" | "jsx" | "mjs" | "cjs" => Some(Self::JavaScript),
            _ => None,
        }
    }

    fn language(self) -> tree_sitter::Language {
        match self {
            Self::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Self::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
            Self::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
        }
    }
}

/// The package a `package.json` names: its `name`, where that is a string
/// a symbol can hold.
fn package_name(text: &str) -> Option<String> {
    let manifest: serde_json::Value = serde_json::from_str(text).ok()?;
    let name = manifest.get("name")?.as_str()?;
    is_field(name).then(|| name.to_owned())
}

/// A `tsconfig.json` names no package.
fn no_package(_: &str) -> Option<String> {
    None
}

/// Where the file at `path` is read as lying, as scip-typescript finds it
/// from the file's folder up: in the package the first `package.json` that
/// names one names, or in none from the first folder holding a
/// `tsconfig.json`, or the root; as each folder from there down and its own
/// name.
pub(crate) fn place(path: &RepoPath, around: &Surroundings) -> Place {
    let parts: Vec<&str> = path.parts().collect();
    for depth in (0..parts.len()).rev() {
        let folder = parts.get(..depth).unwrap_or_default().join("/");
        let below = parts.get(depth..).unwrap_or_default();
        if let Some(Some(package)) = around.at(&folder, PACKAGE_JSON.file) {
            return Place::new(package, below);
        }
        if around.at(&folder, TSCONFIG.file).is_some() {
            return Place::new(NO_PACKAGE, below);
        }
    }
    Place::new(NO_PACKAGE, &parts)
}

/// scip-typescript's arguments: its index written where `invocation` says,
/// and the folder of every `tsconfig.json` listed, the deepest first, so a
/// file is compiled under the nearest project above it before any project
/// above that takes it in. A project is written from `./`, so a folder whose
/// Whether scip-typescript's `symbol` is declared inside a
/// `declare module "…"` or a `declare global`, which it names as a
/// namespace by the module's quoted name or `global`, and which adds to the
/// module or global scope it names: TypeScript merges the declarations, and
/// scip-typescript names each of them wherever the merged name is written.
fn augments(symbol: &Symbol) -> bool {
    symbol
        .descriptors()
        .iter()
        .any(|descriptor| match descriptor {
            Descriptor::Namespace(name) => {
                let name = name.as_str();
                name == "global" || name.starts_with('"') || name.starts_with('\'')
            }
            Descriptor::Type(_)
            | Descriptor::Term(_)
            | Descriptor::Method { .. }
            | Descriptor::TypeParameter(_)
            | Descriptor::Parameter(_)
            | Descriptor::Meta(_)
            | Descriptor::Macro(_) => false,
        })
}

/// name opens with `-` is never read as an option.
fn scip_typescript_arguments(invocation: &Invocation<'_>) -> Vec<OsString> {
    let mut projects: Vec<&str> = invocation.around.holding(TSCONFIG.file).collect();
    projects.sort_by_key(|folder| {
        Reverse(folder.matches('/').count() + usize::from(!folder.is_empty()))
    });
    let mut arguments = vec![
        OsString::from("index"),
        OsString::from("--output"),
        invocation.written.as_os_str().to_owned(),
        OsString::from("--no-progress-bar"),
    ];
    arguments.extend(projects.into_iter().map(|folder| match folder {
        "" => OsString::from("."),
        folder => OsString::from(format!("./{folder}")),
    }));
    arguments
}

fn read(source: &str, place: &Place, reading: Reading) -> Result<FileItems, SyntaxError> {
    let dialect = place
        .module()
        .last()
        .and_then(|name| Dialect::of(name))
        .unwrap_or(Dialect::TypeScript);
    read_in(source, place, reading, dialect, &[])
}

/// What the script `source` holds, read with `dialect`'s grammar, from the
/// `ranges` of it alone where any are given — a component's script blocks —
/// so every line and byte is still counted from the file's top.
pub(crate) fn read_in(
    source: &str,
    place: &Place,
    reading: Reading,
    dialect: Dialect,
    ranges: &[tree_sitter::Range],
) -> Result<FileItems, SyntaxError> {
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
        .set_language(&dialect.language())
        .map_err(|_| SyntaxError::Parser)?;
    if !ranges.is_empty() {
        parser
            .set_included_ranges(ranges)
            .map_err(|_| SyntaxError::Parser)?;
    }
    let tree = crate::parsing::parsed(&mut parser, source)?;
    let mut reader = Reader {
        grammar: &SCRIPT,
        source: source.as_bytes(),
        package: place.package(),
        items: Vec::new(),
        seen: BTreeSet::new(),
        duplicates: Vec::new(),
        unnamed: 0,
        parameters: Vec::new(),
        whole: reading == Reading::Whole,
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
    items.sort_by_key(|item| item.span().bytes().start);
    parameters.sort_by_key(|parameter| parameter.span.bytes.start);
    let mut file = FileItems::new(place, items, surface)?;
    file.duplicates = duplicates;
    file.unnamed = unnamed;
    file.parameters = Some(parameters);
    if reading == Reading::Whole {
        file.calls = calls(root, source.as_bytes());
        file.references = import_lines(root, source.as_bytes());
        file.references
            .extend(loaded_paths(root, source.as_bytes(), file.items()));
        file.endpoints = crate::routes::script(root, source.as_bytes(), &file);
    }
    Ok(file)
}

/// Each line an `import` or a re-export at the module's top is written on,
/// as an import: what it imports is the compiler's to say, but the first
/// line of one written as a path from the file's folder names that path.
fn import_lines(root: Node<'_>, source: &[u8]) -> Vec<Reference> {
    children(root)
        .into_iter()
        .filter(|node| {
            node.kind() == "import_statement"
                || (node.kind() == "export_statement"
                    && node.child_by_field_name("source").is_some())
        })
        .flat_map(|node| {
            let first = node.start_position().row;
            let path = node
                .child_by_field_name("source")
                .and_then(|written| module_path_of(written, source));
            (first..=last_row(node)).map(move |row| Reference {
                from: None,
                kind: LinkKind::Imports,
                line: row.saturating_add(1),
                candidates: if row == first {
                    path.clone().into_iter().collect()
                } else {
                    Vec::new()
                },
            })
        })
        .collect()
}

/// Each `import("./…")` and `require("./…")` of a path from the file's
/// folder, anywhere in it, as an import from the narrowest of `items`
/// holding it.
fn loaded_paths(root: Node<'_>, source: &[u8], items: &[Item]) -> Vec<Reference> {
    let mut found = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "call_expression"
            && let Some(function) = node.child_by_field_name("function")
            && (function.kind() == "import"
                || (function.kind() == "identifier"
                    && function.utf8_text(source).ok() == Some("require")))
            && let Some(arguments) = node.child_by_field_name("arguments")
            && let Some(first) = arguments.named_child(0)
            && let Some(path) = module_path_of(first, source)
        {
            let at = node.start_byte();
            let from = items
                .iter()
                .filter(|item| item.span().bytes().contains(&at))
                .min_by_key(|item| item.span().bytes().len())
                .map(|item| item.symbol().clone());
            found.push(Reference {
                from,
                kind: LinkKind::Imports,
                line: node.start_position().row.saturating_add(1),
                candidates: vec![path],
            });
        }
        stack.extend(children(node).into_iter().rev());
    }
    found
}

/// What a string literal names as a module, as [`module_path`] reads it.
fn module_path_of(written: Node<'_>, source: &[u8]) -> Option<Candidate> {
    if written.kind() != "string" {
        return None;
    }
    let text = written.utf8_text(source).ok()?;
    module_path(text.get(1..text.len().checked_sub(1)?)?)
}

/// What `inner`, a module specifier as written between its quotes, names,
/// as a candidate the graph joins to the file it names: a path from the
/// file's folder where it opens `./` or `../`, and otherwise the specifier,
/// split at its `/`. Nothing for an address with a scheme (`node:fs`,
/// `https://…`), a path from the filesystem's root, or no name at all, none
/// of which an alias or a package of the repository's names.
pub(crate) fn module_path(inner: &str) -> Option<Candidate> {
    let path = inner.split(['?', '#']).next().unwrap_or_default();
    let (root, rule, rest) = if inner.starts_with("./") || inner.starts_with("../") {
        (Root::Folder, Rule::ImportPath, path)
    } else if path.starts_with('/') || has_scheme(path) {
        return None;
    } else {
        (Root::Specifier, Rule::ImportAlias, path)
    };
    let segments: Vec<String> = rest
        .split('/')
        .filter(|segment| !segment.is_empty() && *segment != ".")
        .map(str::to_owned)
        .collect();
    (!segments.is_empty()).then_some(Candidate {
        path: Path { root, segments },
        rule,
    })
}

/// Whether `specifier` opens with a URL's scheme, `node:` or `https:`,
/// which no alias names: letters, then a colon before any `/`.
fn has_scheme(specifier: &str) -> bool {
    specifier.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'))
    })
}

/// What a declaration is to the reader.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// A class or an interface, whose members are read.
    Class,
    /// A type alias or an enum, whose body holds no part.
    Type,
    /// A function or a method with a body.
    Function,
    /// A function, a method or an overload declared with no body.
    Signature,
    /// A `const` or a class field holding a function.
    Term,
    /// A namespace, whose statements are read as a module's are.
    Namespace,
}

/// A declaration the reader makes a part of: the node it is, the node
/// standing for it in its container — an `export`, a `declare`, or the
/// statement a `const` is — and its shape.
#[derive(Clone, Copy)]
struct Definition<'t> {
    node: Node<'t>,
    outer: Node<'t>,
    shape: Shape,
}

/// A declaration, the decorators written before it as its siblings — as a
/// TypeScript class member's are — and the overload signatures above it
/// that declare it, each after its own such decorators.
struct Declared<'t> {
    definition: Definition<'t>,
    decorators: Vec<Node<'t>>,
    overloads: Vec<Node<'t>>,
    /// Where among its container's nodes the first of these is, so the
    /// comments above it are found without a search.
    at: usize,
}

/// An overload signature waiting for the declaration it declares: the
/// signature, its decorators, and where among the container's nodes the
/// first of them is.
type Pending<'t> = (Definition<'t>, Vec<Node<'t>>, usize);

/// Where the declarations of one container are named, and what holds them.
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
    /// Whether the uses of each parameter in its function are read.
    whole: bool,
}

/// The children of `node`, in order.
fn children(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

/// Overload signatures, each after its decorators, as the nodes a
/// declaration's signature hash and span take in.
fn overloads<'t>(signatures: impl Iterator<Item = Pending<'t>>) -> Vec<Node<'t>> {
    signatures
        .flat_map(|(signature, decorators, _)| decorators.into_iter().chain([signature.outer]))
        .collect()
}

/// Signatures of one name that no declaration with a body follows, as one
/// declaration: the last of them, the others its overloads.
fn folded<'t>(pending: &mut Vec<Pending<'t>>) -> Option<Declared<'t>> {
    let (definition, decorators, at) = pending.pop()?;
    Some(Declared {
        definition,
        decorators,
        at: pending.first().map_or(at, |(_, _, first)| *first),
        overloads: overloads(pending.drain(..)),
    })
}

impl<'s> Reader<'s> {
    /// Reads every container under `root` — the module, each namespace and
    /// each class or interface — with a stack of its own, so a file of
    /// deeply nested namespaces is read rather than recursed into.
    fn walk(&mut self, root: Node<'_>, prefix: Vec<Descriptor>) {
        let mut stack = vec![(
            root,
            Scope {
                prefix,
                parent: None,
            },
        )];
        while let Some((container, scope)) = stack.pop() {
            let nodes = children(container);
            let declared = self.declarations(&nodes);
            let mut inner = Vec::new();
            for declared in declared {
                if let Some(found) = self.declare(&declared, &nodes, &scope) {
                    inner.push(found);
                }
            }
            stack.extend(inner.into_iter().rev());
        }
    }

    /// The declarations among a container's `nodes`, in written order, each
    /// with the decorators directly before it, and the overload signatures
    /// of one name folded into the declaration directly after them that has
    /// that name — the last of them where none with a body follows.
    fn declarations<'t>(&self, nodes: &[Node<'t>]) -> Vec<Declared<'t>> {
        let mut found: Vec<Declared<'t>> = Vec::new();
        let mut pending: Vec<Pending<'t>> = Vec::new();
        let mut decorated: Vec<Node<'t>> = Vec::new();
        let mut decorated_at = 0;
        for (index, &node) in nodes.iter().enumerate() {
            if self.grammar.is_comment(node.kind()) {
                continue;
            }
            if node.kind() == "decorator" {
                if decorated.is_empty() {
                    decorated_at = index;
                }
                decorated.push(node);
                continue;
            }
            let definitions = self.definitions(node);
            let at = if decorated.is_empty() {
                index
            } else {
                decorated_at
            };
            let decorators = std::mem::take(&mut decorated);
            for definition in definitions {
                let same = pending.last().is_some_and(|(last, _, _)| {
                    self.name_text(last.node) == self.name_text(definition.node)
                });
                if !same {
                    found.extend(folded(&mut pending));
                }
                if definition.shape == Shape::Signature {
                    pending.push((definition, decorators.clone(), at));
                } else {
                    found.push(Declared {
                        definition,
                        decorators: decorators.clone(),
                        at: pending.first().map_or(at, |(_, _, first)| *first),
                        overloads: overloads(pending.drain(..)),
                    });
                }
            }
        }
        found.extend(folded(&mut pending));
        found
    }

    /// The declarations `node`, a statement or member of a container, makes
    /// parts of: none, one, or one for each function a `const` with several
    /// names holds.
    fn definitions<'t>(&self, node: Node<'t>) -> Vec<Definition<'t>> {
        let Some(inner) = declared_in(node) else {
            return Vec::new();
        };
        let one = |shape| {
            vec![Definition {
                node: inner,
                outer: node,
                shape,
            }]
        };
        match inner.kind() {
            "class_declaration" | "abstract_class_declaration" | "interface_declaration" => {
                one(Shape::Class)
            }
            "type_alias_declaration" | "enum_declaration" => one(Shape::Type),
            "function_declaration" | "generator_function_declaration" => one(Shape::Function),
            "method_definition" => match inner.child_by_field_name("body") {
                Some(_) => one(Shape::Function),
                None => one(Shape::Signature),
            },
            "function_signature" | "method_signature" | "abstract_method_signature" => {
                one(Shape::Signature)
            }
            "internal_module" | "module" | "ambient_declaration" => one(Shape::Namespace),
            "lexical_declaration" | "variable_declaration" => self.terms(inner, node),
            "public_field_definition" | "field_definition" => match holds_function(inner) {
                true => one(Shape::Term),
                false => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    /// The names a `const`, `let` or `var` binds to a function, each a
    /// part standing for the whole statement where it binds that one name
    /// alone.
    fn terms<'t>(&self, declaration: Node<'t>, outer: Node<'t>) -> Vec<Definition<'t>> {
        let declarators: Vec<Node<'t>> = children(declaration)
            .into_iter()
            .filter(|child| child.kind() == "variable_declarator")
            .collect();
        let alone = declarators.len() == 1;
        declarators
            .into_iter()
            .filter(|declarator| holds_function(*declarator))
            .filter(|declarator| {
                declarator
                    .child_by_field_name("name")
                    .is_some_and(|name| name.kind() == "identifier")
            })
            .map(|declarator| Definition {
                node: declarator,
                outer: if alone { outer } else { declarator },
                shape: Shape::Term,
            })
            .collect()
    }

    /// Makes the parts of `declared` and hands back the container to read
    /// inside it, where it has one.
    fn declare<'t>(
        &mut self,
        declared: &Declared<'t>,
        nodes: &[Node<'t>],
        scope: &Scope,
    ) -> Option<(Node<'t>, Scope)> {
        let definition = declared.definition;
        let Some(names) = self.names(definition) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return None;
        };
        let mut descriptors = scope.prefix.clone();
        let mut parent = scope.parent.clone();
        let kind = match definition.shape {
            Shape::Class | Shape::Type => NodeKind::Type,
            Shape::Function | Shape::Signature | Shape::Term => NodeKind::Function,
            Shape::Namespace => NodeKind::Namespace,
        };
        let first = self.first_line_node(declared, nodes);
        for name in names {
            descriptors.push(descriptor(definition.shape, name));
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
            let item = self.part(declared, first, symbol.clone(), kind, parent.clone());
            self.items.push(item);
            parent = Some(symbol);
        }
        if kind == NodeKind::Function
            && let Some(function) = &parent
        {
            self.read_parameters(definition, function);
        }
        let inner = Scope {
            prefix: descriptors,
            parent,
        };
        match definition.shape {
            Shape::Class | Shape::Namespace => body(definition).map(|body| (body, inner)),
            Shape::Type | Shape::Function | Shape::Signature | Shape::Term => None,
        }
    }

    /// The names a declaration's symbol ends in: one, or a namespace's
    /// each, `A.B` being two; `None` where it has none a symbol can hold.
    fn names(&self, definition: Definition<'_>) -> Option<Vec<Name>> {
        let node = definition.node;
        if definition.shape == Shape::Namespace {
            if node.kind() == "ambient_declaration" {
                return Some(vec![Name::new("global").ok()?]);
            }
            let name = node.child_by_field_name("name")?;
            return self
                .identifiers(name)
                .into_iter()
                .map(|word| Name::new(word).ok())
                .collect::<Option<Vec<_>>>()
                .filter(|names| !names.is_empty());
        }
        let name = self.member_name(node)?;
        Some(vec![Name::new(&name).ok()?])
    }

    /// A namespace's name split at its dots, or a module's string as
    /// written, quotes and all.
    fn identifiers(&self, name: Node<'_>) -> Vec<&'s str> {
        if name.kind() == "string" {
            return self.text(name).into_iter().collect();
        }
        let mut words = Vec::new();
        let mut stack = vec![name];
        while let Some(node) = stack.pop() {
            if node.child_count() == 0 {
                if node.kind() != "." {
                    words.extend(self.text(node));
                }
                continue;
            }
            stack.extend(children(node).into_iter().rev());
        }
        words
    }

    /// A declaration's own name as scip-typescript writes it: a
    /// constructor `<constructor>`, an accessor `<get>` or `<set>` before
    /// its name, a string key as written, quotes and all; `None` for a
    /// number or a computed key, which it does not name.
    fn member_name(&self, node: Node<'_>) -> Option<String> {
        let name = node
            .child_by_field_name("name")
            .or_else(|| node.child_by_field_name("property"))?;
        let text = match name.kind() {
            "identifier"
            | "type_identifier"
            | "property_identifier"
            | "private_property_identifier"
            | "string" => self.text(name)?,
            _ => return None,
        };
        let is_method = matches!(
            node.kind(),
            "method_definition" | "method_signature" | "abstract_method_signature"
        );
        if is_method && text == "constructor" && name.kind() == "property_identifier" {
            return Some("<constructor>".to_owned());
        }
        let accessor = children(node)
            .into_iter()
            .take_while(|child| *child != name)
            .find_map(|child| match child.kind() {
                "get" => Some("<get>"),
                "set" => Some("<set>"),
                _ => None,
            });
        Some(match (is_method, accessor) {
            (true, Some(accessor)) => format!("{accessor}{text}"),
            _ => text.to_owned(),
        })
    }

    /// Each parameter of the function `definition` is that is one name, its
    /// type, modifiers and default as written: a rest parameter takes every
    /// argument from its place on, a pattern naming several values keeps
    /// its place and is no part, and TypeScript's `this` parameter, which
    /// no argument binds, takes no place. Where the file is read whole, each
    /// name in the function's body that one of them binds is a use of it.
    fn read_parameters(&mut self, definition: Definition<'_>, function: &Symbol) {
        let node = match definition.shape {
            Shape::Term => match definition.node.child_by_field_name("value") {
                Some(value) => value,
                None => return,
            },
            Shape::Class | Shape::Type | Shape::Function | Shape::Signature | Shape::Namespace => {
                definition.node
            }
        };
        let declared: Vec<Node<'_>> = match node.child_by_field_name("parameters") {
            Some(list) => {
                let mut cursor = list.walk();
                list.named_children(&mut cursor)
                    .filter(|child| !self.grammar.is_comment(child.kind()))
                    .collect()
            }
            None => node.child_by_field_name("parameter").into_iter().collect(),
        };
        let first = self.parameters.len();
        let mut position = 0;
        for declared in declared {
            let Some(name) = parameter_name(declared) else {
                position += 1;
                continue;
            };
            if name.kind() == "this" {
                continue;
            }
            let here = position;
            position += 1;
            if name.kind() != "identifier" {
                continue;
            }
            let Some(symbol) = self
                .text(name)
                .and_then(|text| Name::new(text).ok())
                .and_then(|name| function.child(Descriptor::Parameter(name)).ok())
            else {
                continue;
            };
            let written = self.text(declared).unwrap_or_default();
            self.parameters.push(Parameter {
                symbol,
                function: function.clone(),
                position: here,
                receiver: false,
                rest: is_rest(declared),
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
        if self.whole
            && let Some(body) = node.child_by_field_name("body")
        {
            self.parameter_uses(body, first);
        }
    }

    /// Records, for the parameters from `first` on, each name in `body` that
    /// is one of theirs and binds nothing itself: the syntax keeps no scope,
    /// so a name an inner function or block binds again is still read as
    /// the parameter's.
    fn parameter_uses(&mut self, body: Node<'_>, first: usize) {
        let mut named: HashMap<&str, usize> = HashMap::new();
        for (at, one) in self.parameters.iter().enumerate().skip(first) {
            named.insert(one.symbol.name().as_str(), at);
        }
        if named.is_empty() {
            return;
        }
        let mut found: Vec<(usize, usize)> = Vec::new();
        let mut stack = vec![(body, None)];
        while let Some((node, parent)) = stack.pop() {
            let kind = node.kind();
            if matches!(kind, "identifier" | "shorthand_property_identifier")
                && !binds(node, parent)
                && let Some(at) = self.text(node).and_then(|text| named.get(text))
            {
                found.push((*at, node.start_position().row.saturating_add(1)));
            }
            let mut cursor = node.walk();
            let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
            stack.extend(children.into_iter().rev().map(|child| (child, Some(node))));
        }
        for (at, line) in found {
            if let Some(one) = self.parameters.get_mut(at) {
                one.uses.push(line);
            }
        }
    }

    fn name_text(&self, node: Node<'_>) -> Option<String> {
        self.member_name(node)
    }

    fn text(&self, node: Node<'_>) -> Option<&'s str> {
        std::str::from_utf8(self.source.get(node.byte_range())?).ok()
    }

    /// The node a part's span starts at: the first of the comments
    /// directly above its first overload or itself, no blank line between.
    fn first_line_node<'t>(&self, declared: &Declared<'t>, nodes: &[Node<'t>]) -> Node<'t> {
        let top = declared
            .overloads
            .first()
            .or(declared.decorators.first())
            .copied()
            .unwrap_or(declared.definition.outer);
        let mut at = declared.at;
        if nodes.get(at) != Some(&top) {
            return top;
        }
        let mut first = top;
        while let Some(above) = at.checked_sub(1).and_then(|before| nodes.get(before)) {
            if !self.grammar.is_comment(above.kind())
                || last_row(*above).saturating_add(1) < first.start_position().row
            {
                break;
            }
            first = *above;
            at -= 1;
        }
        first
    }

    /// A declaration's part: its span, its signature as written, and its
    /// hashes — the signature's taking in its decorators and overloads, and
    /// leaving out its name and its body.
    fn part(
        &self,
        declared: &Declared<'_>,
        first: Node<'_>,
        symbol: Symbol,
        kind: NodeKind,
        parent: Option<Symbol>,
    ) -> Item {
        let definition = declared.definition;
        let node = definition.node;
        let body = body(definition);
        let signature_end = body.map_or(node.end_byte(), |body| body.start_byte());
        let signature = self
            .source
            .get(node.start_byte()..signature_end)
            .map(|text| String::from_utf8_lossy(text).trim().to_owned())
            .unwrap_or_default();
        let mut hasher = Hasher::new();
        for decorator in declared
            .decorators
            .iter()
            .copied()
            .chain(decorators(definition))
        {
            feed(&mut hasher, self.grammar, self.source, decorator, &[]);
        }
        for overload in &declared.overloads {
            feed(&mut hasher, self.grammar, self.source, *overload, &[]);
        }
        let mut skipped: Vec<Node<'_>> = children(node)
            .into_iter()
            .filter(|child| child.kind() == "decorator")
            .chain(name_node(node))
            .chain(body)
            .collect();
        skipped.sort_by_key(Node::start_byte);
        feed(&mut hasher, self.grammar, self.source, node, &skipped);
        let body_hash = body.map(|body| {
            let mut hasher = Hasher::new();
            feed(&mut hasher, self.grammar, self.source, body, &[]);
            hasher.finish()
        });
        let end = definition.outer;
        Item {
            symbol,
            kind,
            parent,
            span: Span {
                first_line: first.start_position().row.saturating_add(1),
                last_line: last_row(end).saturating_add(1),
                bytes: first.start_byte()..end.end_byte(),
            },
            signature,
            signature_hash: hasher.finish(),
            body_hash,
            surface_hash: None,
        }
    }

    /// The hash of what the module offers: each `export` at its top, a
    /// declaration's signature without its body — a class's with its
    /// public members' signatures, a namespace's with its own exports — and
    /// anything else exported, a re-export or a default value, as written.
    /// What CommonJS's `module.exports` offers is not read.
    fn surface(&self, root: Node<'_>) -> Sha256 {
        let mut hasher = Hasher::new();
        let mut stack: Vec<Node<'_>> = children(root).into_iter().rev().collect();
        while let Some(node) = stack.pop() {
            if node.kind() != "export_statement" {
                continue;
            }
            let Some(declaration) = node.child_by_field_name("declaration") else {
                let skip: Vec<Node<'_>> = node
                    .child_by_field_name("value")
                    .and_then(function_body)
                    .into_iter()
                    .collect();
                feed(&mut hasher, self.grammar, self.source, node, &skip);
                hasher.update(&[1]);
                continue;
            };
            let definition = self.definitions(node);
            match definition.first().map(|definition| definition.shape) {
                Some(Shape::Namespace) => {
                    if let Some(name) = declaration.child_by_field_name("name") {
                        feed(&mut hasher, self.grammar, self.source, name, &[]);
                    }
                    hasher.update(&[1]);
                    if let Some(body) = declaration.child_by_field_name("body") {
                        stack.extend(children(body).into_iter().rev());
                    }
                    continue;
                }
                Some(Shape::Class) if declaration.kind() != "interface_declaration" => {
                    self.feed_class(&mut hasher, declaration);
                }
                Some(Shape::Term) | None if is_declaration(declaration) => {
                    self.feed_bindings(&mut hasher, declaration);
                }
                Some(_) | None => {
                    let skip: Vec<Node<'_>> = function_body(declaration).into_iter().collect();
                    feed(&mut hasher, self.grammar, self.source, declaration, &skip);
                }
            }
            hasher.update(&[1]);
        }
        hasher.finish()
    }

    /// Feeds a class's heading and its public members' signatures.
    fn feed_class(&self, hasher: &mut Hasher, class: Node<'_>) {
        let body = class.child_by_field_name("body");
        feed(hasher, self.grammar, self.source, class, body.as_slice());
        let Some(body) = body else {
            return;
        };
        for member in children(body) {
            if !self.is_public(member) {
                continue;
            }
            let skip: Vec<Node<'_>> = function_body(member)
                .into_iter()
                .chain(member.child_by_field_name("value"))
                .collect();
            feed(hasher, self.grammar, self.source, member, &skip);
        }
    }

    /// Feeds the names a `const`, `let` or `var` binds and their types,
    /// without the values — but a function's parameters and return type,
    /// which are what it offers.
    fn feed_bindings(&self, hasher: &mut Hasher, declaration: Node<'_>) {
        for declarator in children(declaration) {
            if declarator.kind() != "variable_declarator" {
                continue;
            }
            let value = declarator.child_by_field_name("value");
            let skip: Vec<Node<'_>> = value.into_iter().collect();
            feed(hasher, self.grammar, self.source, declarator, &skip);
            if let Some(value) = value.filter(|value| is_function(value.kind())) {
                let skip: Vec<Node<'_>> = function_body(value).into_iter().collect();
                feed(hasher, self.grammar, self.source, value, &skip);
            }
        }
    }

    /// Whether a class member is offered outside the class: a method, an
    /// accessor or a field, neither `#private` nor marked `private` or
    /// `protected`.
    fn is_public(&self, member: Node<'_>) -> bool {
        if !matches!(
            member.kind(),
            "method_definition"
                | "method_signature"
                | "abstract_method_signature"
                | "public_field_definition"
                | "field_definition"
                | "index_signature"
        ) {
            return false;
        }
        let private_name = member
            .child_by_field_name("name")
            .or_else(|| member.child_by_field_name("property"))
            .is_some_and(|name| name.kind() == "private_property_identifier");
        let hidden = children(member).into_iter().any(|child| {
            child.kind() == "accessibility_modifier"
                && self
                    .text(child)
                    .is_some_and(|text| text == "private" || text == "protected")
        });
        !private_name && !hidden
    }
}

/// The declaration a statement or member is: what an `export` or a
/// `declare` declares, a `namespace` written as a statement, or itself; a
/// `declare global` is itself, the namespace it opens having no node of its
/// own.
fn declared_in(node: Node<'_>) -> Option<Node<'_>> {
    let mut at = node;
    for _ in 0..3 {
        at = match at.kind() {
            "export_statement" => at.child_by_field_name("declaration")?,
            "ambient_declaration" => match children(at)
                .into_iter()
                .find(|child| child.is_named() && !is_comment_kind(child.kind()))
            {
                Some(inner) if inner.kind() != "statement_block" => inner,
                Some(_) | None => return Some(at),
            },
            "expression_statement" => at
                .named_child(0)
                .filter(|child| child.kind() == "internal_module")?,
            _ => return Some(at),
        };
    }
    Some(at)
}

fn is_comment_kind(kind: &str) -> bool {
    SCRIPT.comments.contains(&kind)
}

/// The descriptor a part of `shape` named `name` ends in; a method's has no
/// disambiguator, scip-typescript naming overloads alike.
fn descriptor(shape: Shape, name: Name) -> Descriptor {
    match shape {
        Shape::Class | Shape::Type => Descriptor::Type(name),
        Shape::Function | Shape::Signature => Descriptor::Method {
            name,
            disambiguator: None,
        },
        Shape::Term => Descriptor::Term(name),
        Shape::Namespace => Descriptor::Namespace(name),
    }
}

/// The node a parameter's name is written in: an identifier, `this`, or a
/// pattern naming several values; `None` for what is no parameter.
fn parameter_name(declared: Node<'_>) -> Option<Node<'_>> {
    let pattern = match declared.kind() {
        "required_parameter" | "optional_parameter" => declared.child_by_field_name("pattern")?,
        "assignment_pattern" => declared.child_by_field_name("left")?,
        "identifier" | "rest_pattern" | "object_pattern" | "array_pattern" => declared,
        _ => return None,
    };
    if pattern.kind() == "rest_pattern" {
        return pattern.named_child(0).or(Some(pattern));
    }
    Some(pattern)
}

/// Whether a parameter takes every argument from its place on.
fn is_rest(declared: Node<'_>) -> bool {
    declared.kind() == "rest_pattern"
        || declared
            .child_by_field_name("pattern")
            .is_some_and(|pattern| pattern.kind() == "rest_pattern")
}

/// Whether the name `node`, under `parent`, binds a value rather than uses
/// one: a declarator's name, or a parameter of an inner function.
fn binds(node: Node<'_>, parent: Option<Node<'_>>) -> bool {
    let Some(parent) = parent else {
        return false;
    };
    match parent.kind() {
        "variable_declarator" => parent.child_by_field_name("name") == Some(node),
        "required_parameter" | "optional_parameter" => {
            parent.child_by_field_name("pattern") == Some(node)
        }
        "assignment_pattern" => parent.child_by_field_name("left") == Some(node),
        "formal_parameters" | "rest_pattern" => true,
        "arrow_function" => parent.child_by_field_name("parameter") == Some(node),
        _ => false,
    }
}

/// Each call `root` makes by a name, in the order the names are written: a
/// function by its own name, a method on a value, and a class's
/// constructor by `new`, named `<constructor>` as scip-typescript names it.
fn calls(root: Node<'_>, source: &[u8]) -> Vec<Call> {
    let mut found: Vec<(usize, Call)> = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if let Some(call) = call(node, source) {
            found.push(call);
        }
        let mut cursor = node.walk();
        stack.extend(node.children(&mut cursor));
    }
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, call)| call).collect()
}

/// The call `node` is, beside where the name it calls starts.
fn call(node: Node<'_>, source: &[u8]) -> Option<(usize, Call)> {
    let (name, written, receiver) = match node.kind() {
        "call_expression" => {
            let function = node.child_by_field_name("function")?;
            match function.kind() {
                "identifier" => (function, None, false),
                "member_expression" => (function.child_by_field_name("property")?, None, true),
                _ => return None,
            }
        }
        "new_expression" => {
            let constructor = node.child_by_field_name("constructor")?;
            let name = match constructor.kind() {
                "identifier" => constructor,
                "member_expression" => constructor.child_by_field_name("property")?,
                _ => return None,
            };
            (name, Some("<constructor>"), false)
        }
        _ => return None,
    };
    let arguments = node
        .child_by_field_name("arguments")
        .filter(|list| list.kind() == "arguments")
        .map_or_else(Vec::new, |list| {
            let mut cursor = list.walk();
            list.named_children(&mut cursor)
                .filter(|argument| argument.kind() != "comment")
                .map(|argument| match argument.kind() {
                    "spread_element" => Argument::Spread,
                    _ => Argument::Positional,
                })
                .collect()
        });
    let text = match written {
        Some(written) => written.to_owned(),
        None => String::from_utf8_lossy(source.get(name.byte_range())?).into_owned(),
    };
    Some((
        name.start_byte(),
        Call {
            line: name.start_position().row.saturating_add(1),
            name: text,
            receiver,
            arguments,
        },
    ))
}

/// Whether a declarator or a field holds a function as its value.
fn holds_function(node: Node<'_>) -> bool {
    node.child_by_field_name("value")
        .is_some_and(|value| is_function(value.kind()))
}

fn is_function(kind: &str) -> bool {
    matches!(
        kind,
        "arrow_function" | "function_expression" | "function" | "generator_function"
    )
}

fn is_declaration(node: Node<'_>) -> bool {
    matches!(node.kind(), "lexical_declaration" | "variable_declaration")
}

/// The node a declaration's name is written in, left out of its signature
/// hash so a part renamed is found again.
fn name_node(node: Node<'_>) -> Option<Node<'_>> {
    node.child_by_field_name("name")
        .or_else(|| node.child_by_field_name("property"))
}

/// A definition's body: a class's or an interface's members, a namespace's
/// statements, a function's block, or the block or expression of the
/// function a term holds, whose parameters are its signature.
fn body(definition: Definition<'_>) -> Option<Node<'_>> {
    let node = definition.node;
    match definition.shape {
        Shape::Term => node
            .child_by_field_name("value")
            .and_then(|value| value.child_by_field_name("body")),
        Shape::Namespace if node.kind() == "ambient_declaration" => children(node)
            .into_iter()
            .find(|child| child.kind() == "statement_block"),
        Shape::Class | Shape::Type | Shape::Function | Shape::Namespace => {
            node.child_by_field_name("body")
        }
        Shape::Signature => None,
    }
}

/// The block of a function, method or function value, left out of what
/// the module offers.
fn function_body(node: Node<'_>) -> Option<Node<'_>> {
    match node.kind() {
        "function_declaration"
        | "generator_function_declaration"
        | "method_definition"
        | "arrow_function"
        | "function_expression"
        | "function"
        | "generator_function" => node.child_by_field_name("body"),
        _ => None,
    }
}

/// A definition's decorators, first first: those written in its `export`
/// and those written in it.
fn decorators(definition: Definition<'_>) -> Vec<Node<'_>> {
    let mut found: Vec<Node<'_>> = Vec::new();
    if definition.outer != definition.node {
        found.extend(
            children(definition.outer)
                .into_iter()
                .filter(|child| child.kind() == "decorator"),
        );
    }
    found.extend(
        children(definition.node)
            .into_iter()
            .filter(|child| child.kind() == "decorator"),
    );
    found
}

#[cfg(test)]
mod tests {
    use niobe_logos_core::RepoPath;

    use super::{module_path, package_name, place, scip_typescript_arguments};
    use crate::Surroundings;
    use crate::language::Invocation;
    use crate::reference::{Root, Rule};

    fn path(text: &str) -> RepoPath {
        RepoPath::new(text).expect("a test path")
    }

    #[test]
    fn a_package_json_names_its_package_where_the_name_can_be_a_symbols() {
        assert_eq!(
            package_name(r#"{"name": "@scope/a", "version": "1"}"#),
            Some("@scope/a".to_owned())
        );
        assert_eq!(package_name(r#"{"version": "1"}"#), None);
        assert_eq!(package_name(r#"{"name": "a b"}"#), None);
        assert_eq!(package_name(r#"{"name": 3}"#), None);
        assert_eq!(package_name("not json"), None);
    }

    #[test]
    fn a_file_is_placed_as_scip_typescript_places_it_from_its_folder_up() {
        let mut around = Surroundings::new("repo");
        around.add(&path("package.json"), None);
        around.add(&path("tsconfig.json"), None);
        around.add(
            &path("packages/a/package.json"),
            Some("@scope/a".to_owned()),
        );
        around.add(&path("packages/a/tsconfig.json"), None);
        around.add(&path("packages/b/package.json"), None);
        around.add(&path("packages/b/esm/package.json"), None);
        around.add(&path("packages/c/package.json"), None);
        around.add(&path("packages/c/tsconfig.json"), None);
        let at = |text: &str| {
            let place = place(&path(text), &around);
            (place.package().to_owned(), place.module().join("/"))
        };
        let pair = |package: &str, module: &str| (package.to_owned(), module.to_owned());
        assert_eq!(at("packages/a/src/x.ts"), pair("@scope/a", "src/x.ts"));
        assert_eq!(
            at("packages/b/esm/y.js"),
            pair(".", "packages/b/esm/y.js"),
            "a package.json naming nothing is passed over, up to the root's project"
        );
        assert_eq!(
            at("packages/c/lib/z.ts"),
            pair(".", "lib/z.ts"),
            "a project naming no package is of none, from its own folder"
        );
        assert_eq!(at("tools/w.mjs"), pair(".", "tools/w.mjs"));
        let bare = Surroundings::new("repo");
        let place = place(&path("src/v.ts"), &bare);
        assert_eq!(
            (place.package(), place.module().join("/")),
            (".", "src/v.ts".to_owned())
        );
    }

    #[test]
    fn scip_typescript_is_handed_every_project_the_deepest_first() {
        let mut around = Surroundings::new("repo");
        for file in [
            "tsconfig.json",
            "packages/a/tsconfig.json",
            "packages/a/package.json",
            "-odd/tsconfig.json",
            "packages/a/test/tsconfig.json",
        ] {
            around.add(&path(file), None);
        }
        let invocation = Invocation {
            root: std::path::Path::new("/repo"),
            written: std::path::Path::new("/work/index.scip"),
            work: std::path::Path::new("/work"),
            around: &around,
            sources: &[],
        };
        let arguments: Vec<String> = scip_typescript_arguments(&invocation)
            .into_iter()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            arguments,
            [
                "index",
                "--output",
                "/work/index.scip",
                "--no-progress-bar",
                "./packages/a/test",
                "./packages/a",
                "./-odd",
                "."
            ]
        );
    }

    fn named(inner: &str) -> Option<(Root, Rule, String)> {
        module_path(inner).map(|candidate| {
            (
                candidate.path().root().clone(),
                candidate.rule(),
                candidate.path().segments().join(" "),
            )
        })
    }

    #[test]
    fn a_relative_import_is_a_path_from_the_folder_and_any_other_a_specifier() {
        let folder = |segments: &str| Some((Root::Folder, Rule::ImportPath, segments.to_owned()));
        let specifier =
            |segments: &str| Some((Root::Specifier, Rule::ImportAlias, segments.to_owned()));
        assert_eq!(named("./a/b.svelte"), folder("a b.svelte"));
        assert_eq!(named("../x?raw"), folder(".. x"));
        assert_eq!(named("$lib/ui/button"), specifier("$lib ui button"));
        assert_eq!(named("@scope/pkg/sub"), specifier("@scope pkg sub"));
        assert_eq!(named("~/utils#frag"), specifier("~ utils"));
        assert_eq!(named("@/components/x.vue"), specifier("@ components x.vue"));
        assert_eq!(named("vue"), specifier("vue"));
        assert_eq!(named("c:/x"), specifier("c: x"), "one letter is no scheme");
        for nothing in [
            "node:fs",
            "https://esm.sh/x",
            "virtual:icons",
            "/abs/x",
            "",
            "./",
            "?x",
        ] {
            assert_eq!(named(nothing), None, "{nothing}");
        }
    }
}
