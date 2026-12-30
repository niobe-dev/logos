// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! What a file was read into, as bytes an index keeps and reads back.
//!
//! The form is Logos's own and private to it: a count or a length as a
//! LEB128 number, a text as its length and UTF-8 bytes, a hash as its 32
//! bytes, an absent value as `0` and a present one as `1` before it, a
//! symbol as it is written. Nothing in it says which version wrote it:
//! the index keys each store by [`PARSER`], so a store is only ever read by
//! the reader that wrote it. Reading never trusts a length: each is held to
//! the bytes left before anything is reserved for it, and bytes left over
//! after a whole store refuse it. A file's routes come last but one, as a
//! count and each route, and its parameters and calls last, after `0`
//! where its reader reads no parameters and `1` where it does: both are
//! always written, so a store cut short anywhere is refused rather than
//! read as one with fewer sections.

use std::fmt;
use std::ops::Range;

use niobe_logos_core::link::LinkKind;
use niobe_logos_core::{NodeKind, Sha256, Symbol};

use crate::parameter::{Argument, Call, NamePlace, Parameter};
use crate::reference::{Brings, Candidate, Path, Reference, Root, Rule};
use crate::routes::{Endpoint, Role};
use crate::{FileItems, Item, Span};

/// The version of what [`crate::read_rust`] reads a file into and how it is
/// stored. An index keys every store by it, so raising it has every file
/// read again; `tests/stored.rs` holds the fixture's store to the version.
pub const PARSER: &str = "rust/5";

impl FileItems {
    /// The bytes an index keeps for this file.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Writer::default();
        out.text(&self.package);
        out.count(self.module.len());
        self.module.iter().for_each(|part| out.text(part));
        out.count(self.items.len());
        self.items.iter().for_each(|item| out.item(item));
        out.count(self.references.len());
        self.references
            .iter()
            .for_each(|reference| out.reference(reference));
        out.hash(&self.surface);
        out.count(self.duplicates.len());
        self.duplicates.iter().for_each(|symbol| out.symbol(symbol));
        out.count(self.unnamed);
        out.count(self.endpoints.len());
        self.endpoints
            .iter()
            .for_each(|endpoint| out.endpoint(endpoint));
        out.tag(u8::from(self.parameters.is_some()));
        if let Some(parameters) = &self.parameters {
            out.count(parameters.len());
            parameters
                .iter()
                .for_each(|parameter| out.parameter(parameter));
            out.count(self.calls.len());
            self.calls.iter().for_each(|call| out.call(call));
        }
        out.bytes
    }

    /// Reads back what [`FileItems::encode`] wrote, or refuses bytes that
    /// are not one whole store.
    pub fn decode(bytes: &[u8]) -> Result<Self, Undecodable> {
        let mut read = Reader { bytes, at: 0 };
        let package = read.text()?;
        let module = read.many(Reader::text)?;
        let items = read.many(Reader::item)?;
        let references = read.many(Reader::reference)?;
        let surface = read.hash()?;
        let duplicates = read.many(Reader::symbol)?;
        let unnamed = read.count()?;
        let endpoints = read.many(Reader::endpoint)?;
        let (parameters, calls) = match read.flag()? {
            false => (None, Vec::new()),
            true => (
                Some(read.many(Reader::parameter)?),
                read.many(Reader::call)?,
            ),
        };
        match read.at == bytes.len() {
            true => Ok(Self {
                package,
                module,
                items,
                references,
                surface,
                duplicates,
                unnamed,
                endpoints,
                parameters,
                calls,
            }),
            false => Err(Undecodable { at: read.at }),
        }
    }
}

/// Bytes that are not a whole store, and where reading them failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Undecodable {
    at: usize,
}

impl Undecodable {
    /// The byte reading stopped at.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.at
    }
}

impl fmt::Display for Undecodable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not a whole store: unreadable at byte {}", self.at)
    }
}

impl std::error::Error for Undecodable {}

#[derive(Default)]
struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    fn count(&mut self, value: usize) {
        let mut value = value as u64;
        loop {
            let low = (value & 0x7f) as u8;
            value >>= 7;
            match value {
                0 => {
                    self.bytes.push(low);
                    return;
                }
                _ => self.bytes.push(low | 0x80),
            }
        }
    }

    fn tag(&mut self, tag: u8) {
        self.bytes.push(tag);
    }

    fn text(&mut self, text: &str) {
        self.count(text.len());
        self.bytes.extend_from_slice(text.as_bytes());
    }

    fn hash(&mut self, hash: &Sha256) {
        self.bytes.extend_from_slice(hash.bytes());
    }

    fn symbol(&mut self, symbol: &Symbol) {
        self.text(&symbol.to_string());
    }

    fn maybe<T>(&mut self, value: Option<&T>, write: impl FnOnce(&mut Self, &T)) {
        match value {
            None => self.tag(0),
            Some(value) => {
                self.tag(1);
                write(self, value);
            }
        }
    }

    fn item(&mut self, item: &Item) {
        self.symbol(&item.symbol);
        self.tag(node_kind(item.kind));
        self.maybe(item.parent.as_ref(), Self::symbol);
        self.count(item.span.first_line);
        self.count(item.span.last_line);
        self.count(item.span.bytes.start);
        self.count(item.span.bytes.end);
        self.text(&item.signature);
        self.hash(&item.signature_hash);
        self.maybe(item.body_hash.as_ref(), Self::hash);
        self.maybe(item.surface_hash.as_ref(), Self::hash);
    }

    fn endpoint(&mut self, endpoint: &Endpoint) {
        self.maybe(endpoint.from.as_ref(), Self::symbol);
        self.tag(role(endpoint.role));
        self.count(endpoint.line);
        self.maybe(endpoint.method.as_ref(), |out, method| out.text(method));
        self.count(endpoint.path.len());
        endpoint.path.iter().for_each(|segment| self.text(segment));
    }

    fn parameter(&mut self, parameter: &Parameter) {
        self.symbol(&parameter.symbol);
        self.symbol(&parameter.function);
        self.count(parameter.position);
        self.tag(u8::from(parameter.receiver) | (u8::from(parameter.rest) << 1));
        self.count(parameter.span.first_line);
        self.count(parameter.span.last_line);
        self.count(parameter.span.bytes.start);
        self.count(parameter.span.bytes.end);
        self.text(&parameter.written);
        self.count(parameter.name.line);
        self.count(parameter.name.utf8);
        self.count(parameter.name.utf16);
        self.count(parameter.name.utf32);
        self.count(parameter.uses.len());
        parameter.uses.iter().for_each(|line| self.count(*line));
    }

    fn call(&mut self, call: &Call) {
        self.count(call.line);
        self.text(&call.name);
        self.tag(u8::from(call.receiver));
        self.count(call.arguments.len());
        for argument in &call.arguments {
            match argument {
                Argument::Positional => self.tag(0),
                Argument::Keyword(name) => {
                    self.tag(1);
                    self.text(name);
                }
                Argument::Spread => self.tag(2),
            }
        }
    }

    fn reference(&mut self, reference: &Reference) {
        self.maybe(reference.from.as_ref(), Self::symbol);
        match &reference.brings {
            Brings::LastName => self.tag(link_kind(reference.kind)),
            Brings::Renamed(name) => {
                self.tag(RENAMED);
                self.text(name);
            }
            Brings::Everything => self.tag(EVERYTHING),
        }
        self.count(reference.line);
        self.count(reference.candidates.len());
        for candidate in &reference.candidates {
            match &candidate.path.root {
                Root::This => self.tag(0),
                Root::Other(name) => {
                    self.tag(1);
                    self.text(name);
                }
                Root::Folder => self.tag(2),
                Root::Specifier => self.tag(3),
            }
            self.count(candidate.path.segments.len());
            candidate
                .path
                .segments
                .iter()
                .for_each(|segment| self.text(segment));
            self.tag(rule(candidate.rule));
        }
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn refused<T>(&self) -> Result<T, Undecodable> {
        Err(Undecodable { at: self.at })
    }

    fn left(&self) -> usize {
        self.bytes.len().saturating_sub(self.at)
    }

    fn take(&mut self, length: usize) -> Result<&[u8], Undecodable> {
        let end = self.at.checked_add(length);
        match end.and_then(|end| self.bytes.get(self.at..end)) {
            Some(taken) => {
                self.at = self.at.saturating_add(length);
                Ok(taken)
            }
            None => self.refused(),
        }
    }

    fn tag(&mut self) -> Result<u8, Undecodable> {
        let tag = self.take(1)?;
        Ok(tag.first().copied().unwrap_or_default())
    }

    fn count(&mut self) -> Result<usize, Undecodable> {
        let start = self.at;
        let mut value: u64 = 0;
        for shift in (0..64).step_by(7) {
            let byte = self.tag()?;
            let low = u64::from(byte & 0x7f);
            if shift == 63 && low > 1 {
                self.at = start;
                return self.refused();
            }
            value |= low << shift;
            if byte & 0x80 == 0 {
                return match usize::try_from(value) {
                    Ok(value) => Ok(value),
                    Err(_) => {
                        self.at = start;
                        self.refused()
                    }
                };
            }
        }
        self.at = start;
        self.refused()
    }

    /// A count of things that each take at least one byte, held to the
    /// bytes left so that nothing is reserved past them.
    fn many<T>(
        &mut self,
        read: fn(&mut Self) -> Result<T, Undecodable>,
    ) -> Result<Vec<T>, Undecodable> {
        let count = self.count()?;
        if count > self.left() {
            return self.refused();
        }
        let mut many = Vec::with_capacity(count);
        for _ in 0..count {
            many.push(read(self)?);
        }
        Ok(many)
    }

    fn text(&mut self) -> Result<String, Undecodable> {
        let start = self.at;
        let length = self.count()?;
        let bytes = self.take(length)?;
        match std::str::from_utf8(bytes) {
            Ok(text) => Ok(text.to_owned()),
            Err(_) => Err(Undecodable { at: start }),
        }
    }

    fn hash(&mut self) -> Result<Sha256, Undecodable> {
        let bytes = self.take(32)?;
        match <[u8; 32]>::try_from(bytes) {
            Ok(bytes) => Ok(Sha256::from_bytes(bytes)),
            Err(_) => self.refused(),
        }
    }

    fn symbol(&mut self) -> Result<Symbol, Undecodable> {
        let start = self.at;
        let written = self.text()?;
        Symbol::parse(&written).map_err(|_| Undecodable { at: start })
    }

    fn maybe<T>(
        &mut self,
        read: fn(&mut Self) -> Result<T, Undecodable>,
    ) -> Result<Option<T>, Undecodable> {
        match self.tag()? {
            0 => Ok(None),
            1 => read(self).map(Some),
            _ => {
                self.at = self.at.saturating_sub(1);
                self.refused()
            }
        }
    }

    fn known<T>(&mut self, from: fn(u8) -> Option<T>) -> Result<T, Undecodable> {
        let tag = self.tag()?;
        match from(tag) {
            Some(known) => Ok(known),
            None => {
                self.at = self.at.saturating_sub(1);
                self.refused()
            }
        }
    }

    fn span(&mut self) -> Result<Span, Undecodable> {
        let start = self.at;
        let first_line = self.count()?;
        let last_line = self.count()?;
        let bytes: Range<usize> = self.count()?..self.count()?;
        match first_line <= last_line && bytes.start <= bytes.end {
            true => Ok(Span {
                first_line,
                last_line,
                bytes,
            }),
            false => Err(Undecodable { at: start }),
        }
    }

    fn item(&mut self) -> Result<Item, Undecodable> {
        Ok(Item {
            symbol: self.symbol()?,
            kind: self.known(node_kind_of)?,
            parent: self.maybe(Self::symbol)?,
            span: self.span()?,
            signature: self.text()?,
            signature_hash: self.hash()?,
            body_hash: self.maybe(Self::hash)?,
            surface_hash: self.maybe(Self::hash)?,
        })
    }

    fn root(&mut self) -> Result<Root, Undecodable> {
        match self.tag()? {
            0 => Ok(Root::This),
            1 => self.text().map(Root::Other),
            2 => Ok(Root::Folder),
            3 => Ok(Root::Specifier),
            _ => {
                self.at = self.at.saturating_sub(1);
                self.refused()
            }
        }
    }

    fn candidate(&mut self) -> Result<Candidate, Undecodable> {
        let root = self.root()?;
        let segments = self.many(Self::text)?;
        Ok(Candidate {
            path: Path { root, segments },
            rule: self.known(rule_of)?,
        })
    }

    /// The routes, where the store has any or parameters follow them:
    /// written only then, so a count of none with nothing after it is not
    /// a store's.
    fn flag(&mut self) -> Result<bool, Undecodable> {
        let start = self.at;
        match self.tag()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => {
                self.at = start;
                self.refused()
            }
        }
    }

    fn parameter(&mut self) -> Result<Parameter, Undecodable> {
        let symbol = self.symbol()?;
        let function = self.symbol()?;
        let position = self.count()?;
        let start = self.at;
        let flags = self.tag()?;
        if flags > 0b11 {
            return Err(Undecodable { at: start });
        }
        Ok(Parameter {
            symbol,
            function,
            position,
            receiver: flags & 1 == 1,
            rest: flags & 0b10 == 0b10,
            span: self.span()?,
            written: self.text()?,
            name: NamePlace {
                line: self.count()?,
                utf8: self.count()?,
                utf16: self.count()?,
                utf32: self.count()?,
            },
            uses: self.many(Self::count)?,
        })
    }

    fn call(&mut self) -> Result<Call, Undecodable> {
        let line = self.count()?;
        let name = self.text()?;
        let receiver = match self.tag()? {
            0 => false,
            1 => true,
            _ => {
                self.at = self.at.saturating_sub(1);
                return self.refused();
            }
        };
        Ok(Call {
            line,
            name,
            receiver,
            arguments: self.many(Self::argument)?,
        })
    }

    fn argument(&mut self) -> Result<Argument, Undecodable> {
        match self.tag()? {
            0 => Ok(Argument::Positional),
            1 => self.text().map(Argument::Keyword),
            2 => Ok(Argument::Spread),
            _ => {
                self.at = self.at.saturating_sub(1);
                self.refused()
            }
        }
    }

    fn endpoint(&mut self) -> Result<Endpoint, Undecodable> {
        Ok(Endpoint {
            from: self.maybe(Self::symbol)?,
            role: self.known(role_of)?,
            line: self.count()?,
            method: self.maybe(Self::text)?,
            path: self.many(Self::text)?,
        })
    }

    fn reference(&mut self) -> Result<Reference, Undecodable> {
        let from = self.maybe(Self::symbol)?;
        let (kind, brings) = match self.known(|tag| match tag {
            RENAMED | EVERYTHING => Some((LinkKind::Imports, tag)),
            _ => link_kind_of(tag).map(|kind| (kind, tag)),
        })? {
            (kind, RENAMED) => (kind, Brings::Renamed(self.text()?)),
            (kind, EVERYTHING) => (kind, Brings::Everything),
            (kind, _) => (kind, Brings::LastName),
        };
        Ok(Reference {
            from,
            kind,
            line: self.count()?,
            candidates: self.many(Self::candidate)?,
            brings,
        })
    }
}

const fn node_kind(kind: NodeKind) -> u8 {
    match kind {
        NodeKind::Folder => 0,
        NodeKind::File => 1,
        NodeKind::Namespace => 2,
        NodeKind::Type => 3,
        NodeKind::Function => 4,
        NodeKind::Parameter => 5,
    }
}

const fn node_kind_of(tag: u8) -> Option<NodeKind> {
    match tag {
        0 => Some(NodeKind::Folder),
        1 => Some(NodeKind::File),
        2 => Some(NodeKind::Namespace),
        3 => Some(NodeKind::Type),
        4 => Some(NodeKind::Function),
        5 => Some(NodeKind::Parameter),
        _ => None,
    }
}

/// Where a [`link_kind`] tag would be, an import that brings its path's last
/// name in under another, which follows.
const RENAMED: u8 = 5;

/// An import that brings in every name of the module its path names.
const EVERYTHING: u8 = 6;

const fn link_kind(kind: LinkKind) -> u8 {
    match kind {
        LinkKind::Calls => 0,
        LinkKind::References => 1,
        LinkKind::Imports => 2,
        LinkKind::Implements => 3,
        LinkKind::Passes => 4,
    }
}

const fn link_kind_of(tag: u8) -> Option<LinkKind> {
    match tag {
        0 => Some(LinkKind::Calls),
        1 => Some(LinkKind::References),
        2 => Some(LinkKind::Imports),
        3 => Some(LinkKind::Implements),
        4 => Some(LinkKind::Passes),
        _ => None,
    }
}

const fn role(role: Role) -> u8 {
    match role {
        Role::Serves => 0,
        Role::Requests => 1,
    }
}

const fn role_of(tag: u8) -> Option<Role> {
    match tag {
        0 => Some(Role::Serves),
        1 => Some(Role::Requests),
        _ => None,
    }
}

const fn rule(rule: Rule) -> u8 {
    match rule {
        Rule::UseDeclaration => 0,
        Rule::ImportedName => 1,
        Rule::GlobImport => 2,
        Rule::SameModule => 3,
        Rule::CratePath => 4,
        Rule::OtherCrate => 5,
        Rule::TypeAndMethod => 6,
        Rule::ImportStatement => 7,
        Rule::EnclosingScope => 8,
        Rule::SelfAttribute => 9,
        Rule::ReExport => 10,
        Rule::ImportPath => 11,
        Rule::JvmName => 12,
        Rule::HttpPath => 13,
        Rule::JniName => 14,
        Rule::GeneratedFrom => 15,
        Rule::ImportAlias => 16,
        Rule::WorkspacePackage => 17,
        Rule::ParameterName => 18,
        Rule::CalledName => 19,
    }
}

fn rule_of(tag: u8) -> Option<Rule> {
    Rule::ALL
        .into_iter()
        .find(|candidate| self::rule(*candidate) == tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_reads_back_whatever_its_size() {
        for value in [0, 1, 127, 128, 300, 16_383, 16_384, usize::MAX] {
            let mut out = Writer::default();
            out.count(value);
            let mut read = Reader {
                bytes: &out.bytes,
                at: 0,
            };
            assert_eq!(read.count(), Ok(value));
            assert_eq!(read.at, out.bytes.len());
        }
    }

    #[test]
    fn a_count_past_sixty_four_bits_is_refused() {
        let bytes = [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x02];
        let mut read = Reader {
            bytes: &bytes,
            at: 0,
        };
        assert!(read.count().is_err());
    }

    #[test]
    fn every_tag_reads_back_as_the_kind_it_was_written_for() {
        for kind in [
            NodeKind::Folder,
            NodeKind::File,
            NodeKind::Namespace,
            NodeKind::Type,
            NodeKind::Function,
        ] {
            assert_eq!(node_kind_of(node_kind(kind)), Some(kind));
        }
        for kind in [
            LinkKind::Calls,
            LinkKind::References,
            LinkKind::Imports,
            LinkKind::Implements,
        ] {
            assert_eq!(link_kind_of(link_kind(kind)), Some(kind));
        }
        for known in Rule::ALL {
            assert_eq!(rule_of(rule(known)), Some(known));
        }
        for known in [Role::Serves, Role::Requests] {
            assert_eq!(role_of(role(known)), Some(known));
        }
    }
}
