// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The compiler tier: what a SCIP indexer such as `rust-analyzer scip`
//! wrote of a repository — where each symbol is defined and every place it
//! is used, resolved by the compiler rather than guessed from the text.
//!
//! Only what Logos uses is kept: each document's path, its occurrences —
//! the line and column, the symbol and whether it is defined, imported or
//! used there, from the packed range or the typed one newer indexers write — and which symbols implement which. A symbol local to a
//! function, as a parameter or a variable is, is kept apart by the number
//! the indexer gave it in the document, which names nothing outside it; one
//! that is no symbol in Logos's form, an occurrence with no proper range
//! and a document whose path is not a path inside the repository are
//! counted and left out, so the rest still reads. A file that is not a whole index is refused, saying where.
//!
//! [`Document::encode`] writes a document back as a SCIP document of just
//! those fields, which an index keeps and [`Document::decode`] reads with
//! the same care as the indexer's own file.

mod wire;

use std::collections::HashMap;
use std::fmt;

use niobe_logos_core::{RepoPath, Symbol};

use crate::wire::{Fields, Value, Writer, packed};

/// The largest index read: some six times the compiler tier of a
/// repository of half a million lines. A larger one is refused unread.
pub const LARGEST: usize = 512 * 1024 * 1024;

/// The most occurrences kept of one index, 24 bytes each held: 384 MiB.
/// An index past it has the rest counted as [`Skipped::bounded`] and left
/// out, rather than held whatever its size; the largest index read, at the
/// fewest bytes an occurrence of a readable symbol can be written in, holds
/// about twice as many.
pub const MOST_OCCURRENCES: u64 = 16 * 1024 * 1024;

/// The most bytes kept of the indexer's name or version.
const NAMED: usize = 256;

/// SCIP's role bits.
const DEFINITION: u64 = 0x1;
const IMPORT: u64 = 0x2;

/// What an index holds, as far as Logos reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scip {
    tool: Option<Tool>,
    documents: Vec<Document>,
    skipped: Skipped,
}

impl Scip {
    /// The indexer that wrote it, where it said.
    #[must_use]
    pub const fn tool(&self) -> Option<&Tool> {
        self.tool.as_ref()
    }

    /// The documents, in the order the index holds them, each path once.
    #[must_use]
    pub fn documents(&self) -> &[Document] {
        &self.documents
    }

    /// What was left out and why.
    #[must_use]
    pub const fn skipped(&self) -> &Skipped {
        &self.skipped
    }

    /// The documents, taken out of the index.
    #[must_use]
    pub fn into_documents(self) -> Vec<Document> {
        self.documents
    }
}

/// The program that wrote an index, as it named itself. It holds what the
/// program wrote, so a caller that shows it escapes it first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tool {
    /// What it is called, such as `rust-analyzer`.
    pub name: String,
    /// Its version as it wrote it.
    pub version: String,
}

/// How many of each thing an index held that could not be kept.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Skipped {
    /// Documents with no path, a path that is not one inside the
    /// repository, or a path an earlier document had.
    pub documents: u64,
    /// Occurrences whose symbol is not one in Logos's form.
    pub symbols: u64,
    /// Occurrences with a range of neither three nor four numbers, or a
    /// line past what SCIP can write.
    pub ranges: u64,
    /// Occurrences past the [`MOST_OCCURRENCES`] kept.
    pub bounded: u64,
}

impl Skipped {
    fn add(&mut self, other: Self) {
        self.documents = self.documents.saturating_add(other.documents);
        self.symbols = self.symbols.saturating_add(other.symbols);
        self.ranges = self.ranges.saturating_add(other.ranges);
        self.bounded = self.bounded.saturating_add(other.bounded);
    }
}

/// One file as the indexer saw it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    path: RepoPath,
    symbols: Vec<Symbol>,
    occurrences: Vec<Occurrence>,
    locals: Vec<LocalOccurrence>,
    implementations: Vec<(u32, u32)>,
}

/// One place a symbol local to a function is named in a file: the indexer's
/// `local 3`, by the number this document gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalOccurrence {
    line: usize,
    column: usize,
    local: u32,
    role: Role,
}

impl LocalOccurrence {
    /// The line it starts on, counted from 1.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// The column it starts at, from 0, in the unit the indexer counts in.
    #[must_use]
    pub const fn column(&self) -> usize {
        self.column
    }

    /// The local symbol it names, by its number in this document; the same
    /// number in another document is another symbol.
    #[must_use]
    pub const fn local(&self) -> u32 {
        self.local
    }

    /// What the naming does.
    #[must_use]
    pub const fn role(&self) -> Role {
        self.role
    }
}

/// One place a symbol is named in a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Occurrence {
    line: usize,
    column: usize,
    symbol: u32,
    role: Role,
}

/// What a symbol's naming does where it is named.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    /// Defines it.
    Definition,
    /// Brings it into scope.
    Import,
    /// Uses it.
    Reference,
}

impl Occurrence {
    /// The line it starts on, counted from 1.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// The column it starts at, from 0, in the unit the indexer counts in.
    #[must_use]
    pub const fn column(&self) -> usize {
        self.column
    }

    /// What the naming does.
    #[must_use]
    pub const fn role(&self) -> Role {
        self.role
    }
}

impl Document {
    /// The file, by its path in the repository.
    #[must_use]
    pub const fn path(&self) -> &RepoPath {
        &self.path
    }

    /// Its occurrences, in the order the indexer wrote them.
    #[must_use]
    pub fn occurrences(&self) -> &[Occurrence] {
        &self.occurrences
    }

    /// The occurrences of symbols local to a function, in the order the
    /// indexer wrote them.
    #[must_use]
    pub fn locals(&self) -> &[LocalOccurrence] {
        &self.locals
    }

    /// The symbol an occurrence of this document names.
    #[must_use]
    pub fn symbol(&self, occurrence: &Occurrence) -> &Symbol {
        &self.symbols[occurrence.symbol as usize]
    }

    /// Each symbol defined here that implements another, with the one it
    /// implements: a type and a trait, a method and the trait's method.
    pub fn implementations(&self) -> impl Iterator<Item = (&Symbol, &Symbol)> {
        self.implementations
            .iter()
            .map(|&(by, of)| (&self.symbols[by as usize], &self.symbols[of as usize]))
    }

    /// This document with only the occurrences and implementations whose
    /// symbols `keep` holds to, as an index keeps only its repository's own,
    /// and every local, which is always the document's own.
    #[must_use]
    pub fn only(&self, keep: impl Fn(&Symbol) -> bool) -> Self {
        let mut kept = Interned::default();
        let occurrences = self
            .occurrences
            .iter()
            .filter(|occurrence| keep(self.symbol(occurrence)))
            .map(|occurrence| Occurrence {
                symbol: kept.symbol(self.symbol(occurrence)),
                ..*occurrence
            })
            .collect();
        let implementations = self
            .implementations()
            .filter(|(by, of)| keep(by) && keep(of))
            .map(|(by, of)| (kept.symbol(by), kept.symbol(of)))
            .collect();
        Self {
            path: self.path.clone(),
            symbols: kept.into_symbols(),
            occurrences,
            locals: self.locals.clone(),
            implementations,
        }
    }

    /// The document as SCIP writes one, with only the fields Logos reads:
    /// what an index keeps of it.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Writer::default();
        out.bytes(1, self.path.as_str().as_bytes());
        for occurrence in &self.occurrences {
            let mut one = Writer::default();
            let line = u64::try_from(occurrence.line - 1).unwrap_or(u64::MAX);
            let column = u64::try_from(occurrence.column).unwrap_or(u64::MAX);
            one.packed(1, &[line, column, column]);
            one.bytes(2, written(self.symbol(occurrence)).as_bytes());
            let role = match occurrence.role {
                Role::Definition => DEFINITION,
                Role::Import => IMPORT,
                Role::Reference => 0,
            };
            if role != 0 {
                one.varint(3, role);
            }
            out.bytes(2, &one.bytes);
        }
        for local in &self.locals {
            let mut one = Writer::default();
            let line = u64::try_from(local.line - 1).unwrap_or(u64::MAX);
            let column = u64::try_from(local.column).unwrap_or(u64::MAX);
            one.packed(1, &[line, column, column]);
            one.bytes(2, format!("local {}", local.local).as_bytes());
            if local.role == Role::Definition {
                one.varint(3, DEFINITION);
            }
            out.bytes(2, &one.bytes);
        }
        for (by, of) in self.implementations() {
            let mut relationship = Writer::default();
            relationship.bytes(1, written(of).as_bytes());
            relationship.varint(3, 1);
            let mut information = Writer::default();
            information.bytes(1, written(by).as_bytes());
            information.bytes(4, &relationship.bytes);
            out.bytes(3, &information.bytes);
        }
        out.bytes
    }

    /// Reads back what [`Document::encode`] wrote, on the terms an
    /// indexer's own document is read on; a document that cannot be kept
    /// whole is refused rather than read in part.
    pub fn decode(bytes: &[u8]) -> Result<Self, ScipError> {
        let mut room = MOST_OCCURRENCES;
        match document(bytes, 0, &mut room)? {
            (Some(document), skipped) if skipped == Skipped::default() => Ok(document),
            _ => Err(ScipError::Malformed {
                at: 0,
                what: "a document that cannot be kept whole",
            }),
        }
    }
}

/// A symbol as an indexer writes one, under Logos's own scheme, which
/// [`Symbol::from_scip`] reads back as itself.
fn written(symbol: &Symbol) -> String {
    format!("logos {symbol}")
}

/// Why an index could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScipError {
    /// It is larger than [`LARGEST`].
    TooLarge {
        /// How large it is.
        bytes: usize,
    },
    /// Its bytes are not a whole index.
    Malformed {
        /// The byte where reading failed.
        at: usize,
        /// What was found there.
        what: &'static str,
    },
}

impl fmt::Display for ScipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { bytes } => {
                write!(f, "{bytes} bytes, past the {LARGEST} an index is read to")
            }
            Self::Malformed { at, what } => write!(f, "not a whole index: {what} at byte {at}"),
        }
    }
}

impl std::error::Error for ScipError {}

/// Reads the index an indexer wrote.
pub fn read(bytes: &[u8]) -> Result<Scip, ScipError> {
    read_within(bytes, LARGEST, MOST_OCCURRENCES)
}

fn read_within(bytes: &[u8], largest: usize, most: u64) -> Result<Scip, ScipError> {
    if bytes.len() > largest {
        return Err(ScipError::TooLarge { bytes: bytes.len() });
    }
    let mut scip = Scip::default();
    let mut seen = std::collections::HashSet::new();
    let mut room = most;
    let mut fields = Fields::new(bytes, 0);
    loop {
        let start = fields.offset();
        let Some((field, end, value)) = fields.next()? else {
            break;
        };
        match (field, value) {
            (1, Value::Bytes(metadata)) => scip.tool = tool(metadata, end - metadata.len())?,
            (2, Value::Bytes(found)) => {
                let (document, skipped) = document(found, end - found.len(), &mut room)?;
                scip.skipped.add(skipped);
                match document {
                    Some(document) if seen.insert(document.path.clone()) => {
                        scip.documents.push(document);
                    }
                    Some(_) | None => scip.skipped.documents += 1,
                }
            }
            (1 | 2, _) => {
                return Err(ScipError::Malformed {
                    at: start,
                    what: "a metadata or document field that is not a message",
                });
            }
            _ => {}
        }
    }
    Ok(scip)
}

/// The indexer's name and version from the index's metadata.
fn tool(metadata: &[u8], base: usize) -> Result<Option<Tool>, ScipError> {
    let mut fields = Fields::new(metadata, base);
    let mut found = None;
    while let Some((field, end, value)) = fields.next()? {
        if let (2, Value::Bytes(info)) = (field, value) {
            let mut name = None;
            let mut version = None;
            let mut inner = Fields::new(info, end - info.len());
            while let Some((field, _, value)) = inner.next()? {
                match (field, value) {
                    (1, Value::Bytes(text)) => name = named(text),
                    (2, Value::Bytes(text)) => version = named(text),
                    _ => {}
                }
            }
            if let (Some(name), Some(version)) = (name, version) {
                found = Some(Tool { name, version });
            }
        }
    }
    Ok(found)
}

fn named(text: &[u8]) -> Option<String> {
    (text.len() <= NAMED)
        .then(|| std::str::from_utf8(text).ok().map(str::to_owned))
        .flatten()
}

/// The symbols one document names, each once and held once, by its place
/// in the document's list.
#[derive(Default)]
struct Interned {
    at: HashMap<Symbol, u32>,
}

impl Interned {
    fn symbol(&mut self, symbol: &Symbol) -> u32 {
        if let Some(&at) = self.at.get(symbol) {
            return at;
        }
        let at = u32::try_from(self.at.len()).unwrap_or(u32::MAX);
        self.at.insert(symbol.clone(), at);
        at
    }

    /// The symbols in the order they were first named.
    fn into_symbols(self) -> Vec<Symbol> {
        let mut placed: Vec<(u32, Symbol)> = self
            .at
            .into_iter()
            .map(|(symbol, at)| (at, symbol))
            .collect();
        placed.sort_unstable_by_key(|(at, _)| *at);
        placed.into_iter().map(|(_, symbol)| symbol).collect()
    }
}

/// A document's symbols read from their written form, each written form
/// read once; `None` for one that is local or not a symbol in Logos's form.
#[derive(Default)]
struct Reading<'a> {
    interned: Interned,
    written: HashMap<&'a [u8], Option<u32>>,
    locals: HashMap<&'a [u8], u32>,
}

/// What a symbol written in an index came to.
enum Named {
    /// A symbol, by its place in the document's list.
    Symbol(u32),
    /// A symbol local to a function, by its number in the document.
    Local(u32),
    /// Text that is no symbol in Logos's form.
    Unreadable,
}

impl<'a> Reading<'a> {
    fn symbol(&mut self, written: &'a [u8]) -> Named {
        if written.starts_with(b"local ") {
            let next = u32::try_from(self.locals.len()).unwrap_or(u32::MAX);
            return Named::Local(*self.locals.entry(written).or_insert(next));
        }
        let at = match self.written.get(written) {
            Some(&at) => at,
            None => {
                let symbol = std::str::from_utf8(written)
                    .ok()
                    .and_then(|text| Symbol::from_scip(text).ok());
                let at = symbol.map(|symbol| self.interned.symbol(&symbol));
                self.written.insert(written, at);
                at
            }
        };
        at.map_or(Named::Unreadable, Named::Symbol)
    }
}

/// One document, or `None` where it has no path inside the repository, and
/// what of it was left out; an occurrence kept takes one of `room`, and one
/// found with none left is counted and left out.
fn document(
    bytes: &[u8],
    base: usize,
    room: &mut u64,
) -> Result<(Option<Document>, Skipped), ScipError> {
    let mut fields = Fields::new(bytes, base);
    let mut path = None;
    let mut reading = Reading::default();
    let mut occurrences = Vec::new();
    let mut locals = Vec::new();
    let mut implementations = Vec::new();
    let mut skipped = Skipped::default();
    while let Some((field, end, value)) = fields.next()? {
        match (field, value) {
            (1, Value::Bytes(text)) => {
                // The empty path is the repository's root, which is no file.
                path = std::str::from_utf8(text)
                    .ok()
                    .filter(|text| !text.is_empty())
                    .and_then(|text| RepoPath::new(text).ok());
            }
            (2, Value::Bytes(_)) if *room == 0 => skipped.bounded += 1,
            (2, Value::Bytes(found)) => match occurrence(found, end - found.len(), &mut reading)? {
                Read::Kept(occurrence) => {
                    occurrences.push(occurrence);
                    *room -= 1;
                }
                Read::Local(local) => {
                    locals.push(local);
                    *room -= 1;
                }
                Read::Unreadable => skipped.symbols += 1,
                Read::BadRange => skipped.ranges += 1,
            },
            (3, Value::Bytes(information)) => implementations.extend(implemented(
                information,
                end - information.len(),
                &mut reading,
            )?),
            _ => {}
        }
    }
    let Some(path) = path else {
        return Ok((None, skipped));
    };
    Ok((
        Some(Document {
            path,
            symbols: reading.interned.into_symbols(),
            occurrences,
            locals,
            implementations,
        }),
        skipped,
    ))
}

/// The occurrence's `single_line_range`, which newer indexers write in
/// place of its packed `range`.
const SINGLE_LINE_RANGE: u64 = 8;
/// The occurrence's `multi_line_range`, the same over several lines.
const MULTI_LINE_RANGE: u64 = 9;

/// What reading one occurrence came to.
enum Read {
    Kept(Occurrence),
    Local(LocalOccurrence),
    Unreadable,
    BadRange,
}

fn occurrence<'a>(
    bytes: &'a [u8],
    base: usize,
    reading: &mut Reading<'a>,
) -> Result<Read, ScipError> {
    let mut fields = Fields::new(bytes, base);
    let mut range = Some(Vec::new());
    let mut typed: Option<Option<(usize, usize)>> = None;
    let mut symbol: &[u8] = &[];
    let mut roles = 0;
    while let Some((field, end, value)) = fields.next()? {
        match (field, value) {
            (1, Value::Bytes(numbers)) => range = packed(numbers, 4),
            (1, Value::Varint(number)) => {
                // A range is three or four numbers; a fifth makes it no
                // range, and nothing more of it is held.
                range = range
                    .filter(|numbers| numbers.len() < 4)
                    .map(|mut numbers| {
                        numbers.push(number);
                        numbers
                    });
            }
            (SINGLE_LINE_RANGE | MULTI_LINE_RANGE, Value::Bytes(message)) => {
                typed = Some(typed_start(message, end - message.len())?);
            }
            (2, Value::Bytes(text)) => symbol = text,
            (3, Value::Varint(bits)) => roles = bits,
            _ => {}
        }
    }
    let named = reading.symbol(symbol);
    if let Named::Unreadable = named {
        return Ok(Read::Unreadable);
    }
    let start = match typed {
        Some(typed) => typed,
        None => range.as_deref().and_then(start),
    };
    let Some((line, column)) = start else {
        return Ok(Read::BadRange);
    };
    let role = match (roles & DEFINITION, roles & IMPORT) {
        (0, 0) => Role::Reference,
        (0, _) => Role::Import,
        _ => Role::Definition,
    };
    Ok(match named {
        Named::Symbol(at) => Read::Kept(Occurrence {
            line,
            column,
            symbol: at,
            role,
        }),
        Named::Local(local) => Read::Local(LocalOccurrence {
            line,
            column,
            local,
            role,
        }),
        Named::Unreadable => Read::Unreadable,
    })
}

/// Where a range starts, its line counted from 1: three numbers on one
/// line or four over several, each within what SCIP's `int32` holds.
fn start(range: &[u64]) -> Option<(usize, usize)> {
    let most = u64::try_from(i32::MAX).ok()?;
    if !(3..=4).contains(&range.len()) || range.iter().any(|&number| number > most) {
        return None;
    }
    let line = usize::try_from(range[0]).ok()?.checked_add(1)?;
    Some((line, usize::try_from(range[1]).ok()?))
}

/// Where a typed range starts, its line counted from 1: the first two
/// fields of a `SingleLineRange` and of a `MultiLineRange` alike are the
/// line and the character it starts at, each zero where it is not written;
/// `None` where either is past what SCIP's `int32` holds.
fn typed_start(bytes: &[u8], base: usize) -> Result<Option<(usize, usize)>, ScipError> {
    let mut fields = Fields::new(bytes, base);
    let (mut line, mut character) = (0, 0);
    while let Some((field, _, value)) = fields.next()? {
        match (field, value) {
            (1, Value::Varint(number)) => line = number,
            (2, Value::Varint(number)) => character = number,
            _ => {}
        }
    }
    Ok(start(&[line, character, 0]))
}

/// The symbols a symbol's information says it implements.
fn implemented<'a>(
    bytes: &'a [u8],
    base: usize,
    reading: &mut Reading<'a>,
) -> Result<Vec<(u32, u32)>, ScipError> {
    let mut fields = Fields::new(bytes, base);
    let mut by: &[u8] = &[];
    let mut of = Vec::new();
    while let Some((field, end, value)) = fields.next()? {
        match (field, value) {
            (1, Value::Bytes(text)) => by = text,
            (4, Value::Bytes(relationship)) => {
                let mut inner = Fields::new(relationship, end - relationship.len());
                let mut symbol: &[u8] = &[];
                let mut implementation = false;
                while let Some((field, _, value)) = inner.next()? {
                    match (field, value) {
                        (1, Value::Bytes(text)) => symbol = text,
                        (3, Value::Varint(flag)) => implementation = flag != 0,
                        _ => {}
                    }
                }
                if implementation {
                    of.push(symbol);
                }
            }
            _ => {}
        }
    }
    let Named::Symbol(by) = reading.symbol(by) else {
        return Ok(Vec::new());
    };
    Ok(of
        .into_iter()
        .filter_map(|symbol| match reading.symbol(symbol) {
            Named::Symbol(of) => Some((by, of)),
            Named::Local(_) | Named::Unreadable => None,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::{Document, LARGEST, MOST_OCCURRENCES, Role, ScipError, Skipped, read, read_within};
    use crate::wire::Writer;

    fn occurrence(range: &[u64], symbol: &str, roles: u64) -> Vec<u8> {
        let mut one = Writer::default();
        one.packed(1, range);
        one.bytes(2, symbol.as_bytes());
        one.varint(3, roles);
        one.bytes
    }

    fn document(path: &str, occurrences: &[Vec<u8>]) -> Vec<u8> {
        let mut out = Writer::default();
        out.bytes(1, path.as_bytes());
        occurrences.iter().for_each(|one| out.bytes(2, one));
        out.bytes
    }

    fn index(documents: &[Vec<u8>]) -> Vec<u8> {
        let mut out = Writer::default();
        documents.iter().for_each(|one| out.bytes(2, one));
        out.bytes
    }

    const AREA: &str = "rust-analyzer cargo calls 0.1.0 geometry/Shape#area().";

    #[test]
    fn occurrences_past_the_most_kept_are_counted_and_left_out_across_documents() {
        let one = occurrence(&[4, 2, 6], AREA, 0);
        let bytes = index(&[
            document("src/a.rs", &[one.clone(), one.clone()]),
            document("src/b.rs", &[one.clone(), one]),
        ]);

        let scip = read_within(&bytes, bytes.len(), 3).expect("a whole index");

        let kept: Vec<usize> = scip
            .documents()
            .iter()
            .map(|document| document.occurrences().len())
            .collect();
        assert_eq!(kept, [2, 1]);
        assert_eq!(scip.skipped().bounded, 1);
    }

    #[test]
    fn a_range_written_number_by_number_past_four_is_no_range() {
        let mut one = Writer::default();
        (0..10_000).for_each(|number| one.varint(1, number));
        one.bytes(2, AREA.as_bytes());
        let bytes = index(&[document("src/a.rs", &[one.bytes])]);

        let scip = read(&bytes).expect("a whole index");

        assert_eq!(scip.skipped().ranges, 1);
        assert!(scip.documents()[0].occurrences().is_empty());
    }

    #[test]
    fn what_cannot_be_kept_is_counted_and_the_rest_still_reads() {
        let kept = document(
            "src/a.rs",
            &[
                occurrence(&[4, 2, 6], AREA, 0),
                occurrence(&[4, 2, 6, 9], AREA, 0x2),
                occurrence(&[0, 0, 3], AREA, 0x1 | 0x2),
                occurrence(&[4, 2], AREA, 0),
                occurrence(&[4, 2, 6], "no symbol at all", 0),
                occurrence(&[4, 2, 6], "local 3", 0),
                occurrence(&[1 << 40, 2, 6], AREA, 0),
            ],
        );
        let scip = read(&index(&[
            kept.clone(),
            document("../outside.rs", &[]),
            kept,
            document("", &[]),
        ]))
        .expect("a whole index");
        assert_eq!(
            *scip.skipped(),
            Skipped {
                documents: 3,
                symbols: 2,
                ranges: 4,
                bounded: 0,
            }
        );
        let [only] = scip.documents() else {
            panic!("one document kept");
        };
        let read: Vec<(usize, usize, Role)> = only
            .occurrences()
            .iter()
            .map(|one| (one.line(), one.column(), one.role()))
            .collect();
        assert_eq!(
            read,
            [
                (5, 2, Role::Reference),
                (5, 2, Role::Import),
                (1, 0, Role::Definition)
            ]
        );
    }

    #[test]
    fn a_symbol_local_to_a_function_is_kept_apart_by_its_number_and_written_back_alike() {
        let bytes = index(&[document(
            "src/a.rs",
            &[
                occurrence(&[4, 7, 8], "local 3", 0x1),
                occurrence(&[5, 4, 5], AREA, 0),
                occurrence(&[6, 8, 9], "local 3", 0),
                occurrence(&[6, 12, 13], "local 10", 0),
            ],
        )]);

        let scip = read(&bytes).expect("a whole index");

        let [only] = scip.documents() else {
            panic!("one document kept");
        };
        let locals: Vec<(usize, usize, u32, Role)> = only
            .locals()
            .iter()
            .map(|one| (one.line(), one.column(), one.local(), one.role()))
            .collect();
        assert_eq!(
            locals,
            [
                (5, 7, 0, Role::Definition),
                (7, 8, 0, Role::Reference),
                (7, 12, 1, Role::Reference)
            ]
        );
        assert_eq!(
            only.occurrences().len(),
            1,
            "a local is none of the symbols"
        );
        assert_eq!(
            Document::decode(&only.encode()).as_ref(),
            Ok(only),
            "an index keeps it as it was read"
        );
    }

    #[test]
    fn a_local_takes_room_among_the_occurrences_kept() {
        let bytes = index(&[document(
            "src/a.rs",
            &[
                occurrence(&[4, 7, 8], "local 3", 0x1),
                occurrence(&[6, 8, 9], "local 3", 0),
            ],
        )]);

        let scip = read_within(&bytes, LARGEST, 1).expect("a whole index");

        assert_eq!(scip.skipped().bounded, 1);
        assert_eq!(scip.documents()[0].locals().len(), 1);
    }

    /// An occurrence placed by the typed range newer indexers write in
    /// place of the packed one: `single_line_range` (field 8) or
    /// `multi_line_range` (field 9), each a message whose fields left at
    /// zero are not written.
    fn typed(field: u64, numbers: &[(u64, u64)], symbol: &str) -> Vec<u8> {
        let mut range = Writer::default();
        numbers
            .iter()
            .for_each(|&(number, value)| range.varint(number, value));
        let mut one = Writer::default();
        one.bytes(field, &range.bytes);
        one.bytes(2, symbol.as_bytes());
        one.bytes
    }

    #[test]
    fn an_occurrence_placed_by_a_typed_range_is_read_where_it_starts() {
        let written = document(
            "src/a.go",
            &[
                typed(8, &[(1, 4), (2, 2), (3, 6)], AREA),
                typed(8, &[(3, 9)], AREA),
                typed(9, &[(1, 7), (2, 1), (3, 9), (4, 2)], AREA),
                typed(9, &[(1, 1 << 40), (3, 2)], AREA),
            ],
        );
        let scip = read(&index(&[written])).expect("a whole index");
        assert_eq!(scip.skipped().ranges, 1, "a line past an int32");
        let [only] = scip.documents() else {
            panic!("one document kept");
        };
        let read: Vec<(usize, usize)> = only
            .occurrences()
            .iter()
            .map(|one| (one.line(), one.column()))
            .collect();
        assert_eq!(read, [(5, 2), (1, 0), (8, 1)]);
    }

    #[test]
    fn an_implementation_a_symbol_s_information_names_is_read() {
        let mut relationship = Writer::default();
        relationship.bytes(1, AREA.as_bytes());
        relationship.varint(3, 1);
        let mut information = Writer::default();
        let by = "rust-analyzer cargo calls 0.1.0 square/impl#[Square][Shape]area().";
        information.bytes(1, by.as_bytes());
        information.bytes(4, &relationship.bytes);
        let mut found = Writer::default();
        found.bytes(1, b"src/square.rs");
        found.bytes(3, &information.bytes);
        let scip = read(&index(&[found.bytes])).expect("a whole index");
        let implementations: Vec<(String, String)> = scip.documents()[0]
            .implementations()
            .map(|(by, of)| (by.to_string(), of.to_string()))
            .collect();
        assert_eq!(
            implementations,
            [(
                "cargo calls . square/impl#[Square][Shape]area().".to_owned(),
                "cargo calls . geometry/Shape#area().".to_owned()
            )]
        );
    }

    #[test]
    fn an_index_past_the_largest_is_refused_unread() {
        let bytes = index(&[document("src/a.rs", &[])]);
        assert!(read_within(&bytes, bytes.len(), MOST_OCCURRENCES).is_ok());
        assert_eq!(
            read_within(&bytes, bytes.len() - 1, MOST_OCCURRENCES),
            Err(ScipError::TooLarge { bytes: bytes.len() })
        );
    }

    #[test]
    fn a_document_field_that_is_no_message_refuses_the_index() {
        let mut out = Writer::default();
        out.varint(2, 7);
        assert!(matches!(
            read(&out.bytes),
            Err(ScipError::Malformed { at: 0, .. })
        ));
    }
}
