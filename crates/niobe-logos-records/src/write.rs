// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The one form a record is written in: its keys in a fixed order, each
//! string escaped one way, its time to the millisecond in UTC, so the same
//! decision is the same bytes and the same file name on every machine.

use std::fmt::{self, Write as _};

use niobe_logos_core::fact::{Scalar, Value};
use niobe_logos_core::{
    About, Anchor, Author, CommitId, Decision, HeldBy, Label, NodeId, Part, Sha256, Text,
    Timestamp, Withdrawal,
};

use crate::{FILE, Recorded, VERSION, name_of, written_time};

/// A record's bytes, and the name they are kept under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    bytes: Vec<u8>,
    hash: Sha256,
}

impl Written {
    /// The file's bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The SHA-256 of the bytes, which a record that supersedes this one
    /// names.
    #[must_use]
    pub const fn hash(&self) -> Sha256 {
        self.hash
    }

    /// The file's name: the hash in lowercase hex, then `.md`.
    #[must_use]
    pub fn name(&self) -> String {
        name_of(&self.hash)
    }
}

/// Why a record could not be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    /// A part is held at another commit than the record's, which the format
    /// cannot say: a part's commit is its record's.
    Commit,
    /// The time falls outside the years a TOML date-time holds.
    Time,
    /// The file would be larger than [`FILE`] bytes.
    TooLarge {
        /// How large it would be.
        bytes: usize,
    },
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Commit => write!(f, "a part is held at another commit than the record"),
            Self::Time => write!(f, "the time falls outside the years 0 to 9999"),
            Self::TooLarge { bytes } => {
                write!(
                    f,
                    "the record would be {bytes} bytes, past the {FILE} a record holds"
                )
            }
        }
    }
}

impl std::error::Error for WriteError {}

/// `recorded` in the one form records are written in, or why it cannot be.
pub fn write(recorded: &Recorded) -> Result<Written, WriteError> {
    let decision = recorded.decision();
    let mut out = opened("decision", decision.at(), decision.commit())?;
    decided(&mut out, decision);
    about(&mut out, decision)?;
    author(&mut out, decision.author());
    rule(&mut out, decision);
    extensions(&mut out, recorded);
    closed(out, decision.why())
}

/// `withdrawal` in the one form records are written in, or why it cannot
/// be.
pub fn write_withdrawal(withdrawal: &Withdrawal) -> Result<Written, WriteError> {
    let mut out = opened("withdrawal", withdrawal.at(), withdrawal.commit())?;
    key_string(&mut out, "withdraws", &withdrawal.withdraws().to_string());
    author(&mut out, withdrawal.author());
    closed(out, withdrawal.why())
}

/// A record of `kind` as far as every kind opens alike: the version, the
/// kind, when, and the commit checked out.
fn opened(kind: &str, at: Timestamp, commit: Option<&CommitId>) -> Result<String, WriteError> {
    let at = written_time(at).ok_or(WriteError::Time)?;
    let mut out = format!("+++\nlogos = {VERSION}\nkind = \"{kind}\"\nat = {at}\n");
    if let Some(commit) = commit {
        key_string(&mut out, "commit", commit.as_str());
    }
    Ok(out)
}

/// The record `out` is the header of, closed, with its reason under it.
fn closed(mut out: String, why: Option<&Text>) -> Result<Written, WriteError> {
    out.push_str("+++\n");
    if let Some(why) = why {
        out.push_str(why.as_str());
        out.push('\n');
    }
    if out.len() > FILE {
        return Err(WriteError::TooLarge { bytes: out.len() });
    }
    let bytes = out.into_bytes();
    let hash = Sha256::of(&bytes);
    Ok(Written { bytes, hash })
}

/// The keys at the top of the header that are a decision's own.
fn decided(out: &mut String, decision: &Decision) {
    key_string(out, "what", decision.what().as_str());
    if !decision.turned_down().is_empty() {
        out.push_str("turned_down = [");
        for (at, option) in decision.turned_down().iter().enumerate() {
            if at > 0 {
                out.push_str(", ");
            }
            string(out, option.as_str());
        }
        out.push_str("]\n");
    }
    if let Some(superseded) = decision.supersedes() {
        key_string(out, "supersedes", &superseded.to_string());
    }
}

/// The `[about]` table, every part at the record's commit.
fn about(out: &mut String, decision: &Decision) -> Result<(), WriteError> {
    let about = decision.about();
    let _ = write!(out, "\n[about]\nanchored = \"{}\"\n", about.how());
    match about {
        About::Named(anchor) => part(out, decision, anchor),
        About::Diff(parts) => parts.iter().try_for_each(|anchor| {
            out.push_str("\n[[about.parts]]\n");
            part(out, decision, anchor)
        }),
        About::Root => Ok(()),
    }
}

/// One part's keys.
fn part(out: &mut String, decision: &Decision, anchor: &Anchor) -> Result<(), WriteError> {
    if anchor.commit() != decision.commit() {
        return Err(WriteError::Commit);
    }
    match anchor.node() {
        NodeId::Path(path) => key_string(out, "path", path.as_str()),
        NodeId::Symbol(symbol) => key_string(out, "symbol", &symbol.to_string()),
    }
    let held = anchor.part();
    key_string(out, "part", held.name());
    match held {
        Part::Item { signature, body } => {
            key_string(out, "signature", &signature.to_string());
            if let Some(body) = body {
                key_string(out, "body", &body.to_string());
            }
        }
        Part::Surface(hash) => key_string(out, "hash", &hash.to_string()),
        Part::Path => {}
    }
    Ok(())
}

/// The `[author]` table.
fn author(out: &mut String, author: &Author) {
    out.push_str("\n[author]\n");
    match author {
        Author::Agent { model, session } => {
            out.push_str("kind = \"agent\"\n");
            if let Some(model) = model {
                key_string(out, "model", model.as_str());
            }
            if let Some(session) = session {
                key_string(out, "session", session.as_str());
            }
        }
        Author::Person => out.push_str("kind = \"person\"\n"),
    }
}

/// The `[rule]` table, where the decision set a rule.
fn rule(out: &mut String, decision: &Decision) {
    let Some(rule) = decision.rule() else {
        return;
    };
    out.push_str("\n[rule]\n");
    key_string(out, "text", rule.text().as_str());
    match rule.held_by() {
        HeldBy::Nothing => out.push_str("held_by = \"nothing\"\n"),
        HeldBy::Test(test) => {
            out.push_str("held_by = \"test\"\n");
            key_string(out, "test", test.as_str());
        }
        HeldBy::Proof(proof) => {
            out.push_str("held_by = \"proof\"\n");
            key_string(out, "proof", proof.as_str());
        }
    }
}

/// One `[x.<namespace>]` table each, in order.
fn extensions(out: &mut String, recorded: &Recorded) {
    for (namespace, table) in recorded.extensions().iter() {
        out.push_str("\n[x.");
        key(out, namespace.as_str());
        out.push_str("]\n");
        for (name, value) in table {
            label(out, name);
            out.push_str(" = ");
            match value {
                Value::One(one) => scalar(out, one),
                Value::List(many) => {
                    out.push('[');
                    for (at, one) in many.iter().enumerate() {
                        if at > 0 {
                            out.push_str(", ");
                        }
                        scalar(out, one);
                    }
                    out.push(']');
                }
            }
            out.push('\n');
        }
    }
}

fn label(out: &mut String, name: &Label) {
    key(out, name.as_str());
}

/// A key bare where TOML reads it bare, and quoted otherwise: a label may
/// hold a `.`, which a bare key would split on.
fn key(out: &mut String, name: &str) {
    let bare = !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
    if bare {
        out.push_str(name);
    } else {
        string(out, name);
    }
}

fn scalar(out: &mut String, one: &Scalar) {
    match one {
        Scalar::Text(text) => string(out, text.as_str()),
        Scalar::Integer(number) => {
            let _ = write!(out, "{number}");
        }
        Scalar::Flag(flag) => {
            let _ = write!(out, "{flag}");
        }
    }
}

fn key_string(out: &mut String, name: &str, value: &str) {
    out.push_str(name);
    out.push_str(" = ");
    string(out, value);
    out.push('\n');
}

/// `value` as a TOML basic string: `"` and `\` escaped, a line break and a
/// tab by their short escapes, and any other control character by its code
/// point, though the values written here hold none.
fn string(out: &mut String, value: &str) {
    out.push('"');
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            control if control.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(control));
            }
            other => out.push(other),
        }
    }
    out.push('"');
}
