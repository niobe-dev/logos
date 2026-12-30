// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The calls of a language Logos reads on the syntax tier alone and whose
//! files say nothing of where a name comes from — Swift, which imports
//! whole modules, Objective-C, which includes headers, and PHP, whose
//! autoloader finds a class by a rule the code does not write — each joined
//! to the one function of the repository's files in that language it can
//! name, best effort.
//!
//! A call is looked for by what its language calls a function by: in Swift
//! its name and argument labels, `move(to:by:)`, in Objective-C its
//! selector, `moveTo:by:`, and in PHP its name with case ignored, as PHP
//! ignores it. Where the call is written on `self`, `$this` or, in Swift,
//! on nothing inside a type, it is looked for first among the methods of
//! the type it is written in (`self-attribute`); where on a name, among the
//! methods of the types of that name (`type-and-method`), a PHP `new` only
//! there; and otherwise, or where neither finds it, among every function of
//! the language's files by that name alone (`called-name`). What a value
//! before the name is, a variable's type, is not worked out, so a method
//! called on one is found only where no other function of the files has
//! its name. A call that reaches more than one function is left out, as
//! an ambiguous use is.
//!
//! In Swift, an argument written without a label is first taken for a
//! parameter with none, `_`, and only where no function has the labels so
//! read, for one with any label, since a trailing closure is written
//! without the label its parameter has. A call that leaves out a parameter
//! with a default value, or gives a variadic one other than one value, has
//! labels no function has, and is not joined, nor is one matching none
//! exactly where more than [`LOOSE_MOST`] functions share its name and
//! number of labels.

use std::collections::HashMap;

use niobe_logos_core::link::{Known, LinkKind, Route, Use};
use niobe_logos_core::symbol::Descriptor;
use niobe_logos_core::{NodeId, NodeKind, Symbol};

use crate::FileItems;
use crate::parameter::Call;
use crate::reference::{Brings, Candidate, Path, Reference, Root, Rule};
use crate::resolve::{ReadFile, Resolution};

/// What a call is written on, which decides where its function is looked
/// for first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum On {
    /// Nothing: a bare call, which in Swift is a method of the type it is
    /// written in where that has one.
    Nothing,
    /// The value the method runs on: `self`, `$this`, PHP's `self::` and
    /// `static::`.
    Myself,
    /// A name, a type's where one of the files has that name.
    Named(String),
    /// A PHP `new` of the type of this name, which calls that type's
    /// constructor alone.
    Constructed(String),
    /// Any other value.
    Value,
}

/// A call as a language read it, with what it is written on and what the
/// language calls the function it names.
#[derive(Debug, Clone)]
pub(crate) struct Called {
    pub(crate) call: Call,
    pub(crate) on: On,
    pub(crate) key: String,
}

/// How a language names a function to call it.
#[derive(Clone, Copy)]
pub(crate) struct Naming {
    /// What the language calls the function the last descriptor of its
    /// symbol names; `None` where nothing calls it by name.
    pub(crate) key: fn(&Descriptor) -> Option<String>,
    /// What the key of every function a call may loosely reach shares
    /// with the call's: in Swift, the name and the number of labels.
    pub(crate) bucket: fn(&str) -> String,
    /// Whether a call written as the key `call` may reach a function whose
    /// key is `function`, where none has its key exactly.
    pub(crate) loose: fn(call: &str, function: &str) -> bool,
}

/// The uses `file` makes by each of `called`, the part each is in being
/// the narrowest function or type holding its line, and the calls
/// themselves, in the order written. `implicit_self` says whether a bare
/// call inside a type is looked for among that type's methods first, as
/// Swift's are.
pub(crate) fn split(
    file: &FileItems,
    called: Vec<Called>,
    implicit_self: bool,
) -> (Vec<Reference>, Vec<Call>) {
    let lines: Vec<usize> = called.iter().map(|one| one.call.line).collect();
    let holders = file.narrowest_each(&lines);
    let mut references = Vec::with_capacity(called.len());
    let mut calls = Vec::with_capacity(called.len());
    for (one, holder) in called.into_iter().zip(holders) {
        let from = holder.map(|item| item.symbol().clone());
        let owner = from.as_ref().and_then(owner_type);
        let candidates = candidates(&one, owner, implicit_self);
        references.push(Reference {
            from,
            kind: LinkKind::Calls,
            line: one.call.line,
            candidates,
            brings: Brings::LastName,
        });
        calls.push(one.call);
    }
    (references, calls)
}

/// The names of the type `from` is, or is a method of; `None` where it is
/// neither, as a function outside any type is.
fn owner_type(from: &Symbol) -> Option<Vec<String>> {
    let descriptors: Vec<&Descriptor> = from.descriptors().iter().collect();
    let names = |upto: usize| {
        descriptors
            .iter()
            .take(upto)
            .map(|one| one.name().as_str().to_owned())
            .collect()
    };
    match descriptors.as_slice() {
        [.., Descriptor::Type(_)] => Some(names(descriptors.len())),
        [.., Descriptor::Type(_), Descriptor::Method { .. }] => {
            Some(names(descriptors.len().saturating_sub(1)))
        }
        _ => None,
    }
}

/// The paths `one` may reach its function by, the likeliest first.
fn candidates(one: &Called, owner: Option<Vec<String>>, implicit_self: bool) -> Vec<Candidate> {
    let key = one.key.clone();
    let path = |segments: Vec<String>, rule: Rule| Candidate {
        path: Path {
            root: Root::This,
            segments,
        },
        rule,
    };
    let anywhere = path(vec![key.clone()], Rule::CalledName);
    let mine = owner.map(|mut segments| {
        segments.push(key.clone());
        path(segments, Rule::SelfAttribute)
    });
    match &one.on {
        On::Nothing if implicit_self => mine.into_iter().chain([anywhere]).collect(),
        On::Myself => mine.into_iter().chain([anywhere]).collect(),
        On::Nothing | On::Value => vec![anywhere],
        On::Named(name) => vec![path(vec![name.clone(), key], Rule::TypeAndMethod), anywhere],
        On::Constructed(name) => vec![path(vec![name.clone(), key], Rule::TypeAndMethod)],
    }
}

/// The most functions a call matching none exactly is looked for among,
/// one by one: past it, a call that would be joined loosely is left
/// unjoined, so that a file of thousands of functions of one name and as
/// many calls of it is not read in the square of their number.
const LOOSE_MOST: usize = 64;

/// The functions of one scope a call is looked for in, by the scope and
/// their key, and by the scope and the bucket of their key.
struct Scope<S> {
    exact: HashMap<(S, String), Vec<NodeId>>,
    loose: HashMap<(S, String), Vec<(String, NodeId)>>,
}

impl<S: std::hash::Hash + Eq + Clone> Scope<S> {
    fn new() -> Self {
        Self {
            exact: HashMap::new(),
            loose: HashMap::new(),
        }
    }

    fn add(&mut self, scope: S, key: &str, bucket: String, id: &NodeId) {
        self.exact
            .entry((scope.clone(), key.to_owned()))
            .or_default()
            .push(id.clone());
        self.loose
            .entry((scope, bucket))
            .or_default()
            .push((key.to_owned(), id.clone()));
    }

    /// The functions of `scope` a call written as `key` reaches: those of
    /// its key, or else those its key loosely matches.
    fn reached(&self, scope: S, key: &str, naming: Naming) -> Vec<&NodeId> {
        let bucket = (naming.bucket)(key);
        let exact = (scope, key.to_owned());
        if let Some(found) = self.exact.get(&exact) {
            return found.iter().collect();
        }
        let (scope, _) = exact;
        self.loose
            .get(&(scope, bucket))
            .filter(|found| found.len() <= LOOSE_MOST)
            .map(|found| {
                found
                    .iter()
                    .filter(|(function, _)| (naming.loose)(key, function))
                    .map(|(_, id)| id)
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// The functions of a language's files, by what each may be called by.
struct Functions {
    /// By their key alone.
    anywhere: Scope<()>,
    /// By the names of the type they are methods of.
    in_type: Scope<Vec<String>>,
    /// By the last name of the type they are methods of.
    of_type: Scope<String>,
}

impl Functions {
    fn of(files: &[ReadFile<'_>], naming: Naming) -> Self {
        let mut functions = Self {
            anywhere: Scope::new(),
            in_type: Scope::new(),
            of_type: Scope::new(),
        };
        for item in files.iter().flat_map(|file| file.items.items()) {
            if item.kind() != NodeKind::Function {
                continue;
            }
            let symbol = item.symbol();
            let Some(key) = (naming.key)(symbol.descriptors().last()) else {
                continue;
            };
            let bucket = (naming.bucket)(&key);
            let id = NodeId::Symbol(Box::new(symbol.clone()));
            functions.anywhere.add((), &key, bucket.clone(), &id);
            if let Some(owner) = owner_type(symbol) {
                if let Some(last) = owner.last() {
                    functions
                        .of_type
                        .add(last.clone(), &key, bucket.clone(), &id);
                }
                functions.in_type.add(owner, &key, bucket, &id);
            }
        }
        functions
    }

    /// The functions `candidate` names, by its rule.
    fn reached(&self, candidate: &Candidate, naming: Naming) -> Vec<&NodeId> {
        let segments = candidate.path().segments();
        let Some((key, scope)) = segments.split_last() else {
            return Vec::new();
        };
        match (candidate.rule(), scope) {
            (Rule::SelfAttribute, owner) => self.in_type.reached(owner.to_vec(), key, naming),
            (Rule::TypeAndMethod, [name]) => self.of_type.reached(name.clone(), key, naming),
            _ => self.anywhere.reached((), key, naming),
        }
    }
}

/// Resolves every call in `files`, each read in one language that names
/// its functions by `naming`, to the one function of them it reaches.
pub(crate) fn resolve(files: &[ReadFile<'_>], naming: Naming) -> Resolution {
    let functions = Functions::of(files, naming);
    let mut resolution = Resolution::default();
    for file in files {
        for reference in file.items.references() {
            match reach(&functions, naming, reference) {
                Reach::One(to, rule) => {
                    let Some(label) = rule.label() else {
                        resolution.missed();
                        continue;
                    };
                    let from = reference.from().map_or_else(
                        || NodeId::Path(file.path.clone()),
                        |symbol| NodeId::Symbol(Box::new(symbol.clone())),
                    );
                    resolution.push(
                        file.path,
                        reference.line(),
                        Use {
                            from,
                            to,
                            kind: reference.kind(),
                            known: Known::BestEffort(label),
                            route: Route::Unwritten,
                            line: Some(reference.line()),
                        },
                    );
                }
                Reach::None => resolution.missed(),
                Reach::Many => resolution.many(),
            }
        }
    }
    resolution
}

/// What one call reached.
enum Reach {
    None,
    One(NodeId, Rule),
    Many,
}

/// The function `reference` reaches by its likeliest path that reaches
/// any.
fn reach(functions: &Functions, naming: Naming, reference: &Reference) -> Reach {
    for candidate in reference.candidates() {
        match functions.reached(candidate, naming).as_slice() {
            [] => {}
            [only] => return Reach::One((*only).clone(), candidate.rule()),
            _ => return Reach::Many,
        }
    }
    Reach::None
}
