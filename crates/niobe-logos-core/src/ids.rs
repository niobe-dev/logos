// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The names of things Logos is told about and cannot check: the model that
//! did the work, the session it was done in, the commit checked out, and a
//! digest of some bytes.
//!
//! Each is read once, where it enters, against the alphabet it is written
//! in, so that one held is safe to print and to write into a record's header.

use std::fmt;

/// The longest a [`ModelId`] or a [`SessionId`] may be, in bytes.
pub const LONGEST: usize = 128;

/// A model's id as the backend that ran it spelled it: visible ASCII, no
/// space, at most [`LONGEST`] bytes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModelId(String);

impl ModelId {
    /// Reads `id`, or says why it is not one.
    pub fn new(id: &str) -> Result<Self, IdError> {
        visible(id).map(|()| Self(id.to_owned()))
    }

    /// The id as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ModelId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A session's id as the harness that ran it gave it: visible ASCII, no
/// space, at most [`LONGEST`] bytes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionId(String);

impl SessionId {
    /// Reads `id`, or says why it is not one.
    pub fn new(id: &str) -> Result<Self, IdError> {
        visible(id).map(|()| Self(id.to_owned()))
    }

    /// The id as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A git commit's full name: 40 lowercase hex digits in a SHA-1 repository,
/// 64 in a SHA-256 one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CommitId(String);

impl CommitId {
    /// Reads `id`, or says why it is not a commit's full name.
    pub fn new(id: &str) -> Result<Self, IdError> {
        let hex = matches!(id.len(), 40 | 64) && id.bytes().all(lower_hex);
        match hex {
            true => Ok(Self(id.to_owned())),
            false => Err(IdError::Form {
                expected: "40 or 64 lowercase hex digits",
            }),
        }
    }

    /// The name as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for CommitId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A SHA-256 digest, written `sha256:` and 64 lowercase hex digits, the
/// algorithm named so that a digest written by another one later is never
/// misread as this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sha256([u8; 32]);

impl Sha256 {
    /// The prefix a digest is written with.
    pub const PREFIX: &'static str = "sha256:";

    /// The digest whose bytes are `bytes`.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Reads a digest written as [`Sha256::PREFIX`] and 64 lowercase hex
    /// digits.
    pub fn parse(written: &str) -> Result<Self, IdError> {
        let form = IdError::Form {
            expected: "sha256: and 64 lowercase hex digits",
        };
        let digits = written.strip_prefix(Self::PREFIX).ok_or(form.clone())?;
        if digits.len() != 64 || !digits.bytes().all(lower_hex) {
            return Err(form);
        }
        let mut bytes = [0; 32];
        let (pairs, _) = digits.as_bytes().as_chunks::<2>();
        for (byte, &[high, low]) in bytes.iter_mut().zip(pairs) {
            *byte = (nibble(high) << 4) | nibble(low);
        }
        Ok(Self(bytes))
    }

    /// The digest of `bytes`.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        let mut hasher = crate::sha256::Hasher::new();
        hasher.update(bytes);
        hasher.finish()
    }

    /// The digest's bytes.
    #[must_use]
    pub const fn bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Display for Sha256 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(Self::PREFIX)?;
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

/// Why a name could not be read as one of these ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdError {
    /// The name is empty.
    Empty,
    /// The name is longer than its id allows.
    TooLong {
        /// The most it may be, in bytes.
        longest: usize,
    },
    /// A byte the id may not hold.
    Byte {
        /// Where it is, counted from 0.
        at: usize,
    },
    /// The name is not in the form its id is written in.
    Form {
        /// The form it should have had.
        expected: &'static str,
    },
}

impl fmt::Display for IdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("the id is empty"),
            Self::TooLong { longest } => write!(f, "the id is longer than {longest} bytes"),
            Self::Byte { at } => write!(f, "the id holds a byte at {at} it may not"),
            Self::Form { expected } => write!(f, "the id is not {expected}"),
        }
    }
}

impl std::error::Error for IdError {}

/// Whether `id` is visible ASCII with no space, at most [`LONGEST`] bytes.
fn visible(id: &str) -> Result<(), IdError> {
    if id.is_empty() {
        return Err(IdError::Empty);
    }
    if id.len() > LONGEST {
        return Err(IdError::TooLong { longest: LONGEST });
    }
    match id.bytes().position(|byte| !byte.is_ascii_graphic()) {
        Some(at) => Err(IdError::Byte { at }),
        None => Ok(()),
    }
}

/// Whether `byte` is a lowercase hex digit.
const fn lower_hex(byte: u8) -> bool {
    byte.is_ascii_digit() || matches!(byte, b'a'..=b'f')
}

/// The value of a lowercase hex digit already checked by [`lower_hex`].
const fn nibble(digit: u8) -> u8 {
    match digit {
        b'a'..=b'f' => digit - b'a' + 10,
        _ => digit.wrapping_sub(b'0'),
    }
}

#[cfg(test)]
mod tests {
    use super::{CommitId, IdError, LONGEST, ModelId, SessionId, Sha256};

    #[test]
    fn a_model_id_is_kept_as_the_backend_spelled_it() {
        for id in [
            "claude-sonnet-4-5",
            "claude-haiku-4-5@20251001",
            "us.anthropic.claude-sonnet-4-5-v1:0",
            "claude-sonnet-4-5[1m]",
        ] {
            assert_eq!(ModelId::new(id).expect("a published spelling").as_str(), id);
        }
    }

    #[test]
    fn an_id_that_is_empty_long_or_holds_a_space_or_control_is_refused() {
        assert_eq!(ModelId::new(""), Err(IdError::Empty));
        assert_eq!(
            SessionId::new(&"a".repeat(LONGEST + 1)),
            Err(IdError::TooLong { longest: LONGEST })
        );
        assert!(SessionId::new(&"a".repeat(LONGEST)).is_ok());
        assert_eq!(ModelId::new("a b"), Err(IdError::Byte { at: 1 }));
        assert_eq!(SessionId::new("ab\u{1b}"), Err(IdError::Byte { at: 2 }));
        assert_eq!(SessionId::new("é"), Err(IdError::Byte { at: 0 }));
    }

    #[test]
    fn a_commit_is_named_by_forty_or_sixty_four_lowercase_hex_digits() {
        assert!(CommitId::new(&"a".repeat(40)).is_ok());
        assert!(CommitId::new(&"0123456789abcdef".repeat(4)).is_ok());
        for id in [
            "",
            "abc1234",
            &"a".repeat(41),
            &"A".repeat(40),
            &"g".repeat(40),
        ] {
            assert_eq!(
                CommitId::new(id),
                Err(IdError::Form {
                    expected: "40 or 64 lowercase hex digits"
                }),
                "{id}"
            );
        }
    }

    #[test]
    fn a_digest_reads_back_as_it_was_written() {
        let written = format!("sha256:{}", "0f".repeat(32));
        let digest = Sha256::parse(&written).expect("a well-formed digest");
        assert_eq!(digest.bytes(), &[0x0f; 32]);
        assert_eq!(digest.to_string(), written);
    }

    #[test]
    fn a_digest_without_its_prefix_or_with_the_wrong_digits_is_refused() {
        let form = Err(IdError::Form {
            expected: "sha256: and 64 lowercase hex digits",
        });
        assert_eq!(Sha256::parse(&"0f".repeat(32)), form);
        assert_eq!(Sha256::parse(&format!("sha1:{}", "0f".repeat(32))), form);
        assert_eq!(Sha256::parse(&format!("sha256:{}", "0F".repeat(32))), form);
        assert_eq!(Sha256::parse(&format!("sha256:{}", "0f".repeat(31))), form);
        assert_eq!(Sha256::parse("sha256:é"), form);
    }
}
