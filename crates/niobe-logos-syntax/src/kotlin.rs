// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Kotlin files, read with tree-sitter-kotlin-sg's grammar.
//!
//! A part is named as scip-java 0.14.2's Kotlin analysis names it. Every
//! file is in the one package `.`, and its namespaces are those its
//! `package` header names, none for a file of the root package; a
//! `@file:JvmName` changes none of it. A class, an interface, an enum, an
//! annotation class, an object and a type alias are each a type, under the
//! type it is written in; a companion object is a type named `Companion`
//! where it is given no name. A function and a secondary constructor
//! (`<init>`) are each a method under its type, or under the file's
//! namespaces at the top. Functions of one name in one type or one file are
//! numbered in the order written, the second `(+1)`, an extension among
//! them; a member extension is named as a member, its receiver left out,
//! and an extension at the top of the file is named under its receiver's
//! type, by that type's last simple name and with no number, as
//! `a/b/String#shout().`. A class's primary constructor, written or not, is
//! `<init>()` and no part, so its secondary constructors are numbered from
//! `(+1)`; with none, they are numbered from `<init>()`. A property, an
//! enum entry, an `init` block and every declaration in a function's body,
//! a lambda's, an object expression's or an enum entry's body are no parts,
//! scip-java naming them as local or by a name Logos does not read, so a
//! use of one joins to what holds it. Two parts of one name in one file are
//! one part and a duplicate; two files of one package may each define one
//! name at the top, which scip-java names alike.
//!
//! A part's span runs from the comments directly above it to its last line;
//! its annotations are written in it. Kotlin declares everything public
//! unless it says otherwise, so a file's surface is each declaration at its
//! top that is not private and, in each type of it seen, each member that
//! is not private — functions and constructors by their signatures,
//! properties by their names and types and not their values or accessors,
//! enum entries by their names.
//!
//! Each parameter of a function or secondary constructor is a part under
//! it, the primary constructor's none, since it is no part; read whole, the
//! names in its body it binds are its uses, and each call by a name is kept
//! with its arguments, so a call the compiler resolves passes its values to
//! the parameters they bind. Its other uses are not read from the text, so
//! its links come from the compiler tier alone: scip-java, run as
//! [`crate::Java`] runs it but in a run of its own, its configuration naming the Kotlin files indexed and, as the
//! classpath, the classes `javac` built first of the Java files indexed
//! ([`Before`]), so a Kotlin use of the repository's Java joins. `javac`
//! runs with no annotation processor, no implicit compilation and nothing
//! else on its classpath or source path, again without each file a round
//! refused, four rounds at most; what it cannot build, and every name the
//! Kotlin analysis cannot resolve without the project's dependencies, joins
//! nothing. A `.kts` script is not read.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::OsString;

use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::symbol::{DEEPEST, Descriptor, Name};
use niobe_logos_core::{NodeKind, NonEmpty, RepoPath, Sha256, Symbol};
use tree_sitter::{Node, Parser};

use crate::grammar::{Grammar, KOTLIN};
use crate::java::scip_java_arguments_with;
use crate::language::{
    Arguments, Before, Directory, Indexer, Invocation, Language, Reading, undefined,
};
use crate::parameter::{self, Argument, Call, NamePlace, Parameter};
use crate::tokens::{comments_above, feed, last_row};
use crate::{FileItems, Item, LARGEST, Manifest, Place, Span, Surroundings, SyntaxError};

/// The version of what [`Kotlin`] reads a file into: an index keys every
/// Kotlin store by it, so raising it has every Kotlin file read again.
pub const KOTLIN_PARSER: &str = "kotlin/4";

/// The package manager a Kotlin symbol names.
const MANAGER: &str = "maven";

/// The package every part of the repository's own is in, as scip-java
/// names it.
const PACKAGE: &str = ".";

/// What a constructor is called in a symbol.
const CONSTRUCTOR: &str = "<init>";

/// What a companion object given no name is called.
const COMPANION: &str = "Companion";

/// The configuration scip-java is handed for the Kotlin files.
const CONFIGURATION: &str = "scip-java-kotlin.json";

/// The directory under the work directory the Java is compiled into.
const CLASSES: &str = "java-classes";

/// The file under the work directory naming the Java files `javac` is
/// handed.
const JAVA_SOURCES: &str = "java-sources";

/// The file under the work directory `javac` writes what it says to.
const JAVA_SAID: &str = "java-said";

/// scip-java on the Kotlin files alone, in a run of its own: where its
/// Kotlin analysis is not installed it fails on the first Kotlin file and
/// writes no index, which loses the Kotlin and leaves Java's own run as it
/// was. The Java beside them is compiled first, so the Kotlin analysis reads
/// the Kotlin against its classes.
const SCIP_JAVA_KOTLIN: Indexer = Indexer {
    name: Cow::Borrowed("scip-java for Kotlin"),
    program: Cow::Borrowed("scip-java"),
    directory: Directory::Root,
    arguments: Arguments::Made(|invocation| scip_java_arguments_with(invocation, CONFIGURATION)),
    environment: |_| Vec::new(),
    files: configuration,
    before: Some(JAVAC),
};

/// `javac`, compiling the Java files indexed into the work directory with
/// nothing on its classpath or source path and no annotation processor, so
/// it runs no code of the repository's. A file that names what it cannot
/// find — a library, or the Kotlin beside it — is refused, and where one is
/// refused in a signature `javac` writes no class at all, so it is run again
/// without each file it refused, the files that named those refused in turn.
const JAVAC: Before = Before {
    program: "javac",
    claims: |path| path.as_str().ends_with(".java"),
    output: CLASSES,
    arguments: javac_arguments,
    files: javac_sources,
    said_to: Some(JAVA_SAID),
    refused: javac_refused,
    rounds: 4,
};

/// The declarations that are types.
const TYPES: &[&str] = &[
    "class_declaration",
    "object_declaration",
    "companion_object",
    "type_alias",
];

/// The kinds that hold a type's members.
const BODIES: &[&str] = &["class_body", "enum_class_body"];

/// Kotlin, named as scip-java's Kotlin analysis names its parts.
#[derive(Debug, Clone, Copy, Default)]
pub struct Kotlin;

impl Language for Kotlin {
    fn name(&self) -> &str {
        "Kotlin"
    }

    fn claims(&self, path: &RepoPath) -> bool {
        path.as_str().ends_with(".kt")
    }

    fn parser(&self) -> &str {
        KOTLIN_PARSER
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
        let _ = place;
        read(source, reading)
    }

    fn indexer(&self) -> Option<Indexer> {
        Some(SCIP_JAVA_KOTLIN)
    }

    /// The Java beside a Kotlin file is compiled by `javac`, which names a
    /// Kotlin declaration it cannot see in the package `.` without defining
    /// it; the Kotlin analysis names nothing it cannot resolve.
    fn guessed(&self, symbol: &Symbol, defined: &dyn Fn(&Symbol) -> bool) -> bool {
        undefined(symbol, PACKAGE, defined)
    }
}

/// scip-java's configuration: the Kotlin files indexed as its sources, each
/// resolved against the root it runs in, and the Java compiled before it
/// as their classpath.
fn configuration(invocation: &Invocation<'_>) -> Vec<(&'static str, String)> {
    let sources: Vec<&str> = invocation.sources.iter().map(RepoPath::as_str).collect();
    let classes = invocation.work.join(CLASSES);
    let configuration = serde_json::json!({
        "sourceFiles": sources,
        "classpath": [classes.to_string_lossy()],
    });
    vec![(CONFIGURATION, format!("{configuration}\n"))]
}

/// `javac`'s arguments: English, so what it refuses reads alike in any
/// locale; every error said, and into a file, so a round refuses every file
/// it can; and the files of this round from the file [`javac_sources`]
/// writes.
fn javac_arguments(invocation: &Invocation<'_>, _compiling: &[RepoPath]) -> Vec<OsString> {
    let classes = invocation.work.join(CLASSES).into_os_string();
    let mut listed = OsString::from("@");
    listed.push(invocation.work.join(JAVA_SOURCES));
    vec![
        OsString::from("-J-Duser.language=en"),
        OsString::from("-J-Duser.country=US"),
        OsString::from("-d"),
        classes.clone(),
        OsString::from("-classpath"),
        classes.clone(),
        OsString::from("-sourcepath"),
        classes,
        OsString::from("-proc:none"),
        OsString::from("-implicit:none"),
        OsString::from("-nowarn"),
        OsString::from("-encoding"),
        OsString::from("UTF-8"),
        OsString::from("-Xmaxerrs"),
        OsString::from("1000000"),
        OsString::from("-Xstdout"),
        invocation.work.join(JAVA_SAID).into_os_string(),
        listed,
    ]
}

/// The Java files of this round, one to a line, each quoted as a `javac`
/// argument file quotes one, so a space, a quote or a backslash in a name is
/// read as written.
fn javac_sources(
    _invocation: &Invocation<'_>,
    compiling: &[RepoPath],
) -> Vec<(&'static str, String)> {
    let listed: String = compiling
        .iter()
        .map(|path| {
            let quoted = path.as_str().replace('\\', "\\\\").replace('"', "\\\"");
            format!("\"{quoted}\"\n")
        })
        .collect();
    vec![(JAVA_SOURCES, listed)]
}

/// The files among `compiling` that a line of `javac`'s, `<file>:<line>:
/// error: …`, names: each `: error:` on the line tried, since a file's
/// name or the error's words may hold one too.
fn javac_refused(said: &str, compiling: &[RepoPath]) -> Vec<RepoPath> {
    let named: HashSet<&str> = said
        .lines()
        .flat_map(|line| {
            line.match_indices(": error:").filter_map(|(at, _)| {
                let (path, row) = line.get(..at)?.rsplit_once(':')?;
                row.parse::<u32>().ok().map(|_| path)
            })
        })
        .collect();
    compiling
        .iter()
        .filter(|path| named.contains(path.as_str()))
        .cloned()
        .collect()
}

fn read(source: &str, reading: Reading) -> Result<FileItems, SyntaxError> {
    if source.len() > LARGEST {
        return Err(SyntaxError::TooLarge);
    }
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_kotlin_sg::LANGUAGE.into())
        .map_err(|_| SyntaxError::Parser)?;
    let tree = crate::parsing::parsed(&mut parser, source)?;
    let root = tree.root_node();
    let module = package_of(root, source.as_bytes());
    let prefix = module
        .iter()
        .map(|part| Name::new(part).map(Descriptor::Namespace))
        .collect::<Result<Vec<_>, _>>()
        .map_err(SyntaxError::Name)?;
    let mut reader = Reader {
        grammar: &KOTLIN,
        source: source.as_bytes(),
        items: Vec::new(),
        seen: BTreeSet::new(),
        duplicates: Vec::new(),
        unnamed: 0,
        parameters: Vec::new(),
        whole: reading == Reading::Whole,
    };
    let declarations = members_of(root);
    // A package of more names than a symbol may hold names no part, and
    // each part would copy every one of them to find that out.
    if prefix.len() < DEEPEST {
        reader.members(
            &declarations,
            &Owner {
                descriptors: &prefix,
                symbol: None,
                constructors: 0,
            },
        );
    } else {
        reader.unnamed = declarations
            .iter()
            .filter(|declaration| {
                TYPES.contains(&declaration.kind()) || declaration.kind() == "function_declaration"
            })
            .count();
    }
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
        file.endpoints = crate::routes::kotlin(root, source.as_bytes(), &file);
        file.calls = parameter::calls_in(root, source.as_bytes(), call);
    }
    Ok(file)
}

/// The names the file's `package` header is made of, in order; none for a
/// file of the root package.
fn package_of(root: Node<'_>, source: &[u8]) -> Vec<String> {
    let mut cursor = root.walk();
    let Some(header) = root
        .children(&mut cursor)
        .find(|child| child.kind() == "package_header")
    else {
        return Vec::new();
    };
    let mut cursor = header.walk();
    let Some(name) = header
        .named_children(&mut cursor)
        .find(|child| child.kind() == "identifier")
    else {
        return Vec::new();
    };
    let mut cursor = name.walk();
    name.named_children(&mut cursor)
        .filter(|part| part.kind() == "simple_identifier")
        .filter_map(|part| source.get(part.byte_range()))
        .filter_map(|text| std::str::from_utf8(text).ok())
        .map(|text| text.trim_matches('`'))
        .filter(|text| Name::new(text).is_ok())
        .map(str::to_owned)
        .collect()
}

/// The declarations written directly in `node`, the top of a file or a
/// type's body, with those the grammar wrapped in an error taken out of
/// it: it wraps a function without a body that ends a body written on one
/// line, as `interface S { fun s() }`.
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

/// The body of a declaration: the members of a type, or a function's or a
/// constructor's statements.
fn body_of(node: Node<'_>) -> Option<Node<'_>> {
    let mut cursor = node.walk();
    node.children(&mut cursor).find(|child| {
        BODIES.contains(&child.kind())
            || child.kind() == "function_body"
            || (node.kind() == "secondary_constructor" && child.kind() == "statements")
    })
}

/// Where a body starts as written: at its brace where the grammar leaves
/// that brace out of the body's node, as it does a secondary
/// constructor's.
fn body_start(node: Node<'_>, body: Node<'_>) -> usize {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .find(|child| child.kind() == "{")
        .map_or(body.start_byte(), |brace| {
            brace.start_byte().min(body.start_byte())
        })
}

struct Reader<'a> {
    grammar: &'a Grammar<'a>,
    source: &'a [u8],
    items: Vec<Item>,
    seen: BTreeSet<Symbol>,
    duplicates: Vec<Symbol>,
    unnamed: usize,
    parameters: Vec<Parameter>,
    /// Whether the uses of each parameter in its function are read.
    whole: bool,
}

/// Where a declaration is written: the descriptors of what holds it, the
/// part that does, if a part does, and how many constructors it has before
/// the first one written in its body — one where its header writes a
/// primary constructor.
struct Owner<'o> {
    descriptors: &'o [Descriptor],
    symbol: Option<&'o Symbol>,
    constructors: usize,
}

impl Reader<'_> {
    /// Reads the declarations among `members`, the top of a file or a
    /// type's body, each function numbered among those of its name in the
    /// order written.
    fn members(&mut self, members: &[Node<'_>], owner: &Owner<'_>) {
        let mut overloads: HashMap<String, usize> = HashMap::new();
        let mut constructors = owner.constructors;
        for (at, &member) in members.iter().enumerate() {
            match member.kind() {
                kind if TYPES.contains(&kind) => self.declaration(members, at, owner),
                "function_declaration" => self.function(members, at, owner, &mut overloads),
                "secondary_constructor" if owner.symbol.is_some() => {
                    let disambiguator = number(constructors);
                    constructors = constructors.saturating_add(1);
                    let Ok(name) = Name::new(CONSTRUCTOR) else {
                        continue;
                    };
                    self.method(members, at, owner, name, disambiguator, None);
                }
                _ => {}
            }
        }
    }

    /// Reads the type the node `at` among `siblings` declares, and its
    /// members.
    fn declaration(&mut self, siblings: &[Node<'_>], at: usize, owner: &Owner<'_>) {
        let Some(&node) = siblings.get(at) else {
            return;
        };
        let name = match child_of(node, "type_identifier") {
            Some(name) => self.text(Some(name)).and_then(|text| identifier(&text)),
            None if node.kind() == "companion_object" => Name::new(COMPANION).ok(),
            None => None,
        };
        let Some(name) = name else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let mut descriptors = owner.descriptors.to_vec();
        descriptors.push(Descriptor::Type(name));
        let body = body_of(node);
        let first = comments_above(self.grammar, siblings, at).unwrap_or(node);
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
        let members = members_of(body);
        let constructors = usize::from(child_of(node, "primary_constructor").is_some());
        self.members(
            &members,
            &Owner {
                descriptors: &descriptors,
                symbol: Some(&symbol),
                constructors,
            },
        );
    }

    /// Reads the function the node `at` among `siblings` declares.
    fn function(
        &mut self,
        siblings: &[Node<'_>],
        at: usize,
        owner: &Owner<'_>,
        overloads: &mut HashMap<String, usize>,
    ) {
        let Some(&node) = siblings.get(at) else {
            return;
        };
        let name_node = child_of(node, "simple_identifier");
        let Some(called) = self.text(name_node) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let called = called.trim_matches('`').to_owned();
        let count = overloads.entry(called.clone()).or_default();
        let mut disambiguator = number(*count);
        *count = count.saturating_add(1);
        let Ok(name) = Name::new(&called) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        // An extension at the top of a file is named under its receiver's
        // type, and with no number; a member extension as any member.
        let receiver = match node.child_by_field_name("receiver") {
            Some(receiver) if owner.symbol.is_none() => {
                let Some(receiver) = self.receiver(receiver) else {
                    self.unnamed = self.unnamed.saturating_add(1);
                    return;
                };
                disambiguator = None;
                Some(receiver)
            }
            _ => None,
        };
        self.method(siblings, at, owner, name, disambiguator, receiver);
    }

    /// Keeps the method `name` the node `at` among `siblings` declares,
    /// under `receiver` where it names one.
    fn method(
        &mut self,
        siblings: &[Node<'_>],
        at: usize,
        owner: &Owner<'_>,
        name: Name,
        disambiguator: Option<Name>,
        receiver: Option<Name>,
    ) {
        let Some(&node) = siblings.get(at) else {
            return;
        };
        let mut descriptors = owner.descriptors.to_vec();
        descriptors.extend(receiver.map(Descriptor::Type));
        descriptors.push(Descriptor::Method {
            name,
            disambiguator,
        });
        let body = body_of(node);
        let first = comments_above(self.grammar, siblings, at).unwrap_or(node);
        if let Some(symbol) = self.add(
            &descriptors,
            node,
            first,
            body,
            NodeKind::Function,
            owner.symbol,
        ) {
            self.read_parameters(node, body, &symbol);
        }
    }

    /// Each parameter of the function or constructor `node`, written from
    /// its modifiers to its default value: a `vararg` parameter takes every
    /// argument from its place on. Where the file is read whole, each name
    /// in its `body` one of them binds is a use of it.
    fn read_parameters(&mut self, node: Node<'_>, body: Option<Node<'_>>, function: &Symbol) {
        let Some(list) = child_of(node, "function_value_parameters") else {
            return;
        };
        let first = self.parameters.len();
        let mut cursor = list.walk();
        let children: Vec<Node<'_>> = list.children(&mut cursor).collect();
        let mut position = 0usize;
        for (at, &declared) in children.iter().enumerate() {
            if declared.kind() != "parameter" {
                continue;
            }
            let here = position;
            position = position.saturating_add(1);
            let modifiers = at
                .checked_sub(1)
                .and_then(|before| children.get(before))
                .filter(|before| before.kind() == "parameter_modifiers");
            let rest = modifiers.is_some_and(|modifiers| {
                self.source.get(modifiers.byte_range()).is_some_and(|text| {
                    text.split(u8::is_ascii_whitespace)
                        .any(|word| word == b"vararg")
                })
            });
            let default = match (
                children.get(at.saturating_add(1)),
                children.get(at.saturating_add(2)),
            ) {
                (Some(equals), Some(value)) if equals.kind() == "=" => Some(*value),
                _ => None,
            };
            let Some(name) = child_of(declared, "simple_identifier") else {
                continue;
            };
            let Some(symbol) = self
                .text(Some(name))
                .and_then(|text| identifier(text.trim_matches('`')))
                .and_then(|name| function.child(Descriptor::Parameter(name)).ok())
            else {
                continue;
            };
            let start = modifiers.map_or(declared.start_byte(), Node::start_byte);
            let end = default.map_or(declared.end_byte(), |value| value.end_byte());
            let written = self
                .source
                .get(start..end)
                .map(String::from_utf8_lossy)
                .unwrap_or_default();
            self.parameters.push(Parameter {
                symbol,
                function: function.clone(),
                position: here,
                receiver: false,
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
        let Some(body) = body.filter(|_| self.whole) else {
            return;
        };
        let named: HashMap<&str, usize> = self
            .parameters
            .iter()
            .enumerate()
            .skip(first)
            .map(|(at, one)| (one.symbol.name().as_str(), at))
            .collect();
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

    /// The name of an extension's receiver type: the last simple name of
    /// the first type it names, as `Entry` for `Map.Entry<K, V>?`.
    fn receiver(&self, receiver: Node<'_>) -> Option<Name> {
        let mut stack = vec![receiver];
        while let Some(node) = stack.pop() {
            if node.kind() == "user_type" {
                let mut cursor = node.walk();
                let last = node
                    .children(&mut cursor)
                    .filter(|child| child.kind() == "type_identifier")
                    .last();
                return self.text(last).and_then(|text| identifier(&text));
            }
            let mut cursor = node.walk();
            let children: Vec<Node<'_>> = node.named_children(&mut cursor).collect();
            stack.extend(children.into_iter().rev());
        }
        None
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
        let signature_end = body.map_or(node.end_byte(), |body| body_start(node, body));
        let signature = self
            .source
            .get(node.start_byte()..signature_end)
            .map(|text| String::from_utf8_lossy(text).trim().to_owned())
            .unwrap_or_default();
        let mut hasher = Hasher::new();
        let unhashed: Vec<Node<'_>> = name_of(node).into_iter().chain(body).collect();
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

    /// Feeds each of `members` that is seen from outside: a type without
    /// its body and then its members, a function or a constructor without
    /// its body, a property without its value or accessors, an enum entry
    /// by its name.
    fn feed_members(&self, hasher: &mut Hasher, members: &[Node<'_>]) {
        for &member in members {
            if private(member) {
                continue;
            }
            match member.kind() {
                kind if TYPES.contains(&kind) => {
                    let body = body_of(member);
                    let skipped: Vec<Node<'_>> = body.into_iter().collect();
                    feed(hasher, self.grammar, self.source, member, &skipped);
                    hasher.update(&[1]);
                    if let Some(body) = body {
                        self.feed_members(hasher, &members_of(body));
                    }
                }
                "function_declaration" | "secondary_constructor" => {
                    let body: Vec<Node<'_>> = body_of(member).into_iter().collect();
                    feed(hasher, self.grammar, self.source, member, &body);
                    hasher.update(&[1]);
                }
                "property_declaration" => {
                    let values = values(member);
                    feed(hasher, self.grammar, self.source, member, &values);
                    hasher.update(&[1]);
                }
                "enum_entry" => {
                    if let Some(name) = child_of(member, "simple_identifier") {
                        feed(hasher, self.grammar, self.source, name, &[]);
                        hasher.update(&[1]);
                    }
                }
                _ => {}
            }
        }
    }
}

/// The node that names a declaration, which its signature's hash leaves
/// out.
fn name_of(node: Node<'_>) -> Option<Node<'_>> {
    match node.kind() {
        "function_declaration" => child_of(node, "simple_identifier"),
        _ => child_of(node, "type_identifier"),
    }
}

/// Whether a declaration says it is private.
fn private(node: Node<'_>) -> bool {
    let Some(modifiers) = child_of(node, "modifiers") else {
        return false;
    };
    let mut cursor = modifiers.walk();
    modifiers
        .children(&mut cursor)
        .filter(|modifier| modifier.kind() == "visibility_modifier")
        .any(|modifier| child_of(modifier, "private").is_some())
}

/// What a property's surface leaves out: the value after its `=`, what it
/// is delegated to, and its accessors.
/// Whether the name `node` binds a value, or names something other than a
/// variable, rather than uses one: a lambda's parameter or a variable
/// declared, a member reached on a value, the name of a named argument, or
/// a declaration's own name.
fn binds((node, parent, _): parameter::Placed<'_>) -> bool {
    let Some(parent) = parent else {
        return false;
    };
    match parent.kind() {
        "parameter"
        | "variable_declaration"
        | "navigation_suffix"
        | "function_declaration"
        | "class_parameter" => true,
        "value_argument" => {
            let mut cursor = parent.walk();
            let mut children = parent.children(&mut cursor);
            children.next() == Some(node) && children.any(|child| child.kind() == "=")
        }
        _ => false,
    }
}

/// The call `node` is, beside where the name it calls starts: a function by
/// its name or a method on a value, and a constructor delegated to with
/// `this(…)` or `super(…)`, named `<init>` as scip-java names it. A named
/// argument binds by its name, a spread array to the `vararg` parameter in
/// its place, and a lambda written after the parentheses is the last
/// argument.
fn call(node: Node<'_>, source: &[u8]) -> Option<(usize, Call)> {
    let (name, written, receiver, suffix) = match node.kind() {
        "call_expression" => {
            let callee = node.named_child(0)?;
            let suffix = child_of(node, "call_suffix")?;
            match callee.kind() {
                "simple_identifier" => (callee, None, false, suffix),
                "navigation_expression" => {
                    let mut cursor = callee.walk();
                    let last = callee
                        .named_children(&mut cursor)
                        .filter(|child| child.kind() == "navigation_suffix")
                        .last()?;
                    (child_of(last, "simple_identifier")?, None, true, suffix)
                }
                _ => return None,
            }
        }
        "constructor_delegation_call" => (node, Some(CONSTRUCTOR), false, node),
        _ => return None,
    };
    let mut arguments = Vec::new();
    let mut cursor = suffix.walk();
    for part in suffix.named_children(&mut cursor) {
        match part.kind() {
            "value_arguments" => arguments.extend(parameter::arguments_in(
                part,
                |kind| KOTLIN.comments.contains(&kind),
                |argument| argument_of(argument, source),
            )),
            "annotated_lambda" => arguments.push(Argument::Positional),
            _ => {}
        }
    }
    let text = match written {
        Some(written) => written.to_owned(),
        None => std::str::from_utf8(source.get(name.byte_range())?)
            .ok()?
            .trim_matches('`')
            .to_owned(),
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

/// How the value argument `argument` binds: by its name where it is written
/// `name = value`, and by its place otherwise.
fn argument_of(argument: Node<'_>, source: &[u8]) -> Argument {
    let mut cursor = argument.walk();
    let children: Vec<Node<'_>> = argument.children(&mut cursor).collect();
    match children.as_slice() {
        [label, equals, ..] if label.kind() == "simple_identifier" && equals.kind() == "=" => {
            let name = source
                .get(label.byte_range())
                .map(String::from_utf8_lossy)
                .unwrap_or_default();
            Argument::Keyword(name.trim_matches('`').to_owned())
        }
        _ => Argument::Positional,
    }
}

fn values(property: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = property.walk();
    let mut after_equals = false;
    let mut left_out = Vec::new();
    for child in property.children(&mut cursor) {
        if child.kind() == "=" {
            after_equals = true;
        } else if after_equals || matches!(child.kind(), "property_delegate" | "getter" | "setter")
        {
            left_out.push(child);
            after_equals = false;
        }
    }
    left_out
}

/// The number a method's symbol carries where it is not the first of its
/// name: `+1` for the second.
fn number(before: usize) -> Option<Name> {
    match before {
        0 => None,
        more => Name::new(&format!("+{more}")).ok(),
    }
}

/// A name as written, without the backticks Kotlin lets any name be
/// quoted in.
fn identifier(text: &str) -> Option<Name> {
    Name::new(text.trim_matches('`')).ok()
}
