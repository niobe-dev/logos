// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! Which of a grammar's nodes are which parts, as data, so that the next
//! language is a table rather than a reader.

/// What a grammar node is to the reader.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    /// A namespace whose body holds more items.
    Namespace,
    /// A type whose body holds no items.
    Type,
    /// A type whose body holds method declarations, as a trait's does.
    Trait,
    /// A function or a method.
    Function,
    /// A block that holds methods and is no part itself, as an impl is.
    Impl,
}

/// The node kinds of one tree-sitter grammar that the reader acts on.
#[derive(Debug)]
pub(crate) struct Grammar {
    /// Each item kind and what it is.
    pub(crate) items: &'static [(&'static str, Shape)],
    /// The kinds that are comments, left out of every hash.
    pub(crate) comments: &'static [&'static str],
    /// The kind of an attribute written above an item.
    pub(crate) attribute: &'static str,
    /// The kind that marks an item public.
    pub(crate) visibility: &'static str,
    /// The separator a formatter adds or takes away before a closer.
    pub(crate) separator: &'static [u8],
    /// The closers a separator directly before changes nothing, so a
    /// reformat that adds one leaves every hash as it was.
    pub(crate) quiet_before: &'static [&'static [u8]],
}

impl Grammar {
    /// What `kind` is, where it is an item.
    pub(crate) fn shape(&self, kind: &str) -> Option<Shape> {
        self.items
            .iter()
            .find(|(known, _)| *known == kind)
            .map(|&(_, shape)| shape)
    }

    /// Whether `kind` is a comment.
    pub(crate) fn is_comment(&self, kind: &str) -> bool {
        self.comments.contains(&kind)
    }
}

/// tree-sitter-rust's kinds.
pub(crate) const RUST: Grammar = Grammar {
    items: &[
        ("mod_item", Shape::Namespace),
        ("struct_item", Shape::Type),
        ("enum_item", Shape::Type),
        ("union_item", Shape::Type),
        ("type_item", Shape::Type),
        ("trait_item", Shape::Trait),
        ("function_item", Shape::Function),
        ("function_signature_item", Shape::Function),
        ("impl_item", Shape::Impl),
    ],
    comments: &["line_comment", "block_comment"],
    attribute: "attribute_item",
    visibility: "visibility_modifier",
    separator: b",",
    // Not `)`, where `(x,)` is a tuple and `(x)` is not.
    quiet_before: &[b"}", b"]"],
};
