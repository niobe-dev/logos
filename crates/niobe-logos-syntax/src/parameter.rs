// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A function's parameters, each a part of its own under the function, and
//! the calls a file makes with the arguments each passes, from which a call
//! is joined to the parameters its arguments bind to.
//!
//! A parameter is read where the language's syntax names it: one written
//! as a pattern that names several values, as Rust's `(a, b): (u8, u8)`
//! does, is no part, though it keeps its place among the function's
//! parameters, so the arguments after it still bind where the language
//! binds them. Where its name is written is kept in each unit a
//! compiler-grade indexer counts columns in, so the indexer's own symbol
//! for it, local to the function, is found by where it is defined.

use std::collections::HashMap;

use niobe_logos_core::Symbol;
use tree_sitter::Node;

use crate::Span;

/// The most characters of a parameter as written that are kept.
pub const WRITTEN_MOST: usize = 500;

/// A parameter of a function, named under the function's symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    pub(crate) symbol: Symbol,
    pub(crate) function: Symbol,
    pub(crate) position: usize,
    pub(crate) receiver: bool,
    pub(crate) rest: bool,
    pub(crate) span: Span,
    pub(crate) written: String,
    pub(crate) name: NamePlace,
    pub(crate) uses: Vec<usize>,
}

impl Parameter {
    /// Its name: the function's symbol with the parameter's after it.
    #[must_use]
    pub const fn symbol(&self) -> &Symbol {
        &self.symbol
    }

    /// The function it is a parameter of.
    #[must_use]
    pub const fn function(&self) -> &Symbol {
        &self.function
    }

    /// Its place among the function's parameters, from 0, a parameter that
    /// is no part counted among them.
    #[must_use]
    pub const fn position(&self) -> usize {
        self.position
    }

    /// Whether it is what a method is called on, as Rust's `self` is, which
    /// the value before the method's name in a call binds to.
    #[must_use]
    pub const fn receiver(&self) -> bool {
        self.receiver
    }

    /// Whether every argument from its place on binds to it, as a variadic
    /// parameter takes the rest.
    #[must_use]
    pub const fn rest(&self) -> bool {
        self.rest
    }

    /// Where it is in the file.
    #[must_use]
    pub const fn span(&self) -> &Span {
        &self.span
    }

    /// It as written, its type with it where the language writes one, cut
    /// to [`WRITTEN_MOST`] characters.
    #[must_use]
    pub fn written(&self) -> &str {
        &self.written
    }

    /// Where its name is written.
    #[must_use]
    pub const fn name(&self) -> &NamePlace {
        &self.name
    }

    /// The lines of its function its name is written on, read from the text
    /// alone: a later binding of the same name, which hides it, is not told
    /// apart from it.
    #[must_use]
    pub fn uses(&self) -> &[usize] {
        &self.uses
    }
}

/// Where a name starts: its line, counted from 1, and its column from 0 in
/// each unit an indexer may count in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NamePlace {
    pub(crate) line: usize,
    pub(crate) utf8: usize,
    pub(crate) utf16: usize,
    pub(crate) utf32: usize,
}

impl NamePlace {
    /// The place `node` starts at in `source`.
    pub(crate) fn of(node: Node<'_>, source: &[u8]) -> Self {
        let start = node.start_position();
        let utf8 = start.column;
        let before = source
            .get(node.start_byte().saturating_sub(utf8)..node.start_byte())
            .map(String::from_utf8_lossy)
            .unwrap_or_default();
        Self {
            line: start.row.saturating_add(1),
            utf8,
            utf16: before.encode_utf16().count(),
            utf32: before.chars().count(),
        }
    }

    /// The place the byte `at` of `source` starts at, on the line `row`
    /// counted from 0, for a reader that keeps no tree: the line's bytes
    /// before it are found by looking back to the line's start.
    pub(crate) fn at(source: &[u8], at: usize, row: usize) -> Self {
        let before = source.get(..at).unwrap_or_default();
        let start = before
            .iter()
            .rposition(|&byte| byte == b'\n')
            .map_or(0, |newline| newline.saturating_add(1));
        let before = String::from_utf8_lossy(before.get(start..).unwrap_or_default());
        Self {
            line: row.saturating_add(1),
            utf8: at.saturating_sub(start),
            utf16: before.encode_utf16().count(),
            utf32: before.chars().count(),
        }
    }

    /// Its line, counted from 1.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// Whether `column`, counted from 0 in one of the units an indexer
    /// counts in, is where it starts.
    #[must_use]
    pub const fn starts_at(&self, column: usize) -> bool {
        column == self.utf8 || column == self.utf16 || column == self.utf32
    }
}

/// A call a file makes: the name it calls, written last before the
/// arguments, and the arguments it passes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub(crate) line: usize,
    pub(crate) name: String,
    pub(crate) receiver: bool,
    pub(crate) arguments: Vec<Argument>,
}

impl Call {
    /// The line its name is written on, counted from 1.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// The name it calls, as written, without the path or value before it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether a value is written before the name, as `list.push(x)` writes
    /// `list`, which binds to the callee's receiver where it has one.
    #[must_use]
    pub const fn receiver(&self) -> bool {
        self.receiver
    }

    /// The arguments, in the order written.
    #[must_use]
    pub fn arguments(&self) -> &[Argument] {
        &self.arguments
    }
}

/// One argument of a call, by how it binds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Argument {
    /// Binds to the parameter in its place.
    Positional,
    /// Binds to the parameter of this name.
    Keyword(String),
    /// Spreads values of its own, as `*rest` does: none after it binds by
    /// place.
    Spread,
}

/// The parameters of a call's callee that its arguments bind to, `callee`
/// being the callee's parameters in the order of their places: a value
/// written before the name to a receiver in the first place, each
/// positional argument to the parameter in its place — every one from a
/// rest parameter's place on to that parameter — and a keyword to the
/// parameter of its name. A positional argument after a spread binds to
/// nothing, since the spread's length is not written.
#[must_use]
pub fn bound<'p>(call: &Call, callee: &[&'p Parameter]) -> Vec<&'p Parameter> {
    let at = |place: usize| callee.iter().copied().find(|one| one.position == place);
    let mut found = Vec::new();
    let mut place = 0;
    // Called by its path, as `Type::method(value, …)`, a method has no
    // value before its name and takes its receiver as the first argument,
    // in place 0 like any other.
    if call.receiver
        && let Some(receiver) = at(0).filter(|first| first.receiver)
    {
        found.push(receiver);
        place = 1;
    }
    let mut spread = false;
    for argument in &call.arguments {
        match argument {
            Argument::Positional if spread => {}
            Argument::Positional => {
                let taking = callee
                    .iter()
                    .copied()
                    .find(|one| one.rest && one.position <= place)
                    .or_else(|| at(place));
                if let Some(one) = taking {
                    found.push(one);
                }
                place = place.saturating_add(1);
            }
            Argument::Keyword(name) => {
                if let Some(one) = callee
                    .iter()
                    .copied()
                    .find(|one| one.symbol.name().as_str() == name)
                {
                    found.push(one);
                }
            }
            Argument::Spread => spread = true,
        }
    }
    found
}

/// A node beside its parent and its parent's parent, as a walk hands them
/// down.
pub(crate) type Placed<'t> = (Node<'t>, Option<Node<'t>>, Option<Node<'t>>);

/// Each name under `body` of a kind in `identifiers` that one of `named`
/// is and that `binds` does not say binds a value itself, as the index
/// into `named`'s parameters and the line it is on, in the order written,
/// nothing under a node of a kind in `opaque` — a declaration whose parts
/// read their own bodies — read. The syntax keeps no scope, so a name an
/// inner function or block binds again is still read as the parameter's.
/// The walk keeps a stack of its own and hands each node its parent, which
/// tree-sitter finds only by a walk down from the root.
pub(crate) fn uses_in(
    body: Node<'_>,
    source: &[u8],
    named: &HashMap<&str, usize>,
    (identifiers, opaque): (&[&str], &[&str]),
    binds: fn(Placed<'_>) -> bool,
) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    if named.is_empty() {
        return found;
    }
    let mut stack: Vec<Placed<'_>> = vec![(body, None, None)];
    while let Some(placed) = stack.pop() {
        let (node, parent, _) = placed;
        if identifiers.contains(&node.kind())
            && !binds(placed)
            && let Some(at) = source
                .get(node.byte_range())
                .and_then(|text| std::str::from_utf8(text).ok())
                .and_then(|text| named.get(text))
        {
            found.push((*at, node.start_position().row.saturating_add(1)));
        }
        if opaque.contains(&node.kind()) {
            continue;
        }
        let mut cursor = node.walk();
        let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
        stack.extend(
            children
                .into_iter()
                .rev()
                .map(|child| (child, Some(node), parent)),
        );
    }
    found
}

/// A language's reading of one node as a call: the call, beside the byte
/// the name it calls starts at; `None` where the node is none.
pub(crate) type ReadCall = fn(Node<'_>, &[u8]) -> Option<(usize, Call)>;

/// Each call under `root` that `call` reads, in the order the names they
/// call are written.
pub(crate) fn calls_in(root: Node<'_>, source: &[u8], call: ReadCall) -> Vec<Call> {
    let mut found: Vec<(usize, Call)> = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if let Some(one) = call(node, source) {
            found.push(one);
        }
        let mut cursor = node.walk();
        stack.extend(node.children(&mut cursor));
    }
    found.sort_by_key(|(at, _)| *at);
    found.into_iter().map(|(_, one)| one).collect()
}

/// The arguments of a call written in `list`, each by `argument`, comments
/// left out.
pub(crate) fn arguments_in(
    list: Node<'_>,
    is_comment: impl Fn(&str) -> bool,
    argument: impl Fn(Node<'_>) -> Argument,
) -> Vec<Argument> {
    let mut cursor = list.walk();
    list.named_children(&mut cursor)
        .filter(|one| !is_comment(one.kind()))
        .map(argument)
        .collect()
}

/// `text` cut to at most [`WRITTEN_MOST`] characters.
pub(crate) fn bounded(text: &str) -> String {
    text.chars().take(WRITTEN_MOST).collect()
}

#[cfg(test)]
mod tests {
    use niobe_logos_core::Symbol;

    use super::{Argument, Call, NamePlace, Parameter, bound};
    use crate::Span;

    fn parameter(name: &str, position: usize, receiver: bool, rest: bool) -> Parameter {
        let function = Symbol::from_scip("rust-analyzer cargo demo . f().").expect("a symbol");
        Parameter {
            symbol: Symbol::from_scip(&format!("rust-analyzer cargo demo . f().({name})"))
                .expect("a parameter's symbol"),
            function,
            position,
            receiver,
            rest,
            span: Span::new(1, 1, 0..1).expect("a span"),
            written: name.to_owned(),
            name: NamePlace {
                line: 1,
                utf8: 0,
                utf16: 0,
                utf32: 0,
            },
            uses: Vec::new(),
        }
    }

    fn call(receiver: bool, arguments: Vec<Argument>) -> Call {
        Call {
            line: 1,
            name: "f".to_owned(),
            receiver,
            arguments,
        }
    }

    fn names(found: &[&Parameter]) -> Vec<String> {
        found
            .iter()
            .map(|one| one.symbol.name().as_str().to_owned())
            .collect()
    }

    #[test]
    fn a_place_found_from_a_byte_counts_its_line_from_one_and_its_column_in_each_unit() {
        let source = "-- one\nf(é𝄞 int, side int)".as_bytes();
        let side = source
            .windows(4)
            .position(|window| window == b"side")
            .expect("the source holds the name");

        let place = NamePlace::at(source, side, 1);

        assert_eq!(
            (place.line, place.utf8, place.utf16, place.utf32),
            (2, 14, 11, 10),
            "`f(é𝄞 int, ` is 14 bytes, 11 UTF-16 units and 10 characters"
        );
        assert_eq!(
            NamePlace::at(source, 0, 0).utf8,
            0,
            "the first line starts at 0"
        );
    }

    #[test]
    fn each_positional_argument_binds_to_the_parameter_in_its_place() {
        let (a, b) = (
            parameter("a", 0, false, false),
            parameter("b", 1, false, false),
        );
        let found = bound(
            &call(false, vec![Argument::Positional, Argument::Positional]),
            &[&a, &b],
        );
        assert_eq!(names(&found), ["a", "b"]);
    }

    #[test]
    fn the_value_before_a_methods_name_binds_to_its_receiver_and_the_rest_after_it() {
        let (me, a) = (
            parameter("self", 0, true, false),
            parameter("a", 1, false, false),
        );
        let found = bound(&call(true, vec![Argument::Positional]), &[&me, &a]);
        assert_eq!(names(&found), ["self", "a"]);
    }

    #[test]
    fn a_method_called_by_its_path_takes_its_receiver_as_the_first_argument() {
        let (me, a) = (
            parameter("self", 0, true, false),
            parameter("a", 1, false, false),
        );
        let found = bound(
            &call(false, vec![Argument::Positional, Argument::Positional]),
            &[&me, &a],
        );
        assert_eq!(names(&found), ["self", "a"]);
    }

    #[test]
    fn a_value_before_the_name_of_a_function_with_no_receiver_binds_to_nothing() {
        let a = parameter("a", 0, false, false);
        let found = bound(&call(true, vec![Argument::Positional]), &[&a]);
        assert_eq!(names(&found), ["a"]);
    }

    #[test]
    fn a_parameter_that_is_no_part_keeps_its_place() {
        let b = parameter("b", 1, false, false);
        let found = bound(
            &call(false, vec![Argument::Positional, Argument::Positional]),
            &[&b],
        );
        assert_eq!(names(&found), ["b"]);
    }

    #[test]
    fn a_rest_parameter_takes_every_argument_from_its_place_on_and_a_keyword_binds_by_name() {
        let (a, rest, key) = (
            parameter("a", 0, false, false),
            parameter("rest", 1, false, true),
            parameter("key", 2, false, false),
        );
        let found = bound(
            &call(
                false,
                vec![
                    Argument::Positional,
                    Argument::Positional,
                    Argument::Positional,
                    Argument::Keyword("key".to_owned()),
                ],
            ),
            &[&a, &rest, &key],
        );
        assert_eq!(names(&found), ["a", "rest", "rest", "key"]);
    }

    #[test]
    fn nothing_after_a_spread_binds_by_place() {
        let (a, b) = (
            parameter("a", 0, false, false),
            parameter("b", 1, false, false),
        );
        let found = bound(
            &call(false, vec![Argument::Spread, Argument::Positional]),
            &[&a, &b],
        );
        assert_eq!(names(&found), Vec::<String>::new());
    }

    #[test]
    fn a_name_is_placed_in_each_unit_an_indexer_counts_columns_in() {
        let source = "fn f(/*😀*/ x: u8) {}";
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .expect("the grammar loads");
        let tree = parser.parse(source, None).expect("the source parses");
        let x = (0..tree.root_node().descendant_count())
            .map(|at| {
                let mut cursor = tree.root_node().walk();
                cursor.goto_descendant(at);
                cursor.node()
            })
            .find(|node| node.kind() == "identifier" && &source[node.byte_range()] == "x")
            .expect("x is read");
        let place = NamePlace::of(x, source.as_bytes());
        assert_eq!(
            (place.line, place.utf8, place.utf16, place.utf32),
            (1, 14, 12, 11)
        );
        assert!(place.starts_at(12) && !place.starts_at(13));
    }
}
