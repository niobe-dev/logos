// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Prisma schemas, read for the models they declare: each `model`, `view`,
//! composite `type` and `enum` is a part, and each field of a model, a view
//! or a type a part under it. A `datasource` or a `generator` block, which
//! configures the client rather than declaring data, is no part, nor is an
//! enum's value or a block attribute (`@@map`).
//!
//! Like SQL, a schema is read with no grammar: the language is a sequence
//! of blocks, `keyword Name { … }`, each field one line of its body, so a
//! few rules read it — strings in double quotes with backslash escapes,
//! `//` comments, `///` documentation among them, and brackets counted so a
//! brace inside an attribute's arguments ends no block. A name is kept as
//! written, since Prisma's are case-sensitive. Hashes take in every token
//! but comments, so spacing within a line and comments change none.
//!
//! A schema declares no function: a field is data a model holds, read and
//! written through the client Prisma generates, so no part takes a
//! parameter, and a file's parameters are read as none rather than left
//! unread.

use std::collections::BTreeSet;

use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::symbol::{Descriptor, Name};
use niobe_logos_core::{NodeKind, NonEmpty, RepoPath, Sha256, Symbol};

use crate::language::{Language, Reading};
use crate::{FileItems, Item, LARGEST, Manifest, Place, Span, Surroundings, SyntaxError};

/// The Prisma reader's version and the form a file is kept in.
pub const PRISMA_PARSER: &str = "prisma/3";

/// The manager every Prisma part is named under.
const MANAGER: &str = "prisma";

/// The package every Prisma part is in.
const PACKAGE: &str = ".";

/// The block keywords that declare a part, and whether the block's lines
/// are fields, each a part under it.
const BLOCKS: &[(&str, bool)] = &[
    ("model", true),
    ("view", true),
    ("type", true),
    ("enum", false),
];

/// Prisma's schema language, read by its blocks rather than by a grammar.
#[derive(Debug, Clone, Copy, Default)]
pub struct Prisma;

impl Language for Prisma {
    fn name(&self) -> &str {
        "Prisma"
    }

    fn claims(&self, path: &RepoPath) -> bool {
        path.as_str().ends_with(".prisma")
    }

    fn parser(&self) -> &str {
        PRISMA_PARSER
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
        let _ = (place, reading);
        read(source)
    }
}

fn read(source: &str) -> Result<FileItems, SyntaxError> {
    if source.len() > LARGEST {
        return Err(SyntaxError::TooLarge);
    }
    let tokens = lex(source.as_bytes());
    let mut reader = Reader {
        source: source.as_bytes(),
        tokens: &tokens,
        items: Vec::new(),
        seen: BTreeSet::new(),
        duplicates: Vec::new(),
        unnamed: 0,
    };
    reader.blocks();
    let surface = reader.surface();
    let Reader {
        mut items,
        duplicates,
        unnamed,
        ..
    } = reader;
    items.sort_by_key(|item| item.span.bytes.start);
    Ok(FileItems {
        package: PACKAGE.to_owned(),
        module: Vec::new(),
        items,
        references: Vec::new(),
        surface,
        duplicates,
        unnamed,
        endpoints: Vec::new(),
        parameters: Some(Vec::new()),
        calls: Vec::new(),
    })
}

/// What a token is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A name, a keyword or a number.
    Word,
    /// A string in double quotes.
    Text,
    /// One byte of punctuation.
    Punct,
    /// A comment, which no hash takes in.
    Comment,
}

/// A token, by its bytes in the file and the line it starts on, counted
/// from 0.
#[derive(Debug, Clone, Copy)]
struct Token {
    kind: Kind,
    start: usize,
    end: usize,
    line: usize,
}

/// The tokens of `source`, in order, white space left out; a string or a
/// comment ends at its line's end where nothing closes it first.
fn lex(source: &[u8]) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut at = 0;
    let mut line = 0;
    while let Some(&byte) = source.get(at) {
        if byte == b'\n' {
            line += 1;
            at += 1;
            continue;
        }
        if byte.is_ascii_whitespace() {
            at += 1;
            continue;
        }
        let start = at;
        let rest = source.get(at..).unwrap_or_default();
        let kind = if rest.starts_with(b"//") {
            at += rest
                .iter()
                .position(|&byte| byte == b'\n')
                .unwrap_or(rest.len());
            Kind::Comment
        } else if byte == b'"' {
            at += 1;
            while let Some(&inside) = source.get(at) {
                if inside == b'\n' {
                    break;
                }
                at += 1;
                if inside == b'\\' {
                    if source.get(at).is_some_and(|&next| next != b'\n') {
                        at += 1;
                    }
                } else if inside == b'"' {
                    break;
                }
            }
            Kind::Text
        } else if is_word_byte(byte) {
            at += rest
                .iter()
                .position(|&byte| !is_word_byte(byte))
                .unwrap_or(rest.len());
            Kind::Word
        } else {
            at += 1;
            Kind::Punct
        };
        tokens.push(Token {
            kind,
            start,
            end: at,
            line,
        });
    }
    tokens
}

/// Whether `byte` is part of a word: a letter, a digit, `_`, or any byte of
/// a character past ASCII.
fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte >= 0x80
}

struct Reader<'a> {
    source: &'a [u8],
    tokens: &'a [Token],
    items: Vec<Item>,
    seen: BTreeSet<Symbol>,
    duplicates: Vec<Symbol>,
    unnamed: usize,
}

impl Reader<'_> {
    fn text(&self, token: &Token) -> &[u8] {
        self.source.get(token.start..token.end).unwrap_or_default()
    }

    fn code(&self, at: usize) -> Option<&Token> {
        self.tokens
            .get(at)
            .filter(|token| token.kind != Kind::Comment)
    }

    fn is_punct(&self, at: usize, punct: u8) -> bool {
        self.code(at)
            .is_some_and(|token| token.kind == Kind::Punct && self.text(token) == [punct])
    }

    /// The index of the next token after `at` that is no comment.
    fn next_code(&self, at: usize) -> Option<usize> {
        (at + 1..self.tokens.len()).find(|&next| self.code(next).is_some())
    }

    /// Reads each top-level block: a keyword, a name and a braced body, the
    /// body's braces and brackets counted so its end is found.
    fn blocks(&mut self) {
        let mut at = 0;
        while at < self.tokens.len() {
            let Some(keyword) = self.code(at).filter(|token| token.kind == Kind::Word) else {
                at += 1;
                continue;
            };
            let keyword = String::from_utf8_lossy(self.text(keyword)).into_owned();
            let Some(&(_, fielded)) = BLOCKS.iter().find(|(named, _)| *named == keyword) else {
                at = self.past_block(at);
                continue;
            };
            let name = self.next_code(at);
            let open = name.and_then(|name| self.next_code(name));
            let named = name.filter(|&name| {
                self.code(name)
                    .is_some_and(|token| token.kind == Kind::Word)
            });
            match (named, open.filter(|&open| self.is_punct(open, b'{'))) {
                (Some(name), Some(open)) => {
                    let close = self.close_of(open);
                    self.block(at, name, open, close, fielded);
                    at = close.map_or(self.tokens.len(), |close| close + 1);
                }
                _ => {
                    self.unnamed = self.unnamed.saturating_add(1);
                    at = self.past_block(at);
                }
            }
        }
    }

    /// The token after the block whose `{` is on the line of the word at
    /// `at`, or the first token of the next line where none is, so a line
    /// is looked at once however many words it holds.
    fn past_block(&self, at: usize) -> usize {
        let line = self.tokens.get(at).map_or(0, |token| token.line);
        let mut next = at + 1;
        while let Some(token) = self.tokens.get(next) {
            if token.line != line {
                return next;
            }
            if self.is_punct(next, b'{') {
                return self
                    .close_of(next)
                    .map_or(self.tokens.len(), |close| close + 1);
            }
            next += 1;
        }
        next
    }

    /// The `}` closing the `{` at `open`, braces counted: an attribute's
    /// arguments hold none but in strings.
    fn close_of(&self, open: usize) -> Option<usize> {
        let mut depth: usize = 0;
        for at in open..self.tokens.len() {
            if self.is_punct(at, b'{') {
                depth += 1;
            } else if self.is_punct(at, b'}') {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(at);
                }
            }
        }
        None
    }

    fn block(
        &mut self,
        keyword: usize,
        name: usize,
        open: usize,
        close: Option<usize>,
        fielded: bool,
    ) {
        let Some(type_name) = self.name(name) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let descriptors = vec![Descriptor::Type(type_name)];
        let end = close.unwrap_or(self.tokens.len().saturating_sub(1));
        let Some(symbol) = self.symbol(descriptors.clone()) else {
            return;
        };
        let mut signature = Hasher::new();
        self.feed(&mut signature, (keyword..open).filter(|&at| at != name));
        let mut body = Hasher::new();
        self.feed(&mut body, open..=end);
        let first = self.comments_above(keyword);
        let item = self.item(
            symbol.clone(),
            NodeKind::Type,
            None,
            (first, end),
            (keyword, open),
            (signature.finish(), Some(body.finish())),
        );
        self.items.extend(item);
        if fielded {
            self.fields(open + 1, end, &descriptors, &symbol);
        }
    }

    /// The fields between `from` and `end`: each line's tokens, its first a
    /// name, but a block attribute's, which opens with `@@`.
    fn fields(&mut self, from: usize, end: usize, owner: &[Descriptor], parent: &Symbol) {
        let mut at = from;
        while at < end {
            let Some(first) = self.code(at).copied() else {
                at += 1;
                continue;
            };
            let mut last = at;
            let mut depth: usize = 0;
            let mut next = at + 1;
            while next < end {
                let Some(token) = self.tokens.get(next) else {
                    break;
                };
                if depth == 0 && token.line != first.line {
                    break;
                }
                if token.kind == Kind::Punct {
                    match self.text(token) {
                        b"(" | b"[" | b"{" => depth += 1,
                        b")" | b"]" | b"}" => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                }
                if token.kind != Kind::Comment {
                    last = next;
                }
                next += 1;
            }
            if first.kind == Kind::Word {
                self.field(at, last, owner, parent);
            }
            at = next;
        }
    }

    fn field(&mut self, first: usize, last: usize, owner: &[Descriptor], parent: &Symbol) {
        let Some(name) = self.name(first) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let mut descriptors = owner.to_vec();
        descriptors.push(Descriptor::Term(name));
        let Some(symbol) = self.symbol(descriptors) else {
            return;
        };
        let mut signature = Hasher::new();
        self.feed(&mut signature, first + 1..=last);
        let top = self.comments_above(first);
        let item = self.item(
            symbol,
            NodeKind::Function,
            Some(parent.clone()),
            (top, last),
            (first, last + 1),
            (signature.finish(), None),
        );
        self.items.extend(item);
    }

    fn name(&self, at: usize) -> Option<Name> {
        let token = self.code(at)?;
        let text = std::str::from_utf8(self.text(token)).ok()?;
        Name::new(text).ok()
    }

    fn symbol(&mut self, descriptors: Vec<Descriptor>) -> Option<Symbol> {
        let Some(symbol) =
            NonEmpty::from_vec(descriptors).and_then(|all| Symbol::new(MANAGER, PACKAGE, all).ok())
        else {
            self.unnamed = self.unnamed.saturating_add(1);
            return None;
        };
        if !self.seen.insert(symbol.clone()) {
            self.duplicates.push(symbol);
            return None;
        }
        Some(symbol)
    }

    /// A part spanning the tokens `span`, its signature the source from the
    /// first token of `signature` to the start of its second, trimmed.
    fn item(
        &self,
        symbol: Symbol,
        kind: NodeKind,
        parent: Option<Symbol>,
        span: (usize, usize),
        signature: (usize, usize),
        hashes: (Sha256, Option<Sha256>),
    ) -> Option<Item> {
        let (first, last) = (self.tokens.get(span.0)?, self.tokens.get(span.1)?);
        let start = self.tokens.get(signature.0)?.start;
        let end = self
            .tokens
            .get(signature.1)
            .map_or(last.end, |token| token.start.min(last.end));
        let written = self
            .source
            .get(start..end.max(start))
            .map(|text| String::from_utf8_lossy(text).trim().to_owned())
            .unwrap_or_default();
        Some(Item {
            symbol,
            kind,
            parent,
            span: Span {
                first_line: first.line + 1,
                last_line: last.line + 1,
                bytes: first.start..last.end,
            },
            signature: written,
            signature_hash: hashes.0,
            body_hash: hashes.1,
            surface_hash: None,
        })
    }

    /// The first of the comments directly above the token at `at`, each on
    /// the line before the next and opening its line, or `at` where there is
    /// none: a comment after code on its line is that code's.
    fn comments_above(&self, at: usize) -> usize {
        let mut top = at;
        while top > 0 {
            let (Some(above), Some(below)) = (self.tokens.get(top - 1), self.tokens.get(top))
            else {
                break;
            };
            let opens_its_line = top < 2
                || self
                    .tokens
                    .get(top - 2)
                    .is_none_or(|before| before.line < above.line);
            if above.kind != Kind::Comment || above.line + 1 < below.line || !opens_its_line {
                break;
            }
            top -= 1;
        }
        top
    }

    /// Feeds each token of `range` but comments, with a zero byte after it.
    fn feed(&self, hasher: &mut Hasher, range: impl Iterator<Item = usize>) {
        for at in range {
            if let Some(token) = self.code(at) {
                hasher.update(self.text(token));
                hasher.update(&[0]);
            }
        }
    }

    fn surface(&self) -> Sha256 {
        let mut hasher = Hasher::new();
        self.feed(&mut hasher, 0..self.tokens.len());
        hasher.finish()
    }
}
