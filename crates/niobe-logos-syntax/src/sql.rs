// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! SQL, read for the objects a schema creates: each table, view,
//! materialized view, type, function and procedure a `CREATE` statement
//! makes is a part, each column of a table a part under it, and each index
//! and trigger a part named under the table it is `ON` and held by the file,
//! since its statement is not inside the table's.
//!
//! SQL has a dialect for every database and no grammar reads them all, so
//! the reader is no grammar: it splits a file into statements by its tokens
//! and reads only how a `CREATE` statement opens — its kind and its name —
//! and where its body starts. A statement it does not know, an `INSERT` or
//! an `ALTER`, is no part, and one it cannot read is passed over without
//! the rest of the file. The tokens are those the common dialects share:
//! strings in single quotes, doubling the quote or escaping it with a
//! backslash as MySQL does; identifiers in double quotes, backticks or, on
//! one line, square brackets; PostgreSQL's dollar-quoted bodies; `--` and
//! `/* */` comments, a block comment closing at its first `*/`. A statement
//! ends at a `;`, but inside the `BEGIN` and `END` of a routine or a
//! trigger, at a line of T-SQL's `GO`, or at the delimiter a MySQL
//! `DELIMITER` line sets. Statements are split as the tokens come, and a
//! statement's tokens are kept only where it opens `CREATE`, so a file of
//! `INSERT`s or `COPY` data is read in the memory its text takes.
//!
//! A name is read as the database folds it where it is not quoted: in
//! lower case, which is PostgreSQL's fold; a quoted name is kept as
//! written. A schema-qualified name's schemas are namespaces. Hashes take
//! in every token but comments, each unquoted word in lower case, so a
//! keyword's case changes no hash. A migration's `ALTER TABLE` is no part:
//! a table it changes keeps the hashes of its `CREATE`.
//!
//! A function's or a procedure's parameters are parts under it, each read
//! from the list in parentheses after its name or, for a T-SQL procedure
//! written without them, from the `@` names up to its `AS`: an argument
//! mode before the name (`IN`, `OUT`, `INOUT`, `VARIADIC`) is passed over, a
//! `VARIADIC` one takes every argument from its place on, and a T-SQL name
//! keeps its `@`. PostgreSQL lets a parameter go unnamed, `f(integer)`, so
//! an entry whose only word before its default is a type, or whose first
//! word opens a type of several (`double precision`), is no part, though it
//! keeps its place. A routine's body is often a string only the database
//! parses, so a parameter's uses are not read, nor the calls a body makes.
//! A column, an index and a trigger take no parameters.

use std::collections::BTreeSet;

use niobe_logos_core::sha256::Hasher;
use niobe_logos_core::symbol::{Descriptor, Name};
use niobe_logos_core::{NodeKind, NonEmpty, RepoPath, Sha256, Symbol};

use crate::language::{Language, Reading};
use crate::parameter::{self, NamePlace, Parameter};
use crate::{FileItems, Item, LARGEST, Manifest, Place, Span, Surroundings, SyntaxError};

/// The SQL reader's version and the form a file is kept in.
pub const SQL_PARSER: &str = "sql/3";

/// The manager every SQL part is named under.
const MANAGER: &str = "sql";

/// The package every SQL part is in: a schema names no package of its own.
const PACKAGE: &str = ".";

/// SQL, read by its statements rather than by a grammar.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sql;

impl Language for Sql {
    fn name(&self) -> &str {
        "SQL"
    }

    fn claims(&self, path: &RepoPath) -> bool {
        path.as_str().ends_with(".sql")
    }

    fn parser(&self) -> &str {
        SQL_PARSER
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
    let bytes = source.as_bytes();
    let mut reader = Reader {
        source: bytes,
        tokens: Vec::new(),
        items: Vec::new(),
        seen: BTreeSet::new(),
        duplicates: Vec::new(),
        unnamed: 0,
        parameters: Vec::new(),
    };
    let surface = reader.statements(Lexer::new(bytes));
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
        package: PACKAGE.to_owned(),
        module: Vec::new(),
        items,
        references: Vec::new(),
        surface,
        duplicates,
        unnamed,
        endpoints: Vec::new(),
        parameters: Some(parameters),
        calls: Vec::new(),
    })
}

/// What a token is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// An unquoted word: a keyword, a name, a number.
    Word,
    /// A name in double quotes, backticks or square brackets.
    Quoted,
    /// A string, or a dollar-quoted body.
    Text,
    /// One byte of punctuation.
    Punct,
    /// A comment, which no hash takes in.
    Comment,
    /// Where a statement ends: a `;`, a `GO` line, or the delimiter a
    /// `DELIMITER` line set.
    End,
    /// A `DELIMITER` line, which is no statement.
    Delimiter,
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

/// The tokens of a source, in order, white space left out. Every byte is
/// looked at a bounded number of times: a token unclosed runs to the end of
/// the file, and a square bracket with no close on its line is remembered as
/// such for the rest of the line.
struct Lexer<'a> {
    source: &'a [u8],
    at: usize,
    line: usize,
    /// Whether nothing but white space has been read on the line so far.
    line_start: bool,
    /// The delimiter a `DELIMITER` line set, where it is not `;`.
    delimiter: Option<Vec<u8>>,
    /// The end of a line on which a `[` was found with no `]` after it.
    unclosed_bracket_until: usize,
}

impl Iterator for Lexer<'_> {
    type Item = Token;

    fn next(&mut self) -> Option<Token> {
        while let Some(&byte) = self.source.get(self.at) {
            if byte == b'\n' {
                self.line = self.line.saturating_add(1);
                self.line_start = true;
                self.at = self.at.saturating_add(1);
                continue;
            }
            if byte.is_ascii_whitespace() {
                self.at = self.at.saturating_add(1);
                continue;
            }
            let start = self.at;
            let line = self.line;
            let kind = self.token(byte);
            self.line_start = false;
            return Some(Token {
                kind,
                start,
                end: self.at,
                line,
            });
        }
        None
    }
}

impl<'a> Lexer<'a> {
    const fn new(source: &'a [u8]) -> Self {
        Self {
            source,
            at: 0,
            line: 0,
            line_start: true,
            delimiter: None,
            unclosed_bracket_until: 0,
        }
    }

    /// Reads the token starting at `self.at`, whose first byte is `byte`,
    /// leaving `self.at` past it, and says what it is.
    fn token(&mut self, byte: u8) -> Kind {
        if self.line_start
            && let Some(kind) = self.line_command()
        {
            return kind;
        }
        if let Some(delimiter) = &self.delimiter
            && self.rest().starts_with(delimiter)
        {
            self.at = self.at.saturating_add(delimiter.len());
            return Kind::End;
        }
        match byte {
            b'-' if self.rest().starts_with(b"--") => {
                self.skip_line();
                Kind::Comment
            }
            b'/' if self.rest().starts_with(b"/*") => {
                self.past(b"*/", 2);
                Kind::Comment
            }
            b'\'' => {
                self.quoted(b'\'', true);
                Kind::Text
            }
            b'"' => {
                self.quoted(b'"', false);
                Kind::Quoted
            }
            b'`' => {
                self.quoted(b'`', false);
                Kind::Quoted
            }
            b'[' => self.bracketed(),
            b'$' => self.dollar(),
            b';' if self.delimiter.is_none() => {
                self.at = self.at.saturating_add(1);
                Kind::End
            }
            _ if is_word_byte(byte) => {
                self.word();
                Kind::Word
            }
            _ => {
                self.at = self.at.saturating_add(1);
                Kind::Punct
            }
        }
    }

    fn rest(&self) -> &[u8] {
        self.source.get(self.at..).unwrap_or_default()
    }

    /// The line from `self.at` to its end, its end left out.
    fn line_rest(&self) -> &[u8] {
        let rest = self.rest();
        let end = rest
            .iter()
            .position(|&byte| byte == b'\n')
            .unwrap_or(rest.len());
        rest.get(..end).unwrap_or_default()
    }

    /// A `GO` line or a `DELIMITER` line at `self.at`, the line's first
    /// token, read whole.
    fn line_command(&mut self) -> Option<Kind> {
        let line = self.line_rest();
        let words: Vec<&[u8]> = line
            .split(u8::is_ascii_whitespace)
            .filter(|word| !word.is_empty())
            .collect();
        let first = words.first()?;
        if first.eq_ignore_ascii_case(b"go")
            && (words.len() == 1
                || (words.len() == 2 && words.get(1)?.iter().all(u8::is_ascii_digit)))
        {
            let len = line.len();
            self.at = self.at.saturating_add(len);
            return Some(Kind::End);
        }
        if first.eq_ignore_ascii_case(b"delimiter") && words.len() == 2 {
            let delimiter = words.get(1)?.to_vec();
            let len = line.len();
            self.delimiter = (delimiter != b";").then_some(delimiter);
            self.at = self.at.saturating_add(len);
            return Some(Kind::Delimiter);
        }
        None
    }

    fn skip_line(&mut self) {
        self.at = self.at.saturating_add(self.line_rest().len());
    }

    /// Moves past the first `close` after the `skip` bytes that open the
    /// token, or to the end of the file where there is none, counting the
    /// lines on the way.
    fn past(&mut self, close: &[u8], skip: usize) {
        let from = self.at.saturating_add(skip).min(self.source.len());
        let rest = self.source.get(from..).unwrap_or_default();
        let end = find(rest, close).map_or(self.source.len(), |found| {
            from.saturating_add(found).saturating_add(close.len())
        });
        self.count_lines(self.at, end);
        self.at = end;
    }

    /// Moves past a token quoted by `quote`, a doubled quote standing for
    /// one and, where `backslash` is set, a backslash escaping the byte
    /// after it.
    fn quoted(&mut self, quote: u8, backslash: bool) {
        let mut at = self.at.saturating_add(1);
        while let Some(&byte) = self.source.get(at) {
            at = at.saturating_add(1);
            if backslash && byte == b'\\' {
                at = at.saturating_add(1);
            } else if byte == quote {
                if self.source.get(at) == Some(&quote) {
                    at = at.saturating_add(1);
                } else {
                    break;
                }
            }
        }
        let end = at.min(self.source.len());
        self.count_lines(self.at, end);
        self.at = end;
    }

    /// A name in square brackets, where its `]` is on the same line;
    /// otherwise the `[` alone, as an array's is.
    fn bracketed(&mut self) -> Kind {
        if self.at >= self.unclosed_bracket_until {
            let rest = self.rest();
            let stop = rest
                .iter()
                .position(|&byte| byte == b']' || byte == b'\n')
                .unwrap_or(rest.len());
            if rest.get(stop) == Some(&b']') {
                self.at = self.at.saturating_add(stop).saturating_add(1);
                return Kind::Quoted;
            }
            self.unclosed_bracket_until = self.at.saturating_add(stop);
        }
        self.at = self.at.saturating_add(1);
        Kind::Punct
    }

    /// A dollar-quoted body, `$tag$ … $tag$`, or a `$` that opens none, as
    /// a parameter's `$1` does.
    fn dollar(&mut self) -> Kind {
        let rest = self.rest();
        let tag_end = rest
            .iter()
            .skip(1)
            .position(|&byte| !(byte.is_ascii_alphanumeric() || byte == b'_'))
            .map(|found| found.saturating_add(1));
        let opens = tag_end.is_some_and(|end| {
            rest.get(end) == Some(&b'$') && rest.get(1).is_none_or(|first| !first.is_ascii_digit())
        });
        match tag_end.filter(|_| opens) {
            Some(end) => {
                let tag = rest.get(..=end).unwrap_or_default().to_vec();
                self.past(&tag, tag.len());
                Kind::Text
            }
            None => {
                self.at = self.at.saturating_add(1);
                Kind::Punct
            }
        }
    }

    fn word(&mut self) {
        let rest = self.rest();
        let len = rest
            .iter()
            .position(|&byte| !(is_word_byte(byte) || byte == b'$'))
            .unwrap_or(rest.len());
        self.at = self.at.saturating_add(len);
    }

    fn count_lines(&mut self, from: usize, to: usize) {
        let lines = self
            .source
            .get(from..to)
            .unwrap_or_default()
            .iter()
            .filter(|&&byte| byte == b'\n')
            .count();
        self.line = self.line.saturating_add(lines);
    }
}

/// Whether `byte` opens an unquoted word: a letter, a digit, `_`, or any
/// byte of a character past ASCII, which no punctuation is.
fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte >= 0x80
}

/// Where `needle` first starts in `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let first = *needle.first()?;
    let mut from = 0;
    while let Some(found) = haystack.get(from..)?.iter().position(|&byte| byte == first) {
        let at = from.saturating_add(found);
        if haystack.get(at..)?.starts_with(needle) {
            return Some(at);
        }
        from = at.saturating_add(1);
    }
    None
}

/// A statement: its tokens, from the first after the last statement's end
/// to its own end, which is left out.
#[derive(Debug, Clone)]
struct Statement {
    /// The tokens, comments among them, by their index in those kept.
    tokens: std::ops::Range<usize>,
    /// The token that ended it, where one did.
    end: Option<usize>,
}

/// The words that open a block whose `END` closes it inside a routine or a
/// trigger, so a `;` inside it ends no statement.
const OPENERS: &[&str] = &["begin", "case"];

/// The words after an `END` that close a block no opener above counts.
const UNCOUNTED: &[&str] = &["if", "loop", "while", "repeat", "for"];

/// Where statements end, read a token at a time: at each end, but at a
/// `;` inside the `BEGIN` and `END` of a statement creating a routine or a
/// trigger.
#[derive(Debug, Default)]
struct Split {
    depth: usize,
    routine: bool,
    words: usize,
    creates: bool,
}

impl Split {
    /// Whether `token`, followed by `next`, ends the statement it is in;
    /// where it does, the next statement starts afresh.
    fn ends(&mut self, source: &[u8], token: &Token, next: Option<&Token>) -> bool {
        match token.kind {
            Kind::End | Kind::Delimiter if self.depth == 0 || text(source, token) != b";" => {
                *self = Self::default();
                true
            }
            Kind::Word => {
                let word = lower(text(source, token));
                self.words = self.words.saturating_add(1);
                if self.words == 1 {
                    self.creates = word == "create";
                }
                if self.creates
                    && self.words <= 8
                    && matches!(word.as_str(), "function" | "procedure" | "trigger")
                {
                    self.routine = true;
                }
                if self.routine && OPENERS.contains(&word.as_str()) {
                    self.depth = self.depth.saturating_add(1);
                } else if self.routine && word == "end" {
                    let next = next
                        .filter(|next| next.kind == Kind::Word)
                        .map(|next| lower(text(source, next)));
                    if !next.is_some_and(|next| UNCOUNTED.contains(&next.as_str())) {
                        self.depth = self.depth.saturating_sub(1);
                    }
                }
                false
            }
            Kind::Quoted
            | Kind::Text
            | Kind::Punct
            | Kind::Comment
            | Kind::End
            | Kind::Delimiter => false,
        }
    }
}

fn text<'a>(source: &'a [u8], token: &Token) -> &'a [u8] {
    source.get(token.start..token.end).unwrap_or_default()
}

fn lower(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_ascii_lowercase()
}

/// What a `CREATE` statement makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Object {
    Table,
    View,
    Type,
    Routine,
    Index,
    Trigger,
}

/// Each kind of object by the word that names it after `CREATE`.
const OBJECTS: &[(&str, Object)] = &[
    ("table", Object::Table),
    ("view", Object::View),
    ("type", Object::Type),
    ("function", Object::Routine),
    ("procedure", Object::Routine),
    ("index", Object::Index),
    ("trigger", Object::Trigger),
];

/// The words that may stand between `CREATE` and the kind of object.
const MODIFIERS: &[&str] = &[
    "or",
    "replace",
    "alter",
    "temp",
    "temporary",
    "unlogged",
    "global",
    "local",
    "materialized",
    "unique",
    "clustered",
    "nonclustered",
    "recursive",
    "secure",
    "volatile",
    "transient",
    "external",
    "virtual",
    "fulltext",
    "spatial",
    "constraint",
    "definer",
    "algorithm",
    "sql",
    "security",
    "invoker",
    "aggregate",
];

/// The words that open an entry of a table's list that is no column.
const CONSTRAINTS: &[&str] = &[
    "constraint",
    "primary",
    "foreign",
    "unique",
    "check",
    "exclude",
    "like",
];

/// The words that open an index or a period in MySQL, SQL Server or
/// MariaDB but that PostgreSQL lets a column be named: a constraint where
/// what follows is one — a list, another such word, or a name and then a
/// list — and a column where it is a type (`key varchar(20)`).
const CONSTRAINTS_IF_FOLLOWED: &[&str] = &["key", "index", "fulltext", "spatial", "period"];

/// The words after a `PERIOD`, `KEY` or `INDEX` that continue a constraint.
const CONTINUING: &[&str] = &["key", "index", "for"];

/// The types a column named by a word of [`CONSTRAINTS_IF_FOLLOWED`] is
/// read by where a list follows them, as `key varchar(20)` does.
const TYPES_WITH_LISTS: &[&str] = &[
    "char",
    "character",
    "varchar",
    "nchar",
    "nvarchar",
    "binary",
    "varbinary",
    "bit",
    "numeric",
    "decimal",
    "float",
    "double",
    "time",
    "timestamp",
    "datetime",
    "datetime2",
    "interval",
    "int",
    "integer",
    "bigint",
    "smallint",
    "tinyint",
    "enum",
    "set",
];

/// A qualified name as written: its tokens and the names they read as.
struct Qualified {
    /// The first token and the one after the last, by index in the file's.
    tokens: std::ops::Range<usize>,
    names: Vec<Name>,
}

struct Reader<'a> {
    source: &'a [u8],
    /// The tokens of the statement read now, where it opens `CREATE`; no
    /// other statement's are kept, so a file of data holds none at once.
    tokens: Vec<Token>,
    items: Vec<Item>,
    seen: BTreeSet<Symbol>,
    duplicates: Vec<Symbol>,
    unnamed: usize,
    parameters: Vec<Parameter>,
}

/// The argument modes that may be written before a routine's parameter.
const MODES: &[&str] = &["in", "out", "inout", "variadic"];

/// The words that open a type of several words, so that a parameter list's
/// entry opening with one is a type written alone rather than a name and a
/// type.
const SEVERAL_WORD_TYPES: &[&str] = &[
    "double",
    "character",
    "char",
    "national",
    "nchar",
    "bit",
    "timestamp",
    "time",
    "interval",
];

impl Reader<'_> {
    /// Reads each statement `lexer` yields, keeping the tokens of one only
    /// where it opens `CREATE`, and says the file's surface: every
    /// statement's tokens but comments.
    fn statements(&mut self, lexer: Lexer<'_>) -> Sha256 {
        let mut surface = Hasher::new();
        let mut split = Split::default();
        let mut lexer = lexer.peekable();
        let mut coded = false;
        let mut keeping = true;
        while let Some(token) = lexer.next() {
            if split.ends(self.source, &token, lexer.peek()) {
                if token.kind == Kind::End {
                    self.tokens.push(token);
                }
                self.kept(token.kind == Kind::End);
                if coded {
                    surface.update(&[1]);
                }
                coded = false;
                keeping = true;
                continue;
            }
            if token.kind != Kind::Comment {
                feed_token(&mut surface, self.source, &token);
                if !coded {
                    keeping = token.kind == Kind::Word
                        && text(self.source, &token).eq_ignore_ascii_case(b"create");
                    if !keeping {
                        self.tokens.clear();
                    }
                }
                coded = true;
            }
            if keeping {
                self.tokens.push(token);
            }
        }
        self.kept(false);
        if coded {
            surface.update(&[1]);
        }
        surface.finish()
    }

    /// Reads the statement whose tokens are kept, the last of them its end
    /// where `ended`, and lets them go.
    fn kept(&mut self, ended: bool) {
        let count = self.tokens.len();
        let statement = match ended {
            true => Statement {
                tokens: 0..count.saturating_sub(1),
                end: count.checked_sub(1),
            },
            false => Statement {
                tokens: 0..count,
                end: None,
            },
        };
        if !statement.tokens.is_empty() {
            self.statement(&statement);
        }
        self.tokens.clear();
    }

    fn token(&self, at: usize) -> Option<&Token> {
        self.tokens.get(at)
    }

    fn word(&self, at: usize) -> Option<String> {
        self.token(at)
            .filter(|token| token.kind == Kind::Word)
            .map(|token| lower(text(self.source, token)))
    }

    fn is_punct(&self, at: usize, punct: u8) -> bool {
        self.token(at)
            .is_some_and(|token| token.kind == Kind::Punct && text(self.source, token) == [punct])
    }

    /// The code tokens of `statement`, comments left out, by index.
    fn code(&self, statement: &Statement) -> Vec<usize> {
        statement
            .tokens
            .clone()
            .filter(|&at| {
                self.token(at)
                    .is_some_and(|token| token.kind != Kind::Comment)
            })
            .collect()
    }

    fn statement(&mut self, statement: &Statement) {
        let code = self.code(statement);
        let Some((object, after)) = self.opening(&code) else {
            return;
        };
        let mut at = after;
        if object == Object::Index && self.word_at(&code, at).as_deref() == Some("concurrently") {
            at += 1;
        }
        if self.word_at(&code, at).as_deref() == Some("if") {
            at += 3;
        }
        let Some(name) = self.qualified(&code, at) else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let rest = code
            .iter()
            .position(|&index| index >= name.tokens.end)
            .unwrap_or(code.len());
        let after_name = code.get(rest..).unwrap_or_default();
        match object {
            Object::Table | Object::View | Object::Type => {
                self.typed(statement, &code, &name, object, after_name);
            }
            Object::Routine => {
                let body = self.routine_body(after_name);
                let descriptors = namespaced(&name.names, |last| Descriptor::Method {
                    name: last,
                    disambiguator: None,
                });
                let added = self.add(Part {
                    statement,
                    code: &code,
                    name: &name,
                    body,
                    descriptors,
                    kind: NodeKind::Function,
                    parent: None,
                });
                if let Some(routine) = added {
                    self.routine_parameters(after_name, &routine);
                }
            }
            Object::Index | Object::Trigger => {
                self.on_table(statement, &code, &name, object, after_name);
            }
        }
    }

    fn word_at(&self, code: &[usize], at: usize) -> Option<String> {
        code.get(at).and_then(|&index| self.word(index))
    }

    /// What a statement creates and where in `code` the words after its
    /// kind start, where it opens `CREATE`, then modifiers and options
    /// given a value with `=`, then the kind of object.
    fn opening(&self, code: &[usize]) -> Option<(Object, usize)> {
        if self.word_at(code, 0).as_deref() != Some("create") {
            return None;
        }
        let mut at = 1;
        let mut materialized = false;
        loop {
            let &index = code.get(at)?;
            if self.is_punct(index, b'=') {
                at += 2;
                while code
                    .get(at)
                    .is_some_and(|&index| self.is_punct(index, b'@'))
                {
                    at += 2;
                }
                continue;
            }
            let word = self.word(index)?;
            if let Some(&(_, object)) = OBJECTS.iter().find(|(named, _)| *named == word) {
                let object = if materialized { Object::View } else { object };
                return Some((object, at + 1));
            }
            if !MODIFIERS.contains(&word.as_str()) {
                return None;
            }
            materialized |= word == "materialized";
            at += 1;
        }
    }

    /// The qualified name starting at `code[at]`: names joined by `.`, each
    /// an unquoted word that is no keyword ending the name, or a quoted one.
    fn qualified(&self, code: &[usize], at: usize) -> Option<Qualified> {
        let mut names = Vec::new();
        let mut position = at;
        let first = *code.get(at)?;
        loop {
            let &index = code.get(position)?;
            let token = self.token(index)?;
            let name = match token.kind {
                Kind::Word => {
                    let word = lower(text(self.source, token));
                    if names.is_empty() && matches!(word.as_str(), "on" | "as" | "using") {
                        return None;
                    }
                    Name::new(&word).ok()?
                }
                Kind::Quoted => Name::new(&unquoted(text(self.source, token))).ok()?,
                Kind::Text | Kind::Punct | Kind::Comment | Kind::End | Kind::Delimiter => {
                    return None;
                }
            };
            names.push(name);
            let dotted = code
                .get(position + 1)
                .is_some_and(|&next| self.is_punct(next, b'.'));
            if !dotted {
                let end = index.saturating_add(1);
                return Some(Qualified {
                    tokens: first..end,
                    names,
                });
            }
            position += 2;
        }
    }

    /// A table, a view or a type, and a table's columns.
    fn typed(
        &mut self,
        statement: &Statement,
        code: &[usize],
        name: &Qualified,
        object: Object,
        after_name: &[usize],
    ) {
        let body = match object {
            Object::Table => after_name
                .iter()
                .position(|&index| {
                    self.is_punct(index, b'(') || self.word(index).as_deref() == Some("as")
                })
                .map(|at| after_name.get(at..).unwrap_or_default().to_vec()),
            Object::View | Object::Type => self.at_first_word(after_name, &["as"]),
            Object::Routine | Object::Index | Object::Trigger => None,
        };
        let descriptors = namespaced(&name.names, Descriptor::Type);
        let columns = match object {
            Object::Table => body.as_deref().map(|body| self.columns(body)),
            Object::View | Object::Type | Object::Routine | Object::Index | Object::Trigger => None,
        };
        let Some(symbol) = self.add(Part {
            statement,
            code,
            name,
            body,
            descriptors: descriptors.clone(),
            kind: NodeKind::Type,
            parent: None,
        }) else {
            return;
        };
        for column in columns.unwrap_or_default() {
            self.column(&column, &descriptors, &symbol);
        }
    }

    /// The tokens of `after` from the first word of `words` written outside
    /// brackets, where one is.
    fn at_first_word(&self, after: &[usize], words: &[&str]) -> Option<Vec<usize>> {
        let mut depth: usize = 0;
        for (at, &index) in after.iter().enumerate() {
            if self.is_punct(index, b'(') {
                depth = depth.saturating_add(1);
            } else if self.is_punct(index, b')') {
                depth = depth.saturating_sub(1);
            } else if depth == 0
                && self
                    .word(index)
                    .is_some_and(|word| words.contains(&word.as_str()))
            {
                return Some(after.get(at..).unwrap_or_default().to_vec());
            }
        }
        None
    }

    /// Where a routine's body starts: its `AS`, `IS`, `BEGIN` or `RETURN`, or a
    /// dollar-quoted body, whichever is written first outside brackets.
    fn routine_body(&self, after: &[usize]) -> Option<Vec<usize>> {
        let mut depth: usize = 0;
        for (at, &index) in after.iter().enumerate() {
            if self.is_punct(index, b'(') {
                depth = depth.saturating_add(1);
            } else if self.is_punct(index, b')') {
                depth = depth.saturating_sub(1);
            } else if depth == 0 {
                let opens = self
                    .word(index)
                    .is_some_and(|word| matches!(word.as_str(), "as" | "is" | "begin" | "return"))
                    || self.token(index).is_some_and(|token| {
                        token.kind == Kind::Text && text(self.source, token).starts_with(b"$")
                    });
                if opens {
                    return Some(after.get(at..).unwrap_or_default().to_vec());
                }
            }
        }
        None
    }

    /// The entries of a table's list that are columns: each written between
    /// the list's commas, opening with a name rather than a constraint.
    fn columns(&self, body: &[usize]) -> Vec<Vec<usize>> {
        self.entries(body)
            .into_iter()
            .filter(|entry| self.is_column(entry))
            .collect()
    }

    /// The entries of the list in parentheses `body` opens with, each
    /// written between its commas outside inner brackets; none where it
    /// opens no list.
    fn entries(&self, body: &[usize]) -> Vec<Vec<usize>> {
        if !body
            .first()
            .is_some_and(|&index| self.is_punct(index, b'('))
        {
            return Vec::new();
        }
        let mut entries = Vec::new();
        let mut entry = Vec::new();
        let mut depth: usize = 0;
        for &index in body.iter().skip(1) {
            if self.is_punct(index, b'(') {
                depth = depth.saturating_add(1);
            } else if self.is_punct(index, b')') {
                if depth == 0 {
                    entries.push(std::mem::take(&mut entry));
                    break;
                }
                depth = depth.saturating_sub(1);
            } else if depth == 0 && self.is_punct(index, b',') {
                entries.push(std::mem::take(&mut entry));
                continue;
            }
            entry.push(index);
        }
        entries
    }

    /// The entries of a T-SQL procedure's parameters written without
    /// parentheses, from the first `@` in `after` up to its `AS`, `WITH` or
    /// `FOR`, each written between commas outside brackets.
    fn bare_entries(&self, after: &[usize]) -> Vec<Vec<usize>> {
        let mut entries = Vec::new();
        let mut entry = Vec::new();
        let mut depth: usize = 0;
        for &index in after {
            if self.is_punct(index, b'(') {
                depth = depth.saturating_add(1);
            } else if self.is_punct(index, b')') {
                depth = depth.saturating_sub(1);
            } else if depth == 0 {
                if self.is_punct(index, b',') {
                    entries.push(std::mem::take(&mut entry));
                    continue;
                }
                if self
                    .word(index)
                    .is_some_and(|word| matches!(word.as_str(), "as" | "with" | "for"))
                {
                    break;
                }
            }
            entry.push(index);
        }
        entries.push(entry);
        entries
    }

    /// The parameters of the routine `routine`, read from the tokens after
    /// its name.
    fn routine_parameters(&mut self, after_name: &[usize], routine: &Symbol) {
        let entries = if after_name
            .first()
            .is_some_and(|&index| self.is_punct(index, b'@'))
        {
            self.bare_entries(after_name)
        } else {
            self.entries(after_name)
        };
        let entries: Vec<Vec<usize>> = entries
            .into_iter()
            .filter(|entry| !entry.is_empty())
            .collect();
        for (position, entry) in entries.iter().enumerate() {
            self.routine_parameter(entry, routine, position);
        }
    }

    /// The parameter `entry` declares in `position`, where it names one.
    fn routine_parameter(&mut self, entry: &[usize], routine: &Symbol, position: usize) {
        let mode = self
            .word_at(entry, 0)
            .filter(|word| MODES.contains(&word.as_str()));
        let declared = entry.get(usize::from(mode.is_some())..).unwrap_or_default();
        let Some((name, at)) = self.parameter_name(declared) else {
            return;
        };
        let Some(symbol) = routine.child(Descriptor::Parameter(name)).ok() else {
            return;
        };
        let (Some(first), Some(last), Some(named)) = (
            entry.first().and_then(|&index| self.token(index)),
            entry.last().and_then(|&index| self.token(index)),
            self.token(at),
        ) else {
            return;
        };
        let written = self.written(first.start, last.end);
        self.parameters.push(Parameter {
            symbol,
            function: routine.clone(),
            position,
            receiver: false,
            rest: mode.as_deref() == Some("variadic"),
            span: Span {
                first_line: first.line.saturating_add(1),
                last_line: self.last_line(last).saturating_add(1),
                bytes: first.start..last.end,
            },
            written: parameter::bounded(&written.split_whitespace().collect::<Vec<_>>().join(" ")),
            name: NamePlace::at(self.source, named.start, named.line),
            uses: Vec::new(),
        });
    }

    /// The name a parameter list's entry `declared`, its mode passed over,
    /// gives its parameter, beside the token it starts at: a T-SQL `@` name,
    /// or a word or a quoted name with a type written after it before any
    /// default; `None` where the entry is a type alone.
    fn parameter_name(&self, declared: &[usize]) -> Option<(Name, usize)> {
        let &first = declared.first()?;
        let token = self.token(first)?;
        let named = self.names_before_default(declared) >= 2;
        match token.kind {
            Kind::Punct if text(self.source, token) == b"@" => {
                let word = self.word_at(declared, 1)?;
                Some((Name::new(&format!("@{word}")).ok()?, first))
            }
            Kind::Quoted if named => {
                Some((Name::new(&unquoted(text(self.source, token))).ok()?, first))
            }
            Kind::Word if named => {
                let word = lower(text(self.source, token));
                if SEVERAL_WORD_TYPES.contains(&word.as_str()) {
                    return None;
                }
                Some((Name::new(&word).ok()?, first))
            }
            Kind::Word
            | Kind::Quoted
            | Kind::Text
            | Kind::Punct
            | Kind::Comment
            | Kind::End
            | Kind::Delimiter => None,
        }
    }

    /// How many names `declared` writes before its default, outside
    /// brackets, a name qualified with dots counted once: two where it
    /// names a parameter and its type, one where it writes a type alone.
    fn names_before_default(&self, declared: &[usize]) -> usize {
        let mut depth: usize = 0;
        let mut names: usize = 0;
        let mut after_dot = false;
        for &index in declared {
            if self.is_punct(index, b'=') || self.word(index).as_deref() == Some("default") {
                break;
            }
            if self.is_punct(index, b'(') {
                depth = depth.saturating_add(1);
            } else if self.is_punct(index, b')') {
                depth = depth.saturating_sub(1);
            } else if depth == 0
                && !after_dot
                && self
                    .token(index)
                    .is_some_and(|token| matches!(token.kind, Kind::Word | Kind::Quoted))
            {
                names = names.saturating_add(1);
            }
            after_dot = self.is_punct(index, b'.');
        }
        names
    }

    /// Whether an entry of a table's list is a column: it opens with a
    /// quoted name, or with a word that opens no constraint there.
    fn is_column(&self, entry: &[usize]) -> bool {
        let Some(&first) = entry.first() else {
            return false;
        };
        if self
            .token(first)
            .is_some_and(|token| token.kind == Kind::Quoted)
        {
            return true;
        }
        let Some(word) = self.word(first) else {
            return false;
        };
        if CONSTRAINTS.contains(&word.as_str()) {
            return false;
        }
        if !CONSTRAINTS_IF_FOLLOWED.contains(&word.as_str()) {
            return true;
        }
        let at = |position: usize| entry.get(position).copied();
        let list = |position: usize| at(position).is_some_and(|index| self.is_punct(index, b'('));
        let next = at(1).and_then(|index| self.word(index));
        let constraint = list(1)
            || next
                .as_deref()
                .is_some_and(|next| CONTINUING.contains(&next))
            || (list(2)
                && !next
                    .as_deref()
                    .is_some_and(|next| TYPES_WITH_LISTS.contains(&next)));
        !constraint
    }

    fn column(&mut self, entry: &[usize], table: &[Descriptor], symbol: &Symbol) {
        let Some(name) = self
            .qualified(entry, 0)
            .filter(|name| name.names.len() == 1)
        else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let mut descriptors = table.to_vec();
        descriptors.extend(name.names.iter().cloned().map(Descriptor::Term));
        let Some(symbol_of) = self.symbol(descriptors) else {
            return;
        };
        let (Some(&first), Some(&last)) = (entry.first(), entry.last()) else {
            return;
        };
        let (Some(first_token), Some(last_token)) = (self.token(first), self.token(last)) else {
            return;
        };
        let mut hasher = Hasher::new();
        self.feed(&mut hasher, entry, &name.tokens);
        let signature = self.written(first_token.start, last_token.end);
        self.items.push(Item {
            symbol: symbol_of,
            kind: NodeKind::Function,
            parent: Some(symbol.clone()),
            span: Span {
                first_line: first_token.line.saturating_add(1),
                last_line: self.last_line(last_token).saturating_add(1),
                bytes: first_token.start..last_token.end,
            },
            signature,
            signature_hash: hasher.finish(),
            body_hash: None,
            surface_hash: None,
        });
    }

    /// An index or a trigger, named under the table it is `ON` and held by
    /// the file.
    fn on_table(
        &mut self,
        statement: &Statement,
        code: &[usize],
        name: &Qualified,
        object: Object,
        after_name: &[usize],
    ) {
        let table = self
            .at_first_word(after_name, &["on"])
            .and_then(|on| self.qualified(&on, 1));
        let Some(table) = table else {
            self.unnamed = self.unnamed.saturating_add(1);
            return;
        };
        let mut descriptors = namespaced(&table.names, Descriptor::Type);
        descriptors.extend(name.names.last().cloned().map(Descriptor::Term));
        let body = match object {
            Object::Trigger => self.at_first_word(after_name, &["execute", "begin", "as"]),
            Object::Table | Object::View | Object::Type | Object::Routine | Object::Index => None,
        };
        self.add(Part {
            statement,
            code,
            name,
            body,
            descriptors,
            kind: NodeKind::Function,
            parent: None,
        });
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

    /// Keeps the part a statement makes, its signature the statement up to
    /// its body and its span the statement with the comments directly above
    /// it and its end.
    fn add(&mut self, part: Part<'_>) -> Option<Symbol> {
        let symbol = self.symbol(part.descriptors)?;
        let first_code = *part.code.first()?;
        let last_code = *part.code.last()?;
        let body_start = part.body.as_ref().and_then(|body| body.first().copied());
        let signature_tokens: Vec<usize> = part
            .code
            .iter()
            .copied()
            .take_while(|&index| Some(index) != body_start)
            .collect();
        let mut hasher = Hasher::new();
        self.feed(&mut hasher, &signature_tokens, &part.name.tokens);
        let body_hash = part.body.as_ref().map(|body| {
            let mut hasher = Hasher::new();
            self.feed(&mut hasher, body, &(0..0));
            hasher.finish()
        });
        let start = self.token(first_code)?;
        let signature_end = body_start.and_then(|index| self.token(index)).map_or_else(
            || self.token(last_code).map_or(start.end, |t| t.end),
            |t| t.start,
        );
        let signature = self.written(start.start, signature_end);
        let first = self.comments_above(part.statement, first_code);
        let last = part
            .statement
            .end
            .filter(|&end| {
                self.token(end)
                    .is_some_and(|token| text(self.source, token) == b";")
            })
            .unwrap_or(last_code);
        let (first, last) = (self.token(first)?, self.token(last)?);
        self.items.push(Item {
            symbol: symbol.clone(),
            kind: part.kind,
            parent: part.parent,
            span: Span {
                first_line: first.line.saturating_add(1),
                last_line: self.last_line(last).saturating_add(1),
                bytes: first.start..last.end,
            },
            signature,
            signature_hash: hasher.finish(),
            body_hash,
            surface_hash: None,
        });
        Some(symbol)
    }

    /// The first of the comments directly above the token `first`, each on
    /// the line before the next, or `first` where there is none.
    fn comments_above(&self, statement: &Statement, first: usize) -> usize {
        let mut top = first;
        let mut at = first;
        while at > statement.tokens.start {
            at -= 1;
            let (Some(above), Some(below)) = (self.token(at), self.token(top)) else {
                break;
            };
            if above.kind != Kind::Comment || self.last_line(above).saturating_add(1) < below.line {
                break;
            }
            top = at;
        }
        top
    }

    /// The line `token` ends on, counted from 0.
    fn last_line(&self, token: &Token) -> usize {
        let inside = text(self.source, token)
            .iter()
            .take(token.end.saturating_sub(token.start).saturating_sub(1))
            .filter(|&&byte| byte == b'\n')
            .count();
        token.line.saturating_add(inside)
    }

    /// The source from `start` to `end`, trimmed, as the signature reads.
    fn written(&self, start: usize, end: usize) -> String {
        self.source
            .get(start..end)
            .map(|text| String::from_utf8_lossy(text).trim().to_owned())
            .unwrap_or_default()
    }

    /// Feeds each token of `tokens` but those in `skip`, each unquoted word
    /// in lower case, with a zero byte after it.
    fn feed(&self, hasher: &mut Hasher, tokens: &[usize], skip: &std::ops::Range<usize>) {
        for &index in tokens {
            if skip.contains(&index) {
                continue;
            }
            if let Some(token) = self.token(index) {
                feed_token(hasher, self.source, token);
            }
        }
    }
}

/// A part a statement makes, as the reader keeps it.
struct Part<'a> {
    statement: &'a Statement,
    code: &'a [usize],
    name: &'a Qualified,
    body: Option<Vec<usize>>,
    descriptors: Vec<Descriptor>,
    kind: NodeKind,
    parent: Option<Symbol>,
}

/// Feeds `token` but a comment, an unquoted word in lower case, with a zero
/// byte after it.
fn feed_token(hasher: &mut Hasher, source: &[u8], token: &Token) {
    match token.kind {
        Kind::Word => hasher.update(lower(text(source, token)).as_bytes()),
        Kind::Quoted | Kind::Text | Kind::Punct | Kind::End | Kind::Delimiter => {
            hasher.update(text(source, token));
        }
        Kind::Comment => return,
    }
    hasher.update(&[0]);
}

/// `names` as descriptors: each but the last a namespace, the last made by
/// `last`.
fn namespaced(names: &[Name], last: impl Fn(Name) -> Descriptor) -> Vec<Descriptor> {
    let mut descriptors: Vec<Descriptor> = names
        .iter()
        .take(names.len().saturating_sub(1))
        .cloned()
        .map(Descriptor::Namespace)
        .collect();
    descriptors.extend(names.last().cloned().map(last));
    descriptors
}

/// A quoted name's text without its quotes, a doubled quote read as one.
fn unquoted(token: &[u8]) -> String {
    let text = String::from_utf8_lossy(token);
    let mut chars = text.chars();
    let (Some(open), Some(_)) = (chars.next(), chars.next_back()) else {
        return String::new();
    };
    let close = if open == '[' { ']' } else { open };
    let inner: String = chars.collect();
    inner.replace(&format!("{close}{close}"), &close.to_string())
}
