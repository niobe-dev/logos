// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The parts of a source file read from its syntax alone: a file's
//! namespaces, types and functions, each with its span and the hash of its
//! signature and body, read before any compiler has answered and for a file
//! changed since the last index.
//!
//! Each language is a [`Language`], and a [`Languages`] says which one a file
//! is read in; this build reads Rust ([`Rust`]), Python ([`Python`]),
//! TypeScript ([`TypeScript`]), JavaScript ([`JavaScript`]), the scripts of
//! Vue, Svelte and Astro components, Go ([`Go`]), Java ([`Java`]), Kotlin
//! ([`Kotlin`]), Swift ([`Swift`]), Objective-C ([`ObjectiveC`]), C and C++
//! ([`Cpp`]), C# ([`CSharp`]) and PHP ([`Php`]), the schemas of Protocol
//! Buffers ([`Protobuf`]) and GraphQL ([`GraphQl`]), the objects SQL
//! creates ([`Sql`]), the models of Prisma ([`Prisma`]), MDX documents
//! ([`Mdx`]), and each language a description adds. A part is named as
//! its language's compiler-grade indexer names it, so that the compiler
//! tier's answer joins it by name, and is found again by its hashes where
//! the two names differ.
//!
//! A file's uses of names are read with the paths each may stand for,
//! worked out from the file's imports and scope; [`resolve`] joins them
//! across a set of files to the parts they reach. Every use it joins is best
//! effort, labelled with the rule that joined it, until a compiler's answer
//! replaces it.
//!
//! A Python, TypeScript or JavaScript file's HTTP routes, served and
//! requested, are read with its parts as [`Endpoint`]s, for a request to be
//! joined to the handler another language serves it with.

mod called;
mod components;
mod cpp;
mod csharp;
mod described;
pub mod generated;
mod go;
mod grammar;
mod graphql;
mod java;
mod kotlin;
mod language;
mod layout;
mod mdx;
mod objc;
mod parameter;
mod parsing;
mod php;
mod prisma;
mod proto;
mod python;
mod reference;
mod resolve;
mod routes;
mod rust;
mod script;
mod sql;
mod stored;
mod surroundings;
mod swift;
mod template;
mod tokens;
pub mod unread;

use std::fmt;
use std::ops::Range;

use niobe_logos_core::symbol::SymbolError;
use niobe_logos_core::{NodeKind, Sha256, Symbol};

pub use components::{ASTRO_PARSER, Astro, SVELTE_PARSER, Svelte, VUE_PARSER, Vue};
pub use cpp::{CPP_PARSER, Cpp};
pub use csharp::{CSHARP_PARSER, CSharp};
pub use described::{
    Described, Description, DescriptionError, Indexing, Joins, Module, ParameterKinds,
};
pub use go::{GO_PARSER, Go};
pub use graphql::{GRAPHQL_PARSER, GraphQl};
pub use java::{JAVA_PARSER, Java};
pub use kotlin::{KOTLIN_PARSER, Kotlin};
pub use language::{
    Arguments, Before, Directory, Indexer, Invocation, Language, Languages, LanguagesError,
    Reading, Refused, WorkFile,
};
pub use layout::{Place, place};
pub use mdx::{MDX_PARSER, Mdx};
pub use objc::{MATLAB, OBJC_PARSER, ObjectiveC, objective_c};
pub use parameter::{Argument, Call, NamePlace, Parameter, WRITTEN_MOST, bound};
pub use parsing::{CHECKS_PER_KIB, HANDED_PER_BYTE};
pub use php::{PHP_PARSER, Php};
pub use prisma::{PRISMA_PARSER, Prisma};
pub use proto::{PROTO_PARSER, Protobuf};
pub use python::{PYTHON_PARSER, Python, module_name};
pub use reference::{Candidate, Path, Reference, Root, Rule};
pub use resolve::{ReadFile, Resolution, Resolved, resolve};
pub use routes::{Endpoint, Role};
pub use rust::{Rust, read_rust, read_rust_parts};
pub use script::{JAVASCRIPT_PARSER, JavaScript, TYPESCRIPT_PARSER, TypeScript};
pub use sql::{SQL_PARSER, Sql};
pub use stored::{PARSER, Undecodable};
pub use surroundings::{Manifest, Surroundings};
pub use swift::{SWIFT_PARSER, Swift};
pub use template::{Template, TemplateError};

/// The largest file read, in bytes. A source file past it is generated or
/// data, and is refused rather than held whole.
pub const LARGEST: usize = 16 * 1024 * 1024;

/// Where a part is in its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    first_line: usize,
    last_line: usize,
    bytes: Range<usize>,
}

impl Span {
    /// The lines from `first_line` to `last_line`, counted from 1, at
    /// `bytes` in the file; `None` where the lines run backwards or start
    /// before the first, or the bytes do.
    #[must_use]
    pub const fn new(first_line: usize, last_line: usize, bytes: Range<usize>) -> Option<Self> {
        if first_line == 0 || last_line < first_line || bytes.end < bytes.start {
            return None;
        }
        Some(Self {
            first_line,
            last_line,
            bytes,
        })
    }

    /// Its first line, counted from 1.
    #[must_use]
    pub const fn first_line(&self) -> usize {
        self.first_line
    }

    /// Its last line, counted from 1.
    #[must_use]
    pub const fn last_line(&self) -> usize {
        self.last_line
    }

    /// Its bytes in the file.
    #[must_use]
    pub fn bytes(&self) -> Range<usize> {
        self.bytes.clone()
    }

    /// Whether it holds every line from `first` to `last`.
    #[must_use]
    pub const fn holds(&self, first: usize, last: usize) -> bool {
        self.first_line <= first && last <= self.last_line
    }
}

/// What a language's reader says of one part, which [`Item::new`] makes a
/// part of: each field is as the accessor of the same name on [`Item`]
/// says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemParts {
    /// Its name.
    pub symbol: Symbol,
    /// What kind of part it is.
    pub kind: NodeKind,
    /// The part holding it, or `None` where the file does.
    pub parent: Option<Symbol>,
    /// Where it is in the file.
    pub span: Span,
    /// Its signature as written.
    pub signature: String,
    /// The hash of its signature, its own name left out.
    pub signature_hash: Sha256,
    /// The hash of its body, where it has one.
    pub body_hash: Option<Sha256>,
    /// For a namespace, the hash of its public items' signatures.
    pub surface_hash: Option<Sha256>,
}

/// A namespace, a type or a function read from a file's syntax.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    symbol: Symbol,
    kind: NodeKind,
    parent: Option<Symbol>,
    span: Span,
    signature: String,
    signature_hash: Sha256,
    body_hash: Option<Sha256>,
    surface_hash: Option<Sha256>,
}

impl Item {
    /// The part `parts` says.
    #[must_use]
    pub fn new(parts: ItemParts) -> Self {
        Self {
            symbol: parts.symbol,
            kind: parts.kind,
            parent: parts.parent,
            span: parts.span,
            signature: parts.signature,
            signature_hash: parts.signature_hash,
            body_hash: parts.body_hash,
            surface_hash: parts.surface_hash,
        }
    }

    /// Its name, as its language's compiler-grade indexer would write it.
    #[must_use]
    pub const fn symbol(&self) -> &Symbol {
        &self.symbol
    }

    /// What kind of part it is.
    #[must_use]
    pub const fn kind(&self) -> NodeKind {
        self.kind
    }

    /// The part holding it, or `None` where the file does.
    #[must_use]
    pub const fn parent(&self) -> Option<&Symbol> {
        self.parent.as_ref()
    }

    /// Where it is in the file, from the doc comments and attributes
    /// directly above it.
    #[must_use]
    pub const fn span(&self) -> &Span {
        &self.span
    }

    /// Its signature as written: the item without its doc comments,
    /// attributes and body. It holds what the file holds, so a caller that
    /// shows it escapes it first.
    #[must_use]
    pub fn signature(&self) -> &str {
        &self.signature
    }

    /// The hash of its signature's tokens, its attributes with them, and
    /// comments, spacing and its own name left out: its symbol says its
    /// name, and an item renamed or moved with nothing else changed is
    /// found again by this hash and its body's.
    #[must_use]
    pub const fn signature_hash(&self) -> &Sha256 {
        &self.signature_hash
    }

    /// The hash of its body's tokens, comments and spacing left out; `None`
    /// where it has no body, as a unit struct or a trait's method
    /// declaration has none.
    #[must_use]
    pub const fn body_hash(&self) -> Option<&Sha256> {
        self.body_hash.as_ref()
    }

    /// For a namespace, the hash of its public items' signatures, as
    /// [`FileItems::surface`] is a file's; `None` for anything else.
    #[must_use]
    pub const fn surface_hash(&self) -> Option<&Sha256> {
        self.surface_hash.as_ref()
    }
}

/// Every part read from one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileItems {
    package: String,
    module: Vec<String>,
    items: Vec<Item>,
    references: Vec<Reference>,
    surface: Sha256,
    duplicates: Vec<Symbol>,
    unnamed: usize,
    endpoints: Vec<Endpoint>,
    parameters: Option<Vec<Parameter>>,
    calls: Vec<Call>,
}

impl FileItems {
    /// The parts of a file of `place`, with no uses of names, `surface`
    /// being the hash of its public parts' signatures. The parts are kept
    /// in the order they start in the file.
    ///
    /// # Errors
    ///
    /// Where two parts share a name, or a part names a parent no other part
    /// is, since the tree could hold neither.
    pub fn new(place: &Place, mut items: Vec<Item>, surface: Sha256) -> Result<Self, SyntaxError> {
        let names: std::collections::HashSet<&Symbol> =
            items.iter().map(|item| &item.symbol).collect();
        if names.len() != items.len() {
            return Err(SyntaxError::Parts("two parts share a name"));
        }
        if items
            .iter()
            .filter_map(|item| item.parent.as_ref())
            .any(|parent| !names.contains(parent))
        {
            return Err(SyntaxError::Parts("a part names a parent no part is"));
        }
        items.sort_by_key(|item| item.span.bytes.start);
        Ok(Self {
            package: place.package().to_owned(),
            module: place.module().to_vec(),
            items,
            references: Vec::new(),
            surface,
            duplicates: Vec::new(),
            unnamed: 0,
            endpoints: Vec::new(),
            parameters: None,
            calls: Vec::new(),
        })
    }

    /// The package the file was read as part of.
    #[must_use]
    pub fn package(&self) -> &str {
        &self.package
    }

    /// The module the file is, from the crate's root; empty for the root.
    #[must_use]
    pub fn module(&self) -> &[String] {
        &self.module
    }

    /// The uses of names the file makes, in the order they are written.
    #[must_use]
    pub fn references(&self) -> &[Reference] {
        &self.references
    }

    /// The parts, in the order they start in the file.
    #[must_use]
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// The hash of the signatures of the file's public items, its public
    /// methods among them: what changes when the file's surface does.
    #[must_use]
    pub const fn surface(&self) -> &Sha256 {
        &self.surface
    }

    /// The names a second part in the file would have had too, as two
    /// functions under different `cfg`s do; only the first of each is a part.
    #[must_use]
    pub fn duplicates(&self) -> &[Symbol] {
        &self.duplicates
    }

    /// How many items could not be named in a symbol, as one nested past
    /// the deepest a symbol goes cannot; none of them is a part.
    #[must_use]
    pub const fn unnamed(&self) -> usize {
        self.unnamed
    }

    /// The HTTP routes the file serves and requests, in the order they are
    /// written.
    #[must_use]
    pub fn endpoints(&self) -> &[Endpoint] {
        &self.endpoints
    }

    /// Its functions' parameters, in the order written; `None` where the
    /// file's language reader does not read parameters, which is not the
    /// same as a file whose functions take none.
    #[must_use]
    pub fn parameters(&self) -> Option<&[Parameter]> {
        self.parameters.as_deref()
    }

    /// The calls the file makes, in the order written, each with the
    /// arguments it passes; empty where its reader does not read them.
    #[must_use]
    pub fn calls(&self) -> &[Call] {
        &self.calls
    }

    /// The parts holding the lines of `ranges`, each first and last line
    /// counted from 1: for each line the narrowest part holding it, and
    /// whether only the file holds one. A part inside another found is left
    /// out, since a change to it changes the one around it.
    #[must_use]
    pub fn holding(&self, ranges: &[(usize, usize)]) -> Holding<'_> {
        let mut found: Vec<&Item> = Vec::new();
        let mut outside = false;
        for &(first, last) in ranges {
            let mut line = first;
            while line <= last {
                // Every later line of the part found is held by it or by a
                // part inside it, and every line before the next part that
                // starts is held by none, so neither needs looking at.
                let next = match self.narrowest(line, line) {
                    Some(item) => {
                        found.push(item);
                        item.span.last_line.saturating_add(1)
                    }
                    None => {
                        outside = true;
                        let after = self
                            .items
                            .partition_point(|item| item.span.first_line <= line);
                        match self.items.get(after) {
                            Some(item) => item.span.first_line,
                            None => break,
                        }
                    }
                };
                if next <= line {
                    break;
                }
                line = next;
            }
        }
        found.sort_by_key(|item| (item.span.bytes.start, item.span.bytes.end));
        found.dedup_by(|one, other| std::ptr::eq(*one, *other));
        let items = found
            .iter()
            .copied()
            .filter(|item| !found.iter().any(|other| inside(item, other)))
            .collect();
        Holding { items, outside }
    }

    /// The narrowest part holding every line from `first` to `last`, counted
    /// from 1; `None` where only the file holds them. Of parts as narrow as
    /// each other the innermost, which comes last: `namespace A.B` is two
    /// parts with one span.
    #[must_use]
    pub fn narrowest(&self, first: usize, last: usize) -> Option<&Item> {
        self.items
            .iter()
            .rev()
            .filter(|item| item.span.holds(first, last))
            .min_by_key(|item| {
                (
                    item.span.last_line - item.span.first_line,
                    item.span.bytes.len(),
                )
            })
    }
}

impl FileItems {
    /// The narrowest part holding each of `lines`, as [`FileItems::narrowest`]
    /// finds it for one, found in one pass over the parts rather than one
    /// for each line, where every part's lines lie inside its parent's or
    /// apart from them, as a syntax tree's do.
    #[must_use]
    pub fn narrowest_each(&self, lines: &[usize]) -> Vec<Option<&Item>> {
        let mut order: Vec<usize> = (0..lines.len()).collect();
        order.sort_by_key(|&at| lines.get(at).copied().unwrap_or_default());
        let mut found = vec![None; lines.len()];
        let mut open: Vec<&Item> = Vec::new();
        let mut next = self.items.iter().peekable();
        for at in order {
            let Some(&line) = lines.get(at) else {
                continue;
            };
            while let Some(item) = next.next_if(|item| item.span.first_line <= line) {
                while open
                    .last()
                    .is_some_and(|last| last.span.last_line < item.span.first_line)
                {
                    open.pop();
                }
                open.push(item);
            }
            while open.last().is_some_and(|last| last.span.last_line < line) {
                open.pop();
            }
            if let Some(slot) = found.get_mut(at) {
                *slot = open.last().copied();
            }
        }
        found
    }
}

/// Whether `item` lies inside `other` and is not where `other` is.
fn inside(item: &Item, other: &Item) -> bool {
    let (item, other) = (&item.span.bytes, &other.span.bytes);
    other.start <= item.start && item.end <= other.end && other != item
}

/// The parts that hold some lines of a file, as [`FileItems::holding`]
/// finds them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holding<'a> {
    items: Vec<&'a Item>,
    outside: bool,
}

impl<'a> Holding<'a> {
    /// Each part that is the narrowest holding one of the lines, none of
    /// them inside another, in the order they start in the file.
    #[must_use]
    pub fn items(&self) -> &[&'a Item] {
        &self.items
    }

    /// Whether a line is held by no part, only by the file.
    #[must_use]
    pub const fn outside(&self) -> bool {
        self.outside
    }
}

/// Why a file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyntaxError {
    /// The file is larger than [`LARGEST`].
    TooLarge,
    /// The parser gave no tree.
    Parser,
    /// The parser was stopped past the work a file of its size is allowed:
    /// [`CHECKS_PER_KIB`] of tree-sitter's progress checks a kibibyte, or
    /// [`HANDED_PER_BYTE`] times its bytes handed to the lexer.
    Costly,
    /// The package or a module path cannot be written in a symbol.
    Name(SymbolError),
    /// A language's reader said parts no tree can hold, and why.
    Parts(&'static str),
    /// A language's grammar, read at run time, could not be compiled.
    Grammar,
    /// The file holds code of the kind named, another language's that its
    /// path does not tell from this one's, as a `.m` file of MATLAB does.
    Holds(&'static str),
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => write!(f, "the file is larger than {LARGEST} bytes"),
            Self::Parser => f.write_str("the parser gave no tree"),
            Self::Costly => write!(
                f,
                "the parser was stopped past the work a file of its size takes: \
                 {CHECKS_PER_KIB} progress checks a kibibyte, or {HANDED_PER_BYTE} \
                 times its bytes handed to the lexer"
            ),
            Self::Name(error) => write!(f, "a name cannot be written in a symbol: {error}"),
            Self::Parts(why) => write!(f, "the parts read cannot be kept: {why}"),
            Self::Grammar => f.write_str("the language's grammar could not be compiled"),
            Self::Holds(kind) => write!(f, "the file holds {kind}"),
        }
    }
}

impl std::error::Error for SyntaxError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(name: &str, parent: Option<&str>, start: usize) -> Item {
        let symbol = |name: &str| Symbol::parse(&format!("toy shapes . {name}().")).ok();
        Item::new(ItemParts {
            symbol: symbol(name).unwrap_or_else(|| unreachable!("a plain name parses")),
            kind: NodeKind::Function,
            parent: parent.and_then(symbol),
            span: Span::new(1, 1, start..start + 1)
                .unwrap_or_else(|| unreachable!("one line, one byte")),
            signature: format!("fn {name}"),
            signature_hash: Sha256::of(name.as_bytes()),
            body_hash: None,
            surface_hash: None,
        })
    }

    #[test]
    fn a_span_that_runs_backwards_or_starts_before_the_first_line_is_refused() {
        assert_eq!(Span::new(0, 1, 0..1), None);
        assert_eq!(Span::new(3, 2, 0..1), None);
        #[allow(clippy::reversed_empty_ranges, reason = "the range refused")]
        let backwards = 5..4;
        assert_eq!(Span::new(1, 2, backwards), None);
        let span = Span::new(2, 4, 7..9).map(|span| (span.first_line(), span.last_line()));
        assert_eq!(span, Some((2, 4)));
    }

    #[test]
    fn a_language_s_parts_are_kept_in_the_order_they_start_with_the_place_given() {
        let place = Place::new("shapes", &["a", "b"]);
        let file = FileItems::new(
            &place,
            vec![part("later", None, 9), part("first", None, 2)],
            Sha256::of(b"surface"),
        );
        let file = file.unwrap_or_else(|error| unreachable!("{error}"));
        let names: Vec<String> = file
            .items()
            .iter()
            .map(|item| item.signature().to_owned())
            .collect();
        assert_eq!(names, ["fn first", "fn later"]);
        assert_eq!(
            (file.package(), file.module()),
            ("shapes", &["a".to_owned(), "b".to_owned()][..])
        );
        assert!(file.references().is_empty());
    }

    #[test]
    fn parts_sharing_a_name_or_naming_a_parent_no_part_is_are_refused() {
        let place = Place::new("shapes", &[]);
        let surface = Sha256::of(b"surface");
        assert_eq!(
            FileItems::new(
                &place,
                vec![part("one", None, 0), part("one", None, 4)],
                surface
            ),
            Err(SyntaxError::Parts("two parts share a name"))
        );
        assert_eq!(
            FileItems::new(&place, vec![part("child", Some("missing"), 0)], surface),
            Err(SyntaxError::Parts("a part names a parent no part is"))
        );
        assert!(
            FileItems::new(
                &place,
                vec![part("outer", None, 0), part("inner", Some("outer"), 1)],
                surface
            )
            .is_ok()
        );
    }

    #[test]
    fn the_narrowest_part_of_each_line_is_the_one_found_for_it_alone() {
        let source = "\
import os

class Outer:
    def one(self):
        def inner():
            return 1
        return inner

    class Nested:
        def two(self):
            pass

def three():
    pass
# after
";
        let place = Place::new("shapes", &["m"]);
        let file = crate::Python
            .read(source, &place, Reading::Parts)
            .unwrap_or_else(|error| unreachable!("{error}"));
        let lines: Vec<usize> = (1..=17).rev().chain([5, 1, 10]).collect();
        let each: Vec<Option<&Symbol>> = file
            .narrowest_each(&lines)
            .into_iter()
            .map(|item| item.map(Item::symbol))
            .collect();
        let alone: Vec<Option<&Symbol>> = lines
            .iter()
            .map(|&line| file.narrowest(line, line).map(Item::symbol))
            .collect();
        assert_eq!(each, alone);
        assert!(
            each.iter().flatten().count() > 8,
            "most lines are in a part"
        );
    }
}
