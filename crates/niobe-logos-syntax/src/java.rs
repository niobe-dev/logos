// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Java files, read with tree-sitter's Java grammar.
//!
//! A part is named as scip-java 0.14.2 names it. Every file is in the one
//! package `.`, since scip-java names a repository's own code by no Maven
//! coordinate, and its namespaces are those its `package` declaration names,
//! none for a file of the unnamed package. A class, an interface, an enum, a
//! record and an annotation type are each a type, under the type it is
//! written in; a method, a constructor (`<init>`) and an annotation's
//! element are each a method under its type, the second of one name `(+1)`,
//! the third `(+2)`, in the order written — a record's canonical
//! constructor that is not written comes after every one that is, so it
//! moves no number. A class, interface, enum or record declared inside a
//! method's or a constructor's body, a lambda's in it among them, is a type
//! under that method; one inside an anonymous class, an enum constant's
//! body, an initializer or a field's value is no part, scip-java naming it
//! as local or by a name Logos does not read. A field, an enum constant and
//! a record's component are no parts, so a use of one joins to its type. A
//! part's parent is the type or the method it is written in; a top-level
//! type's is the file. Two parts of one name, as two local classes of one
//! name in one method's blocks are, are one part and a duplicate.
//!
//! A part's span runs from the comments directly above it to its last line;
//! its annotations are written in it. A file's surface is what code outside
//! its package can see: each public type, and in it each public or
//! protected member — every member of an interface or an annotation type
//! that is not private — fields by their types and names and not their
//! values, enum constants by their names, methods and constructors by their
//! signatures.
//!
//! Each parameter of a method or constructor is a part under it, read whole
//! with the names in its body it binds, and each call by a name is kept
//! with its arguments, so a call the compiler resolves passes its values to
//! the parameters they bind. Its other uses are not read from the text, so
//! its links come from the compiler tier alone: scip-java, run at the repository's root as [`Java::indexer`]
//! runs it, with the build tool that reads a configuration file and a file
//! of Logos's own handed to it, naming as its sources the Java files
//! indexed and no classpath, annotation processor or option. It compiles
//! them with the JDK's `javac` and its own plugin alone — never a Kotlin
//! file, which it would otherwise take too and which the Kotlin reader has
//! indexed in a run of its own, nor a file git ignores — so it
//! runs no Maven, Gradle or sbt and no code of the repository's, and
//! writes the classes into a temporary directory it removes. What does not
//! compile without the project's dependencies is still indexed where javac
//! can place it; a name it cannot resolve it names as though it were the
//! repository's own, defining it nowhere, and [`Java::guessed`] tells it
//! from one that is, so it joins nothing — but a guess at a Kotlin
//! function's name, which [`Java::meant`] reads as the function, joined as
//! a best effort. It compiles the whole root in one
//! `javac`, so two files declaring one class — as a project keeping two
//! flavours of its sources does — are a duplicate javac refuses, the file
//! it refuses left unindexed and its links to the syntax tier, which reads
//! none; and it holds the whole project in one JVM, some
//! three gigabytes for three thousand files.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};
use std::ffi::OsString;

use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::symbol::{DEEPEST, Descriptor, Name};
use niobe_logos_core::{NodeKind, NonEmpty, RepoPath, Sha256, Symbol};
use tree_sitter::{Node, Parser};

use crate::grammar::{Grammar, JAVA};
use crate::language::{Arguments, Directory, Indexer, Invocation, Language, Reading, undefined};
use crate::parameter::{self, Argument, Call, NamePlace, Parameter};
use crate::tokens::{comments_above, feed, last_row};
use crate::{FileItems, Item, LARGEST, Manifest, Place, Rule, Span, Surroundings, SyntaxError};

/// The version of what [`Java`] reads a file into: an index keys every Java
/// store by it, so raising it has every Java file read again.
pub const JAVA_PARSER: &str = "java/4";

/// The package manager a Java symbol names.
const MANAGER: &str = "maven";

/// The package every part of the repository's own is in, as scip-java
/// names it: SCIP's mark for an empty field.
const PACKAGE: &str = ".";

/// What a constructor is called in a symbol.
const CONSTRUCTOR: &str = "<init>";

/// The configuration scip-java's own build tool is handed: the Java files
/// indexed, and no classpath, annotation processor or option.
const CONFIGURATION: &str = "scip-java.json";

/// scip-java, compiling with `javac` alone the Java files indexed.
pub(crate) const SCIP_JAVA: Indexer = Indexer {
    name: Cow::Borrowed("scip-java"),
    program: Cow::Borrowed("scip-java"),
    directory: Directory::Root,
    arguments: Arguments::Made(scip_java_arguments),
    environment: |_| Vec::new(),
    files: scip_java_configuration,
    before: None,
};

/// The declarations that are types.
const TYPES: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "annotation_type_declaration",
];

/// The declarations that are methods.
const METHODS: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "compact_constructor_declaration",
    "annotation_type_element_declaration",
];

/// Java, named as scip-java names its parts.
#[derive(Debug, Clone, Copy, Default)]
pub struct Java;

impl Language for Java {
    fn name(&self) -> &str {
        "Java"
    }

    fn claims(&self, path: &RepoPath) -> bool {
        path.as_str().ends_with(".java")
    }

    fn parser(&self) -> &str {
        JAVA_PARSER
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
        Some(SCIP_JAVA)
    }

    /// scip-java compiles with nothing on the classpath, so it names a type
    /// it cannot resolve in the package `.`, under the namespaces written or
    /// under the class that names it, as `org/junit/Test#` or
    /// `SquareTest#assertEquals#` for a static import. Every declaration of
    /// the repository's own it defines, but for the members a type has
    /// unwritten — an enum's `values()`, a record's accessors — which are
    /// methods of a type it defines.
    fn guessed(&self, symbol: &Symbol, defined: &dyn Fn(&Symbol) -> bool) -> bool {
        undefined(symbol, PACKAGE, defined)
    }

    /// javac, compiling Java without the Kotlin beside it, guesses a
    /// Kotlin function called from Java as a type of the function's name
    /// under the class it is called on: `Square#inUnits#`,
    /// ``Square#`<init>`#`` for a constructor, `ShapeKt#largest#` for a
    /// top-level function, which the JVM sees as a static method of a class
    /// named after its file. Such a guess stands for the first of these
    /// that is known: the method of that name under the class, the method
    /// under its companion object, and, under a class named `…Kt`, the
    /// function of that name in the class's namespaces. The method meant is
    /// the first of its name, since the guess does not say which overload.
    fn meant(&self, symbol: &Symbol, known: &dyn Fn(&Symbol) -> bool) -> Option<(Symbol, Rule)> {
        jvm_name(symbol, known).map(|meant| (meant, Rule::JvmName))
    }
}

/// The function a guess of javac's at a Kotlin function's name stands for,
/// as [`Java::meant`] reads it.
fn jvm_name(symbol: &Symbol, known: &dyn Fn(&Symbol) -> bool) -> Option<Symbol> {
    let descriptors = symbol.descriptors();
    let Descriptor::Type(name) = descriptors.last() else {
        return None;
    };
    let owner: Vec<Descriptor> = descriptors
        .iter()
        .take(descriptors.len().saturating_sub(1))
        .cloned()
        .collect();
    let Some(Descriptor::Type(class)) = owner.last() else {
        return None;
    };
    let method = Descriptor::Method {
        name: name.clone(),
        disambiguator: None,
    };
    let under = |mut descriptors: Vec<Descriptor>, added: &[Descriptor]| {
        descriptors.extend_from_slice(added);
        Symbol::new(
            symbol.manager(),
            symbol.package(),
            NonEmpty::from_vec(descriptors)?,
        )
        .ok()
    };
    let companion = Descriptor::Type(Name::new(COMPANION).ok()?);
    let mut candidates = vec![
        under(owner.clone(), std::slice::from_ref(&method)),
        under(owner.clone(), &[companion, method.clone()]),
    ];
    if class.as_str().len() > FILE_CLASS.len() && class.as_str().ends_with(FILE_CLASS) {
        let namespaces = owner
            .iter()
            .take(owner.len().saturating_sub(1))
            .cloned()
            .collect();
        candidates.push(under(namespaces, &[method]));
    }
    candidates
        .into_iter()
        .flatten()
        .find(|candidate| known(candidate))
}

/// What Kotlin names a class's companion object that names it no other way.
const COMPANION: &str = "Companion";

/// What the class the JVM sees a Kotlin file's top-level functions in ends
/// with, after the file's name.
const FILE_CLASS: &str = "Kt";

/// scip-java's arguments: the build tool that reads a configuration, the
/// one written into the work directory, the index written where
/// `invocation` says and the files it writes on the way into the work
/// directory.
fn scip_java_arguments(invocation: &Invocation<'_>) -> Vec<OsString> {
    scip_java_arguments_with(invocation, CONFIGURATION)
}

/// scip-java's arguments, reading the configuration written into the work
/// directory as `configuration`.
pub(crate) fn scip_java_arguments_with(
    invocation: &Invocation<'_>,
    configuration: &str,
) -> Vec<OsString> {
    vec![
        OsString::from("index"),
        OsString::from("--build-tool=scip"),
        OsString::from("--scip-config"),
        invocation.work.join(configuration).into_os_string(),
        OsString::from("--output"),
        invocation.written.as_os_str().to_owned(),
        OsString::from("--targetroot"),
        invocation.work.join("target").into_os_string(),
    ]
}

/// scip-java's configuration, naming the Java files indexed as its
/// `sourceFiles`, each resolved against the root it runs in. Left to find
/// its sources it takes every `.java` and `.kt` file under the root, those
/// git ignores among them, and where its Kotlin analysis is not installed
/// it fails on the first Kotlin file and writes no index, the Java lost
/// with it. An empty list has it look for itself, so it is run only where
/// a Java file was indexed.
fn scip_java_configuration(invocation: &Invocation<'_>) -> Vec<(&'static str, String)> {
    let sources: Vec<&str> = invocation.sources.iter().map(RepoPath::as_str).collect();
    let configuration = serde_json::json!({ "sourceFiles": sources });
    vec![(CONFIGURATION, format!("{configuration}\n"))]
}

fn read(source: &str, reading: Reading) -> Result<FileItems, SyntaxError> {
    if source.len() > LARGEST {
        return Err(SyntaxError::TooLarge);
    }
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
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
        grammar: &JAVA,
        source: source.as_bytes(),
        items: Vec::new(),
        seen: BTreeSet::new(),
        duplicates: Vec::new(),
        unnamed: 0,
        parameters: Vec::new(),
        whole: reading == Reading::Whole,
    };
    let mut cursor = root.walk();
    let declarations: Vec<Node<'_>> = root.children(&mut cursor).collect();
    // A package of more names than a symbol may hold names no part, and
    // each part would copy every one of them to find that out.
    if prefix.len() < DEEPEST {
        for at in 0..declarations.len() {
            reader.declaration(&declarations, at, &prefix, None);
        }
    } else {
        reader.unnamed = declarations
            .iter()
            .filter(|declaration| TYPES.contains(&declaration.kind()))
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
        file.endpoints = crate::routes::java(root, source.as_bytes(), &file);
        file.calls = parameter::calls_in(root, source.as_bytes(), call);
    }
    Ok(file)
}

/// The names the file's `package` declaration is made of, in order; none
/// for a file of the unnamed package. A name the parser put in where one is
/// missing is empty, and left out.
fn package_of(root: Node<'_>, source: &[u8]) -> Vec<String> {
    let mut cursor = root.walk();
    let Some(declaration) = root
        .children(&mut cursor)
        .find(|child| child.kind() == "package_declaration")
    else {
        return Vec::new();
    };
    let mut cursor = declaration.walk();
    let Some(name) = declaration
        .named_children(&mut cursor)
        .find(|child| matches!(child.kind(), "identifier" | "scoped_identifier"))
    else {
        return Vec::new();
    };
    let mut names = Vec::new();
    let mut stack = vec![name];
    while let Some(node) = stack.pop() {
        if node.kind() == "identifier" {
            if let Some(text) = source
                .get(node.byte_range())
                .and_then(|text| std::str::from_utf8(text).ok())
                .filter(|text| Name::new(text).is_ok())
            {
                names.push(text.to_owned());
            }
            continue;
        }
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.named_children(&mut cursor).collect();
        stack.extend(children.into_iter().rev());
    }
    names
}

struct Reader<'a> {
    grammar: &'a Grammar<'a>,
    source: &'a [u8],
    items: Vec<Item>,
    seen: BTreeSet<Symbol>,
    duplicates: Vec<Symbol>,
    unnamed: usize,
    parameters: Vec<Parameter>,
    /// Whether the uses of each parameter in its method are read.
    whole: bool,
}

/// Where a declaration is written: the descriptors of what holds it, and
/// the part that does, if a part does.
struct Owner<'o> {
    descriptors: &'o [Descriptor],
    symbol: Option<&'o Symbol>,
}

impl Reader<'_> {
    /// Reads the type the node `at` among `siblings` declares, and what it
    /// holds, where it is a type's declaration.
    fn declaration(
        &mut self,
        siblings: &[Node<'_>],
        at: usize,
        owner: &[Descriptor],
        parent: Option<&Symbol>,
    ) {
        let Some(&node) = siblings.get(at) else {
            return;
        };
        if !TYPES.contains(&node.kind()) {
            return;
        }
        let Some(name) = self.name(node) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let mut descriptors = owner.to_vec();
        descriptors.push(Descriptor::Type(name));
        let body = node.child_by_field_name("body");
        let first = comments_above(self.grammar, siblings, at).unwrap_or(node);
        let Some(symbol) = self.add(&descriptors, node, first, body, NodeKind::Type, parent) else {
            return;
        };
        if let Some(body) = body {
            self.members(
                body,
                &Owner {
                    descriptors: &descriptors,
                    symbol: Some(&symbol),
                },
            );
        }
    }

    /// Reads the members of a type's body: its types and its methods, each
    /// method numbered among those of its name in the order written.
    fn members(&mut self, body: Node<'_>, owner: &Owner<'_>) {
        let mut cursor = body.walk();
        let members: Vec<Node<'_>> = body.children(&mut cursor).collect();
        // An enum's methods are written after its constants, in a node of
        // their own.
        if let Some(&declarations) = members
            .iter()
            .find(|member| member.kind() == "enum_body_declarations")
        {
            self.members(declarations, owner);
            return;
        }
        let mut overloads: HashMap<String, usize> = HashMap::new();
        for (at, &member) in members.iter().enumerate() {
            if TYPES.contains(&member.kind()) {
                self.declaration(&members, at, owner.descriptors, owner.symbol);
                continue;
            }
            if !METHODS.contains(&member.kind()) {
                continue;
            }
            let called = match member.kind() {
                "constructor_declaration" | "compact_constructor_declaration" => {
                    Some(CONSTRUCTOR.to_owned())
                }
                _ => self.text(member.child_by_field_name("name")),
            };
            let Some(called) = called else {
                self.unnamed = self.unnamed.saturating_add(1);
                continue;
            };
            let count = overloads.entry(called.clone()).or_default();
            let disambiguator = match *count {
                0 => None,
                more => Name::new(&format!("+{more}")).ok(),
            };
            *count = count.saturating_add(1);
            let Ok(name) = Name::new(&called) else {
                self.unnamed = self.unnamed.saturating_add(1);
                continue;
            };
            let mut descriptors = owner.descriptors.to_vec();
            descriptors.push(Descriptor::Method {
                name,
                disambiguator,
            });
            let body = member.child_by_field_name("body");
            let first = comments_above(self.grammar, &members, at).unwrap_or(member);
            let Some(symbol) = self.add(
                &descriptors,
                member,
                first,
                body,
                NodeKind::Function,
                owner.symbol,
            ) else {
                continue;
            };
            self.read_parameters(member, body, &symbol);
            if let Some(body) = body {
                self.locals(
                    body,
                    &Owner {
                        descriptors: &descriptors,
                        symbol: Some(&symbol),
                    },
                );
            }
        }
    }

    /// Each parameter of the method `node`, with its modifiers and type as
    /// written: a varargs parameter takes every argument from its place on,
    /// and the receiver parameter `this`, which no argument binds, takes no
    /// place. Where the file is read whole, each name in the method's `body`
    /// one of them binds is a use of it, the body of a type declared in it,
    /// whose methods read their own, left out.
    fn read_parameters(&mut self, node: Node<'_>, body: Option<Node<'_>>, method: &Symbol) {
        let Some(list) = node.child_by_field_name("parameters") else {
            return;
        };
        let first = self.parameters.len();
        let mut cursor = list.walk();
        let declared: Vec<Node<'_>> = list
            .named_children(&mut cursor)
            .filter(|child| matches!(child.kind(), "formal_parameter" | "spread_parameter"))
            .collect();
        for (position, declared) in declared.into_iter().enumerate() {
            let rest = declared.kind() == "spread_parameter";
            let name = match rest {
                false => declared.child_by_field_name("name"),
                true => {
                    let mut cursor = declared.walk();
                    let declarator = declared
                        .named_children(&mut cursor)
                        .find(|child| child.kind() == "variable_declarator");
                    declarator.and_then(|declarator| declarator.child_by_field_name("name"))
                }
            };
            let Some(name) = name.filter(|name| name.kind() == "identifier") else {
                continue;
            };
            let Some(symbol) = self
                .text(Some(name))
                .and_then(|text| Name::new(&text).ok())
                .and_then(|name| method.child(Descriptor::Parameter(name)).ok())
            else {
                continue;
            };
            let written = self.text(Some(declared)).unwrap_or_default();
            self.parameters.push(Parameter {
                symbol,
                function: method.clone(),
                position,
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
        let found = parameter::uses_in(body, self.source, &named, (&["identifier"], TYPES), binds);
        for (at, line) in found {
            if let Some(one) = self.parameters.get_mut(at) {
                one.uses.push(line);
            }
        }
    }

    /// Reads the types declared in a method's body, in any block or lambda
    /// of it but not in an anonymous class, whose are local.
    fn locals(&mut self, body: Node<'_>, owner: &Owner<'_>) {
        let mut stack = vec![body];
        while let Some(node) = stack.pop() {
            let mut cursor = node.walk();
            let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
            for (at, &child) in children.iter().enumerate() {
                if TYPES.contains(&child.kind()) {
                    self.declaration(&children, at, owner.descriptors, owner.symbol);
                } else if !(child.kind() == "class_body"
                    && node.kind() == "object_creation_expression")
                {
                    stack.push(child);
                }
            }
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

    /// A declaration's name.
    fn name(&self, node: Node<'_>) -> Option<Name> {
        self.text(node.child_by_field_name("name"))
            .and_then(|text| Name::new(&text).ok())
    }

    fn text(&self, node: Option<Node<'_>>) -> Option<String> {
        let node = node?;
        let text = std::str::from_utf8(self.source.get(node.byte_range())?).ok()?;
        Some(text.to_owned())
    }

    /// The hash of what code outside the file's package can see: each
    /// public type at its top, in the order written, each ended by a mark.
    fn surface(&self, declarations: &[Node<'_>]) -> Sha256 {
        let mut hasher = Hasher::new();
        for &declaration in declarations {
            self.feed_type(&mut hasher, declaration, false);
        }
        hasher.finish()
    }

    /// Feeds a type's declaration without its body, where it is seen from
    /// outside the package, then each member of it that is.
    fn feed_type(&self, hasher: &mut Hasher, node: Node<'_>, in_interface: bool) {
        if !TYPES.contains(&node.kind()) || !self.seen_outside(node, in_interface) {
            return;
        }
        let body = node.child_by_field_name("body");
        let skipped: Vec<Node<'_>> = body.into_iter().collect();
        feed(hasher, self.grammar, self.source, node, &skipped);
        hasher.update(&[1]);
        let Some(body) = body else {
            return;
        };
        let interface = matches!(
            node.kind(),
            "interface_declaration" | "annotation_type_declaration"
        );
        self.feed_members(hasher, body, interface);
    }

    /// Feeds the members of a type's body that are seen from outside the
    /// package.
    fn feed_members(&self, hasher: &mut Hasher, body: Node<'_>, interface: bool) {
        let mut cursor = body.walk();
        let members: Vec<Node<'_>> = body.children(&mut cursor).collect();
        for member in members {
            match member.kind() {
                "enum_body_declarations" => self.feed_members(hasher, member, interface),
                "enum_constant" => {
                    if let Some(name) = member.child_by_field_name("name") {
                        feed(hasher, self.grammar, self.source, name, &[]);
                        hasher.update(&[1]);
                    }
                }
                kind if TYPES.contains(&kind) => self.feed_type(hasher, member, interface),
                kind if METHODS.contains(&kind) && self.seen_outside(member, interface) => {
                    let body: Vec<Node<'_>> =
                        member.child_by_field_name("body").into_iter().collect();
                    feed(hasher, self.grammar, self.source, member, &body);
                    hasher.update(&[1]);
                }
                "field_declaration" | "constant_declaration"
                    if self.seen_outside(member, interface) =>
                {
                    let values = values(member);
                    feed(hasher, self.grammar, self.source, member, &values);
                    hasher.update(&[1]);
                }
                _ => {}
            }
        }
    }

    /// Whether a declaration is seen from outside its package: it is public
    /// or protected, or a member of an interface that is not private.
    fn seen_outside(&self, node: Node<'_>, in_interface: bool) -> bool {
        let mut cursor = node.walk();
        let Some(modifiers) = node
            .children(&mut cursor)
            .find(|child| child.kind() == "modifiers")
        else {
            return in_interface;
        };
        let mut cursor = modifiers.walk();
        let said: Vec<&str> = modifiers
            .children(&mut cursor)
            .map(|child| child.kind())
            .collect();
        let open = said
            .iter()
            .any(|kind| matches!(*kind, "public" | "protected"));
        let private = said.contains(&"private");
        open || (in_interface && !private)
    }
}

/// The values a field's declarators give it, which its surface leaves out.
/// Whether the name `node` binds a value, or names something other than a
/// variable, rather than uses one: a parameter of a lambda, a `catch` or an
/// inner declaration, a local variable declared, a `for` loop's variable, a
/// field reached on a value or a method called by name.
fn binds((node, parent, _): parameter::Placed<'_>) -> bool {
    let Some(parent) = parent else {
        return false;
    };
    let is = |field: &str| parent.child_by_field_name(field) == Some(node);
    match parent.kind() {
        "formal_parameter"
        | "catch_formal_parameter"
        | "spread_parameter"
        | "inferred_parameters" => true,
        "variable_declarator" | "enhanced_for_statement" | "resource" => is("name"),
        "lambda_expression" => is("parameters"),
        "field_access" => is("field"),
        "method_invocation" => is("name"),
        _ => false,
    }
}

/// The call `node` is, beside where the name it calls starts: a method by
/// its name, on a value or a type or neither, and a constructor by `new`,
/// `this(…)` or `super(…)`, named `<init>` as scip-java names it.
fn call(node: Node<'_>, source: &[u8]) -> Option<(usize, Call)> {
    let (name, written, receiver) = match node.kind() {
        "method_invocation" => (
            node.child_by_field_name("name")?,
            None,
            node.child_by_field_name("object").is_some(),
        ),
        "object_creation_expression" => {
            (node.child_by_field_name("type")?, Some(CONSTRUCTOR), false)
        }
        "explicit_constructor_invocation" => (
            node.child_by_field_name("constructor")?,
            Some(CONSTRUCTOR),
            false,
        ),
        _ => return None,
    };
    let arguments = node
        .child_by_field_name("arguments")
        .map_or_else(Vec::new, |list| {
            parameter::arguments_in(
                list,
                |kind| JAVA.comments.contains(&kind),
                |_| Argument::Positional,
            )
        });
    let text = match written {
        Some(written) => written.to_owned(),
        None => std::str::from_utf8(source.get(name.byte_range())?)
            .ok()?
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

fn values(field: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = field.walk();
    field
        .children_by_field_name("declarator", &mut cursor)
        .filter_map(|declarator| declarator.child_by_field_name("value"))
        .collect()
}
