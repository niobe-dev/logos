// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A syntax node's tokens, hashed with comments and spacing left out.
//!
//! Each token is fed with a zero byte after it, so `a b` and `ab` hash
//! apart while `a+b` and `a + b` hash alike. A separator directly before a
//! closer the grammar says it changes nothing before is left out too, as a
//! formatter adds one where it breaks a list over lines. The walk keeps its own stack:
//! a file of thousands of nested brackets is read, not recursed into.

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
    'walk: loop {
        let at = cursor.node();
        let passed = grammar.is_comment(at.kind()) || skipped(skip, at);
        if !passed
            && at.child_count() == 0
            && let Some(token) = source
                .get(at.byte_range())
                .filter(|token| !token.is_empty())
        {
            held = take(hasher, grammar, held, token);
        }
        if !passed && cursor.goto_first_child() {
            continue;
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
        }
    }
    if held {
        token_to(hasher, grammar.separator);
    }
}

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
