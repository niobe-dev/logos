// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! An answer written as JSON for an agent to read, every string in it —
//! every key too — with each character that would act on a terminal, or
//! make text read otherwise than its bytes, shown as the mark the terminal
//! output shows it as (`printable::acts`, `printable::mark`).
//!
//! serde's JSON escapes the C0 controls and nothing else: a direction mark,
//! an invisible character or a C1 control reaches a client as itself, and
//! one that shows the text draws it reordered or hidden. A client decoding
//! `\u001b` gets the escape back, so those are marked as well; a line break
//! and a tab are kept, since a decision's text runs over lines.

use std::io;

use niobe_logos_core::printable::{Shape, acts, mark};
use niobe_logos_proto::budget::{Counted, Measure};
use serde::Serialize;
use serde_json::ser::{CharEscape, CompactFormatter, Formatter};

/// The formatter that writes a string's characters shown as marks.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Shown;

impl Formatter for Shown {
    fn write_string_fragment<W>(&mut self, writer: &mut W, fragment: &str) -> io::Result<()>
    where
        W: ?Sized + io::Write,
    {
        // A fragment holds no quote, backslash or C0 control: serde hands
        // those to `write_char_escape`. A mark is a backslash and ASCII,
        // so only its backslash needs escaping in the JSON.
        let mut plain = 0;
        for (at, character) in fragment.char_indices() {
            if acts(character, Shape::Lines) {
                writer.write_all(&fragment.as_bytes()[plain..at])?;
                write_mark(writer, character)?;
                plain = at + character.len_utf8();
            }
        }
        writer.write_all(&fragment.as_bytes()[plain..])
    }

    fn write_char_escape<W>(&mut self, writer: &mut W, escape: CharEscape) -> io::Result<()>
    where
        W: ?Sized + io::Write,
    {
        let control = match escape {
            CharEscape::Backspace => '\u{8}',
            CharEscape::FormFeed => '\u{c}',
            CharEscape::CarriageReturn => '\r',
            CharEscape::AsciiControl(byte) => char::from(byte),
            CharEscape::Quote
            | CharEscape::ReverseSolidus
            | CharEscape::Solidus
            | CharEscape::LineFeed
            | CharEscape::Tab => return CompactFormatter.write_char_escape(writer, escape),
        };
        write_mark(writer, control)
    }
}

/// `character`'s mark as JSON string content: its backslash escaped.
fn write_mark<W: ?Sized + io::Write>(writer: &mut W, character: char) -> io::Result<()> {
    writer.write_all(b"\\")?;
    writer.write_all(mark(character).as_bytes())
}

impl Measure for Shown {
    fn bytes<T: Serialize + ?Sized>(entry: &T) -> Option<usize> {
        let mut counted = Counted::default();
        entry
            .serialize(&mut serde_json::Serializer::with_formatter(
                &mut counted,
                Self,
            ))
            .ok()?;
        Some(counted.0)
    }
}

/// `answer` as compact JSON with its strings shown as marks.
pub(crate) fn to_string<T: Serialize + ?Sized>(answer: &T) -> serde_json::Result<String> {
    let mut bytes = Vec::new();
    answer.serialize(&mut serde_json::Serializer::with_formatter(
        &mut bytes, Shown,
    ))?;
    // Every byte written is serde's own UTF-8 or a mark's ASCII.
    String::from_utf8(bytes).map_err(|why| serde::ser::Error::custom(why.to_string()))
}

/// `answer` as a command prints it for `--json`: indented, a line break
/// after it, and each character that would act on a terminal written as its
/// JSON escape. A program reads back the very text recorded, where
/// [`to_string`] hands an agent its mark, and a terminal shows neither
/// reordered nor hidden what a clone brought.
pub(crate) fn printed<T: Serialize + ?Sized>(answer: &T) -> serde_json::Result<String> {
    let written = serde_json::to_string_pretty(answer)?;
    let mut out = String::with_capacity(written.len().saturating_add(1));
    for character in written.chars() {
        // Outside a string JSON is ASCII, which no character here but the
        // line breaks of its indenting acts as, and those are kept.
        if acts(character, Shape::Lines) {
            for unit in character.encode_utf16(&mut [0; 2]) {
                out.push_str(&format!("\\u{unit:04x}"));
            }
        } else {
            out.push(character);
        }
    }
    out.push('\n');
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use niobe_logos_core::printable::defuse;
    use niobe_logos_proto::budget::{Json, tokens_by};
    use serde_json::{Value, json};

    #[test]
    fn plain_text_is_written_as_serde_writes_it() {
        let answer = json!({ "what": "café 字 🦀 \"quoted\" back\\slash", "lines": "a\n\tb" });
        assert_eq!(
            to_string(&answer).expect("written"),
            serde_json::to_string(&answer).expect("written")
        );
    }

    #[test]
    fn every_character_the_terminal_marks_is_marked_here_as_the_terminal_shows_it() {
        let hostile: String = (0..=0x10_ffff_u32)
            .filter_map(char::from_u32)
            .filter(|&character| acts(character, Shape::Lines))
            .chain("plain\n\tend".chars())
            .collect();
        let written = to_string(&json!({ "text": hostile })).expect("written");
        let read: Value = serde_json::from_str(&written).expect("the JSON reads back");
        assert_eq!(
            read["text"],
            defuse(&hostile, Shape::Lines, usize::MAX),
            "decoded, it is what the terminal shows"
        );
        assert!(
            written
                .chars()
                .all(|character| !acts(character, Shape::Lines)),
            "the JSON itself carries none raw"
        );
    }

    #[test]
    fn what_a_command_prints_reads_back_whole_and_carries_nothing_that_acts() {
        let every: String = (0..=0x10_ffff_u32).filter_map(char::from_u32).collect();
        let answer = json!({ "text": every, "src/a\u{202e}b.rs": ["café 字"] });

        let text = printed(&answer).expect("written");

        assert!(text.chars().all(|character| !acts(character, Shape::Lines)));
        let read: Value = serde_json::from_str(&text).expect("the JSON reads back");
        assert!(read == answer, "decoded, it is what was recorded");
        let plain = json!({ "what": "café 字 \"quoted\"", "lines": ["a\n\tb"] });
        let pretty = serde_json::to_string_pretty(&plain).expect("written");
        assert_eq!(printed(&plain).expect("written"), format!("{pretty}\n"));
    }

    #[test]
    fn a_key_is_shown_as_a_value_is() {
        let written = to_string(&json!({ "src/a\u{202e}b.rs": 1 })).expect("written");
        assert_eq!(written, r#"{"src/a\\u{202e}b.rs":1}"#);
    }

    #[test]
    fn an_entry_is_measured_as_it_is_written() {
        let entry = json!({ "what": "\u{202e}\u{1b}x" });
        let written = to_string(&entry).expect("written");
        assert_eq!(Shown::bytes(&entry), Some(written.len()));
        assert!(
            tokens_by::<Shown, _>(&entry) > tokens_by::<Json, _>(&entry),
            "a mark takes more than the character it shows"
        );
    }
}
