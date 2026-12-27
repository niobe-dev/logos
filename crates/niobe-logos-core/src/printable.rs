// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Text from a repository, made safe to print or hand on.
//!
//! What a repository holds — a file's bytes, a path git listed, what a tool
//! said — is data, and a terminal acts on some of it: an escape sequence
//! moves the cursor, recolours the screen or sets the window's title, a
//! carriage return writes over the line, and a direction mark or an
//! invisible character makes text read otherwise than its bytes say, to a
//! person and to an agent alike. Every such character is shown as one that
//! says where it was, `\u{1b}`, and a byte that is not UTF-8 as `\x{ff}`;
//! the text is cut at a stated length, saying how much was left out.

use std::fmt::Write as _;

/// How the text is laid out where it is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// On one line: a line break or a tab is shown as a mark too.
    Line,
    /// Over as many lines as it holds: line breaks and tabs are kept.
    Lines,
}

/// `text` with every character that would act on a terminal, or read
/// otherwise than it is, shown as a mark, cut once the result would pass
/// `most` characters.
#[must_use]
pub fn defuse(text: &str, shape: Shape, most: usize) -> String {
    let mut out = Out::new(most);
    out.push_str(text, shape);
    out.finish(text.len())
}

/// `bytes` as [`defuse`] shows text, a byte that is not UTF-8 shown as
/// `\x{..}`.
#[must_use]
pub fn defuse_bytes(bytes: &[u8], shape: Shape, most: usize) -> String {
    let mut out = Out::new(most);
    for chunk in bytes.utf8_chunks() {
        if !out.push_str(chunk.valid(), shape) {
            break;
        }
        for byte in chunk.invalid() {
            if !out.push_mark(&format!("\\x{{{byte:02x}}}"), 1) {
                break;
            }
        }
    }
    out.finish(bytes.len())
}

/// What has been written so far, and how much of the input it covers.
struct Out {
    text: String,
    written: usize,
    most: usize,
    read: usize,
    cut: bool,
}

impl Out {
    const fn new(most: usize) -> Self {
        Self {
            text: String::new(),
            written: 0,
            most,
            read: 0,
            cut: false,
        }
    }

    /// Writes `text`, each character as itself or as its mark; says
    /// whether all of it fitted.
    fn push_str(&mut self, text: &str, shape: Shape) -> bool {
        for character in text.chars() {
            let fitted = if acts(character, shape) {
                self.push_mark(&mark(character), character.len_utf8())
            } else {
                self.push_mark(character.encode_utf8(&mut [0; 4]), character.len_utf8())
            };
            if !fitted {
                return false;
            }
        }
        true
    }

    /// Writes `shown`, which stands for `bytes` of the input, if it fits.
    fn push_mark(&mut self, shown: &str, bytes: usize) -> bool {
        let width = shown.chars().count();
        if self.cut || self.written.saturating_add(width) > self.most {
            self.cut = true;
            return false;
        }
        self.text.push_str(shown);
        self.written += width;
        self.read = self.read.saturating_add(bytes);
        true
    }

    /// The text, with how many bytes of the `total` were left out where
    /// any were.
    fn finish(mut self, total: usize) -> String {
        let left = total.saturating_sub(self.read);
        if left > 0 {
            let _ = write!(self.text, "… ({left} more bytes)");
        }
        self.text
    }
}

/// How `character` is shown where it [`acts`]: `\u{1b}`, its code point
/// in hexadecimal.
#[must_use]
pub fn mark(character: char) -> String {
    format!("\\u{{{:x}}}", u32::from(character))
}

/// Whether `character` acts on a terminal, or makes text read otherwise
/// than its characters, where text has `shape`: the one rule every place
/// that hands a repository's text on shows such a character by.
#[must_use]
pub const fn acts(character: char, shape: Shape) -> bool {
    match character {
        '\n' | '\t' => matches!(shape, Shape::Line),
        // C0 controls, DEL and the C1 controls a terminal reads as escapes.
        '\0'..='\u{1f}' | '\u{7f}'..='\u{9f}' => true,
        // Invisible or direction-changing: the soft hyphen, the Arabic
        // letter mark, the Mongolian vowel separator, zero-width spaces and
        // joiners, the direction marks, embeddings, overrides and isolates,
        // the line and paragraph separators, invisible operators, the byte
        // order mark, interlinear annotations, tag characters and the
        // variation selectors past the sixteen emoji use.
        '\u{ad}'
        | '\u{61c}'
        | '\u{180e}'
        | '\u{200b}'..='\u{200f}'
        | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}'
        | '\u{feff}'
        | '\u{fff9}'..='\u{fffb}'
        | '\u{e0000}'..='\u{e007f}'
        | '\u{e0100}'..='\u{e01ef}' => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_is_shown_as_it_is() {
        assert_eq!(defuse("fn main() {}", Shape::Line, 100), "fn main() {}");
        assert_eq!(defuse("a\n\tb", Shape::Lines, 100), "a\n\tb");
        assert_eq!(defuse("café 字 🦀", Shape::Line, 100), "café 字 🦀");
    }

    #[test]
    fn an_escape_sequence_is_shown_as_marks() {
        assert_eq!(
            defuse("red\u{1b}[31m\u{7}", Shape::Line, 100),
            "red\\u{1b}[31m\\u{7}"
        );
    }

    #[test]
    fn a_line_break_and_a_tab_are_marks_on_one_line() {
        assert_eq!(defuse("a\nb\tc", Shape::Line, 100), "a\\u{a}b\\u{9}c");
    }

    #[test]
    fn a_carriage_return_is_a_mark_even_over_lines() {
        assert_eq!(
            defuse("safe\rrm -rf", Shape::Lines, 100),
            "safe\\u{d}rm -rf"
        );
    }

    #[test]
    fn a_direction_override_and_a_tag_character_are_marks() {
        assert_eq!(
            defuse("a\u{202e}b\u{e0041}", Shape::Line, 100),
            "a\\u{202e}b\\u{e0041}"
        );
    }

    #[test]
    fn a_byte_that_is_not_utf8_is_shown_by_its_value() {
        assert_eq!(
            defuse_bytes(b"ok\xff\xfe!", Shape::Line, 100),
            "ok\\x{ff}\\x{fe}!"
        );
    }

    #[test]
    fn text_past_the_bound_is_cut_saying_how_much_was_left_out() {
        assert_eq!(defuse("abcdef", Shape::Line, 4), "abcd… (2 more bytes)");
        assert_eq!(defuse("ab\u{1b}cd", Shape::Line, 4), "ab… (3 more bytes)");
        assert_eq!(
            defuse_bytes(b"ab\xffcd", Shape::Line, 3),
            "ab… (3 more bytes)"
        );
    }

    #[test]
    fn a_payload_of_controls_escapes_and_marks_leaves_none_in_the_bytes_written() {
        let marks = [
            0xad, 0x61c, 0x180e, 0x200b, 0x200e, 0x200f, 0x2028, 0x2029, 0x202a, 0x202e, 0x2066,
            0x2069, 0xfeff, 0xe0001, 0xe0041, 0xe0100,
        ];
        let mut payload = String::new();
        for code in (0..=0x9f_u32).chain(marks) {
            if let Some(character) = char::from_u32(code) {
                payload.push(character);
                payload.push_str("x\u{1b}]0;title\u{7}\u{9b}31m");
            }
        }
        for shape in [Shape::Line, Shape::Lines] {
            let shown = defuse(&payload, shape, usize::MAX);
            let bytes = defuse_bytes(payload.as_bytes(), shape, usize::MAX);
            for written in [&shown, &bytes] {
                let kept =
                    |character: char| shape == Shape::Lines && matches!(character, '\n' | '\t');
                assert!(
                    written
                        .chars()
                        .all(|character| !character.is_control() || kept(character)),
                    "a control is left in {written:?}"
                );
                for code in marks {
                    let mark = char::from_u32(code).expect("the test names characters");
                    assert!(!written.contains(mark), "U+{code:04X} is left in");
                }
            }
        }
    }
}
