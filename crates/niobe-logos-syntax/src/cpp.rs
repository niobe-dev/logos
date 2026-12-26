// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! C and C++ files, read as one language: a `.c` file with tree-sitter's C
//! grammar and every other with its C++ grammar, which extends C's and
//! reads a C header with fewer errors than C's own does, its macros being
//! read as C++'s attributes and calls rather than as nothing.
//!
//! A part is named in the form scip-clang 0.4.3 writes, in the package `.`
//! of the manager `.`: a namespace is no part but a prefix of the parts
//! declared in it, as a namespace written in many files would otherwise
//! hold parts of every one; a class, struct, union or enum declared with a
//! body, a `typedef` and a `using` alias are each a type under the type
//! they are written in; a function or method with a body is a method, as
//! is one declared `= 0`, `= default` or `= delete`, which scip-clang
//! defines where it is declared. A constructor is named as its class is, a
//! destructor `~` and its class, an operator by its symbol after
//! `operator`. Of two of one name in one scope, the second is `(+1)`, the
//! third `(+2)`, in the order written. A function written outside its
//! class, as `int Shape::sides() const { … }` is, is named by the names its
//! declarator qualifies it with, each read as a namespace where the file
//! opens a namespace of that name and as a type otherwise, and is held by
//! the file. A function declared `static` outside a class, and everything
//! in an anonymous namespace, is under the anonymous namespace of its file,
//! `` `$anonymous_namespace_<path>`/ ``, as scip-clang names the latter, so
//! that two files' helpers of one name are two parts. A declaration that
//! is not a definition — a prototype, a method declared in its class and
//! defined elsewhere — is no part, nor is a variable, a field, an
//! enumerator, a macro, a friend, or a type declared in a function's body.
//!
//! Each named parameter of a function with a body, or of a method declared
//! `= 0`, `= default` or `= delete`, is a part under it, written from its
//! type to its default value, a parameter pack taking every argument from
//! its place on, and an unnamed one or C's `...` keeping its place. Read
//! whole, each name it binds in the function's body or a constructor's
//! member initializers is a use of it, but a name a variable, a lambda's
//! parameter or a range-`for` declares, or one another qualifies; and each
//! call is kept with its arguments — a function by its name, a method on a
//! value, or a constructor by its class's name, by `new` or a variable
//! built with arguments — so a call the compiler resolves passes its values
//! to the parameters they bind.
//!
//! scip-clang names a function by a hash of its type the text cannot give,
//! so the compiler tier joins its functions and types to the parts of their
//! names defined where it defines them rather than by symbol. It names a
//! file an `#include` names, and the file a macro is defined in, by its
//! path, and a prototype as it names a call.
//!
//! A part's span runs from the comments directly above it to its last line,
//! a template's parameters inside it. A file's surface is what another file
//! including it can use: every declaration and definition outside a
//! function's body, a namespace and preprocessor conditions read through,
//! but none `static` and nothing in an anonymous namespace.

use std::collections::{BTreeSet, HashMap, HashSet};

use niobe_logos_core::link::LinkKind;
use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::symbol::{DEEPEST, Descriptor, Name};
use niobe_logos_core::{NodeKind, NonEmpty, RepoPath, Sha256, Symbol};
use tree_sitter::{Node, Parser};

use crate::grammar::{CPP, Grammar};
use crate::language::{Indexer, Language, Reading, undefined};
use crate::parameter::{self, Argument, Call, NamePlace, Parameter};
use crate::tokens::{comments_above, feed, last_row};
use crate::{FileItems, Item, LARGEST, Manifest, Place, Span, Surroundings, SyntaxError};

/// The version of what [`Cpp`] reads a file into: an index keys every C and
/// C++ store by it, so raising it has every such file read again.
pub const CPP_PARSER: &str = "cpp/3";

mod compile;

/// What opens the name scip-clang gives a file it read, as a namespace.
const FILE: &str = "<file>/";

/// The package manager a C or C++ symbol names, as scip-clang names none.
const MANAGER: &str = ".";

/// The package every part is in, as scip-clang names it with no package
/// map: SCIP's mark for an empty field.
const PACKAGE: &str = ".";

/// The extension of a file read with C's grammar, in this case alone.
const C_EXTENSION: &str = "c";

/// The extensions of a file read with C++'s: its sources, its headers and
/// C's, and the files a template's definitions are kept in.
const CPP_EXTENSIONS: &[&str] = &[
    "cc", "cpp", "cxx", "c++", "h", "hh", "hpp", "hxx", "h++", "ipp", "inl", "tcc", "tpp",
];

/// The specifiers that declare a type with a body.
const CLASSES: &[&str] = &[
    "class_specifier",
    "struct_specifier",
    "union_specifier",
    "enum_specifier",
];

/// The nodes a namespace's or a class's declarations are written in that
/// hold declarations of the same scope.
const THROUGH: &[&str] = &[
    "preproc_if",
    "preproc_ifdef",
    "preproc_else",
    "preproc_elif",
    "preproc_elifdef",
    "linkage_specification",
    "declaration_list",
];

/// The declarator nodes a function's name is found under.
const WRAPPERS: &[&str] = &[
    "array_declarator",
    "pointer_declarator",
    "reference_declarator",
    "parenthesized_declarator",
    "attributed_declarator",
];

/// The nodes a function's name is written as.
const NAMES: &[&str] = &[
    "identifier",
    "field_identifier",
    "qualified_identifier",
    "destructor_name",
    "operator_name",
    "operator_cast",
    "template_function",
    "template_method",
];

/// What a function's parameter list holds a parameter as: one named or
/// not, one with a default value, a parameter pack, and C's `...`, which
/// names none but takes a place.
pub(crate) const PARAMETERS: &[&str] = &[
    "parameter_declaration",
    "optional_parameter_declaration",
    "variadic_parameter_declaration",
    "variadic_parameter",
];

/// C and C++, named in the form scip-clang writes.
#[derive(Debug, Clone, Copy, Default)]
pub struct Cpp;

impl Language for Cpp {
    fn name(&self) -> &str {
        "C and C++"
    }

    /// A file of any of its extensions, in any case: `.C` and `.H`, which
    /// some C++ projects use, are read with C++'s grammar.
    fn claims(&self, path: &RepoPath) -> bool {
        extension(path.as_str()).is_some_and(|extension| {
            let extension = extension.to_ascii_lowercase();
            extension == C_EXTENSION || CPP_EXTENSIONS.contains(&extension.as_str())
        })
    }

    fn parser(&self) -> &str {
        CPP_PARSER
    }

    fn manifests(&self) -> &'static [Manifest] {
        &[]
    }

    /// The file's path is its module: the anonymous namespace of a file is
    /// named by it, so one source at two paths reads into two sets of parts.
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

    fn indexer(&self) -> Option<Indexer> {
        Some(compile::SCIP_CLANG)
    }

    /// scip-clang names a function by a hash of its type, and a type in a
    /// namespace a macro opens by namespaces the text does not show.
    fn joins_by_place(&self) -> bool {
        true
    }

    /// A function's or a type's part is the one of its name, a template's
    /// arguments taken off it: `` `Box<T>` `` is the constructor `Box`.
    fn defined_as(&self, symbol: &Symbol) -> Option<String> {
        match symbol.descriptors().last() {
            Descriptor::Method { name, .. } | Descriptor::Type(name) => {
                Some(untemplated(name.as_str()).to_owned())
            }
            _ => None,
        }
    }

    /// scip-clang names each file it reads as a namespace, `` `<file>/<path>`/ ``,
    /// written where an `#include` names it, and a macro by where it is
    /// defined, `` `<path>:<line>:<column>`! ``.
    fn file_named(&self, symbol: &Symbol) -> Option<(RepoPath, LinkKind)> {
        let descriptors = symbol.descriptors();
        match (descriptors.len(), descriptors.last()) {
            (1, Descriptor::Namespace(name)) => {
                let path = name.as_str().strip_prefix(FILE)?;
                Some((RepoPath::new(path).ok()?, LinkKind::Imports))
            }
            (1, Descriptor::Macro(name)) => {
                let (rest, _column) = name.as_str().rsplit_once(':')?;
                let (path, _line) = rest.rsplit_once(':')?;
                Some((RepoPath::new(path).ok()?, LinkKind::References))
            }
            _ => None,
        }
    }

    /// scip-clang names a prototype where it names a call.
    fn declared_outside_functions(&self, symbol: &Symbol) -> bool {
        matches!(symbol.descriptors().last(), Descriptor::Method { .. })
    }

    /// scip-clang names the system's headers' declarations in the package
    /// `.` too, as `std/__1/vector#`, so a name no file it read defines is
    /// none of the repository's — but a member a type of the repository's
    /// has unwritten, such as a constructor the compiler declares.
    fn guessed(&self, symbol: &Symbol, defined: &dyn Fn(&Symbol) -> bool) -> bool {
        undefined(symbol, PACKAGE, defined)
    }
}

/// `name` without the template arguments scip-clang writes after a
/// constructor's or a destructor's name, an operator's left whole.
fn untemplated(name: &str) -> &str {
    if name.starts_with("operator") {
        return name;
    }
    name.split('<').next().unwrap_or(name)
}

/// The extension of `path`'s file name, where it has one after a name.
fn extension(path: &str) -> Option<&str> {
    let name = path.rsplit('/').next()?;
    let (stem, extension) = name.rsplit_once('.')?;
    (!stem.is_empty()).then_some(extension)
}

fn read(source: &str, path: &str, reading: Reading) -> Result<FileItems, SyntaxError> {
    if source.len() > LARGEST {
        return Err(SyntaxError::TooLarge);
    }
    let grammar: tree_sitter::Language = match extension(path) {
        Some(C_EXTENSION) => tree_sitter_c::LANGUAGE.into(),
        _ => tree_sitter_cpp::LANGUAGE.into(),
    };
    let mut parser = Parser::new();
    parser
        .set_language(&grammar)
        .map_err(|_| SyntaxError::Parser)?;
    let tree = crate::parsing::parsed(&mut parser, source)?;
    let root = tree.root_node();
    let mut reader = Reader {
        grammar: &CPP,
        source: source.as_bytes(),
        anonymous: Name::new(&format!("$anonymous_namespace_{path}")).ok(),
        namespaces: namespaces(root, source.as_bytes()),
        items: Vec::new(),
        seen: BTreeSet::new(),
        overloads: HashMap::new(),
        duplicates: Vec::new(),
        unnamed: 0,
        parameters: Vec::new(),
        whole: reading == Reading::Whole,
    };
    reader.scope(
        root,
        &Owner {
            descriptors: &[],
            symbol: None,
            in_class: false,
        },
    );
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
    let calls = if reading == Reading::Whole {
        parameter::calls_in(root, source.as_bytes(), call)
    } else {
        Vec::new()
    };
    Ok(FileItems {
        package: PACKAGE.to_owned(),
        module: vec![path.to_owned()],
        items,
        references: Vec::new(),
        surface,
        duplicates,
        unnamed,
        endpoints: Vec::new(),
        parameters: Some(parameters),
        calls,
    })
}

/// The names of the namespaces the file opens, anywhere in it: a name a
/// definition outside its class is qualified with is read as a namespace
/// where it is one of these.
fn namespaces(root: Node<'_>, source: &[u8]) -> HashSet<String> {
    let mut names = HashSet::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "namespace_identifier"
            && node
                .parent()
                .is_some_and(|parent| parent.kind() != "qualified_identifier")
            && let Some(text) = text(source, node)
        {
            names.insert(text.to_owned());
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor).filter(|child| {
            matches!(
                child.kind(),
                "namespace_definition" | "nested_namespace_specifier" | "namespace_identifier"
            ) || THROUGH.contains(&child.kind())
                || child.kind() == "translation_unit"
        }));
    }
    names
}

fn text<'s>(source: &'s [u8], node: Node<'_>) -> Option<&'s str> {
    std::str::from_utf8(source.get(node.byte_range())?).ok()
}

struct Reader<'a> {
    grammar: &'a Grammar<'a>,
    source: &'a [u8],
    /// The anonymous namespace of the file, where its path makes a name.
    anonymous: Option<Name>,
    namespaces: HashSet<String>,
    items: Vec<Item>,
    seen: BTreeSet<Symbol>,
    /// How many functions of each name each scope has had, by the scope's
    /// descriptors and the name.
    overloads: HashMap<(Vec<Descriptor>, String), usize>,
    duplicates: Vec<Symbol>,
    unnamed: usize,
    parameters: Vec<Parameter>,
    /// Whether the uses of each parameter in its function are read.
    whole: bool,
}

/// Where a declaration is written: the descriptors of what holds it, the
/// part that does, if a part does, and whether that is a class.
struct Owner<'o> {
    descriptors: &'o [Descriptor],
    symbol: Option<&'o Symbol>,
    in_class: bool,
}

/// One declaration to read: the node its span is read from, which a
/// template's parameters are in, and the declaration itself.
#[derive(Clone, Copy)]
struct Declared<'t> {
    span: Node<'t>,
    inner: Node<'t>,
}

impl Reader<'_> {
    /// Reads the declarations written in `container`, through the
    /// preprocessor's conditions and `extern "C"` blocks, in the order
    /// written. The conditions are walked with a stack of their own, so a
    /// file of thousands of nested `#if`s is read, not recursed into.
    fn scope(&mut self, container: Node<'_>, owner: &Owner<'_>) {
        let mut frames: Vec<(Vec<Node<'_>>, usize)> = vec![(children(container), 0)];
        while let Some((siblings, at)) = frames.pop() {
            let Some(&node) = siblings.get(at) else {
                continue;
            };
            if THROUGH.contains(&node.kind()) {
                let inner = match node.child_by_field_name("body") {
                    Some(body) if body.kind() == "declaration_list" => children(body),
                    Some(body) => vec![body],
                    None => children(node),
                };
                frames.push((siblings, at.saturating_add(1)));
                frames.push((inner, 0));
                continue;
            }
            self.entry(&siblings, at, owner);
            frames.push((siblings, at.saturating_add(1)));
        }
    }

    /// Reads the declaration `at` among `siblings`.
    fn entry(&mut self, siblings: &[Node<'_>], at: usize, owner: &Owner<'_>) {
        let Some(&node) = siblings.get(at) else {
            return;
        };
        let declared = Declared {
            span: node,
            inner: templated(node),
        };
        match declared.inner.kind() {
            "namespace_definition" if !owner.in_class => self.namespace(declared.inner, owner),
            "function_definition" => self.function(siblings, at, declared, owner),
            kind if CLASSES.contains(&kind) => {
                self.class(siblings, at, declared, declared.inner, owner)
            }
            "declaration" | "field_declaration" => {
                if let Some(class) = declared
                    .inner
                    .child_by_field_name("type")
                    .filter(|class| CLASSES.contains(&class.kind()))
                {
                    self.class(siblings, at, declared, class, owner);
                } else if owner.in_class && is_declared_defined(declared.inner) {
                    self.function(siblings, at, declared, owner);
                }
            }
            "type_definition" => self.typedef(siblings, at, declared, owner),
            "alias_declaration" => {
                let named = declared.inner.child_by_field_name("name");
                if let Some(name) = self.name_of(named) {
                    self.add_type(siblings, at, declared, (named, None), name, owner);
                }
            }
            _ => {}
        }
    }

    /// Reads a namespace's body under its names, or under the file's
    /// anonymous namespace where it has none.
    fn namespace(&mut self, node: Node<'_>, owner: &Owner<'_>) {
        let Some(body) = node.child_by_field_name("body") else {
            return;
        };
        let mut descriptors = owner.descriptors.to_vec();
        match node.child_by_field_name("name") {
            Some(name) => {
                let mut cursor = name.walk();
                let parts: Vec<Node<'_>> = match name.kind() {
                    "nested_namespace_specifier" => name
                        .named_children(&mut cursor)
                        .filter(|part| part.kind() == "namespace_identifier")
                        .collect(),
                    _ => vec![name],
                };
                for part in parts {
                    let Some(part) = text(self.source, part).and_then(|part| Name::new(part).ok())
                    else {
                        self.unnamed = self.unnamed.saturating_add(1);
                        return;
                    };
                    descriptors.push(Descriptor::Namespace(part));
                }
            }
            None => match self.anonymous.clone() {
                Some(anonymous)
                    if !descriptors.contains(&Descriptor::Namespace(anonymous.clone())) =>
                {
                    descriptors.push(Descriptor::Namespace(anonymous));
                }
                Some(_) => {}
                None => {
                    self.unnamed = self.unnamed.saturating_add(1);
                    return;
                }
            },
        }
        // A namespace nested past what a symbol holds names no part, and
        // each part would copy every name to find that out.
        if descriptors.len() >= DEEPEST {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        }
        self.scope(
            body,
            &Owner {
                descriptors: &descriptors,
                symbol: owner.symbol,
                in_class: false,
            },
        );
    }

    /// Reads a class, struct, union or enum written with a body, and the
    /// members of all but an enum.
    fn class(
        &mut self,
        siblings: &[Node<'_>],
        at: usize,
        declared: Declared<'_>,
        class: Node<'_>,
        owner: &Owner<'_>,
    ) {
        let Some(body) = class.child_by_field_name("body") else {
            return;
        };
        // A class with no name, as a `typedef`'s often is, is no part, and
        // no name was lost.
        let Some(named) = class.child_by_field_name("name") else {
            return;
        };
        let Some((scope, name)) = self.class_name(Some(named)) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let mut prefix = owner.descriptors.to_vec();
        prefix.extend(scope);
        let held = Owner {
            descriptors: &prefix,
            symbol: owner.symbol,
            in_class: owner.in_class,
        };
        let Some((descriptors, symbol)) = self.add_type(
            siblings,
            at,
            declared,
            (Some(named), Some(body)),
            name,
            &held,
        ) else {
            return;
        };
        if class.kind() == "enum_specifier" || descriptors.len() >= DEEPEST {
            return;
        }
        self.scope(
            body,
            &Owner {
                descriptors: &descriptors,
                symbol: Some(&symbol),
                in_class: true,
            },
        );
    }

    /// A class's name, with the names a definition outside its scope is
    /// qualified with: a specialization's is its template's.
    fn class_name(&self, node: Option<Node<'_>>) -> Option<(Vec<Descriptor>, Name)> {
        let node = node?;
        match node.kind() {
            "qualified_identifier" => self.qualified(node),
            "template_type" => self
                .name_of(node.child_by_field_name("name"))
                .map(|name| (Vec::new(), name)),
            _ => self.name_of(Some(node)).map(|name| (Vec::new(), name)),
        }
    }

    /// Reads a `typedef`: the type it declares with a body, where it does,
    /// then each name it gives.
    fn typedef(
        &mut self,
        siblings: &[Node<'_>],
        at: usize,
        declared: Declared<'_>,
        owner: &Owner<'_>,
    ) {
        if let Some(class) = declared
            .inner
            .child_by_field_name("type")
            .filter(|class| CLASSES.contains(&class.kind()))
        {
            self.class(siblings, at, declared, class, owner);
        }
        let mut cursor = declared.inner.walk();
        let declarators: Vec<Node<'_>> = declared
            .inner
            .children_by_field_name("declarator", &mut cursor)
            .collect();
        for declarator in declarators {
            let named = typedef_name(declarator);
            match self.name_of(named) {
                Some(name) => {
                    self.add_type(siblings, at, declared, (named, None), name, owner);
                }
                None => self.unnamed = self.unnamed.saturating_add(1),
            }
        }
    }

    /// Keeps a type named `name` in `owner`, its name written as the first
    /// of `written` and its body the second; its descriptors and symbol,
    /// where it was kept.
    fn add_type(
        &mut self,
        siblings: &[Node<'_>],
        at: usize,
        declared: Declared<'_>,
        written: (Option<Node<'_>>, Option<Node<'_>>),
        name: Name,
        owner: &Owner<'_>,
    ) -> Option<(Vec<Descriptor>, Symbol)> {
        let (named, body) = written;
        let mut descriptors = owner.descriptors.to_vec();
        descriptors.push(Descriptor::Type(name));
        let first = comments_above(self.grammar, siblings, at).unwrap_or(declared.span);
        let symbol = self.add(
            &descriptors,
            Written {
                span: declared.span,
                first,
                name: named,
                body,
            },
            NodeKind::Type,
            owner.symbol.filter(|_| owner.in_class),
        )?;
        Some((descriptors, symbol))
    }

    /// Reads a function's definition, or a method's declaration as `= 0`.
    fn function(
        &mut self,
        siblings: &[Node<'_>],
        at: usize,
        declared: Declared<'_>,
        owner: &Owner<'_>,
    ) {
        let Some(name_node) = function_name(declared.inner) else {
            return;
        };
        let Some((scope, name)) = self.function_name(name_node) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let outside = !scope.is_empty();
        let mut descriptors = owner.descriptors.to_vec();
        if !owner.in_class
            && !outside
            && self.is_static(declared)
            && let Some(anonymous) = self.anonymous.clone()
            && !descriptors.contains(&Descriptor::Namespace(anonymous.clone()))
        {
            descriptors.push(Descriptor::Namespace(anonymous));
        }
        descriptors.extend(scope);
        if descriptors.len() >= DEEPEST {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        }
        let count = self
            .overloads
            .entry((descriptors.clone(), name.as_str().to_owned()))
            .or_default();
        let disambiguator = match *count {
            0 => None,
            more => Name::new(&format!("+{more}")).ok(),
        };
        *count = count.saturating_add(1);
        descriptors.push(Descriptor::Method {
            name,
            disambiguator,
        });
        let first = comments_above(self.grammar, siblings, at).unwrap_or(declared.span);
        let parent = owner.symbol.filter(|_| owner.in_class && !outside);
        let added = self.add(
            &descriptors,
            Written {
                span: declared.span,
                first,
                name: Some(name_node),
                body: declared.inner.child_by_field_name("body"),
            },
            NodeKind::Function,
            parent,
        );
        if let Some(symbol) = added {
            self.read_parameters(declared.inner, &symbol);
        }
    }

    /// Each parameter of the function `node` that is named, written from
    /// its type to its default value; a parameter pack takes every argument
    /// from its place on, and an unnamed parameter keeps its place. Where
    /// the file is read whole, each name in the function's body, and in a
    /// constructor's member initializers, one of them binds is a use of it.
    fn read_parameters(&mut self, node: Node<'_>, function: &Symbol) {
        let Some(list) = parameter_list(node) else {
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
        if named.is_empty() {
            return;
        }
        let mut cursor = node.walk();
        let read: Vec<Node<'_>> = node
            .children(&mut cursor)
            .filter(|child| {
                child.kind() == "field_initializer_list"
                    || node.child_by_field_name("body") == Some(*child)
            })
            .collect();
        let found: Vec<(usize, usize)> = read
            .into_iter()
            .flat_map(|part| {
                parameter::uses_in(part, self.source, &named, (&["identifier"], &[]), binds)
            })
            .collect();
        for (at, line) in found {
            if let Some(one) = self.parameters.get_mut(at) {
                one.uses.push(line);
            }
        }
    }

    /// The parameter `declared` declares, where it names one.
    fn read_parameter(&mut self, declared: Node<'_>, function: &Symbol, position: usize) {
        let Some(name) = declared
            .child_by_field_name("declarator")
            .and_then(declared_name)
        else {
            return;
        };
        let Some(written_name) = text(self.source, name) else {
            return;
        };
        let Some(symbol) = Name::new(written_name)
            .ok()
            .and_then(|name| function.child(Descriptor::Parameter(name)).ok())
        else {
            return;
        };
        let written = text(self.source, declared).unwrap_or(written_name);
        self.parameters.push(Parameter {
            symbol,
            function: function.clone(),
            position,
            receiver: false,
            rest: declared.kind() == "variadic_parameter_declaration",
            span: Span {
                first_line: declared.start_position().row.saturating_add(1),
                last_line: last_row(declared).saturating_add(1),
                bytes: declared.byte_range(),
            },
            written: parameter::bounded(&collapsed(written)),
            name: NamePlace::of(name, self.source),
            uses: Vec::new(),
        });
    }

    /// Whether a declaration is `static`, which outside a class gives it
    /// the file's linkage alone.
    fn is_static(&self, declared: Declared<'_>) -> bool {
        let mut cursor = declared.inner.walk();
        declared.inner.children(&mut cursor).any(|child| {
            child.kind() == "storage_class_specifier" && text(self.source, child) == Some("static")
        })
    }

    /// A function's name, with the names it is qualified with where it is
    /// written outside its scope.
    fn function_name(&self, node: Node<'_>) -> Option<(Vec<Descriptor>, Name)> {
        match node.kind() {
            "qualified_identifier" => self.qualified(node),
            "template_function" | "template_method" => {
                self.function_name(node.child_by_field_name("name")?)
            }
            "destructor_name" => {
                let written: String = text(self.source, node)?
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect();
                Some((Vec::new(), Name::new(&written).ok()?))
            }
            "operator_name" => Some((
                Vec::new(),
                Name::new(&operator(text(self.source, node)?)).ok()?,
            )),
            "operator_cast" => {
                let written = text(self.source, node.child_by_field_name("type")?)?;
                let written = format!("operator {}", collapsed(written));
                Some((Vec::new(), Name::new(&written).ok()?))
            }
            _ => self.name_of(Some(node)).map(|name| (Vec::new(), name)),
        }
    }

    /// A qualified name: each name before the last a namespace where the
    /// file opens one of that name and a type otherwise, a template's a
    /// type.
    fn qualified(&self, node: Node<'_>) -> Option<(Vec<Descriptor>, Name)> {
        let mut scope = Vec::new();
        let mut at = node;
        loop {
            if let Some(written) = at.child_by_field_name("scope") {
                let descriptor = match written.kind() {
                    "template_type" => {
                        Descriptor::Type(self.name_of(written.child_by_field_name("name"))?)
                    }
                    _ => {
                        let name = self.name_of(Some(written))?;
                        if self.namespaces.contains(name.as_str()) {
                            Descriptor::Namespace(name)
                        } else {
                            Descriptor::Type(name)
                        }
                    }
                };
                scope.push(descriptor);
            }
            let name = at.child_by_field_name("name")?;
            if name.kind() == "qualified_identifier" {
                at = name;
                continue;
            }
            let (inner, name) = match name.kind() {
                "template_type" => (Vec::new(), self.name_of(name.child_by_field_name("name"))?),
                _ => self.function_name(name)?,
            };
            scope.extend(inner);
            return Some((scope, name));
        }
    }

    /// The text of a name node as a name.
    fn name_of(&self, node: Option<Node<'_>>) -> Option<Name> {
        text(self.source, node?).and_then(|text| Name::new(text).ok())
    }

    /// Keeps the part `descriptors` name, written as `written`, where no
    /// part of the file has that name already; its symbol, where it was
    /// kept.
    fn add(
        &mut self,
        descriptors: &[Descriptor],
        written: Written<'_>,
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
        written: Written<'_>,
        kind: NodeKind,
        parent: Option<Symbol>,
        symbol: Symbol,
    ) -> Item {
        let node = written.span;
        let signature_end = written
            .body
            .map_or(node.end_byte(), |body| body.start_byte());
        let signature = self
            .source
            .get(node.start_byte()..signature_end)
            .map(|text| String::from_utf8_lossy(text).trim().to_owned())
            .unwrap_or_default();
        let mut hasher = Hasher::new();
        let unhashed: Vec<Node<'_>> = written.name.into_iter().chain(written.body).collect();
        feed(&mut hasher, self.grammar, self.source, node, &unhashed);
        let body_hash = written.body.map(|body| {
            let mut hasher = Hasher::new();
            feed(&mut hasher, self.grammar, self.source, body, &[]);
            hasher.finish()
        });
        Item {
            symbol,
            kind,
            parent,
            span: Span {
                first_line: written.first.start_position().row.saturating_add(1),
                last_line: last_row(node).saturating_add(1),
                bytes: written.first.start_byte()..node.end_byte(),
            },
            signature,
            signature_hash: hasher.finish(),
            body_hash,
            surface_hash: None,
        }
    }

    /// The hash of what a file including this one can use: each
    /// declaration outside a function's body, its functions' bodies left
    /// out, but none `static` and nothing in an anonymous namespace, each
    /// ended by a mark.
    fn surface(&self, root: Node<'_>) -> Sha256 {
        let mut hasher = Hasher::new();
        let mut stack = vec![root];
        let mut declarations = Vec::new();
        while let Some(node) = stack.pop() {
            for child in children(node).into_iter().rev() {
                match child.kind() {
                    "namespace_definition" => {
                        if child.child_by_field_name("name").is_some()
                            && let Some(body) = child.child_by_field_name("body")
                        {
                            stack.push(body);
                        }
                    }
                    kind if THROUGH.contains(&kind) => match child.child_by_field_name("body") {
                        Some(body) => stack.push(body),
                        None => stack.push(child),
                    },
                    "comment" | "preproc_include" | "ERROR" => {}
                    _ if self.is_static(Declared {
                        span: child,
                        inner: templated(child),
                    }) => {}
                    _ if child.is_named() => declarations.push(child),
                    _ => {}
                }
            }
            // A container's declarations were gathered last first; those of
            // the containers it holds are fed after its own.
            declarations.reverse();
            for declaration in declarations.drain(..) {
                feed(
                    &mut hasher,
                    self.grammar,
                    self.source,
                    declaration,
                    &bodies(declaration),
                );
                hasher.update(&[1]);
            }
        }
        hasher.finish()
    }
}

/// Where a part is written: the node its span ends with, the node it starts
/// with, its name, and its body.
#[derive(Clone, Copy)]
struct Written<'t> {
    span: Node<'t>,
    first: Node<'t>,
    name: Option<Node<'t>>,
    body: Option<Node<'t>>,
}

fn children(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

/// What a template declares, through any templates it is in: the
/// declaration itself where it is none.
fn templated(node: Node<'_>) -> Node<'_> {
    let mut at = node;
    while at.kind() == "template_declaration" {
        let mut cursor = at.walk();
        let Some(inner) = at
            .named_children(&mut cursor)
            .filter(|child| child.kind() != "template_parameter_list" && child.kind() != "comment")
            .last()
        else {
            break;
        };
        at = inner;
    }
    at
}

/// Whether a member is declared `= 0`, `= default` or `= delete`, which
/// scip-clang defines where it is declared.
fn is_declared_defined(node: Node<'_>) -> bool {
    if function_name(node).is_none() {
        return false;
    }
    let mut cursor = node.walk();
    node.children(&mut cursor).any(|child| {
        matches!(
            child.kind(),
            "default_method_clause" | "delete_method_clause"
        ) || (node.child_by_field_name("default_value") == Some(child))
    })
}

/// The node a function's name is written as: the declarator of the
/// innermost function declarator whose declarator is a name, so that a
/// function returning a pointer to a function is named, not its return.
pub(crate) fn function_name(node: Node<'_>) -> Option<Node<'_>> {
    let mut at = node.child_by_field_name("declarator")?;
    let mut found = None;
    loop {
        match at.kind() {
            "function_declarator" => {
                let inner = at.child_by_field_name("declarator")?;
                if NAMES.contains(&inner.kind()) {
                    found = Some(inner);
                }
                at = inner;
            }
            "operator_cast" => return Some(at),
            kind if WRAPPERS.contains(&kind) => {
                let mut cursor = at.walk();
                let inner = at.child_by_field_name("declarator").or_else(|| {
                    at.named_children(&mut cursor)
                        .find(|child| child.kind() != "type_qualifier")
                });
                at = inner?;
            }
            _ => return found,
        }
    }
}

/// The parameter list of the innermost function declarator whose
/// declarator is a name, as [`function_name`] finds the name.
pub(crate) fn parameter_list(node: Node<'_>) -> Option<Node<'_>> {
    let mut at = node.child_by_field_name("declarator")?;
    let mut found = None;
    loop {
        match at.kind() {
            "function_declarator" => {
                let inner = at.child_by_field_name("declarator")?;
                if NAMES.contains(&inner.kind()) {
                    found = at.child_by_field_name("parameters");
                }
                at = inner;
            }
            kind if WRAPPERS.contains(&kind) => {
                let mut cursor = at.walk();
                let inner = at.child_by_field_name("declarator").or_else(|| {
                    at.named_children(&mut cursor)
                        .find(|child| child.kind() != "type_qualifier")
                });
                at = inner?;
            }
            _ => return found,
        }
    }
}

/// The name a parameter's declarator declares, under any pointer,
/// reference, array, function or pack declarator; none where it is
/// abstract, as in `int (*)(int)`.
pub(crate) fn declared_name(node: Node<'_>) -> Option<Node<'_>> {
    let mut at = node;
    loop {
        match at.kind() {
            "identifier" => return Some(at),
            "function_declarator" | "variadic_declarator" => {}
            kind if WRAPPERS.contains(&kind) => {}
            _ => return None,
        }
        let mut cursor = at.walk();
        let inner = at.child_by_field_name("declarator").or_else(|| {
            at.named_children(&mut cursor)
                .find(|child| child.kind() != "type_qualifier")
        });
        at = inner?;
    }
}

/// Whether the name `node` binds a value rather than uses one: a variable,
/// a lambda's parameter or a structured binding declared, the name a
/// range-`for` declares, or a name another qualifies, as `std::size` is.
pub(crate) fn binds((node, parent, _): parameter::Placed<'_>) -> bool {
    let Some(parent) = parent else {
        return false;
    };
    match parent.kind() {
        "qualified_identifier" | "template_function" => {
            parent.child_by_field_name("name") == Some(node)
        }
        "declaration"
        | "init_declarator"
        | "parameter_declaration"
        | "optional_parameter_declaration"
        | "for_range_loop"
        | "function_declarator"
        | "pointer_declarator"
        | "array_declarator"
        | "parenthesized_declarator"
        | "attributed_declarator" => parent.child_by_field_name("declarator") == Some(node),
        "reference_declarator" | "variadic_declarator" | "structured_binding_declarator" => true,
        _ => false,
    }
}

/// The call `node` is, beside where the name it calls starts: a function by
/// its name or the names qualifying it, a method on a value, or a class's
/// constructor by `new` or by a variable declared with arguments, as
/// `geo::Square square(3)` is.
fn call(node: Node<'_>, source: &[u8]) -> Option<(usize, Call)> {
    let (name, receiver, arguments) = match node.kind() {
        "call_expression" => {
            let (name, receiver) = callee(node.child_by_field_name("function")?)?;
            (name, receiver, node.child_by_field_name("arguments"))
        }
        "new_expression" => (
            type_name(node.child_by_field_name("type")?)?,
            false,
            node.child_by_field_name("arguments"),
        ),
        "init_declarator" => {
            let arguments = node
                .child_by_field_name("value")
                .filter(|value| value.kind() == "argument_list")?;
            let declaration = node
                .parent()
                .filter(|above| above.kind() == "declaration")?;
            (
                type_name(declaration.child_by_field_name("type")?)?,
                false,
                Some(arguments),
            )
        }
        _ => return None,
    };
    let arguments = arguments
        .filter(|list| list.kind() == "argument_list")
        .map_or_else(Vec::new, |list| {
            parameter::arguments_in(
                list,
                |kind| CPP.comments.contains(&kind),
                |_| Argument::Positional,
            )
        });
    Some((
        name.start_byte(),
        Call {
            line: name.start_position().row.saturating_add(1),
            name: text(source, name)?.to_owned(),
            receiver,
            arguments,
        },
    ))
}

/// The name a call's function is written as, and whether it is a method
/// on a value.
fn callee(function: Node<'_>) -> Option<(Node<'_>, bool)> {
    match function.kind() {
        "identifier" => Some((function, false)),
        "template_function" => Some((function.child_by_field_name("name")?, false)),
        "qualified_identifier" => {
            callee(function.child_by_field_name("name")?).map(|(name, _)| (name, false))
        }
        "field_expression" => {
            let field = function.child_by_field_name("field")?;
            let name = match field.kind() {
                "template_method" => field.child_by_field_name("name")?,
                _ => field,
            };
            Some((name, true))
        }
        _ => None,
    }
}

/// The name of the class a type is written as, through the names
/// qualifying it and its template's arguments.
fn type_name(node: Node<'_>) -> Option<Node<'_>> {
    match node.kind() {
        "type_identifier" => Some(node),
        "qualified_identifier" => type_name(node.child_by_field_name("name")?),
        "template_type" => type_name(node.child_by_field_name("name")?),
        _ => None,
    }
}

/// The name a `typedef` declarator gives: its type identifier, under any
/// pointer, array or function declarator.
fn typedef_name(node: Node<'_>) -> Option<Node<'_>> {
    let mut at = node;
    loop {
        if at.kind() == "type_identifier" {
            return Some(at);
        }
        let mut cursor = at.walk();
        let inner = at.child_by_field_name("declarator").or_else(|| {
            at.named_children(&mut cursor)
                .find(|child| child.kind() != "type_qualifier")
        });
        at = inner?;
    }
}

/// An operator's name as scip-clang writes it: `operator` and its symbol
/// with no space, or one space before a word, as in `operator new`.
fn operator(written: &str) -> String {
    let rest = written
        .trim()
        .strip_prefix("operator")
        .unwrap_or(written)
        .trim();
    if rest.starts_with(|c: char| c.is_alphabetic() || c == '_') {
        format!("operator {}", collapsed(rest))
    } else {
        let symbol: String = rest.chars().filter(|c| !c.is_whitespace()).collect();
        format!("operator{symbol}")
    }
}

/// `written` with each run of spacing one space.
fn collapsed(written: &str) -> String {
    written.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The bodies of the functions defined in `node`, in the order written and
/// none inside another, which a surface leaves out.
fn bodies(node: Node<'_>) -> Vec<Node<'_>> {
    let mut found = Vec::new();
    let mut stack = vec![node];
    while let Some(at) = stack.pop() {
        if at.kind() == "function_definition"
            && let Some(body) = at.child_by_field_name("body")
        {
            found.push(body);
            continue;
        }
        let mut cursor = at.walk();
        let inner: Vec<Node<'_>> = at.named_children(&mut cursor).collect();
        stack.extend(inner.into_iter().rev());
    }
    found
}
