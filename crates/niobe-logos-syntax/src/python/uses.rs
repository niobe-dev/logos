// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A Python file's uses, read from its text alone, each with the paths it
//! may name.
//!
//! A name is looked up as Python looks it up: in the function it is
//! written in, then the functions around that, never a class body but the
//! one it is written in, then the module, then what a `*` import brings
//! in. A name bound there by a `def` or `class` names that part; by an
//! import, what the import names; by anything else — a parameter, an
//! assignment, a loop's target — a variable, which is no use. A name
//! bound nowhere is a builtin or a mistake, and no use either.
//!
//! A path is a module's dotted name followed by the names inside it, as a
//! part's symbol is written. `a.b.c` where `a` is a module is tried as the
//! module `a.b.c`, then `c` in `a.b`, then `b.c` in `a`, then as the modules
//! alone; `self.m` in a method names `m` in the method's class. A dotted
//! name opening with a class or function names what is inside it, or, where
//! nothing inside it has the name — an attribute, or a method inherited —
//! the class or function itself, as the compiler names each name of the
//! chain and the first is that one. A relative
//! import is worked out from the module's dotted name, which does not say
//! whether the file is a package's `__init__.py`, so both readings are
//! tried, the package's first.

use std::collections::{HashMap, HashSet};

use niobe_logos_core::link::LinkKind;
use tree_sitter::Node;

use crate::parameter::{Argument, Call};
use crate::reference::{Brings, Candidate, Path, Reference, Root, Rule};

/// The most paths a use is given.
const CANDIDATES: usize = 16;

/// The most scopes a name is looked for through before the module's, so a
/// file of deeply nested functions costs no more for each use.
const SCOPES_DEEP: usize = 16;

/// The most names a dotted use is read with; one longer is read as its
/// first names.
const CHAIN: usize = 6;

/// The most dots a relative import is read with.
const LEVELS: usize = 16;

/// The comprehensions, each a scope of its own.
const COMPREHENSIONS: &[&str] = &[
    "list_comprehension",
    "set_comprehension",
    "dictionary_comprehension",
    "generator_expression",
];

/// The nodes whose identifiers bind names where they are assignment
/// targets.
const PATTERNS: &[&str] = &[
    "pattern_list",
    "tuple_pattern",
    "list_pattern",
    "tuple",
    "list",
    "parenthesized_expression",
    "list_splat_pattern",
    "list_splat",
    "expression_list",
];

/// What a name is bound to in a scope.
#[derive(Debug, Clone)]
enum Binding {
    /// A class or function defined there, by its path.
    Part(Vec<String>),
    /// A module, by each dotted name it may have.
    Module(Vec<String>),
    /// A name imported from a module, by each dotted name the module may
    /// have and the name there.
    From(Vec<String>, String),
    /// A method's first parameter: the instance of the class at this path,
    /// and the byte its name is written at.
    Receiver(Vec<String>, usize),
    /// Any other parameter, by the byte its name is written at.
    Parameter(usize),
    /// A variable.
    Local,
}

impl Binding {
    const fn is_local(&self) -> bool {
        matches!(self, Self::Local | Self::Parameter(_))
    }

    /// The byte the name of the parameter it is, where it is one, is
    /// written at.
    const fn parameter(&self) -> Option<usize> {
        match self {
            Self::Receiver(_, at) | Self::Parameter(at) => Some(*at),
            Self::Part(_) | Self::Module(_) | Self::From(_, _) | Self::Local => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Module,
    Class,
    Function,
}

#[derive(Debug)]
struct Scope {
    kind: Kind,
    parent: Option<usize>,
    /// Where a class or function defined in it is named.
    prefix: Vec<String>,
    names: HashMap<String, Binding>,
    /// Names declared `global` or `nonlocal`, which no assignment in it
    /// makes a variable of its own.
    declared: HashSet<String>,
    globals: HashSet<String>,
    /// The modules a `*` import reads names from, each by the dotted names
    /// it may have.
    stars: Vec<Vec<String>>,
}

impl Scope {
    fn new(kind: Kind, parent: Option<usize>, prefix: Vec<String>) -> Self {
        Self {
            kind,
            parent,
            prefix,
            names: HashMap::new(),
            declared: HashSet::new(),
            globals: HashSet::new(),
            stars: Vec::new(),
        }
    }

    /// Binds `name`; a variable never hides a part or an import bound by
    /// the same name, which is what the name is likelier to stand for.
    fn bind(&mut self, name: &str, binding: Binding) {
        if binding.is_local() && (self.names.contains_key(name) || self.declared.contains(name)) {
            return;
        }
        self.names.insert(name.to_owned(), binding);
    }
}

/// A name written somewhere, waiting for every scope's names to be known.
struct Pending {
    scope: usize,
    kind: LinkKind,
    chain: Vec<String>,
    line: usize,
    /// Whether it is the value an attribute is assigned on, `self` in
    /// `self.side = side`, which uses a parameter it names and names no
    /// part.
    assigned_on: bool,
}

/// One node to read, the scope it is read in, and whether a function it is
/// is a static method.
struct Visit<'t> {
    node: Node<'t>,
    scope: usize,
    static_method: bool,
}

/// What [`read`] reads of a module.
pub(super) struct Read {
    /// Each use with the line it is written on, the paths it may name and
    /// no part it is written in yet, which the caller knows from the parts'
    /// spans.
    pub(super) references: Vec<Reference>,
    /// Each name a parameter binds where it is written, as the byte the
    /// parameter's own name is written at and the line of the use.
    pub(super) parameter_uses: Vec<(usize, usize)>,
    /// Each call by a name, with its arguments.
    pub(super) calls: Vec<Call>,
}

/// The uses, the parameters' uses and the calls of the module named
/// `module` whose syntax tree is `root`.
pub(super) fn read(root: Node<'_>, source: &[u8], module: &str) -> Read {
    let mut reader = Reader {
        source,
        module,
        scopes: vec![Scope::new(Kind::Module, None, vec![module.to_owned()])],
        pending: Vec::new(),
        references: Vec::new(),
        parameter_uses: Vec::new(),
        calls: Vec::new(),
    };
    reader.walk(root);
    reader.resolve();
    Read {
        references: reader.references,
        parameter_uses: reader.parameter_uses,
        calls: reader.calls,
    }
}

struct Reader<'a> {
    source: &'a [u8],
    module: &'a str,
    scopes: Vec<Scope>,
    pending: Vec<Pending>,
    references: Vec<Reference>,
    parameter_uses: Vec<(usize, usize)>,
    calls: Vec<Call>,
}

impl Reader<'_> {
    fn text(&self, node: Node<'_>) -> String {
        node.utf8_text(self.source).unwrap_or_default().to_owned()
    }

    fn walk(&mut self, root: Node<'_>) {
        let mut stack = vec![Visit {
            node: root,
            scope: 0,
            static_method: false,
        }];
        while let Some(visit) = stack.pop() {
            self.visit(visit, &mut stack);
        }
    }

    fn push_children<'t>(stack: &mut Vec<Visit<'t>>, node: Node<'t>, scope: usize) {
        let mut cursor = node.walk();
        let children: Vec<Node<'t>> = node.named_children(&mut cursor).collect();
        stack.extend(children.into_iter().rev().map(|node| Visit {
            node,
            scope,
            static_method: false,
        }));
    }

    fn push<'t>(stack: &mut Vec<Visit<'t>>, node: Option<Node<'t>>, scope: usize) {
        if let Some(node) = node {
            stack.push(Visit {
                node,
                scope,
                static_method: false,
            });
        }
    }

    fn visit<'t>(&mut self, visit: Visit<'t>, stack: &mut Vec<Visit<'t>>) {
        let Visit { node, scope, .. } = visit;
        match node.kind() {
            "decorated_definition" => self.decorated(node, scope, stack),
            "function_definition" => self.function(node, scope, visit.static_method, stack),
            "class_definition" => self.class(node, scope, stack),
            "lambda" => self.lambda(node, scope, stack),
            kind if COMPREHENSIONS.contains(&kind) => self.comprehension(node, scope, stack),
            "import_statement" => self.import(node, scope),
            "import_from_statement" => self.import_from(node, scope),
            "future_import_statement" | "comment" | "string" => {
                if node.kind() == "string" {
                    Self::push_interpolations(stack, node, scope);
                }
            }
            "global_statement" | "nonlocal_statement" => self.declare(node, scope),
            "assignment" | "augmented_assignment" => {
                if let Some(left) = node.child_by_field_name("left") {
                    self.target(left, scope, stack);
                }
                Self::push(stack, node.child_by_field_name("type"), scope);
                Self::push(stack, node.child_by_field_name("right"), scope);
            }
            "for_statement" => {
                if let Some(left) = node.child_by_field_name("left") {
                    self.target(left, scope, stack);
                }
                Self::push(stack, node.child_by_field_name("alternative"), scope);
                Self::push(stack, node.child_by_field_name("body"), scope);
                Self::push(stack, node.child_by_field_name("right"), scope);
            }
            "as_pattern" => {
                if let Some(alias) = node.child_by_field_name("alias") {
                    self.target(alias, scope, stack);
                }
                Self::push(stack, node.named_child(0), scope);
            }
            "named_expression" => {
                if let Some(name) = node.child_by_field_name("name") {
                    self.target(name, scope, stack);
                }
                Self::push(stack, node.child_by_field_name("value"), scope);
            }
            "keyword_argument" => Self::push(stack, node.child_by_field_name("value"), scope),
            "call" => {
                self.call(node);
                if let Some(function) = node.child_by_field_name("function") {
                    self.expression(function, scope, LinkKind::Calls, stack);
                }
                Self::push(stack, node.child_by_field_name("arguments"), scope);
            }
            "attribute" | "identifier" => {
                self.expression(node, scope, LinkKind::References, stack);
            }
            _ => Self::push_children(stack, node, scope),
        }
    }

    /// The expressions inside an f-string, which are read; the rest of a
    /// string names nothing.
    fn push_interpolations<'t>(stack: &mut Vec<Visit<'t>>, node: Node<'t>, scope: usize) {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() == "interpolation" {
                Self::push_children(stack, child, scope);
            }
        }
    }

    /// A name or a dotted name read as a use; anything else read for the
    /// uses inside it.
    fn expression<'t>(
        &mut self,
        node: Node<'t>,
        scope: usize,
        kind: LinkKind,
        stack: &mut Vec<Visit<'t>>,
    ) {
        match self.chain(node) {
            Ok((chain, line)) => self.pending.push(Pending {
                scope,
                kind,
                chain,
                line,
                assigned_on: false,
            }),
            Err(base) => Self::push(stack, base, scope),
        }
    }

    /// `a.b.c` as its names, at most [`CHAIN`] of them, and the line of
    /// the last; where it is not names joined by dots, the expression at
    /// its bottom, which is read for its own uses — the names above it
    /// being attributes of what it makes, none of them a use — so a long
    /// chain over a call is walked once.
    fn chain<'t>(&self, node: Node<'t>) -> Result<(Vec<String>, usize), Option<Node<'t>>> {
        let line = node
            .child_by_field_name("attribute")
            .unwrap_or(node)
            .start_position()
            .row
            .saturating_add(1);
        let mut names = Vec::new();
        let mut at = node;
        loop {
            match at.kind() {
                "identifier" => {
                    names.push(at);
                    break;
                }
                "attribute" => {
                    names.push(at.child_by_field_name("attribute").ok_or(None)?);
                    at = at.child_by_field_name("object").ok_or(None)?;
                }
                _ => return Err(Some(at)),
            }
        }
        let chain = names
            .iter()
            .rev()
            .take(CHAIN)
            .map(|name| self.text(*name))
            .collect();
        Ok((chain, line))
    }

    /// Binds what an assignment's target names in `scope`; what a target
    /// reads — `a[i]`'s `a` and `i` — is read as a use, and `x.y` defines
    /// an attribute, which is no part.
    fn target<'t>(&mut self, node: Node<'t>, scope: usize, stack: &mut Vec<Visit<'t>>) {
        let mut targets = vec![node];
        while let Some(target) = targets.pop() {
            match target.kind() {
                "identifier" => {
                    let name = self.text(target);
                    self.bind(scope, &name, Binding::Local);
                }
                "attribute" => {
                    let on = target
                        .child_by_field_name("object")
                        .filter(|on| on.kind() == "identifier");
                    if let Some(on) = on {
                        self.pending.push(Pending {
                            scope,
                            kind: LinkKind::References,
                            chain: vec![self.text(on)],
                            line: on.start_position().row.saturating_add(1),
                            assigned_on: true,
                        });
                    }
                }
                "subscript" => Self::push_children(stack, target, scope),
                kind if PATTERNS.contains(&kind) || kind == "as_pattern_target" => {
                    let mut cursor = target.walk();
                    targets.extend(target.named_children(&mut cursor));
                }
                _ => Self::push(stack, Some(target), scope),
            }
        }
    }

    /// Binds `name` in `scope`, or in the module where `scope` declares
    /// it `global`.
    fn bind(&mut self, scope: usize, name: &str, binding: Binding) {
        let at = match self.scopes.get(scope) {
            Some(here) if here.globals.contains(name) => 0,
            Some(_) | None => scope,
        };
        if let Some(scope) = self.scopes.get_mut(at) {
            scope.bind(name, binding);
        }
    }

    fn declare(&mut self, node: Node<'_>, scope: usize) {
        let global = node.kind() == "global_statement";
        let mut cursor = node.walk();
        let names: Vec<String> = node
            .named_children(&mut cursor)
            .filter(|child| child.kind() == "identifier")
            .map(|child| self.text(child))
            .collect();
        if let Some(scope) = self.scopes.get_mut(scope) {
            for name in names {
                if global {
                    scope.globals.insert(name.clone());
                }
                scope.declared.insert(name);
            }
        }
    }

    fn decorated<'t>(&self, node: Node<'t>, scope: usize, stack: &mut Vec<Visit<'t>>) {
        let mut static_method = false;
        let mut cursor = node.walk();
        let decorators: Vec<Node<'t>> = node
            .named_children(&mut cursor)
            .filter(|child| child.kind() == "decorator")
            .collect();
        for decorator in &decorators {
            if self.text(*decorator).trim_start_matches('@').trim() == "staticmethod" {
                static_method = true;
            }
        }
        if let Some(definition) = node.child_by_field_name("definition") {
            stack.push(Visit {
                node: definition,
                scope,
                static_method,
            });
        }
        stack.extend(decorators.into_iter().rev().map(|node| Visit {
            node,
            scope,
            static_method: false,
        }));
    }

    fn new_scope(&mut self, kind: Kind, parent: usize, prefix: Vec<String>) -> usize {
        self.scopes.push(Scope::new(kind, Some(parent), prefix));
        self.scopes.len().saturating_sub(1)
    }

    fn prefix(&self, scope: usize) -> Vec<String> {
        self.scopes
            .get(scope)
            .map(|scope| scope.prefix.clone())
            .unwrap_or_default()
    }

    fn function<'t>(
        &mut self,
        node: Node<'t>,
        scope: usize,
        static_method: bool,
        stack: &mut Vec<Visit<'t>>,
    ) {
        let mut path = self.prefix(scope);
        let name = node.child_by_field_name("name").map(|name| self.text(name));
        if let Some(name) = &name {
            path.push(name.clone());
            self.bind(scope, name, Binding::Part(path.clone()));
        }
        let class = self
            .scopes
            .get(scope)
            .filter(|outer| outer.kind == Kind::Class && !static_method)
            .map(|outer| outer.prefix.clone());
        let inner = self.new_scope(Kind::Function, scope, path);
        Self::push(stack, node.child_by_field_name("body"), inner);
        Self::push(stack, node.child_by_field_name("return_type"), scope);
        if let Some(parameters) = node.child_by_field_name("parameters") {
            self.parameters(parameters, scope, inner, class, stack);
        }
    }

    /// Binds a function's parameters in `inner`, its first the instance of
    /// `class` where it is a method, and reads their defaults and
    /// annotations in `outer`, where Python evaluates them.
    fn parameters<'t>(
        &mut self,
        parameters: Node<'t>,
        outer: usize,
        inner: usize,
        class: Option<Vec<String>>,
        stack: &mut Vec<Visit<'t>>,
    ) {
        let mut cursor = parameters.walk();
        let mut first = true;
        for parameter in parameters.named_children(&mut cursor) {
            let name = match parameter.kind() {
                "identifier" => Some(parameter),
                "typed_parameter" => parameter.named_child(0),
                "default_parameter" | "typed_default_parameter" => {
                    parameter.child_by_field_name("name")
                }
                "list_splat_pattern" | "dictionary_splat_pattern" => parameter.named_child(0),
                _ => None,
            };
            Self::push(stack, parameter.child_by_field_name("type"), outer);
            Self::push(stack, parameter.child_by_field_name("value"), outer);
            if let Some(name) = name.filter(|name| name.kind() == "identifier") {
                let text = self.text(name);
                let binding = match (&class, first) {
                    (Some(class), true) => Binding::Receiver(class.clone(), name.start_byte()),
                    (Some(_) | None, _) => Binding::Parameter(name.start_byte()),
                };
                self.bind(inner, &text, binding);
            }
            first = false;
        }
    }

    /// Keeps the call `node` with the arguments it passes, where it calls a
    /// name: a function by its name, or an attribute of a value.
    fn call(&mut self, node: Node<'_>) {
        let Some(function) = node.child_by_field_name("function") else {
            return;
        };
        let (name, receiver) = match function.kind() {
            "identifier" => (Some(function), false),
            "attribute" => (function.child_by_field_name("attribute"), true),
            _ => (None, false),
        };
        let Some(name) = name else {
            return;
        };
        let arguments = node
            .child_by_field_name("arguments")
            .filter(|list| list.kind() == "argument_list")
            .map_or_else(Vec::new, |list| {
                let mut cursor = list.walk();
                list.named_children(&mut cursor)
                    .filter_map(|argument| match argument.kind() {
                        "comment" | "dictionary_splat" => None,
                        "list_splat" => Some(Argument::Spread),
                        "keyword_argument" => argument
                            .child_by_field_name("name")
                            .map(|name| Argument::Keyword(self.text(name))),
                        _ => Some(Argument::Positional),
                    })
                    .collect()
            });
        self.calls.push(Call {
            line: name.start_position().row.saturating_add(1),
            name: self.text(name),
            receiver,
            arguments,
        });
    }

    fn class<'t>(&mut self, node: Node<'t>, scope: usize, stack: &mut Vec<Visit<'t>>) {
        let mut path = self.prefix(scope);
        if let Some(name) = node.child_by_field_name("name") {
            let name = self.text(name);
            path.push(name.clone());
            self.bind(scope, &name, Binding::Part(path.clone()));
        }
        let inner = self.new_scope(Kind::Class, scope, path);
        Self::push(stack, node.child_by_field_name("body"), inner);
        Self::push(stack, node.child_by_field_name("superclasses"), scope);
    }

    fn lambda<'t>(&mut self, node: Node<'t>, scope: usize, stack: &mut Vec<Visit<'t>>) {
        let prefix = self.prefix(scope);
        let inner = self.new_scope(Kind::Function, scope, prefix);
        Self::push(stack, node.child_by_field_name("body"), inner);
        if let Some(parameters) = node.child_by_field_name("parameters") {
            self.parameters(parameters, scope, inner, None, stack);
        }
    }

    fn comprehension<'t>(&mut self, node: Node<'t>, scope: usize, stack: &mut Vec<Visit<'t>>) {
        let prefix = self.prefix(scope);
        let inner = self.new_scope(Kind::Function, scope, prefix);
        let mut cursor = node.walk();
        let children: Vec<Node<'t>> = node.named_children(&mut cursor).collect();
        for child in children.into_iter().rev() {
            if child.kind() == "for_in_clause" {
                if let Some(left) = child.child_by_field_name("left") {
                    self.target(left, inner, stack);
                }
                Self::push(stack, child.child_by_field_name("right"), inner);
            } else {
                Self::push(stack, Some(child), inner);
            }
        }
    }

    /// The dotted names a module written `from <node> import …` in this
    /// module may have: a relative one read from the module's own name both
    /// as a package's and as a plain module's.
    fn module_names(&self, node: Node<'_>) -> Vec<String> {
        if node.kind() != "relative_import" {
            return vec![dotted(&self.text(node))];
        }
        let mut cursor = node.walk();
        let mut dots = 0_usize;
        let mut below = None;
        for child in node.children(&mut cursor) {
            match child.kind() {
                "import_prefix" => dots = self.text(child).matches('.').count(),
                "dotted_name" => below = Some(dotted(&self.text(child))),
                _ => {}
            }
        }
        relative(self.module, dots.min(LEVELS), below.as_deref())
    }

    fn import(&mut self, node: Node<'_>, scope: usize) {
        let mut cursor = node.walk();
        let names: Vec<Node<'_>> = node.children_by_field_name("name", &mut cursor).collect();
        for name in names {
            let (written, alias) = match name.kind() {
                "aliased_import" => (
                    name.child_by_field_name("name"),
                    name.child_by_field_name("alias"),
                ),
                _ => (Some(name), None),
            };
            let Some(written) = written else {
                continue;
            };
            let module = dotted(&self.text(written));
            match alias {
                Some(alias) => {
                    let alias = self.text(alias);
                    self.bind(scope, &alias, Binding::Module(vec![module.clone()]));
                }
                None => {
                    let first = module.split('.').next().unwrap_or_default().to_owned();
                    self.bind(scope, &first, Binding::Module(vec![first.clone()]));
                }
            }
            self.import_reference(written, vec![vec![module]], Rule::ImportStatement);
        }
    }

    fn import_from(&mut self, node: Node<'_>, scope: usize) {
        let Some(from) = node.child_by_field_name("module_name") else {
            return;
        };
        let modules = self.module_names(from);
        self.import_reference(
            from,
            modules.iter().map(|module| vec![module.clone()]).collect(),
            Rule::ImportStatement,
        );
        let mut cursor = node.walk();
        let wildcard = node
            .named_children(&mut cursor)
            .any(|child| child.kind() == "wildcard_import");
        if wildcard && let Some(scope) = self.scopes.get_mut(scope) {
            scope.stars.push(modules.clone());
        }
        let mut cursor = node.walk();
        let names: Vec<Node<'_>> = node.children_by_field_name("name", &mut cursor).collect();
        for name in names {
            let (written, alias) = match name.kind() {
                "aliased_import" => (
                    name.child_by_field_name("name"),
                    name.child_by_field_name("alias"),
                ),
                _ => (Some(name), None),
            };
            let Some(written) = written else {
                continue;
            };
            let imported = dotted(&self.text(written));
            let bound = alias.map_or_else(|| imported.clone(), |alias| self.text(alias));
            self.bind(
                scope,
                &bound,
                Binding::From(modules.clone(), imported.clone()),
            );
            let paths = modules
                .iter()
                .map(|module| vec![module.clone(), imported.clone()])
                .chain(
                    modules
                        .iter()
                        .map(|module| vec![format!("{module}.{imported}")]),
                )
                .collect();
            // An import under another name is no re-export of the name
            // imported, so it is told apart by its rule.
            let rule = match alias {
                Some(_) => Rule::ImportedName,
                None => Rule::ImportStatement,
            };
            self.import_reference(written, paths, rule);
        }
    }

    fn import_reference(&mut self, node: Node<'_>, paths: Vec<Vec<String>>, rule: Rule) {
        let candidates = candidates(paths, rule);
        if candidates.is_empty() {
            return;
        }
        self.references.push(Reference {
            from: None,
            kind: LinkKind::Imports,
            line: node.start_position().row.saturating_add(1),
            candidates,
            brings: Brings::LastName,
        });
    }

    /// Each name written, now that every scope's names are known.
    fn resolve(&mut self) {
        for pending in std::mem::take(&mut self.pending) {
            let parameter = pending
                .chain
                .first()
                .and_then(|first| self.lookup(pending.scope, first))
                .and_then(|(binding, _)| binding.parameter());
            if let Some(at) = parameter {
                self.parameter_uses.push((at, pending.line));
            }
            if pending.assigned_on {
                continue;
            }
            let candidates = self.paths(&pending);
            if candidates.is_empty() {
                continue;
            }
            self.references.push(Reference {
                from: None,
                kind: pending.kind,
                line: pending.line,
                candidates,
                brings: Brings::LastName,
            });
        }
    }

    /// Where the name `pending` opens with is bound, and the scope that
    /// binds it.
    fn lookup(&self, scope: usize, name: &str) -> Option<(&Binding, usize)> {
        let mut at = scope;
        let mut looked = 0_usize;
        loop {
            let here = self.scopes.get(at)?;
            if at != 0 && here.globals.contains(name) {
                at = 0;
                continue;
            }
            if (at == scope || here.kind != Kind::Class)
                && let Some(binding) = here.names.get(name)
            {
                return Some((binding, at));
            }
            looked = looked.saturating_add(1);
            at = match here.parent {
                Some(_) if looked > SCOPES_DEEP => 0,
                Some(parent) => parent,
                None => return None,
            };
        }
    }

    fn paths(&self, pending: &Pending) -> Vec<Candidate> {
        let Some((first, rest)) = pending.chain.split_first() else {
            return Vec::new();
        };
        let Some((binding, at)) = self.lookup(pending.scope, first) else {
            return self.starred(first, rest);
        };
        let own = if at == 0 {
            Rule::SameModule
        } else {
            Rule::EnclosingScope
        };
        match binding {
            Binding::Local | Binding::Parameter(_) => Vec::new(),
            Binding::Part(path) => candidates(vec![joined(path, rest), path.clone()], own),
            Binding::Receiver(class, _) if !rest.is_empty() => {
                candidates(vec![joined(class, rest)], Rule::SelfAttribute)
            }
            Binding::Receiver(_, _) => Vec::new(),
            Binding::Module(modules) => candidates(in_modules(modules, rest), Rule::ImportedName),
            Binding::From(modules, name) => {
                let mut paths: Vec<Vec<String>> = modules
                    .iter()
                    .map(|module| {
                        let mut path = vec![module.clone(), name.clone()];
                        path.extend(rest.iter().cloned());
                        path
                    })
                    .collect();
                let submodules: Vec<String> = modules
                    .iter()
                    .map(|module| format!("{module}.{name}"))
                    .collect();
                paths.extend(in_modules(&submodules, rest));
                paths.extend(
                    modules
                        .iter()
                        .map(|module| vec![module.clone(), name.clone()]),
                );
                candidates(paths, Rule::ImportedName)
            }
        }
    }

    /// The paths a name bound nowhere may have in a module the module
    /// imports with `*`.
    fn starred(&self, first: &str, rest: &[String]) -> Vec<Candidate> {
        let Some(module) = self.scopes.first() else {
            return Vec::new();
        };
        let paths = module
            .stars
            .iter()
            .flatten()
            .map(|star| {
                let mut path = vec![star.clone(), first.to_owned()];
                path.extend(rest.iter().cloned());
                path
            })
            .collect();
        candidates(paths, Rule::ImportedName)
    }
}

/// `path` with `rest` after it.
fn joined(path: &[String], rest: &[String]) -> Vec<String> {
    path.iter().chain(rest).cloned().collect()
}

/// `names` read after a module that may have each of `modules`' dotted
/// names: the longest run of them a module, the rest names inside it, then
/// the modules alone, the longest first.
fn in_modules(modules: &[String], names: &[String]) -> Vec<Vec<String>> {
    let mut paths = Vec::new();
    for module in modules {
        for split in (0..=names.len()).rev() {
            let (dotted_part, inside) = names.split_at(split);
            let mut path = vec![extended(module, dotted_part)];
            path.extend(inside.iter().cloned());
            paths.push(path);
        }
    }
    for module in modules {
        for split in (0..names.len()).rev() {
            paths.push(vec![extended(
                module,
                names.get(..split).unwrap_or_default(),
            )]);
        }
    }
    paths
}

fn extended(module: &str, names: &[String]) -> String {
    let mut dotted = module.to_owned();
    for name in names {
        dotted.push('.');
        dotted.push_str(name);
    }
    dotted
}

/// The paths, each once, at most [`CANDIDATES`] of them, as candidates.
fn candidates(paths: Vec<Vec<String>>, rule: Rule) -> Vec<Candidate> {
    let mut seen = HashSet::new();
    paths
        .into_iter()
        .filter(|path| !path.is_empty() && path.iter().all(|name| !name.is_empty()))
        .filter(|path| seen.insert(path.clone()))
        .take(CANDIDATES)
        .map(|segments| Candidate {
            path: Path {
                root: Root::This,
                segments,
            },
            rule,
        })
        .collect()
}

/// A dotted name as written, its spacing and comments left out.
fn dotted(written: &str) -> String {
    written
        .split('.')
        .map(|part| part.split('#').next().unwrap_or_default().trim())
        .collect::<Vec<_>>()
        .join(".")
}

/// The module `dots` dots and `below` name from the module `module`: read
/// as a package's `__init__.py`, the dots climb from `module` itself, and
/// read as a plain module, from the package holding it.
fn relative(module: &str, dots: usize, below: Option<&str>) -> Vec<String> {
    let parts: Vec<&str> = match module {
        "__init__" => Vec::new(),
        named => named.split('.').collect(),
    };
    let mut names = Vec::new();
    for plain in [0_usize, 1] {
        let Some(kept) = parts
            .len()
            .checked_sub(plain)
            .and_then(|kept| kept.checked_sub(dots.saturating_sub(1)))
        else {
            continue;
        };
        let base = parts.get(..kept).unwrap_or_default().join(".");
        let name = match (base.is_empty(), below) {
            (true, None) => continue,
            (true, Some(below)) => below.to_owned(),
            (false, None) => base,
            (false, Some(below)) => format!("{base}.{below}"),
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relative_import_is_read_as_from_a_package_then_from_a_plain_module() {
        assert_eq!(
            relative("geometry", 1, Some("shape")),
            ["geometry.shape", "shape"]
        );
        assert_eq!(
            relative("geometry.square", 1, Some("shape")),
            ["geometry.square.shape", "geometry.shape"]
        );
        assert_eq!(relative("a.b.c", 2, None), ["a.b", "a"]);
        assert_eq!(relative("a", 3, Some("x")), Vec::<String>::new());
        assert_eq!(relative("__init__", 1, Some("x")), ["x"]);
    }

    #[test]
    fn names_after_a_module_are_tried_as_modules_first_then_inside_them() {
        let names = |written: &[&str]| -> Vec<String> {
            written.iter().map(|name| (*name).to_owned()).collect()
        };
        assert_eq!(
            in_modules(&["geometry".to_owned()], &names(&["shape", "Shape"])),
            vec![
                vec!["geometry.shape.Shape".to_owned()],
                vec!["geometry.shape".to_owned(), "Shape".to_owned()],
                vec![
                    "geometry".to_owned(),
                    "shape".to_owned(),
                    "Shape".to_owned()
                ],
                vec!["geometry.shape".to_owned()],
                vec!["geometry".to_owned()],
            ]
        );
    }
}
