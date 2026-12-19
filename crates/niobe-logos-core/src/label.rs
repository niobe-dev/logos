// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A short name a rule, a namespace or a key is called by.

use std::fmt;

/// The longest a [`Label`] may be, in bytes.
pub const LONGEST: usize = 64;

/// A short name: a lowercase ASCII letter, then lowercase letters, digits,
/// `-`, `_` and `.`, at most [`LONGEST`] bytes.
///
/// Every character is one a terminal prints as itself, so a label may be
/// shown as it is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Label(String);

impl Label {
    /// Reads `label`, or says why it is not one.
    pub fn new(label: &str) -> Result<Self, LabelError> {
        let bytes = label.as_bytes();
        let Some(first) = bytes.first() else {
            return Err(LabelError::Empty);
        };
        if bytes.len() > LONGEST {
            return Err(LabelError::TooLong);
        }
        if !first.is_ascii_lowercase() {
            return Err(LabelError::Opening);
        }
        match bytes.iter().position(|byte| !allowed(*byte)) {
            Some(at) => Err(LabelError::Byte { at }),
            None => Ok(Self(label.to_owned())),
        }
    }

    /// A label written in Logos's own source, which a test holds to
    /// [`Label::new`]'s rules; never one that came from outside.
    pub(crate) fn fixed(label: &'static str) -> Self {
        Self(label.to_owned())
    }

    /// The label as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Label {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Whether a label may hold `byte`.
const fn allowed(byte: u8) -> bool {
    byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_' | b'.')
}

/// Why a name could not be read as a [`Label`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LabelError {
    /// The name is empty.
    Empty,
    /// The name is longer than [`LONGEST`] bytes.
    TooLong,
    /// The name does not open with a lowercase ASCII letter.
    Opening,
    /// A byte a label may not hold.
    Byte {
        /// Where it is, counted from 0.
        at: usize,
    },
}

impl fmt::Display for LabelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("the name is empty"),
            Self::TooLong => write!(f, "the name is longer than {LONGEST} bytes"),
            Self::Opening => f.write_str("the name does not open with a lowercase letter"),
            Self::Byte { at } => write!(
                f,
                "the name holds a byte at {at} that is not a lowercase letter, a digit, `-`, `_` or `.`"
            ),
        }
    }
}

impl std::error::Error for LabelError {}

#[cfg(test)]
mod tests {
    use super::{LONGEST, Label, LabelError};

    #[test]
    fn a_short_lowercase_name_is_a_label() {
        for name in ["logos", "use-path", "shared.by_touch", "v1"] {
            let label = Label::new(name).expect("the name is plain");
            assert_eq!(label.as_str(), name);
            assert_eq!(label.to_string(), name);
        }
    }

    #[test]
    fn a_name_that_is_empty_long_or_badly_opened_is_refused() {
        assert_eq!(Label::new(""), Err(LabelError::Empty));
        assert_eq!(
            Label::new(&"a".repeat(LONGEST + 1)),
            Err(LabelError::TooLong)
        );
        assert!(Label::new(&"a".repeat(LONGEST)).is_ok());
        for name in ["1st", "-x", ".x", "Logos"] {
            assert_eq!(Label::new(name), Err(LabelError::Opening), "{name}");
        }
    }

    #[test]
    fn a_name_with_a_byte_outside_the_set_is_refused_where_it_is() {
        assert_eq!(Label::new("a b"), Err(LabelError::Byte { at: 1 }));
        assert_eq!(Label::new("logoS"), Err(LabelError::Byte { at: 4 }));
        assert_eq!(Label::new("é"), Err(LabelError::Opening));
        assert_eq!(Label::new("aé"), Err(LabelError::Byte { at: 1 }));
        assert_eq!(Label::new("a\u{1b}"), Err(LabelError::Byte { at: 1 }));
    }
}
