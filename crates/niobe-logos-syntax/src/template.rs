// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! An argument an indexer is handed, as a language's description writes it:
//! text with the places it runs and writes to named in braces, filled in
//! once it is run.
//!
//! `{root}` is the repository's root, `{output}` the file it is to write its
//! index to and `{work}` its work directory; `{{` and `}}` are a brace.
//! Anything else in braces is refused when the description is read, so a
//! misspelt placeholder is said rather than handed over as written.

use std::ffi::OsString;
use std::fmt;

use crate::language::Invocation;

/// One argument, read from what a description writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template(Vec<Piece>);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Piece {
    Text(String),
    Root,
    Output,
    Work,
}

impl Template {
    /// The argument `written` writes.
    ///
    /// # Errors
    ///
    /// Where a brace opens no placeholder this knows, or one is left open
    /// or closed alone, with what was written there.
    pub fn parse(written: &str) -> Result<Self, TemplateError> {
        let mut pieces = Vec::new();
        let mut text = String::new();
        let mut rest = written;
        while let Some(at) = rest.find(['{', '}']) {
            let (before, from) = rest.split_at(at);
            text.push_str(before);
            if let Some(after) = from.strip_prefix("{{") {
                text.push('{');
                rest = after;
            } else if let Some(after) = from.strip_prefix("}}") {
                text.push('}');
                rest = after;
            } else if let Some(after) = from.strip_prefix('{') {
                let Some((name, after)) = after.split_once('}') else {
                    return Err(TemplateError(from.to_owned()));
                };
                let piece = match name {
                    "root" => Piece::Root,
                    "output" => Piece::Output,
                    "work" => Piece::Work,
                    _ => return Err(TemplateError(format!("{{{name}}}"))),
                };
                if !text.is_empty() {
                    pieces.push(Piece::Text(std::mem::take(&mut text)));
                }
                pieces.push(piece);
                rest = after;
            } else {
                return Err(TemplateError("}".to_owned()));
            }
        }
        text.push_str(rest);
        if !text.is_empty() {
            pieces.push(Piece::Text(text));
        }
        Ok(Self(pieces))
    }

    /// The argument for an indexer run as `invocation` says.
    #[must_use]
    pub fn fill(&self, invocation: &Invocation<'_>) -> OsString {
        let mut filled = OsString::new();
        for piece in &self.0 {
            match piece {
                Piece::Text(text) => filled.push(text),
                Piece::Root => filled.push(invocation.root),
                Piece::Output => filled.push(invocation.written),
                Piece::Work => filled.push(invocation.work),
            }
        }
        filled
    }
}

/// A brace in an argument that opens no placeholder: what was written from
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateError(String);

impl fmt::Display for TemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "`{}` is no placeholder: an argument names `{{root}}`, `{{output}}` or `{{work}}`, and writes a brace as `{{{{` or `}}}}`",
            self.0
        )
    }
}

impl std::error::Error for TemplateError {}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        reason = "test helpers: a failed expectation is the test failing"
    )]

    use std::path::Path;

    use super::*;
    use crate::Surroundings;

    fn filled(written: &str) -> OsString {
        let around = Surroundings::new("repo");
        let invocation = Invocation {
            root: Path::new("/r"),
            written: Path::new("/w/index.scip"),
            work: Path::new("/w"),
            around: &around,
            sources: &[],
        };
        Template::parse(written)
            .expect("the template is one")
            .fill(&invocation)
    }

    #[test]
    fn each_placeholder_is_filled_where_it_is_written() {
        assert_eq!(filled("--output={output}"), "--output=/w/index.scip");
        assert_eq!(filled("{root}"), "/r");
        assert_eq!(filled("{work}/target:{root}"), "/w/target:/r");
        assert_eq!(filled("index"), "index");
        assert_eq!(filled(""), "");
    }

    #[test]
    fn a_doubled_brace_is_a_brace() {
        assert_eq!(filled("{{root}}"), "{root}");
        assert_eq!(filled("a}}b{{"), "a}b{");
    }

    #[test]
    fn a_brace_that_opens_no_placeholder_is_refused_with_what_was_written() {
        let refused = |written: &str| Template::parse(written).map_err(|error| error.0);
        assert_eq!(refused("{out}"), Err("{out}".to_owned()));
        assert_eq!(refused("--x={root"), Err("{root".to_owned()));
        assert_eq!(refused("a}b"), Err("}".to_owned()));
        assert_eq!(refused("{}"), Err("{}".to_owned()));
    }
}
