// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A syntax node's tokens, hashed with comments and spacing left out.
//!
//! Each token is fed with a zero byte after it, so `a b` and `ab` hash
//! apart while `a+b` and `a + b` hash alike. A separator directly before a
//! closer the grammar says it changes nothing before is left out too, as a
//! formatter adds one where it breaks a list over lines. Where a grammar
//! marks a node kind — Python's blocks and statements, whose bounds its
//! indentation writes and no token does, or each statement of Kotlin's
//! statement lists, which a line break ends — a mark is fed where each such
//! node starts and where it ends, so a statement moved out of a block hashes
//! apart. The walk keeps its own stack: a file of thousands of nested
//! brackets is read, not recursed into.

use niobe_logos_core::sha256::Hasher;
use tree_sitter::Node;

use crate::grammar::Grammar;

/// Feeds every token of `node` to `hasher`, leaving out comments and the
/// subtrees in `skip`, which are in the order they are written and none
/// inside another, so each node is looked for by its start.
pub(crate) fn feed(
    hasher: &mut Hasher,
    grammar: &Grammar,
    source: &[u8],
    node: Node<'_>,
    skip: &[Node<'_>],
) {
    let root = node.id();
    let mut cursor = node.walk();
    let mut held = false;
    // The kinds of the nodes climbed into, the innermost last, so a
    // token's parent is known without walking the tree from its root.
    let mut parents: Vec<&str> = Vec::new();
    'walk: loop {
        let at = cursor.node();
        let passed = grammar.is_comment(at.kind()) || skipped(skip, at);
        let marked = !passed && grammar.marks(at, parents.last().copied());
        if marked {
            held = take(hasher, grammar, held, OPENS);
        }
        if !passed
            && at.child_count() == 0
            && let Some(token) = source
                .get(at.byte_range())
                .filter(|token| !token.is_empty())
            && !grammar.is_dropped(token, parents.last().copied())
        {
            held = if grammar.is_spaced(at.kind()) {
                take_spaced(hasher, grammar, held, token)
            } else {
                take(hasher, grammar, held, token)
            };
        }
        if !passed && cursor.goto_first_child() {
            parents.push(at.kind());
            continue;
        }
        if marked {
            held = take(hasher, grammar, held, CLOSES);
        }
        loop {
            if cursor.node().id() == root {
                break 'walk;
            }
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                break 'walk;
            }
            parents.pop();
            // Every child of the node climbed back to is read, and it was
            // not passed over, or it would not have been entered.
            if grammar.marks(cursor.node(), parents.last().copied()) {
                held = take(hasher, grammar, held, CLOSES);
            }
        }
    }
    if held {
        token_to(hasher, grammar.separator);
    }
}

/// The marks fed where a marked node starts and ends: no token of source
/// text is a lone control character.
const OPENS: &[u8] = b"\x01(";
const CLOSES: &[u8] = b"\x01)";

/// Whether `node` is one of `skip`, which are in written order and none
/// inside another, so at most one starts where it does.
fn skipped(skip: &[Node<'_>], node: Node<'_>) -> bool {
    skip.binary_search_by_key(&node.start_byte(), Node::start_byte)
        .is_ok_and(|at| skip.get(at) == Some(&node))
}

/// Feeds `token`, a separator held from before it first unless `token` is
/// a closer it changes nothing before; says whether `token` is now held.
fn take(hasher: &mut Hasher, grammar: &Grammar, held: bool, token: &[u8]) -> bool {
    if held && !grammar.quiet_before.contains(&token) {
        token_to(hasher, grammar.separator);
    }
    if token == grammar.separator {
        return true;
    }
    token_to(hasher, token);
    false
}

/// Feeds `text`'s words, each a token, so that how it is spaced and where
/// its lines break change nothing; says whether a separator is now held.
fn take_spaced(hasher: &mut Hasher, grammar: &Grammar, mut held: bool, text: &[u8]) -> bool {
    for word in text
        .split(u8::is_ascii_whitespace)
        .filter(|word| !word.is_empty())
    {
        held = take(hasher, grammar, held, word);
    }
    held
}

/// Feeds one token and the zero byte that ends it.
fn token_to(hasher: &mut Hasher, token: &[u8]) {
    hasher.update(token);
    hasher.update(&[0]);
}

/// The tokens of `node`, joined as rust-analyzer writes a type: a space
/// between two words, after a comma or a semicolon, and around `->`, `=`
/// and `+`; nothing elsewhere.
pub(crate) fn written(grammar: &Grammar, source: &[u8], node: Node<'_>) -> String {
    let mut tokens = Vec::new();
    let root = node.id();
    let mut cursor = node.walk();
    loop {
        let at = cursor.node();
        let comment = grammar.is_comment(at.kind());
        if !comment
            && at.child_count() == 0
            && let Some(token) = source
                .get(at.byte_range())
                .filter(|token| !token.is_empty())
        {
            tokens.push(String::from_utf8_lossy(token).into_owned());
        }
        if !comment && cursor.goto_first_child() {
            continue;
        }
        loop {
            if cursor.node().id() == root {
                return join(&tokens);
            }
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return join(&tokens);
            }
        }
    }
}

fn join(tokens: &[String]) -> String {
    let mut out = String::new();
    let mut before: Option<&str> = None;
    for token in tokens {
        if let Some(last) = before {
            let spaced = matches!(last, "," | ";")
                || matches!(token.as_str(), "->" | "=" | "+")
                || matches!(last, "->" | "=" | "+")
                || (word_end(last) && word_start(token));
            if spaced {
                out.push(' ');
            }
        }
        out.push_str(token);
        before = Some(token);
    }
    out
}

fn word_end(token: &str) -> bool {
    token
        .chars()
        .next_back()
        .is_some_and(|c| c.is_alphanumeric() || c == '_')
}

fn word_start(token: &str) -> bool {
    token
        .chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || c == '_')
}

/// The last row a node's text is on: a node that ends at the start of a
/// line, as a line comment holding its newline does, ends on the row before.
pub(crate) fn last_row(node: Node<'_>) -> usize {
    let end = node.end_position();
    if end.column == 0 && end.row > node.start_position().row {
        end.row - 1
    } else {
        end.row
    }
}

/// The first of the comments directly above the sibling `at`, no blank
/// line between them and it, or that sibling where there is none; none
/// where there is no sibling `at`.
///
/// The siblings are walked back by their index in a slice the caller holds:
/// tree-sitter finds a node's previous sibling by walking its parent's
/// children from the first, so walking back over thousands of comments
/// with it goes over all of them for each.
pub(crate) fn comments_above<'t>(
    grammar: &Grammar,
    siblings: &[Node<'t>],
    at: usize,
) -> Option<Node<'t>> {
    let mut first = *siblings.get(at)?;
    for &comment in siblings.get(..at)?.iter().rev() {
        if !grammar.is_comment(comment.kind())
            || last_row(comment).saturating_add(1) < first.start_position().row
        {
            break;
        }
        first = comment;
    }
    Some(first)
}
