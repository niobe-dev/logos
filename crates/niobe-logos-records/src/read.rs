// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A record read as hostile bytes: bounded before it is parsed, its header
//! parsed into an untyped table and checked key by key, so that nothing it
//! holds becomes part of a decision unless a key Logos knows says so, and a
//! key it does not know refuses the record rather than being dropped.

use std::fmt;

use niobe_logos_core::anchor::AnchorError;
use niobe_logos_core::decision::{DecisionError, TestName};
use niobe_logos_core::fact::{FactError, Namespace, NamespaceError, Scalar, Value};
use niobe_logos_core::ids::IdError;
use niobe_logos_core::label::LabelError;
use niobe_logos_core::path::PathError;
use niobe_logos_core::symbol::SymbolError;
use niobe_logos_core::text::{Text, TextError};
use niobe_logos_core::{
    About, Anchor, Author, CommitId, Decision, Draft, HeldBy, Label, ModelId, NodeId, NonEmpty,
    Part, RepoPath, Rule, SessionId, Sha256, Symbol, Timestamp, Withdrawal,
};
use toml::de::{DeTable, DeValue};
use toml_datetime::{Datetime, Offset};

use crate::civil::Civil;
use crate::extensions::EXTENSION_TEXT;
use crate::{Extensions, FILE, Recorded, VERSION, name_of};

/// The line a header opens and closes with.
const FENCE: &str = "+++";

/// What a record file was read as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read {
    /// A decision, with what others keep beside it.
    Decision(Box<Recorded>),
    /// A decision taken back with nothing decided in its place.
    Withdrawal(Box<Withdrawal>),
    /// A record of a kind this reader does not know, kept and listed as
    /// such rather than refused; nothing else in it is read.
    OtherKind {
        /// The kind it names.
        kind: Label,
    },
    /// A record of a newer version of the format than this reader's,
    /// unreadable by this version rather than broken; nothing else in it is
    /// read.
    Newer {
        /// The version it names.
        version: u64,
    },
}

/// Why a record file could not be read.
///
/// A `key` is where in the header the fault is, `about.part` for a key in a
/// table, as the file spells it; it came from the file, so it is printed
/// through the printer that defuses what a terminal would act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    /// The file is larger than [`FILE`] bytes; nothing of it was parsed.
    TooLarge {
        /// How large it is.
        bytes: usize,
    },
    /// The file's name is not the SHA-256 of its bytes: it was changed in
    /// place, or put there under another name.
    NotItsName,
    /// The file is not UTF-8.
    NotUtf8,
    /// The file does not open with a `+++` line.
    NoHeader,
    /// No line after the first is `+++`.
    Unclosed,
    /// The header is not TOML.
    Toml {
        /// What the parser said.
        message: String,
        /// Where in the file, in bytes from its start, where it said.
        at: Option<usize>,
    },
    /// A key the record needs is not there.
    Missing {
        /// The key.
        key: &'static str,
    },
    /// A key a record of this version does not have.
    Unknown {
        /// The key.
        key: String,
    },
    /// A key holds something other than what it is for.
    Wrong {
        /// The key.
        key: String,
        /// What it holds when it is right.
        expected: &'static str,
    },
    /// A text past its bound or holding a character it may not.
    Text {
        /// The key.
        key: String,
        /// What was wrong with it.
        error: TextError,
    },
    /// A commit, a model, a session or a hash that is not one.
    Id {
        /// The key.
        key: String,
        /// What was wrong with it.
        error: IdError,
    },
    /// A path that is not one inside the repository.
    Path {
        /// The key.
        key: String,
        /// What was wrong with it.
        error: PathError,
    },
    /// A symbol not in Logos's form.
    Symbol {
        /// The key.
        key: String,
        /// What was wrong with it.
        error: SymbolError,
    },
    /// A key under a namespaced table that is not a label.
    Label {
        /// The key.
        key: String,
        /// What was wrong with it.
        error: LabelError,
    },
    /// A namespaced table under a name that is not one of one's own.
    Namespace {
        /// The key.
        key: String,
        /// What was wrong with it.
        error: NamespaceError,
    },
    /// A namespaced value past a fact's bounds.
    Fact {
        /// The key.
        key: String,
        /// What was wrong with it.
        error: FactError,
    },
    /// A part the node it names does not have.
    Anchor(AnchorError),
    /// Words of the decision past their bounds.
    Decision(DecisionError),
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { bytes } => {
                write!(f, "{bytes} bytes, past the {FILE} a record holds")
            }
            Self::NotItsName => write!(f, "its name is not the SHA-256 of its bytes"),
            Self::NotUtf8 => write!(f, "it is not UTF-8"),
            Self::NoHeader => write!(f, "it does not open with a {FENCE} line"),
            Self::Unclosed => write!(f, "its header is not closed by a {FENCE} line"),
            Self::Toml { message, at } => match at {
                Some(at) => write!(f, "its header is not TOML at byte {at}: {message}"),
                None => write!(f, "its header is not TOML: {message}"),
            },
            Self::Missing { key } => write!(f, "{key} is missing"),
            Self::Unknown { key } => write!(f, "{key} is not a key of version {VERSION}"),
            Self::Wrong { key, expected } => write!(f, "{key} is not {expected}"),
            Self::Text { key, error } => write!(f, "{key}: {error}"),
            Self::Id { key, error } => write!(f, "{key}: {error}"),
            Self::Path { key, error } => write!(f, "{key}: {error}"),
            Self::Symbol { key, error } => write!(f, "{key}: {error}"),
            Self::Label { key, error } => write!(f, "{key}: {error}"),
            Self::Namespace { key, error } => write!(f, "{key}: {error}"),
            Self::Fact { key, error } => write!(f, "{key}: {error}"),
            Self::Anchor(error) => write!(f, "about: {error}"),
            Self::Decision(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for ReadError {}

/// `bytes` read as the record kept under `name`, refused where the name is
/// not the SHA-256 of the bytes.
pub fn read_named(name: &str, bytes: &[u8]) -> Result<Read, ReadError> {
    bounded(bytes)?;
    if name != name_of(&Sha256::of(bytes)) {
        return Err(ReadError::NotItsName);
    }
    read(bytes)
}

/// `bytes` read as a record, whatever it is named.
pub fn read(bytes: &[u8]) -> Result<Read, ReadError> {
    bounded(bytes)?;
    let text = std::str::from_utf8(bytes).map_err(|_| ReadError::NotUtf8)?;
    let (header, body) = split(text)?;
    let table = DeTable::parse(header).map_err(|error| ReadError::Toml {
        message: error.message().to_owned(),
        at: error
            .span()
            .map(|span| span.start.saturating_add(FENCE.len() + 1)),
    })?;
    let mut top = Fields::new(table.get_ref(), "");
    let version = version(top.take("logos"))?;
    if version > VERSION {
        return Ok(Read::Newer { version });
    }
    let kind = kind(top.take("kind"))?;
    let read = match kind.as_str() {
        "decision" => Read::Decision(Box::new(decision(&mut top, body)?)),
        "withdrawal" => Read::Withdrawal(Box::new(withdrawal(&mut top, body)?)),
        _ => return Ok(Read::OtherKind { kind }),
    };
    top.finish()?;
    Ok(read)
}

fn bounded(bytes: &[u8]) -> Result<(), ReadError> {
    if bytes.len() > FILE {
        return Err(ReadError::TooLarge { bytes: bytes.len() });
    }
    Ok(())
}

/// The header and the body: the header from the first line, which is
/// `+++`, to the next line that is `+++`, and the body after it.
fn split(text: &str) -> Result<(&str, &str), ReadError> {
    let rest = text
        .strip_prefix(FENCE)
        .and_then(|rest| rest.strip_prefix('\n'))
        .ok_or(ReadError::NoHeader)?;
    let mut start = 0;
    loop {
        let end = rest[start..].find('\n').map(|at| start + at);
        if &rest[start..end.unwrap_or(rest.len())] == FENCE {
            let body = end.map_or("", |end| &rest[end + 1..]);
            return Ok((&rest[..start], body));
        }
        start = end.ok_or(ReadError::Unclosed)? + 1;
    }
}

/// The decision a version 1 record's keys hold, and its body.
fn decision(top: &mut Fields<'_>, body: &str) -> Result<Recorded, ReadError> {
    let at = at(top.take("at"))?;
    let commit = commit(top.take("commit"))?;
    let what = need_str(top.take("what"), "what")?.to_owned();
    let turned_down = turned_down(top.take("turned_down"))?;
    let supersedes = optional_str(top.take("supersedes"), "supersedes")?
        .map(|written| record_named(written, "supersedes"))
        .transpose()?;
    let about = about(top.take("about"), commit.as_ref())?;
    let author = author(top.take("author"))?;
    let rule = rule(top.take("rule"))?;
    let extensions = extensions(top.take("x"))?;
    let draft = Draft {
        what,
        why: why(body),
        turned_down,
        about,
        author,
        at,
        commit,
        rule,
        supersedes,
    };
    let decision = Decision::new(draft).map_err(ReadError::Decision)?;
    Ok(Recorded::new(decision, extensions))
}

/// The withdrawal a version 1 record's keys hold, and its body.
fn withdrawal(top: &mut Fields<'_>, body: &str) -> Result<Withdrawal, ReadError> {
    let at = at(top.take("at"))?;
    let commit = commit(top.take("commit"))?;
    let withdraws = record_named(need_str(top.take("withdraws"), "withdraws")?, "withdraws")?;
    let author = author(top.take("author"))?;
    Withdrawal::new(withdraws, why(body), author, at, commit).map_err(|error| ReadError::Text {
        key: "why".to_owned(),
        error,
    })
}

/// The commit checked out, where the record names one.
fn commit(value: Option<&DeValue<'_>>) -> Result<Option<CommitId>, ReadError> {
    optional_str(value, "commit")?
        .map(CommitId::new)
        .transpose()
        .map_err(|error| ReadError::Id {
            key: "commit".to_owned(),
            error,
        })
}

/// The record `written` names by its hash, under the key `key`.
fn record_named(written: &str, key: &'static str) -> Result<Sha256, ReadError> {
    Sha256::parse(written).map_err(|error| ReadError::Id {
        key: key.to_owned(),
        error,
    })
}

/// Why, from the body: what the writer wrote, the line break it ends with
/// taken off; a body of nothing but blank lines gives no reason.
fn why(body: &str) -> Option<String> {
    let body = body.strip_suffix('\n').unwrap_or(body);
    (!body.chars().all(char::is_whitespace)).then(|| body.to_owned())
}

/// The format's version: a whole number from 1.
fn version(value: Option<&DeValue<'_>>) -> Result<u64, ReadError> {
    let value = value.ok_or(ReadError::Missing { key: "logos" })?;
    integer(value)
        .and_then(|number| u64::try_from(number).ok())
        .filter(|number| *number >= 1)
        .ok_or_else(|| wrong("logos", "a whole number from 1"))
}

fn kind(value: Option<&DeValue<'_>>) -> Result<Label, ReadError> {
    Label::new(need_str(value, "kind")?).map_err(|error| ReadError::Label {
        key: "kind".to_owned(),
        error,
    })
}

/// When: a date-time in UTC, ending `Z`, to the millisecond at most.
fn at(value: Option<&DeValue<'_>>) -> Result<Timestamp, ReadError> {
    let value = value.ok_or(ReadError::Missing { key: "at" })?;
    let DeValue::Datetime(datetime) = value else {
        return Err(wrong_at());
    };
    moment(datetime).ok_or_else(wrong_at)
}

fn wrong_at() -> ReadError {
    wrong(
        "at",
        "a date-time in UTC, ending Z, to the millisecond at most",
    )
}

fn moment(datetime: &Datetime) -> Option<Timestamp> {
    let (Some(date), Some(time), Some(Offset::Z)) = (datetime.date, datetime.time, datetime.offset)
    else {
        return None;
    };
    if time.nanosecond % 1_000_000 != 0 {
        return None;
    }
    Civil {
        year: i64::from(date.year),
        month: i64::from(date.month),
        day: i64::from(date.day),
        hour: i64::from(time.hour),
        minute: i64::from(time.minute),
        second: i64::from(time.second),
        milli: i64::from(time.nanosecond / 1_000_000),
    }
    .moment()
}

fn turned_down(value: Option<&DeValue<'_>>) -> Result<Vec<String>, ReadError> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let expected = || wrong("turned_down", "a list of strings");
    let DeValue::Array(options) = value else {
        return Err(expected());
    };
    options
        .iter()
        .map(|option| {
            option
                .get_ref()
                .as_str()
                .map(str::to_owned)
                .ok_or_else(expected)
        })
        .collect()
}

/// Where a part's keys sit: alone in `[about]`, or in one of its
/// `[[about.parts]]`.
#[derive(Clone, Copy)]
enum Within {
    About,
    Parts,
}

impl Within {
    const fn table(self) -> &'static str {
        match self {
            Self::About => "about",
            Self::Parts => "about.parts",
        }
    }

    const fn part(self) -> &'static str {
        match self {
            Self::About => "about.part",
            Self::Parts => "about.parts.part",
        }
    }

    const fn hash(self) -> &'static str {
        match self {
            Self::About => "about.hash",
            Self::Parts => "about.parts.hash",
        }
    }

    const fn signature(self) -> &'static str {
        match self {
            Self::About => "about.signature",
            Self::Parts => "about.parts.signature",
        }
    }

    const fn body(self) -> &'static str {
        match self {
            Self::About => "about.body",
            Self::Parts => "about.parts.body",
        }
    }
}

fn about(value: Option<&DeValue<'_>>, commit: Option<&CommitId>) -> Result<About, ReadError> {
    let mut fields = table(value, "about")?;
    let about = match need_str(fields.take("anchored"), "about.anchored")? {
        "named" => About::Named(part(&mut fields, Within::About, commit)?),
        "diff" => About::Diff(parts(fields.take("parts"), commit)?),
        "root" => About::Root,
        _ => return Err(wrong("about.anchored", "named, diff or root")),
    };
    fields.finish()?;
    Ok(about)
}

fn parts(
    value: Option<&DeValue<'_>>,
    commit: Option<&CommitId>,
) -> Result<NonEmpty<Anchor>, ReadError> {
    let value = value.ok_or(ReadError::Missing { key: "about.parts" })?;
    let expected = || wrong("about.parts", "at least one table");
    let DeValue::Array(tables) = value else {
        return Err(expected());
    };
    let anchors = tables
        .iter()
        .map(|one| {
            let mut fields = table(Some(one.get_ref()), "about.parts")?;
            let anchor = part(&mut fields, Within::Parts, commit)?;
            fields.finish()?;
            Ok(anchor)
        })
        .collect::<Result<Vec<_>, ReadError>>()?;
    NonEmpty::from_vec(anchors).ok_or_else(expected)
}

/// One part, held at the record's commit.
fn part(
    fields: &mut Fields<'_>,
    within: Within,
    commit: Option<&CommitId>,
) -> Result<Anchor, ReadError> {
    let node = node(fields, within)?;
    let held = match need_str(fields.take("part"), within.part())? {
        "path" => Part::Path,
        "surface" => Part::Surface(hash(fields.take("hash"), within.hash())?),
        "item" => Part::Item {
            signature: hash(fields.take("signature"), within.signature())?,
            body: fields
                .take("body")
                .map(|body| hash(Some(body), within.body()))
                .transpose()?,
        },
        _ => return Err(wrong(within.part(), "item, surface or path")),
    };
    Anchor::new(node, held, commit.cloned()).map_err(ReadError::Anchor)
}

/// A part's hash, written as `sha256:` and its hex, under `key`.
fn hash(value: Option<&DeValue<'_>>, key: &'static str) -> Result<Sha256, ReadError> {
    Sha256::parse(need_str(value, key)?).map_err(|error| ReadError::Id {
        key: key.to_owned(),
        error,
    })
}

fn node(fields: &mut Fields<'_>, within: Within) -> Result<NodeId, ReadError> {
    let symbol = fields.take("symbol");
    let path = fields.take("path");
    let key = |name: &str| format!("{}.{name}", within.table());
    match (symbol, path) {
        (Some(symbol), None) => {
            let written = symbol
                .as_str()
                .ok_or_else(|| wrong(key("symbol"), "a string"))?;
            Symbol::parse(written)
                .map(NodeId::from)
                .map_err(|error| ReadError::Symbol {
                    key: key("symbol"),
                    error,
                })
        }
        (None, Some(path)) => {
            let written = path
                .as_str()
                .ok_or_else(|| wrong(key("path"), "a string"))?;
            RepoPath::new(written)
                .map(NodeId::from)
                .map_err(|error| ReadError::Path {
                    key: key("path"),
                    error,
                })
        }
        (Some(_), Some(_)) | (None, None) => Err(wrong(
            within.table(),
            "a table holding exactly one of symbol and path",
        )),
    }
}

fn author(value: Option<&DeValue<'_>>) -> Result<Author, ReadError> {
    let mut fields = table(value, "author")?;
    let author = match need_str(fields.take("kind"), "author.kind")? {
        "agent" => Author::Agent {
            model: optional_str(fields.take("model"), "author.model")?
                .map(ModelId::new)
                .transpose()
                .map_err(|error| ReadError::Id {
                    key: "author.model".to_owned(),
                    error,
                })?,
            session: optional_str(fields.take("session"), "author.session")?
                .map(SessionId::new)
                .transpose()
                .map_err(|error| ReadError::Id {
                    key: "author.session".to_owned(),
                    error,
                })?,
        },
        "person" => Author::Person,
        _ => return Err(wrong("author.kind", "agent or person")),
    };
    fields.finish()?;
    Ok(author)
}

fn rule(value: Option<&DeValue<'_>>) -> Result<Option<Rule>, ReadError> {
    if value.is_none() {
        return Ok(None);
    }
    let mut fields = table(value, "rule")?;
    let text = need_str(fields.take("text"), "rule.text")?;
    let held_by = match need_str(fields.take("held_by"), "rule.held_by")? {
        "nothing" => HeldBy::Nothing,
        "test" => {
            let name = need_str(fields.take("test"), "rule.test")?;
            HeldBy::Test(TestName::new(name).map_err(|error| ReadError::Text {
                key: "rule.test".to_owned(),
                error,
            })?)
        }
        "proof" => {
            let path = need_str(fields.take("proof"), "rule.proof")?;
            HeldBy::Proof(RepoPath::new(path).map_err(|error| ReadError::Path {
                key: "rule.proof".to_owned(),
                error,
            })?)
        }
        _ => return Err(wrong("rule.held_by", "nothing, test or proof")),
    };
    fields.finish()?;
    Rule::new(text, held_by)
        .map(Some)
        .map_err(|error| ReadError::Text {
            key: "rule.text".to_owned(),
            error,
        })
}

/// The `[x.<namespace>]` tables, each key's value as a fact holds one.
fn extensions(value: Option<&DeValue<'_>>) -> Result<Extensions, ReadError> {
    let mut extensions = Extensions::new();
    let Some(value) = value else {
        return Ok(extensions);
    };
    let DeValue::Table(namespaces) = value else {
        return Err(wrong("x", "a table of namespaced tables"));
    };
    for (name, table) in namespaces {
        let name = name.get_ref().as_ref();
        let key = format!("x.{name}");
        let namespace = Namespace::new(name).map_err(|error| ReadError::Namespace {
            key: key.clone(),
            error,
        })?;
        let DeValue::Table(entries) = table.get_ref() else {
            return Err(wrong(key, "a table"));
        };
        for (entry, value) in entries {
            let entry = entry.get_ref().as_ref();
            let key = format!("x.{name}.{entry}");
            let label = Label::new(entry).map_err(|error| ReadError::Label {
                key: key.clone(),
                error,
            })?;
            let value = extension(value.get_ref(), &key)?;
            extensions
                .insert(namespace.clone(), label, value)
                .map_err(|error| ReadError::Fact { key, error })?;
        }
    }
    Ok(extensions)
}

fn extension(value: &DeValue<'_>, key: &str) -> Result<Value, ReadError> {
    match value {
        DeValue::Array(items) => items
            .iter()
            .map(|item| scalar(item.get_ref(), key))
            .collect::<Result<_, _>>()
            .map(Value::List),
        DeValue::String(_)
        | DeValue::Integer(_)
        | DeValue::Float(_)
        | DeValue::Boolean(_)
        | DeValue::Datetime(_)
        | DeValue::Table(_) => scalar(value, key).map(Value::One),
    }
}

fn scalar(value: &DeValue<'_>, key: &str) -> Result<Scalar, ReadError> {
    let expected = || {
        wrong(
            key,
            "a text, a whole number, true or false, or a list of them",
        )
    };
    match value {
        DeValue::String(text) => Text::new(text.as_ref(), EXTENSION_TEXT)
            .map(Scalar::Text)
            .map_err(|error| ReadError::Text {
                key: key.to_owned(),
                error,
            }),
        DeValue::Integer(_) => integer(value).map(Scalar::Integer).ok_or_else(expected),
        DeValue::Boolean(flag) => Ok(Scalar::Flag(*flag)),
        DeValue::Float(_) | DeValue::Datetime(_) | DeValue::Array(_) | DeValue::Table(_) => {
            Err(expected())
        }
    }
}

fn integer(value: &DeValue<'_>) -> Option<i64> {
    let number = value.as_integer()?;
    i64::from_str_radix(number.as_str(), number.radix()).ok()
}

fn need_str<'a>(value: Option<&'a DeValue<'_>>, key: &'static str) -> Result<&'a str, ReadError> {
    optional_str(value, key)?.ok_or(ReadError::Missing { key })
}

fn optional_str<'a>(
    value: Option<&'a DeValue<'_>>,
    key: &'static str,
) -> Result<Option<&'a str>, ReadError> {
    value
        .map(|value| value.as_str().ok_or_else(|| wrong(key, "a string")))
        .transpose()
}

fn wrong(key: impl Into<String>, expected: &'static str) -> ReadError {
    ReadError::Wrong {
        key: key.into(),
        expected,
    }
}

/// The table `value` holds, with each of its keys to be taken.
fn table<'a>(value: Option<&'a DeValue<'a>>, key: &'static str) -> Result<Fields<'a>, ReadError> {
    match value.ok_or(ReadError::Missing { key })? {
        DeValue::Table(table) => Ok(Fields::new(table, key)),
        DeValue::String(_)
        | DeValue::Integer(_)
        | DeValue::Float(_)
        | DeValue::Boolean(_)
        | DeValue::Datetime(_)
        | DeValue::Array(_) => Err(wrong(key, "a table")),
    }
}

/// A table's keys, each taken once by the reader that knows it, so that
/// one left over is one this version does not know.
struct Fields<'a> {
    within: &'static str,
    entries: Vec<(&'a str, &'a DeValue<'a>, bool)>,
}

impl<'a> Fields<'a> {
    fn new(table: &'a DeTable<'a>, within: &'static str) -> Self {
        let entries = table
            .iter()
            .map(|(key, value)| (key.get_ref().as_ref(), value.get_ref(), false))
            .collect();
        Self { within, entries }
    }

    fn take(&mut self, key: &str) -> Option<&'a DeValue<'a>> {
        let entry = self.entries.iter_mut().find(|(name, _, _)| *name == key)?;
        entry.2 = true;
        Some(entry.1)
    }

    /// Refuses the first key nobody took.
    fn finish(self) -> Result<(), ReadError> {
        match self.entries.iter().find(|(_, _, taken)| !taken) {
            Some((name, _, _)) if self.within.is_empty() => Err(ReadError::Unknown {
                key: (*name).to_owned(),
            }),
            Some((name, _, _)) => Err(ReadError::Unknown {
                key: format!("{}.{name}", self.within),
            }),
            None => Ok(()),
        }
    }
}
