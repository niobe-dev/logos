// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! C# files, read with tree-sitter's C# grammar.
//!
//! A part is named in the form scip-dotnet 0.2.16 writes, in the package `.`
//! of the manager `nuget`, but by every namespace it is declared in, where
//! scip-dotnet writes the innermost alone: `Geo.Shapes.Square` is
//! `Geo/Shapes/Square#` here and `Shapes/Square#` there. A namespace is no
//! part but a prefix of the parts declared in it, whether it opens a block
//! or the rest of the file, as one namespace is written in many files; a
//! type in no namespace has none. A class, struct, interface, enum, record
//! and delegate are each a type, under the type they are written in, a
//! generic named with its type parameters, `` `Pair<T>` ``, where scip-dotnet
//! names it and a type of its name apart from it alike. A method, a
//! constructor (`.ctor`, `.cctor` where it is static), a finalizer
//! (`Finalize`), an operator and a conversion (by the names .NET gives them,
//! `op_Addition`, `op_Implicit`), a property, an indexer (`this[]`) and an
//! event written with accessors are each a part of the type they are in; of
//! two methods or indexers of one name in one type, the second is `(+1)`, the
//! third `(+2)`, in the order written. A method implementing an
//! interface's explicitly is named by the interface as written, then its
//! own name, `` `IShape.Area`() ``. The members of a C# 14 `extension`
//! block are the class's it is written in. A field, a constant, an enum's
//! member and an event declared as a field are no parts, nor is a local
//! function or a statement at the top of a file, so a use of one joins to
//! what holds it.
//!
//! A type declared `partial` in two files is a part of each; the tree keeps
//! the first, and a member of the second is held by its file. Written twice
//! in one file, its second part is a duplicate, its members with it.
//!
//! A part's span runs from the comments directly above it to its last line;
//! its attributes are written in it. A file's surface is what another file
//! of its assembly can use: each type that is neither `private` nor
//! `file`, and in it each member that is not private — a class's, struct's
//! or record's member with no modifier is, an interface's and an enum's is
//! not — fields by their types and names and not their values, methods by
//! their signatures and not their bodies; and its `global using`s.
//!
//! Each parameter of a method, constructor, operator or indexer is a part
//! under it, written from its modifiers to its default value, an extension
//! method's `this` its receiver and a `params` array every argument from
//! its place on; a primary constructor is no part, so its parameters are
//! none. Read whole, the names in its body and a constructor's initializer
//! it binds are its uses, and each call by a name or on a value is kept
//! with its arguments, so a call the compiler resolves passes its values to
//! the parameters they bind. A constructor called is not kept: scip-dotnet
//! names such a call by its type alone.
//!
//! scip-dotnet names a type by its innermost namespace alone and a generic
//! by its name alone, so the compiler tier joins its symbols to the parts of
//! their names defined where it defines them rather than by symbol, as it
//! does C++'s; `compile.rs` is how it is run.

use std::collections::{BTreeSet, HashMap};

use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::symbol::{DEEPEST, Descriptor, Name};
use niobe_logos_core::{NodeKind, NonEmpty, RepoPath, Sha256, Symbol};
use tree_sitter::{Node, Parser};

use crate::grammar::{CSHARP, Grammar};
use crate::language::{Indexer, Language, Reading, undefined};
use crate::parameter::{self, Argument, Call, NamePlace, Parameter};
use crate::tokens::{comments_above, feed, last_row};
use crate::{FileItems, Item, LARGEST, Manifest, Place, Span, Surroundings, SyntaxError};

mod compile;

/// The version of what [`CSharp`] reads a file into: an index keys every
/// C# store by it, so raising it has every C# file read again.
pub const CSHARP_PARSER: &str = "csharp/3";

/// The package manager a C# symbol names.
const MANAGER: &str = "nuget";

/// The package every part of the repository's own is in, as scip-dotnet
/// names it: SCIP's mark for an empty field.
const PACKAGE: &str = ".";

/// The declarations that are types.
const TYPES: &[&str] = &[
    "class_declaration",
    "struct_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "delegate_declaration",
    "union_declaration",
];

/// The declarations that hold more declarations and are no part.
const NAMESPACES: &[&str] = &["namespace_declaration", "file_scoped_namespace_declaration"];

/// The names .NET gives an operator, by its token and how many operands
/// it takes; a unary and a binary one share none but `+` and `-`.
const OPERATORS: &[(&str, usize, &str)] = &[
    ("+", 1, "op_UnaryPlus"),
    ("-", 1, "op_UnaryNegation"),
    ("!", 1, "op_LogicalNot"),
    ("~", 1, "op_OnesComplement"),
    ("++", 1, "op_Increment"),
    ("--", 1, "op_Decrement"),
    ("true", 1, "op_True"),
    ("false", 1, "op_False"),
    ("+", 2, "op_Addition"),
    ("-", 2, "op_Subtraction"),
    ("*", 2, "op_Multiply"),
    ("/", 2, "op_Division"),
    ("%", 2, "op_Modulus"),
    ("&", 2, "op_BitwiseAnd"),
    ("|", 2, "op_BitwiseOr"),
    ("^", 2, "op_ExclusiveOr"),
    ("<<", 2, "op_LeftShift"),
    (">>", 2, "op_RightShift"),
    (">>>", 2, "op_UnsignedRightShift"),
    ("==", 2, "op_Equality"),
    ("!=", 2, "op_Inequality"),
    ("<", 2, "op_LessThan"),
    (">", 2, "op_GreaterThan"),
    ("<=", 2, "op_LessThanOrEqual"),
    (">=", 2, "op_GreaterThanOrEqual"),
    ("+=", 1, "op_AdditionAssignment"),
    ("-=", 1, "op_SubtractionAssignment"),
    ("*=", 1, "op_MultiplicationAssignment"),
    ("/=", 1, "op_DivisionAssignment"),
    ("%=", 1, "op_ModulusAssignment"),
    ("&=", 1, "op_BitwiseAndAssignment"),
    ("|=", 1, "op_BitwiseOrAssignment"),
    ("^=", 1, "op_ExclusiveOrAssignment"),
    ("<<=", 1, "op_LeftShiftAssignment"),
    (">>=", 1, "op_RightShiftAssignment"),
    (">>>=", 1, "op_UnsignedRightShiftAssignment"),
    ("++", 0, "op_IncrementAssignment"),
    ("--", 0, "op_DecrementAssignment"),
];

/// C#, named as scip-dotnet names its parts but by every namespace.
#[derive(Debug, Clone, Copy, Default)]
pub struct CSharp;

impl Language for CSharp {
    fn name(&self) -> &str {
        "C#"
    }

    fn claims(&self, path: &RepoPath) -> bool {
        path.as_str().ends_with(".cs")
    }

    fn parser(&self) -> &str {
        CSHARP_PARSER
    }

    fn manifests(&self) -> &'static [Manifest] {
        &[]
    }

    /// A C# file is placed by nothing but what it declares, its namespaces
    /// being written in it.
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
        Some(compile::SCIP_DOTNET)
    }

    /// scip-dotnet names a type by the innermost namespace it is declared
    /// in alone, and a generic by its name alone, so its symbols are
    /// joined by where it defines them.
    fn joins_by_place(&self) -> bool {
        true
    }

    /// A type's, a method's and a property's part is the one of its name;
    /// a field, an enum member or a parameter makes none. A generic's part
    /// is named with its type parameters, `Pair<T>`, where scip-dotnet
    /// names it `Pair`, so it joins the narrowest part holding it: the
    /// generic, which scip-dotnet names in no use, only its members.
    fn defined_as(&self, symbol: &Symbol) -> Option<String> {
        match symbol.descriptors().last() {
            Descriptor::Type(name) | Descriptor::Method { name, .. } | Descriptor::Term(name) => {
                Some(name.as_str().to_owned())
            }
            _ => None,
        }
    }

    /// scip-dotnet defines every declaration of the repository's own but
    /// the members a type has unwritten — a record's positional
    /// properties, a default constructor — which are members of a type it
    /// defines.
    fn guessed(&self, symbol: &Symbol, defined: &dyn Fn(&Symbol) -> bool) -> bool {
        undefined(symbol, PACKAGE, defined)
    }
}

fn read(source: &str, reading: Reading) -> Result<FileItems, SyntaxError> {
    if source.len() > LARGEST {
        return Err(SyntaxError::TooLarge);
    }
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .map_err(|_| SyntaxError::Parser)?;
    let tree = crate::parsing::parsed(&mut parser, source)?;
    let root = tree.root_node();
    let mut reader = Reader {
        grammar: &CSHARP,
        source: source.as_bytes(),
        items: Vec::new(),
        seen: BTreeSet::new(),
        duplicates: Vec::new(),
        unnamed: 0,
        parameters: Vec::new(),
        whole: reading == Reading::Whole,
    };
    reader.scope(root, &[]);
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
        module: Vec::new(),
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

/// A node's children, in the order written.
fn children(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

/// Whether a declaration says `modifier`.
fn says(node: Node<'_>, source: &[u8], modifier: &str) -> bool {
    children(node)
        .into_iter()
        .filter(|child| child.kind() == "modifier")
        .any(|child| source.get(child.byte_range()) == Some(modifier.as_bytes()))
}

/// The text of a node with its spacing and comments taken out, as a name
/// written over lines reads as the one name.
fn joined_text(source: &[u8], node: Node<'_>) -> Option<String> {
    let mut text = String::new();
    let mut stack = vec![node];
    while let Some(at) = stack.pop() {
        if CSHARP.is_comment(at.kind()) {
            continue;
        }
        if at.child_count() == 0 {
            text.push_str(std::str::from_utf8(source.get(at.byte_range())?).ok()?);
            continue;
        }
        let mut inner = children(at);
        inner.reverse();
        stack.extend(inner);
    }
    Some(text)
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

/// Where a member is written: the descriptors of its type, and the type's
/// part where it was kept.
struct Owner<'o> {
    descriptors: &'o [Descriptor],
    symbol: Option<&'o Symbol>,
}

impl Reader<'_> {
    /// Reads the namespaces and types written in `container`, under
    /// `prefix`, the namespaces it is in.
    fn scope(&mut self, container: Node<'_>, prefix: &[Descriptor]) {
        let siblings = children(container);
        for (at, &node) in siblings.iter().enumerate() {
            if NAMESPACES.contains(&node.kind()) {
                self.namespace(node, prefix);
            } else if TYPES.contains(&node.kind()) {
                self.declaration(&siblings, at, prefix, None);
            }
        }
    }

    /// Reads a namespace's declarations under its names: a block's in its
    /// body, a file's in itself, the rest of the file being its children.
    fn namespace(&mut self, node: Node<'_>, prefix: &[Descriptor]) {
        let mut descriptors = prefix.to_vec();
        for name in self.names(node.child_by_field_name("name")) {
            let Ok(name) = Name::new(&name) else {
                self.unnamed = self.unnamed.saturating_add(1);
                return;
            };
            descriptors.push(Descriptor::Namespace(name));
        }
        // A namespace deeper than a symbol may hold names no part, and each
        // part would copy every name to find that out.
        if descriptors.len() >= DEEPEST {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        }
        match node.child_by_field_name("body") {
            Some(body) => self.scope(body, &descriptors),
            None => self.scope(node, &descriptors),
        }
    }

    /// The identifiers a namespace's name is written with, in order.
    fn names(&self, name: Option<Node<'_>>) -> Vec<String> {
        let mut names = Vec::new();
        let mut stack: Vec<Node<'_>> = name.into_iter().collect();
        while let Some(node) = stack.pop() {
            if node.kind() == "identifier" {
                if let Some(text) = self.text(Some(node)) {
                    names.push(text);
                }
                continue;
            }
            let mut inner: Vec<Node<'_>> = {
                let mut cursor = node.walk();
                node.named_children(&mut cursor).collect()
            };
            inner.reverse();
            stack.extend(inner);
        }
        names
    }

    /// Reads the type the node `at` among `siblings` declares, and what it
    /// holds.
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
        let Some(name) = self.type_name(node) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let mut descriptors = owner.to_vec();
        descriptors.push(Descriptor::Type(name));
        let body = node.child_by_field_name("body");
        let first = comments_above(self.grammar, siblings, at).unwrap_or(node);
        let Some(symbol) = self.add(&descriptors, (node, first), body, NodeKind::Type, parent)
        else {
            return;
        };
        if let Some(body) = body.filter(|body| body.kind() == "declaration_list") {
            let mut overloads = HashMap::new();
            self.members(
                body,
                &Owner {
                    descriptors: &descriptors,
                    symbol: Some(&symbol),
                },
                &mut overloads,
            );
        }
    }

    /// Reads the members of a type's body: its types and its members, each
    /// method numbered among those of its name in the order written, an
    /// `extension` block's among its class's.
    fn members(
        &mut self,
        body: Node<'_>,
        owner: &Owner<'_>,
        overloads: &mut HashMap<String, usize>,
    ) {
        let members = children(body);
        for (at, &member) in members.iter().enumerate() {
            if TYPES.contains(&member.kind()) {
                self.declaration(&members, at, owner.descriptors, owner.symbol);
                continue;
            }
            if member.kind() == "extension_declaration" {
                for extension in children(member)
                    .into_iter()
                    .filter(|child| child.kind() == "extension_body")
                {
                    self.members(extension, owner, overloads);
                }
                continue;
            }
            let Some((called, method)) = self.member_name(member) else {
                continue;
            };
            let Ok(name) = Name::new(&called) else {
                self.unnamed = self.unnamed.saturating_add(1);
                continue;
            };
            let descriptor = match method {
                true => {
                    let count = overloads.entry(called).or_default();
                    let disambiguator = match *count {
                        0 => None,
                        more => Name::new(&format!("+{more}")).ok(),
                    };
                    *count = count.saturating_add(1);
                    Descriptor::Method {
                        name,
                        disambiguator,
                    }
                }
                false => Descriptor::Term(name),
            };
            let mut descriptors = owner.descriptors.to_vec();
            descriptors.push(descriptor);
            let first = comments_above(self.grammar, &members, at).unwrap_or(member);
            let added = self.add(
                &descriptors,
                (member, first),
                body_of(member),
                NodeKind::Function,
                owner.symbol,
            );
            if let Some(symbol) = added {
                self.read_parameters(member, &symbol);
            }
        }
    }

    /// Each parameter of the member `member`, written from its modifiers to
    /// its default value: an extension method's `this` its receiver, a
    /// `params` array every argument from its place on. Where the file is
    /// read whole, each name in the member's body, and in a constructor's
    /// initializer, one of them binds is a use of it.
    fn read_parameters(&mut self, member: Node<'_>, function: &Symbol) {
        let Some(list) = member.child_by_field_name("parameters") else {
            return;
        };
        let first = self.parameters.len();
        for (position, declared) in declared_parameters(list).into_iter().enumerate() {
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
        let read: Vec<Node<'_>> = body_of(member)
            .into_iter()
            .chain(
                children(member)
                    .into_iter()
                    .filter(|child| child.kind() == "constructor_initializer"),
            )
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

    /// The parameter `declared` declares, in `position`.
    fn read_parameter(&mut self, declared: Declared<'_>, function: &Symbol, position: usize) {
        let Some(written_name) = self.text(Some(declared.name)) else {
            return;
        };
        let Some(symbol) = Name::new(&written_name)
            .ok()
            .and_then(|name| function.child(Descriptor::Parameter(name)).ok())
        else {
            return;
        };
        let receiver = declared.from.kind() == "parameter"
            && children(declared.from).into_iter().any(|child| {
                child.kind() == "modifier" && self.text(Some(child)).as_deref() == Some("this")
            });
        let written = self
            .source
            .get(declared.from.start_byte()..declared.to.end_byte())
            .map(String::from_utf8_lossy)
            .unwrap_or_default();
        self.parameters.push(Parameter {
            symbol,
            function: function.clone(),
            position,
            receiver,
            rest: declared.rest,
            span: Span {
                first_line: declared.from.start_position().row.saturating_add(1),
                last_line: last_row(declared.to).saturating_add(1),
                bytes: declared.from.start_byte()..declared.to.end_byte(),
            },
            written: parameter::bounded(&written.split_whitespace().collect::<Vec<_>>().join(" ")),
            name: NamePlace::of(declared.name, self.source),
            uses: Vec::new(),
        });
    }

    /// The name a member's part has, and whether it is numbered among its
    /// overloads, as a method and an indexer are; none where the member is
    /// no part or has no name.
    fn member_name(&mut self, member: Node<'_>) -> Option<(String, bool)> {
        let named = |reader: &mut Self| {
            let name = reader.text(member.child_by_field_name("name"));
            if name.is_none() {
                reader.unnamed = reader.unnamed.saturating_add(1);
            }
            name
        };
        let qualified = |reader: &mut Self, name: String| match children(member)
            .into_iter()
            .find(|child| child.kind() == "explicit_interface_specifier")
            .and_then(|specifier| reader.interface(specifier))
        {
            Some(interface) => format!("{interface}.{name}"),
            None => name,
        };
        match member.kind() {
            "method_declaration" => {
                let name = named(self)?;
                Some((qualified(self, name), true))
            }
            "constructor_declaration" => {
                let name = match says(member, self.source, "static") {
                    true => ".cctor",
                    false => ".ctor",
                };
                Some((name.to_owned(), true))
            }
            "destructor_declaration" => Some(("Finalize".to_owned(), true)),
            "operator_declaration" => {
                let name = self.operator(member)?;
                Some((qualified(self, name), true))
            }
            "conversion_operator_declaration" => {
                let name = self.conversion(member);
                Some((qualified(self, name), true))
            }
            "property_declaration" | "event_declaration" => {
                let name = named(self)?;
                Some((qualified(self, name), false))
            }
            "indexer_declaration" => Some((qualified(self, "this[]".to_owned()), true)),
            _ => None,
        }
    }

    /// The interface an explicit implementation names, as written.
    fn interface(&self, specifier: Node<'_>) -> Option<String> {
        let name = children(specifier)
            .into_iter()
            .find(|child| child.is_named() && !CSHARP.is_comment(child.kind()))?;
        joined_text(self.source, name).filter(|text| !text.is_empty())
    }

    /// The name .NET gives an operator, by its token, its operands and
    /// whether it is `checked`; none for a token it names none by.
    fn operator(&mut self, member: Node<'_>) -> Option<String> {
        let token = member
            .child_by_field_name("operator")
            .and_then(|token| self.text(Some(token)));
        let operands = member
            .child_by_field_name("parameters")
            .map_or(0, |parameters| {
                children(parameters)
                    .into_iter()
                    .filter(|child| child.kind() == "parameter")
                    .count()
            });
        let named = token.and_then(|token| {
            OPERATORS
                .iter()
                .find(|(known, count, _)| *known == token && *count == operands)
                .map(|&(_, _, name)| name)
        });
        let Some(name) = named else {
            self.unnamed = self.unnamed.saturating_add(1);
            return None;
        };
        Some(self.checked(member, name))
    }

    /// The name .NET gives a conversion, by whether it is implicit and
    /// whether it is `checked`.
    fn conversion(&self, member: Node<'_>) -> String {
        let implicit = children(member)
            .into_iter()
            .any(|child| child.kind() == "implicit");
        let name = match implicit {
            true => "op_Implicit",
            false => "op_Explicit",
        };
        self.checked(member, name)
    }

    /// `name`, or its checked form where the member says `checked`.
    fn checked(&self, member: Node<'_>, name: &str) -> String {
        let checked = children(member)
            .into_iter()
            .any(|child| child.kind() == "checked");
        match (checked, name.strip_prefix("op_")) {
            (true, Some(rest)) => format!("op_Checked{rest}"),
            _ => name.to_owned(),
        }
    }

    /// Keeps the part `descriptors` name, written as `node` from `first`,
    /// where no part of the file has that name already; its symbol, where
    /// it was kept.
    fn add(
        &mut self,
        descriptors: &[Descriptor],
        (node, first): (Node<'_>, Node<'_>),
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
        let item = self.part((node, first), body, kind, parent.cloned(), symbol.clone());
        self.items.push(item);
        Some(symbol)
    }

    /// A part: its span from the comments directly above it, its signature
    /// as written, and its hashes.
    fn part(
        &self,
        (node, first): (Node<'_>, Node<'_>),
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

    /// A type's name, and a generic's type parameters after it, as
    /// `Pair<T,U>`, so a generic and a type of its name apart from it are
    /// two parts, as .NET holds them.
    fn type_name(&self, node: Node<'_>) -> Option<Name> {
        let name = self.text(node.child_by_field_name("name"))?;
        let parameters: Vec<String> = children(node)
            .into_iter()
            .filter(|child| child.kind() == "type_parameter_list")
            .flat_map(children)
            .filter(|child| child.kind() == "type_parameter")
            .filter_map(|parameter| self.text(parameter.child_by_field_name("name")))
            .collect();
        let written = match parameters.is_empty() {
            true => name,
            false => format!("{name}<{}>", parameters.join(",")),
        };
        Name::new(&written).ok()
    }

    fn text(&self, node: Option<Node<'_>>) -> Option<String> {
        let node = node?;
        let text = std::str::from_utf8(self.source.get(node.byte_range())?).ok()?;
        Some(text.to_owned())
    }

    /// The hash of what another file of the assembly can use: its
    /// `global using`s and the types it declares that are neither private
    /// nor the file's own, each under the namespaces it is in, each ended
    /// by a mark.
    fn surface(&self, root: Node<'_>) -> Sha256 {
        let mut hasher = Hasher::new();
        let mut stack = vec![root];
        while let Some(container) = stack.pop() {
            let mut inner = Vec::new();
            for node in children(container) {
                match node.kind() {
                    "using_directive"
                        if children(node).iter().any(|child| child.kind() == "global") =>
                    {
                        feed(&mut hasher, self.grammar, self.source, node, &[]);
                        hasher.update(&[1]);
                    }
                    kind if NAMESPACES.contains(&kind) => {
                        if let Some(name) = node.child_by_field_name("name") {
                            feed(&mut hasher, self.grammar, self.source, name, &[]);
                        }
                        hasher.update(&[2]);
                        inner.push(node.child_by_field_name("body").unwrap_or(node));
                    }
                    kind if TYPES.contains(&kind) => self.feed_type(&mut hasher, node, true),
                    _ => {}
                }
            }
            inner.reverse();
            stack.extend(inner);
        }
        hasher.finish()
    }

    /// Feeds a type's declaration without its body, where another file can
    /// use it, then each member of it another file can.
    fn feed_type(&self, hasher: &mut Hasher, node: Node<'_>, top: bool) {
        if !self.seen_elsewhere(node, top, false) {
            return;
        }
        let body = node.child_by_field_name("body");
        let skipped: Vec<Node<'_>> = body.into_iter().collect();
        feed(hasher, self.grammar, self.source, node, &skipped);
        hasher.update(&[1]);
        let Some(body) = body else {
            return;
        };
        let open = matches!(node.kind(), "interface_declaration" | "enum_declaration");
        self.feed_members(hasher, body, open);
    }

    /// Feeds the members of a type's body another file can use: in an
    /// interface's or an enum's, every member not declared private.
    fn feed_members(&self, hasher: &mut Hasher, body: Node<'_>, open: bool) {
        for member in children(body) {
            match member.kind() {
                "enum_member_declaration" => {
                    let values: Vec<Node<'_>> =
                        member.child_by_field_name("value").into_iter().collect();
                    feed(hasher, self.grammar, self.source, member, &values);
                    hasher.update(&[1]);
                }
                "extension_declaration" => {
                    for extension in children(member)
                        .into_iter()
                        .filter(|child| child.kind() == "extension_body")
                    {
                        let skipped: Vec<Node<'_>> = vec![extension];
                        feed(hasher, self.grammar, self.source, member, &skipped);
                        hasher.update(&[2]);
                        self.feed_members(hasher, extension, open);
                    }
                }
                kind if TYPES.contains(&kind) => self.feed_type(hasher, member, false),
                "field_declaration" | "event_field_declaration"
                    if self.seen_elsewhere(member, false, open) =>
                {
                    let values = values(member);
                    feed(hasher, self.grammar, self.source, member, &values);
                    hasher.update(&[1]);
                }
                "method_declaration"
                | "constructor_declaration"
                | "destructor_declaration"
                | "operator_declaration"
                | "conversion_operator_declaration"
                | "property_declaration"
                | "event_declaration"
                | "indexer_declaration"
                    if self.seen_elsewhere(member, false, open) =>
                {
                    // A property's initializer is its value, as a field's
                    // is, written after its accessors.
                    let skipped: Vec<Node<'_>> = body_of(member)
                        .into_iter()
                        .chain(member.child_by_field_name("value"))
                        .fold(Vec::new(), |mut skipped, node| {
                            if !skipped.contains(&node) {
                                skipped.push(node);
                            }
                            skipped
                        });
                    feed(hasher, self.grammar, self.source, member, &skipped);
                    hasher.update(&[1]);
                }
                _ => {}
            }
        }
    }

    /// Whether another file of the assembly can use a declaration: it is
    /// neither `private` nor `file`, and says how far it is seen or is a
    /// type at the top of the file or a member of an interface or an enum,
    /// which are seen unless they say otherwise.
    fn seen_elsewhere(&self, node: Node<'_>, top: bool, open: bool) -> bool {
        let modifiers: Vec<&[u8]> = children(node)
            .into_iter()
            .filter(|child| child.kind() == "modifier")
            .filter_map(|child| self.source.get(child.byte_range()))
            .collect();
        if modifiers
            .iter()
            .any(|modifier| matches!(*modifier, b"private" | b"file"))
        {
            return false;
        }
        let said = modifiers
            .iter()
            .any(|modifier| matches!(*modifier, b"public" | b"protected" | b"internal"));
        said || top || open
    }
}

/// One parameter as a parameter list writes it: from the node it starts
/// at to the node it ends at, its name, and whether it is a `params`
/// array, which the grammar writes as the list's own tokens rather than a
/// parameter.
#[derive(Clone, Copy)]
struct Declared<'t> {
    from: Node<'t>,
    to: Node<'t>,
    name: Node<'t>,
    rest: bool,
}

/// The parameters `list` declares, in the order written.
fn declared_parameters(list: Node<'_>) -> Vec<Declared<'_>> {
    let mut found = Vec::new();
    let mut params = None;
    let mut cursor = list.walk();
    if !cursor.goto_first_child() {
        return found;
    }
    loop {
        let node = cursor.node();
        match (node.kind(), cursor.field_name()) {
            ("parameter", _) => {
                if let Some(name) = node.child_by_field_name("name") {
                    found.push(Declared {
                        from: node,
                        to: node,
                        name,
                        rest: false,
                    });
                }
            }
            ("params", _) => params = Some(node),
            (_, Some("name")) => {
                if let Some(from) = params.take() {
                    found.push(Declared {
                        from,
                        to: node,
                        name: node,
                        rest: true,
                    });
                }
            }
            _ => {}
        }
        if !cursor.goto_next_sibling() {
            return found;
        }
    }
}

/// Whether the name `node` binds or names something other than a value in
/// scope: a variable, a lambda's or local function's parameter, a
/// `foreach` variable or one a pattern declares, a member reached on a
/// value, a named argument's name, a member an initializer sets, a type, or
/// a generic method's name.
fn binds((node, parent, grandparent): parameter::Placed<'_>) -> bool {
    let Some(parent) = parent else {
        return false;
    };
    let field = |name: &str| parent.child_by_field_name(name) == Some(node);
    if field("type") {
        return true;
    }
    match parent.kind() {
        "variable_declarator"
        | "parameter"
        | "parameter_list"
        | "argument"
        | "member_access_expression"
        | "member_binding_expression"
        | "declaration_expression"
        | "catch_declaration"
        | "local_function_statement" => field("name"),
        "foreach_statement" => field("left"),
        "lambda_expression" => field("parameters"),
        "single_variable_designation" | "generic_name" | "qualified_name" => true,
        "assignment_expression" => {
            field("left")
                && grandparent.is_some_and(|above| above.kind() == "initializer_expression")
        }
        _ => false,
    }
}

/// The call `node` is, beside where the name it calls starts: a method by
/// its name, generic or not, or on a value. A constructor called by `new`
/// or `this(…)` is not kept: scip-dotnet names such a call by its type
/// alone, so nothing joins its arguments to the constructor.
fn call(node: Node<'_>, source: &[u8]) -> Option<(usize, Call)> {
    if node.kind() != "invocation_expression" {
        return None;
    }
    let function = node.child_by_field_name("function")?;
    let (name, receiver) = match function.kind() {
        "identifier" => (function, false),
        "generic_name" => (generic(function)?, false),
        "member_access_expression" | "member_binding_expression" => {
            let name = function.child_by_field_name("name")?;
            let name = match name.kind() {
                "generic_name" => generic(name)?,
                _ => name,
            };
            (name, true)
        }
        _ => return None,
    };
    let arguments = node
        .child_by_field_name("arguments")
        .map_or_else(Vec::new, |list| {
            parameter::arguments_in(
                list,
                |kind| CSHARP.is_comment(kind),
                |argument| {
                    argument
                        .child_by_field_name("name")
                        .and_then(|name| std::str::from_utf8(source.get(name.byte_range())?).ok())
                        .map_or(Argument::Positional, |name| {
                            Argument::Keyword(name.to_owned())
                        })
                },
            )
        });
    let text = std::str::from_utf8(source.get(name.byte_range())?).ok()?;
    Some((
        name.start_byte(),
        Call {
            line: name.start_position().row.saturating_add(1),
            name: text.to_owned(),
            receiver,
            arguments,
        },
    ))
}

/// The name a generic name is written with, before its type arguments.
fn generic(node: Node<'_>) -> Option<Node<'_>> {
    children(node)
        .into_iter()
        .find(|child| child.kind() == "identifier")
}

/// What a member's body is: a method's block or arrow, a property's,
/// indexer's or event's accessors, or else its arrow.
fn body_of(member: Node<'_>) -> Option<Node<'_>> {
    member
        .child_by_field_name("body")
        .or_else(|| member.child_by_field_name("accessors"))
        .or_else(|| {
            member
                .child_by_field_name("value")
                .filter(|value| value.kind() == "arrow_expression_clause")
        })
}

/// The values a field's declarators give it, which its surface leaves out:
/// what each declarator holds after its `=`.
fn values(field: Node<'_>) -> Vec<Node<'_>> {
    let mut found = Vec::new();
    for declaration in children(field)
        .into_iter()
        .filter(|child| child.kind() == "variable_declaration")
    {
        for declarator in children(declaration)
            .into_iter()
            .filter(|child| child.kind() == "variable_declarator")
        {
            let mut after = false;
            for child in children(declarator) {
                if after {
                    found.push(child);
                } else if child.kind() == "=" {
                    after = true;
                }
            }
        }
    }
    found
}
