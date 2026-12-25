// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A tree-sitter parse held to work in proportion to the file. Some
//! grammars take time that grows faster than the file on text a repository
//! can hold — a token opened again and again and never closed, which the
//! lexer scans to the end of the file for each time — so each parse is
//! stopped once it has done more work than any file of that size was
//! measured to take, and the file is left unread, saying why.
//!
//! The work is counted, not timed, so the same bytes are read or refused
//! alike on any machine: the bytes the lexer is handed, in chunks of
//! [`CHUNK`] so that it asks again each time it scans past one, and the
//! progress checks the parser makes, one after a fixed number of its own
//! operations.

use std::ops::ControlFlow;

use tree_sitter::{ParseOptions, ParseState, Parser, Tree};

use crate::SyntaxError;

/// The progress checks a parse may make for each kibibyte of the file.
pub const CHECKS_PER_KIB: usize = 1_000;

/// The bytes the lexer is handed at a time.
const CHUNK: usize = 4096;

/// The bytes the lexer may be handed for each byte of the file.
pub const HANDED_PER_BYTE: usize = 64;

/// The bytes the lexer may be handed in any parse, however short the file.
const HANDED_AT_LEAST: usize = 1024 * 1024;

/// The progress checks any parse may make, however short the file.
const CHECKS_AT_LEAST: usize = 10_000;

/// The progress checks a parse of `bytes` bytes may make.
const fn allowed(bytes: usize) -> usize {
    let per_kib = (bytes / 1024)
        .saturating_add(1)
        .saturating_mul(CHECKS_PER_KIB);
    if per_kib > CHECKS_AT_LEAST {
        per_kib
    } else {
        CHECKS_AT_LEAST
    }
}

/// The tree `parser`, its language set, reads of `source`, or why there is
/// none: the parser stopped past the work allowed, or gave no tree.
pub(crate) fn parsed(parser: &mut Parser, source: &str) -> Result<Tree, SyntaxError> {
    let bytes = source.as_bytes();
    let most = allowed(bytes.len());
    let most_handed = bytes
        .len()
        .saturating_mul(HANDED_PER_BYTE)
        .max(HANDED_AT_LEAST);
    let mut checks = 0_usize;
    let mut handed = 0_usize;
    let tree = {
        let mut progress = |_: &ParseState| {
            checks = checks.saturating_add(1);
            match checks > most {
                true => ControlFlow::Break(()),
                false => ControlFlow::Continue(()),
            }
        };
        let mut read = |at: usize, _| {
            let chunk = bytes
                .get(at..at.saturating_add(CHUNK).min(bytes.len()))
                .unwrap_or_default();
            handed = handed.saturating_add(chunk.len());
            match handed > most_handed {
                true => &[][..],
                false => chunk,
            }
        };
        parser.parse_with_options(
            &mut read,
            None,
            Some(ParseOptions::new().progress_callback(&mut progress)),
        )
    };
    if checks > most || handed > most_handed {
        parser.reset();
        return Err(SyntaxError::Costly);
    }
    tree.ok_or(SyntaxError::Parser)
}
