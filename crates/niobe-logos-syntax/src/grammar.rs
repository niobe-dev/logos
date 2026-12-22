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
    /// The kinds whose bounds are hashed as well as their tokens, since the
    /// language writes them with indentation rather than with a token, or
    /// with a token it may leave out.
    pub(crate) marked: &'static [&'static str],
    /// A token left out of every hash, the bounds of the statements it
    /// ends being marked instead: JavaScript's `;`, which a line break
    /// stands for wherever it may be left out. Empty where none is.
    pub(crate) dropped: &'static [u8],
    /// The kinds a dropped token is kept in, where it separates what a
    /// mark does not: the three clauses of a `for`.
    pub(crate) dropped_kept_in: &'static [&'static str],
    /// The kinds whose text is hashed with its runs of spacing taken as
    /// one space and none at either end, as JSX lays its text out.
    pub(crate) spaced: &'static [&'static str],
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

    /// Whether `kind`'s bounds are hashed.
    pub(crate) fn is_marked(&self, kind: &str) -> bool {
        self.marked.contains(&kind)
    }

    /// Whether `token`, written directly in a node of `parent`'s kind, is
    /// left out of the hash.
    pub(crate) fn is_dropped(&self, token: &[u8], parent: Option<&str>) -> bool {
        !self.dropped.is_empty()
            && token == self.dropped
            && !parent.is_some_and(|parent| self.dropped_kept_in.contains(&parent))
    }

    /// Whether `kind`'s text is hashed with its spacing taken as one space.
    pub(crate) fn is_spaced(&self, kind: &str) -> bool {
        self.spaced.contains(&kind)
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
    marked: &[],
    dropped: b"",
    dropped_kept_in: &[],
    spaced: &[],
};

/// tree-sitter-python's kinds.
pub(crate) const PYTHON: Grammar = Grammar {
    items: &[
        ("class_definition", Shape::Type),
        ("function_definition", Shape::Function),
    ],
    // A backslash that continues a line is spacing, as a line break inside
    // brackets is.
    comments: &["comment", "line_continuation"],
    attribute: "decorator",
    visibility: "",
    separator: b",",
    // Not `)`, where `(x,)` is a tuple and `(x)` is not.
    quiet_before: &[b"}", b"]"],
    // A block and the statements in it, since indentation alone says
    // where a block ends: `if a:` then `b()` then `c()` reads as one token
    // sequence whether `c()` is in the block or after it.
    marked: &[
        "block",
        "assert_statement",
        "break_statement",
        "class_definition",
        "continue_statement",
        "decorated_definition",
        "delete_statement",
        "exec_statement",
        "expression_statement",
        "for_statement",
        "function_definition",
        "future_import_statement",
        "global_statement",
        "if_statement",
        "elif_clause",
        "else_clause",
        "except_clause",
        "finally_clause",
        "import_from_statement",
        "import_statement",
        "match_statement",
        "case_clause",
        "nonlocal_statement",
        "pass_statement",
        "print_statement",
        "raise_statement",
        "return_statement",
        "try_statement",
        "type_alias_statement",
        "while_statement",
        "with_statement",
    ],
    dropped: b"",
    dropped_kept_in: &[],
    spaced: &[],
};

/// tree-sitter-typescript's kinds, for TypeScript and TSX, and
/// tree-sitter-javascript's, which they extend. The reader names the parts
/// itself (`script.rs`), so no kind is an item here.
pub(crate) const SCRIPT: Grammar = Grammar {
    items: &[],
    comments: &["comment", "html_comment", "hash_bang_line"],
    attribute: "decorator",
    visibility: "",
    separator: b",",
    // A trailing comma means nothing before any of these: `f(a,)` is
    // `f(a)` and `<T,>` is `<T>`.
    quiet_before: &[b"}", b"]", b")", b">"],
    // Each statement and member, so that a `;` left out — which a line
    // break stands for wherever it may be — hashes as one written.
    marked: &[
        "abstract_method_signature",
        "ambient_declaration",
        "break_statement",
        "call_signature",
        "class_static_block",
        "construct_signature",
        "continue_statement",
        "debugger_statement",
        "do_statement",
        "empty_statement",
        "export_statement",
        "expression_statement",
        "field_definition",
        "function_signature",
        "import_alias",
        "import_statement",
        "index_signature",
        "lexical_declaration",
        "method_signature",
        "property_signature",
        "public_field_definition",
        "return_statement",
        "throw_statement",
        "type_alias_declaration",
        "using_declaration",
        "variable_declaration",
    ],
    dropped: b";",
    dropped_kept_in: &["for_statement"],
    spaced: &["jsx_text"],
};

/// tree-sitter-go's kinds. The reader names the parts itself (`go.rs`), so
/// no kind is an item here.
pub(crate) const GO: Grammar = Grammar {
    items: &[],
    comments: &["comment"],
    attribute: "",
    visibility: "",
    separator: b",",
    // A trailing comma means nothing before any of these: `f(a,)` is
    // `f(a)`, and gofmt adds one where a list's closer goes on a line of
    // its own.
    quiet_before: &[b"}", b"]", b")"],
    // Each statement, declaration and member, so that a `;` written where
    // a line break would end it hashes as the line break does. Not an
    // empty statement, a `;` with nothing before it, which gofmt takes out.
    marked: &[
        "assignment_statement",
        "break_statement",
        "const_declaration",
        "const_spec",
        "continue_statement",
        "dec_statement",
        "defer_statement",
        "expression_statement",
        "fallthrough_statement",
        "field_declaration",
        "for_statement",
        "function_declaration",
        "go_statement",
        "goto_statement",
        "if_statement",
        "import_declaration",
        "import_spec",
        "inc_statement",
        "labeled_statement",
        "method_declaration",
        "method_elem",
        "package_clause",
        "return_statement",
        "select_statement",
        "send_statement",
        "short_var_declaration",
        "expression_switch_statement",
        "type_switch_statement",
        "type_alias",
        "type_declaration",
        "type_elem",
        "type_spec",
        "var_declaration",
        "var_spec",
    ],
    dropped: b";",
    // The clauses of a `for`, and the statement an `if` or a `switch`
    // runs before its condition, which a `;` alone separates.
    dropped_kept_in: &[
        "for_clause",
        "if_statement",
        "expression_switch_statement",
        "type_switch_statement",
    ],
    spaced: &[],
};

pub(crate) const JAVA: Grammar = Grammar {
    items: &[],
    comments: &["line_comment", "block_comment"],
    attribute: "",
    visibility: "",
    separator: b",",
    // A trailing comma means nothing before the `}` that closes an array's
    // or an annotation's values, nor before the `;` or `}` that ends an
    // enum's constants; Java allows one nowhere else.
    quiet_before: &[b"}", b";"],
    // Java ends every statement with a token and opens every block with
    // one, so no bound needs hashing of its own.
    marked: &[],
    dropped: b"",
    dropped_kept_in: &[],
    spaced: &[],
};

/// C's and C++'s, read with tree-sitter-c for a `.c` file and tree-sitter-cpp
/// for every other, which extends it and names the nodes the two share alike.
/// The reader names the parts itself, so no node is an item here.
pub(crate) const CPP: Grammar = Grammar {
    items: &[],
    comments: &["comment"],
    attribute: "",
    visibility: "",
    separator: b",",
    // A trailing comma means nothing before the `}` that closes a braced
    // initialiser or an enum's enumerators; C and C++ allow one nowhere
    // else.
    quiet_before: &[b"}"],
    // Both end every statement with a token and open every block with one.
    marked: &[],
    dropped: b"",
    dropped_kept_in: &[],
    spaced: &[],
};

/// C#'s. The reader names the parts itself, so no node is an item here.
pub(crate) const CSHARP: Grammar = Grammar {
    items: &[],
    // A `///` comment is a node of its own, which a `<summary>` written
    // over lines runs on in.
    comments: &["comment", "documentation_comment"],
    attribute: "",
    visibility: "",
    separator: b",",
    // A trailing comma means nothing before the `}` that closes an enum's
    // members, an initializer or a switch expression's arms, nor before the
    // `]` that closes a collection expression or a list pattern.
    quiet_before: &[b"}", b"]"],
    // C# ends every statement with a token and opens every block with one.
    marked: &[],
    dropped: b"",
    dropped_kept_in: &[],
    spaced: &[],
};
