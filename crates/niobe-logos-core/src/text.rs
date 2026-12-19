// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Text a person or an agent wrote, held to a bound.
//!
//! What an agent hands to Logos, and what a record that arrived with a clone
//! holds, was written by someone Logos cannot vouch for. A [`Text`] is the
//! only way such words enter a fact, and building one is where they are held
//! to a bound and refused for a character that would act on a terminal or
//! break the line a field is written on. Direction marks are not refused
//! here: they change how text reads, not what a terminal does, and the
//! printer that shows text, [`crate::printable`], shows them as marks.

use std::fmt;

/// How far a piece of text may run, and whether it may break lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    /// At most this many characters (Unicode scalar values), on one line,
    /// with no tab: a sentence such as what was decided.
    Line(usize),
    /// At most this many bytes of UTF-8, over as many lines as it needs,
    /// tabs allowed: a body of prose such as why it was decided.
    Lines(usize),
}

/// Text that held to its [`Bound`] when it was built: never blank, and with
/// no control character but the line breaks and tabs its bound allows.
///
/// It has no `Display`, so that nothing prints it raw: what reaches a
/// terminal or an agent goes through the printer that defuses it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Text(String);

impl Text {
    /// Holds `text` to `bound`, or says why it cannot.
    ///
    /// The length is checked before anything else is read, so a vast input
    /// is refused after reading no more of it than the bound.
    pub fn new(text: impl Into<String>, bound: Bound) -> Result<Self, TextError> {
        let text = text.into();
        if past(&text, bound) {
            return Err(TextError::TooLong(bound));
        }
        if text.chars().all(char::is_whitespace) {
            return Err(TextError::Blank);
        }
        refuse_controls(&text, bound)?;
        Ok(Self(text))
    }

    /// The text as it was written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether `text` runs past `bound`, read no further than the bound.
fn past(text: &str, bound: Bound) -> bool {
    match bound {
        Bound::Line(chars) => text.chars().nth(chars).is_some(),
        Bound::Lines(bytes) => text.len() > bytes,
    }
}

/// The first character of `text` that its bound does not allow.
fn refuse_controls(text: &str, bound: Bound) -> Result<(), TextError> {
    let lines = matches!(bound, Bound::Lines(_));
    for (at, character) in text.chars().enumerate() {
        match character {
            '\n' | '\t' if lines => {}
            '\n' => return Err(TextError::LineBreak { at }),
            control if control.is_control() => {
                return Err(TextError::Control { at, character });
            }
            _ => {}
        }
    }
    Ok(())
}

/// Why a piece of text could not be held as a [`Text`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextError {
    /// Nothing but whitespace, or nothing at all.
    Blank,
    /// Longer than its bound allows.
    TooLong(Bound),
    /// A line break in a field that is one line.
    LineBreak {
        /// Which character it was, counted from 0.
        at: usize,
    },
    /// A control character, which a terminal may act on.
    Control {
        /// Which character it was, counted from 0.
        at: usize,
        /// The character itself, shown by its code point and never as is.
        character: char,
    },
}

impl fmt::Display for TextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Blank => f.write_str("the text is blank"),
            Self::TooLong(Bound::Line(chars)) => {
                write!(f, "the text is longer than {chars} characters")
            }
            Self::TooLong(Bound::Lines(bytes)) => {
                write!(f, "the text is longer than {bytes} bytes")
            }
            Self::LineBreak { at } => {
                write!(
                    f,
                    "the text breaks a line at character {at}, and must be one line"
                )
            }
            Self::Control { at, character } => write!(
                f,
                "the text holds the control character U+{:04X} at character {at}",
                u32::from(*character)
            ),
        }
    }
}

impl std::error::Error for TextError {}

#[cfg(test)]
mod tests {
    use super::{Bound, Text, TextError};

    #[test]
    fn a_sentence_within_its_bound_is_held_as_written() {
        let text = Text::new("Refuse a header past 4 KiB.", Bound::Line(300))
            .expect("the sentence is short and plain");
        assert_eq!(text.as_str(), "Refuse a header past 4 KiB.");
    }

    #[test]
    fn a_line_is_bounded_in_characters_not_bytes() {
        let five = "ééééé";
        assert!(Text::new(five, Bound::Line(5)).is_ok());
        assert_eq!(
            Text::new(five, Bound::Line(4)),
            Err(TextError::TooLong(Bound::Line(4)))
        );
    }

    #[test]
    fn a_body_is_bounded_in_bytes() {
        assert!(Text::new("éé", Bound::Lines(4)).is_ok());
        assert_eq!(
            Text::new("ééé", Bound::Lines(4)),
            Err(TextError::TooLong(Bound::Lines(4)))
        );
    }

    #[test]
    fn blank_text_is_refused() {
        assert_eq!(Text::new("", Bound::Line(10)), Err(TextError::Blank));
        assert_eq!(Text::new(" \n\t ", Bound::Lines(10)), Err(TextError::Blank));
    }

    #[test]
    fn a_line_break_is_refused_in_a_line_and_kept_in_a_body() {
        assert_eq!(
            Text::new("one\ntwo", Bound::Line(10)),
            Err(TextError::LineBreak { at: 3 })
        );
        let body = Text::new("one\n\ttwo", Bound::Lines(10)).expect("a body may break lines");
        assert_eq!(body.as_str(), "one\n\ttwo");
    }

    #[test]
    fn a_control_character_is_refused_wherever_it_is() {
        for (text, at, character) in [
            ("a\u{1b}[2J", 1, '\u{1b}'),
            ("tab\there", 3, '\t'),
            ("cr\r", 2, '\r'),
            ("del\u{7f}", 3, '\u{7f}'),
            ("c1\u{9b}", 2, '\u{9b}'),
        ] {
            assert_eq!(
                Text::new(text, Bound::Line(20)),
                Err(TextError::Control { at, character }),
                "{text:?}"
            );
        }
        assert_eq!(
            Text::new("body\r\n", Bound::Lines(20)),
            Err(TextError::Control {
                at: 4,
                character: '\r'
            })
        );
    }

    #[test]
    fn a_vast_input_is_refused_for_its_length() {
        let vast = "x".repeat(10_000_000);
        assert_eq!(
            Text::new(vast, Bound::Line(300)),
            Err(TextError::TooLong(Bound::Line(300)))
        );
    }

    #[test]
    fn a_refusal_shows_a_control_character_by_its_code_point() {
        let error = TextError::Control {
            at: 1,
            character: '\u{1b}',
        };
        assert_eq!(
            error.to_string(),
            "the text holds the control character U+001B at character 1"
        );
    }
}
