// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The uses of names a Rust file makes — its `use` declarations, the
//! functions it calls by a name or a path, and the types it names — each
//! with the paths it may stand for, worked out from the file's imports and
//! module scope alone.
//!
//! A method called on a value, what a macro's arguments name and a path
//! that is neither called nor a type are not read: their target needs the
//! types a compiler works out.
//!
//! Every call is also kept with the arguments it passes, a method called on
//! a value among them, for the call to be joined to the parameters its
//! arguments bind to once its target is known; and each place a function's
//! parameter's name is written in the function, outside a macro's
//! arguments, is kept as a use of the parameter.

use std::collections::{HashMap, HashSet};

use niobe_logos_core::Symbol;
use niobe_logos_core::link::LinkKind;
use tree_sitter::Node;

use crate::grammar::Grammar;
use crate::parameter::{Argument, Call, Parameter};
use crate::reference::{Brings, Candidate, Path, Reference, Root, Rule};

/// The most paths one use is given, so a file of many glob imports costs
/// each use no more than this.
const CANDIDATES: usize = 8;

/// The most imports a name is followed through, so imports naming each
/// other end.
const IMPORTS_DEEP: usize = 4;

/// The most scopes a name is looked for in, from the innermost out, so a
/// file of functions nested thousands deep costs each use no more.
const SCOPES_OUT: usize = 16;

/// The kinds of node that declare a name in the scope they are written in;
/// an expression that names something, such as a struct expression, does
/// not.
const DECLARATIONS: &[&str] = &[
    "mod_item",
    "struct_item",
    "enum_item",
    "union_item",
    "type_item",
    "trait_item",
    "function_item",
    "const_item",
    "static_item",
    "macro_definition",
];

/// The names in scope in a module or a function's body.
struct Scope {
    /// The module the scope is in, from the crate's root.
    module: Vec<String>,
    /// Each name a `use` brings in, and the path it was written with.
    imports: HashMap<String, Vec<String>>,
    /// The paths the glob imports here stand for, worked out once.
    globs: Vec<Candidate>,
    /// The names of the items declared here.
    declared: HashSet<String>,
    /// The scope around a function's body; none around a module, which
    /// sees nothing of the scope it is written in.
    outer: Option<usize>,
}

/// A `use` declaration's leaf: the path it names, and the name it brings
/// in, or none for a glob.
struct Leaf {
    path: Vec<String>,
    name: Option<String>,
}

/// Reads the uses under `root`, a file that is `module` of its crate,
/// each from the part `owners` names for the nearest node around it, and
/// the calls it makes; each of `parameters` is given the lines its name is
/// written on in its function.
pub(super) fn read(
    grammar: &Grammar,
    source: &[u8],
    root: Node<'_>,
    module: &[&str],
    owners: &HashMap<usize, Symbol>,
    parameters: &mut [Parameter],
) -> (Vec<Reference>, Vec<Call>) {
    let mut named: HashMap<Symbol, HashMap<String, usize>> = HashMap::new();
    for (at, parameter) in parameters.iter().enumerate() {
        named
            .entry(parameter.function.clone())
            .or_default()
            .entry(parameter.symbol.name().as_str().to_owned())
            .or_insert(at);
    }
    let mut reading = Reading {
        grammar,
        source,
        owners,
        scopes: Vec::new(),
        references: Vec::new(),
        calls: Vec::new(),
        named,
        parameter_uses: Vec::new(),
    };
    let file = reading.scope(
        root,
        module.iter().map(|part| (*part).to_owned()).collect(),
        None,
    );
    reading.walk(root, file);
    for (at, line) in reading.parameter_uses {
        if let Some(parameter) = parameters.get_mut(at) {
            parameter.uses.push(line);
        }
    }
    let mut references = reading.references;
    references.sort_by_key(|reference| reference.line);
    (references, reading.calls)
}

struct Reading<'a> {
    grammar: &'a Grammar<'a>,
    source: &'a [u8],
    owners: &'a HashMap<usize, Symbol>,
    scopes: Vec<Scope>,
    references: Vec<Reference>,
    calls: Vec<Call>,
    /// Each function's parameters, by name, with their places in the list
    /// the reader handed in.
    named: HashMap<Symbol, HashMap<String, usize>>,
    /// Each parameter's place in that list and a line its name is written on.
    parameter_uses: Vec<(usize, usize)>,
}

impl<'a> Reading<'a> {
    /// Visits every node under `root` in the order written, with a stack
    /// of its own, keeping the part and the scope each is in.
    fn walk(&mut self, root: Node<'_>, file: usize) {
        // Each node is handed the node above it: asking tree-sitter for a
        // node's parent walks down from the root, which a name nested deep
        // would pay for with every name.
        type Held<'t, 's> = (Node<'t>, Option<&'s Symbol>, usize, Option<Node<'t>>);
        let mut stack: Vec<Held<'_, 'a>> = vec![(root, None, file, None)];
        while let Some((node, owner, scope, parent)) = stack.pop() {
            let owner = self.owners.get(&node.id()).or(owner);
            let mut next: Vec<(Node<'_>, usize)> = Vec::new();
            match node.kind() {
                "use_declaration" => self.imports_of(node, owner, scope),
                "macro_invocation"
                | "macro_definition"
                | "attribute_item"
                | "inner_attribute_item"
                | "token_tree" => {}
                kind if self.grammar.is_comment(kind) => {}
                // A module that is no part — one written twice, or nested past
                // the deepest symbol — is passed over, as the parts are.
                "mod_item" if self.owners.contains_key(&node.id()) => {
                    if let (Some(body), Some(name)) =
                        (node.child_by_field_name("body"), self.name(node))
                    {
                        let mut module = self.module_of(scope).to_vec();
                        module.push(name);
                        next.push((body, self.scope(body, module, None)));
                    }
                }
                "mod_item" => {}
                "function_item" => {
                    for child in self.children_but_name(node) {
                        if Some(child) == node.child_by_field_name("body") {
                            let module = self.module_of(scope).to_vec();
                            next.push((child, self.scope(child, module, Some(scope))));
                        } else {
                            next.push((child, scope));
                        }
                    }
                }
                "identifier" | "self" => self.parameter_use(node, parent, owner),
                "call_expression" => {
                    self.call(node);
                    if let Some(mut function) = node.child_by_field_name("function") {
                        if function.kind() == "generic_function" {
                            next.extend(
                                function
                                    .child_by_field_name("type_arguments")
                                    .map(|types| (types, scope)),
                            );
                            function = function.child_by_field_name("function").unwrap_or(function);
                        }
                        if matches!(function.kind(), "identifier" | "scoped_identifier") {
                            self.parameter_use(function, Some(node), owner);
                            self.refer(LinkKind::Calls, function, owner, scope);
                        } else {
                            next.push((function, scope));
                        }
                    }
                    next.extend(
                        node.child_by_field_name("arguments")
                            .map(|arguments| (arguments, scope)),
                    );
                }
                "type_identifier" | "scoped_type_identifier" => {
                    self.refer(LinkKind::References, node, owner, scope);
                }
                "struct_expression" => {
                    let mut cursor = node.walk();
                    next.extend(node.children(&mut cursor).map(|child| (child, scope)));
                }
                _ => next.extend(
                    self.children_but_name(node)
                        .into_iter()
                        .map(|child| (child, scope)),
                ),
            }
            stack.extend(
                next.into_iter()
                    .rev()
                    .map(|(child, scope)| (child, owner, scope, Some(node))),
            );
        }
    }

    /// Keeps `node`, a name written in the function `owner`, as a use of
    /// the function's parameter of that name, where it is one: not the
    /// parameter's own name, a name a `let` binds, a closure's parameter or
    /// a segment of a path.
    fn parameter_use(&mut self, node: Node<'_>, parent: Option<Node<'_>>, owner: Option<&Symbol>) {
        let Some(named) = owner.and_then(|owner| self.named.get(owner)) else {
            return;
        };
        let binds = parent.is_some_and(|parent| match parent.kind() {
            "scoped_identifier"
            | "scoped_type_identifier"
            | "parameter"
            | "self_parameter"
            | "ref_pattern"
            | "mut_pattern"
            | "closure_parameters" => true,
            "let_declaration" => parent.child_by_field_name("pattern") == Some(node),
            _ => false,
        });
        if binds {
            return;
        }
        let text = self.source.get(node.byte_range()).unwrap_or_default();
        let at = std::str::from_utf8(text)
            .ok()
            .and_then(|text| named.get(text));
        if let Some(at) = at {
            self.parameter_uses
                .push((*at, node.start_position().row.saturating_add(1)));
        }
    }

    /// Keeps the call `node` with the arguments it passes, where it calls a
    /// name: a function by its name or path, or a method on a value.
    fn call(&mut self, node: Node<'_>) {
        let Some(mut function) = node.child_by_field_name("function") else {
            return;
        };
        if function.kind() == "generic_function" {
            function = function.child_by_field_name("function").unwrap_or(function);
        }
        let (name, receiver) = match function.kind() {
            "identifier" => (Some(function), false),
            "scoped_identifier" => (function.child_by_field_name("name"), false),
            "field_expression" => (function.child_by_field_name("field"), true),
            _ => (None, false),
        };
        let Some(name) = name else {
            return;
        };
        let arguments = node
            .child_by_field_name("arguments")
            .map_or_else(Vec::new, |list| {
                let mut cursor = list.walk();
                list.named_children(&mut cursor)
                    .filter(|argument| {
                        argument.kind() != "attribute_item"
                            && !self.grammar.is_comment(argument.kind())
                    })
                    .map(|_| Argument::Positional)
                    .collect()
            });
        self.calls.push(Call {
            line: name.start_position().row.saturating_add(1),
            name: String::from_utf8_lossy(self.source.get(name.byte_range()).unwrap_or_default())
                .into_owned(),
            receiver,
            arguments,
        });
    }

    /// A node's children but the one that names it, which is no use of
    /// that name.
    fn children_but_name<'t>(&self, node: Node<'t>) -> Vec<Node<'t>> {
        let name = node.child_by_field_name("name");
        let mut cursor = node.walk();
        node.children(&mut cursor)
            .filter(|child| Some(*child) != name)
            .collect()
    }

    /// Makes the scope of `container`, a module's body or a function's,
    /// from the names declared and imported directly in it.
    fn scope(&mut self, container: Node<'_>, module: Vec<String>, outer: Option<usize>) -> usize {
        let mut imports = HashMap::new();
        let mut declared = HashSet::new();
        let mut glob_paths = Vec::new();
        let mut cursor = container.walk();
        for child in container.children(&mut cursor) {
            if child.kind() == "use_declaration" {
                for leaf in self.leaves(child) {
                    match leaf.name {
                        Some(name) if name != "_" => {
                            imports.entry(name).or_insert(leaf.path);
                        }
                        Some(_) => {}
                        None => glob_paths.push(leaf.path),
                    }
                }
            } else if DECLARATIONS.contains(&child.kind())
                && let Some(name) = self.name(child)
            {
                declared.insert(name);
            }
        }
        let at = self.scopes.len();
        self.scopes.push(Scope {
            module,
            imports,
            globs: Vec::new(),
            declared,
            outer,
        });
        let mut globs = Vec::new();
        for path in glob_paths {
            if globs.len() >= CANDIDATES {
                break;
            }
            globs.extend(self.resolve(at, &path, 0, false));
        }
        globs.truncate(CANDIDATES);
        if let Some(scope) = self.scopes.get_mut(at) {
            scope.globs = globs;
        }
        at
    }

    /// Records what a `use` declaration imports.
    fn imports_of(&mut self, node: Node<'_>, owner: Option<&Symbol>, scope: usize) {
        let line = node.start_position().row.saturating_add(1);
        for leaf in self.leaves(node) {
            let candidates: Vec<Candidate> = self
                .resolve(scope, &leaf.path, 0, true)
                .into_iter()
                .map(|candidate| Candidate {
                    rule: Rule::UseDeclaration,
                    ..candidate
                })
                .collect();
            // The path a name stands for may end with another than the one
            // written, where the import names what another import renamed.
            let brings = match leaf.name {
                None => Brings::Everything,
                Some(name)
                    if candidates
                        .iter()
                        .all(|candidate| candidate.path().segments().last() == Some(&name)) =>
                {
                    Brings::LastName
                }
                Some(name) => Brings::Renamed(name),
            };
            self.references.push(Reference {
                from: owner.cloned(),
                kind: LinkKind::Imports,
                line,
                candidates,
                brings,
            });
        }
    }

    /// Records a use of the name or path `node` writes.
    fn refer(&mut self, kind: LinkKind, node: Node<'_>, owner: Option<&Symbol>, scope: usize) {
        let Some(path) = self.written(node) else {
            return;
        };
        if path.first().is_some_and(|first| first == "Self") {
            return;
        }
        let candidates = self.resolve(scope, &path, 0, true);
        self.references.push(Reference {
            from: owner.cloned(),
            kind,
            line: node.start_position().row.saturating_add(1),
            candidates,
            brings: Brings::LastName,
        });
    }

    /// The paths `path`, written in `scope`, may stand for, the likeliest
    /// first; glob imports are looked through only where `globs` says.
    fn resolve(&self, scope: usize, path: &[String], deep: usize, globs: bool) -> Vec<Candidate> {
        let Some((first, rest)) = path.split_first() else {
            return Vec::new();
        };
        if deep > IMPORTS_DEEP {
            return Vec::new();
        }
        let module = self.module_of(scope);
        match first.as_str() {
            "" => match rest.split_first() {
                Some((krate, rest)) => vec![candidate(
                    Root::Other(krate.clone()),
                    rest,
                    Rule::OtherCrate,
                )],
                None => Vec::new(),
            },
            "crate" => vec![candidate(Root::This, rest, Rule::CratePath)],
            "self" => vec![candidate(
                Root::This,
                &joined(module, rest),
                Rule::CratePath,
            )],
            "super" => {
                let up = path.iter().take_while(|part| *part == "super").count();
                match module.len().checked_sub(up) {
                    Some(kept) => {
                        let below = path.get(up..).unwrap_or_default();
                        let base = module.get(..kept).unwrap_or_default();
                        vec![candidate(Root::This, &joined(base, below), Rule::CratePath)]
                    }
                    None => Vec::new(),
                }
            }
            "Self" => Vec::new(),
            _ => self.resolve_name(scope, first, rest, deep, globs),
        }
    }

    /// The paths a path opening with the plain name `first` may stand for:
    /// what an import or a declaration in scope names, else what a glob
    /// import brings in or another crate holds.
    fn resolve_name(
        &self,
        scope: usize,
        first: &str,
        rest: &[String],
        deep: usize,
        globs: bool,
    ) -> Vec<Candidate> {
        for at in self.chain(scope) {
            let Some(here) = self.scopes.get(at) else {
                break;
            };
            if let Some(imported) = here.imports.get(first) {
                return self
                    .resolve(at, imported, deep.saturating_add(1), globs)
                    .into_iter()
                    .map(|found| {
                        candidate(
                            found.path.root,
                            &joined(&found.path.segments, rest),
                            Rule::ImportedName,
                        )
                    })
                    .collect();
            }
            if here.declared.contains(first) {
                if here.outer.is_some() {
                    // Declared in a function's body, which holds no part.
                    return Vec::new();
                }
                let mut path = here.module.clone();
                path.push(first.to_owned());
                return vec![candidate(
                    Root::This,
                    &joined(&path, rest),
                    Rule::SameModule,
                )];
            }
        }
        let mut found = Vec::new();
        if globs {
            for at in self.chain(scope) {
                let Some(here) = self.scopes.get(at) else {
                    break;
                };
                for glob in &here.globs {
                    let mut path = glob.path.segments.clone();
                    path.push(first.to_owned());
                    found.push(candidate(
                        glob.path.root.clone(),
                        &joined(&path, rest),
                        Rule::GlobImport,
                    ));
                }
            }
        }
        if !rest.is_empty() {
            found.push(candidate(
                Root::Other(first.to_owned()),
                rest,
                Rule::OtherCrate,
            ));
        }
        found.truncate(CANDIDATES);
        found
    }

    /// `scope` and the scopes around it, innermost first, at most
    /// [`SCOPES_OUT`] of them.
    fn chain(&self, scope: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(Some(scope), |at| {
            self.scopes.get(*at).and_then(|here| here.outer)
        })
        .take(SCOPES_OUT)
    }

    /// The module `scope` is in.
    fn module_of(&self, scope: usize) -> &[String] {
        self.scopes
            .get(scope)
            .map_or(&[], |here| here.module.as_slice())
    }

    /// The leaves of a `use` declaration's tree.
    fn leaves(&self, declaration: Node<'_>) -> Vec<Leaf> {
        let mut leaves = Vec::new();
        let Some(argument) = declaration.child_by_field_name("argument") else {
            return leaves;
        };
        let mut pending = vec![(argument, Vec::new())];
        while let Some((node, prefix)) = pending.pop() {
            match node.kind() {
                "use_list" => {
                    let mut cursor = node.walk();
                    pending.extend(
                        node.named_children(&mut cursor)
                            .map(|child| (child, prefix.clone())),
                    );
                }
                "scoped_use_list" => {
                    let path = match node.child_by_field_name("path") {
                        Some(path) => self.written(path),
                        None => Some(Vec::new()),
                    };
                    if let (Some(path), Some(list)) = (path, node.child_by_field_name("list")) {
                        pending.push((list, joined(&prefix, &path)));
                    }
                }
                "use_as_clause" => {
                    let path = node
                        .child_by_field_name("path")
                        .and_then(|path| self.written(path));
                    let alias = node
                        .child_by_field_name("alias")
                        .and_then(|alias| self.text(alias));
                    if let (Some(path), Some(alias)) = (path, alias) {
                        leaves.push(Leaf {
                            path: joined(&prefix, &path),
                            name: Some(alias),
                        });
                    }
                }
                "use_wildcard" => {
                    let path = match node.named_child(0) {
                        Some(path) => self.written(path),
                        None => Some(Vec::new()),
                    };
                    if let Some(path) = path {
                        leaves.push(Leaf {
                            path: joined(&prefix, &path),
                            name: None,
                        });
                    }
                }
                _ => {
                    if let Some(path) = self.written(node) {
                        let path = if path == ["self"] {
                            prefix
                        } else {
                            joined(&prefix, &path)
                        };
                        let name = path.last().cloned();
                        leaves.push(Leaf { path, name });
                    }
                }
            }
        }
        leaves
    }

    /// The names a path is written with, a leading `::` as an empty name
    /// and generic arguments left out; `None` for a path through what is no
    /// name, such as `<T as Trait>::`.
    fn written(&self, node: Node<'_>) -> Option<Vec<String>> {
        let mut parts = Vec::new();
        let mut at = node;
        loop {
            match at.kind() {
                "scoped_identifier" | "scoped_type_identifier" => {
                    parts.push(self.text(at.child_by_field_name("name")?)?);
                    match at.child_by_field_name("path") {
                        Some(path) => at = path,
                        None => {
                            parts.push(String::new());
                            break;
                        }
                    }
                }
                "generic_type" => at = at.child_by_field_name("type")?,
                "identifier" | "type_identifier" | "crate" | "self" | "super" => {
                    parts.push(self.text(at)?);
                    break;
                }
                _ => return None,
            }
        }
        parts.reverse();
        Some(parts)
    }

    /// The name an item declares, a raw identifier's `r#` left off.
    fn name(&self, node: Node<'_>) -> Option<String> {
        self.text(node.child_by_field_name("name")?)
    }

    /// A node's text, a raw identifier's `r#` left off.
    fn text(&self, node: Node<'_>) -> Option<String> {
        let text = std::str::from_utf8(self.source.get(node.byte_range())?).ok()?;
        Some(text.strip_prefix("r#").unwrap_or(text).to_owned())
    }
}

fn candidate(root: Root, segments: &[String], rule: Rule) -> Candidate {
    Candidate {
        path: Path {
            root,
            segments: segments.to_vec(),
        },
        rule,
    }
}

fn joined(first: &[String], then: &[String]) -> Vec<String> {
    first.iter().chain(then).cloned().collect()
}
