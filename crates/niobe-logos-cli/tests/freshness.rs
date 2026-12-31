// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The freshness gate: a decision held on every part of a generated crate,
//! the crate edited by seeded edits — a token changed in a body, a
//! parameter added, a part renamed, moved to another file, deleted or
//! duplicated, an attribute or a visibility changed — and every decision
//! read again.
//!
//! The crate is generated from a model, and an edit is made to the model,
//! which is then written out again in another layout — other spacing, line
//! breaks, comments and trailing commas — so what each decision should read
//! is worked out from the model alone: whether the part at its node holds
//! the same tokens, and where else the same tokens stand. No hash is
//! computed here. Reading every decision against the crate as it was, in
//! yet another layout, finds each fresh again.

#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers: a failed expectation is the test failing"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use niobe_logos_cli::anchoring::{Asked, OnDisk, Parts};
use niobe_logos_cli::freshness::Now;
use niobe_logos_core::{Anchor, CommitId, Freshness, RepoPath};
use niobe_logos_syntax::{FileItems, read_rust};

const PACKAGE: &str = "fixture";
/// Seeds per test, each test a share of them so the shares run at once.
const SEEDS: u64 = 320;

/// Where a trailing comma may be written, or not, in a list a formatter
/// may end with one; no token of the code.
const SLOT: &str = "\u{4}";
/// Where a line comment would document the item that follows.
const DOC: &str = "\u{5}";

/// A small generator, so a failing seed can be run again on its own.
struct Seeded(u64);

impl Seeded {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(n).expect("a small bound"))
            .expect("below a usize")
    }

    fn chance(&mut self) -> bool {
        self.next().is_multiple_of(2)
    }

    fn pick<'a, T>(&mut self, from: &'a [T]) -> &'a T {
        &from[self.below(from.len())]
    }
}

const TYPES: &[&str] = &["u32", "i64", "bool", "String"];
const ATTRIBUTES: &[&str] = &["inline", "must_use", "cold"];
const PARAMS: &[&str] = &["x", "y", "z"];
const FIELDS: &[&str] = &["a", "b", "c"];
const STRINGS: &[&str] = &["\"x\"", "\"y z\"", "\"q\\n\""];
const CHARS: &[&str] = &["'a'", "'b'", "'\\t'"];
const OPERATORS: &[&str] = &["+", "-", "*", "=="];

#[derive(Debug, Clone, PartialEq)]
struct Func {
    public: bool,
    attributes: Vec<&'static str>,
    name: String,
    receiver: bool,
    params: Vec<(String, &'static str)>,
    returns: Option<&'static str>,
    body: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct Kind {
    public: bool,
    attributes: Vec<&'static str>,
    name: String,
    fields: Option<Vec<(bool, String, &'static str)>>,
}

#[derive(Debug, Clone, PartialEq)]
struct Impl {
    of: String,
    methods: Vec<Func>,
}

#[derive(Debug, Clone, PartialEq)]
struct Module {
    public: bool,
    name: String,
    funcs: Vec<Func>,
}

#[derive(Debug, Clone, PartialEq)]
enum Thing {
    Func(Func),
    Kind(Kind),
    Impl(Impl),
    Module(Module),
}

#[derive(Debug, Clone, PartialEq)]
struct File {
    stem: String,
    things: Vec<Thing>,
}

#[derive(Debug, Clone)]
struct Model {
    files: Vec<File>,
    names: usize,
}

impl Model {
    fn name(&mut self, prefix: &str) -> String {
        self.names += 1;
        format!("{prefix}{}", self.names)
    }
}

fn tokens(written: &[&str]) -> Vec<String> {
    written.iter().map(|&token| token.to_owned()).collect()
}

fn attribute_tokens(attributes: &[&str]) -> Vec<String> {
    attributes
        .iter()
        .flat_map(|attribute| tokens(&["#", "[", attribute, "]"]))
        .collect()
}

/// A function's signature, its attributes with it, with or without its own
/// name.
fn func_signature(func: &Func, named: bool) -> Vec<String> {
    let mut out = attribute_tokens(&func.attributes);
    if func.public {
        out.push("pub".to_owned());
    }
    out.push("fn".to_owned());
    if named {
        out.push(func.name.clone());
    }
    out.push("(".to_owned());
    let mut first = true;
    if func.receiver {
        out.extend(tokens(&["&", "self"]));
        first = false;
    }
    for (name, kind) in &func.params {
        if !first {
            out.push(",".to_owned());
        }
        out.extend([name.clone(), ":".to_owned(), (*kind).to_owned()]);
        first = false;
    }
    out.push(")".to_owned());
    if let Some(kind) = func.returns {
        out.extend(tokens(&["->", kind]));
    }
    out
}

fn func_body(func: &Func) -> Vec<String> {
    let mut out = vec!["{".to_owned()];
    out.extend(func.body.iter().cloned());
    out.push("}".to_owned());
    out
}

fn kind_signature(kind: &Kind, named: bool) -> Vec<String> {
    let mut out = attribute_tokens(&kind.attributes);
    if kind.public {
        out.push("pub".to_owned());
    }
    out.push("struct".to_owned());
    if named {
        out.push(kind.name.clone());
    }
    if kind.fields.is_none() {
        out.push(";".to_owned());
    }
    out
}

fn kind_body(kind: &Kind) -> Option<Vec<String>> {
    kind.fields.as_ref().map(|fields| {
        let mut out = vec!["{".to_owned()];
        for (at, (public, name, of)) in fields.iter().enumerate() {
            if at > 0 {
                out.push(",".to_owned());
            }
            if *public {
                out.push("pub".to_owned());
            }
            out.extend([name.clone(), ":".to_owned(), (*of).to_owned()]);
        }
        out.extend([SLOT.to_owned(), "}".to_owned()]);
        out
    })
}

/// The code a part is: its signature without its name, and its body.
type Content = (Vec<String>, Option<Vec<String>>);

fn code(written: Vec<String>) -> Vec<String> {
    written.into_iter().filter(|token| token != SLOT).collect()
}

fn func_content(func: &Func) -> Content {
    (
        code(func_signature(func, false)),
        Some(code(func_body(func))),
    )
}

fn kind_content(kind: &Kind) -> Content {
    (code(kind_signature(kind, false)), kind_body(kind).map(code))
}

/// A container's public surface: each public item's signature with its
/// attributes and name, a function's body left out and a type whole, each
/// impl with a public method by its type and those methods' signatures,
/// and each public module by its name and its own surface.
fn surface(things: &[Thing]) -> Vec<String> {
    let mut out = Vec::new();
    for thing in things {
        match thing {
            Thing::Func(func) if func.public => {
                out.push("\u{1}".to_owned());
                out.extend(func_signature(func, true));
            }
            Thing::Kind(kind) if kind.public => {
                out.push("\u{1}".to_owned());
                out.extend(kind_signature(kind, true));
                out.extend(kind_body(kind).map(code).unwrap_or_default());
            }
            Thing::Impl(block) if block.methods.iter().any(|method| method.public) => {
                out.extend(tokens(&["\u{1}", "impl", &block.of]));
                for method in block.methods.iter().filter(|method| method.public) {
                    out.push("\u{1}".to_owned());
                    out.extend(func_signature(method, true));
                }
            }
            Thing::Module(module) if module.public => {
                out.extend(tokens(&["\u{1}", "pub", "mod", &module.name, "\u{2}"]));
                let inner: Vec<Thing> = module.funcs.iter().cloned().map(Thing::Func).collect();
                out.extend(surface(&inner));
                out.push("\u{3}".to_owned());
            }
            Thing::Func(_) | Thing::Kind(_) | Thing::Impl(_) | Thing::Module(_) => {}
        }
    }
    out
}

fn symbol(written: &str) -> String {
    format!("cargo {PACKAGE} . {written}")
}

fn file_path(stem: &str) -> String {
    format!("src/{stem}.rs")
}

/// Every function and type in the model, by the symbol it is named by.
fn items(model: &Model) -> BTreeMap<String, Content> {
    let mut out = BTreeMap::new();
    for file in &model.files {
        let module = &file.stem;
        for thing in &file.things {
            match thing {
                Thing::Func(func) => {
                    out.insert(
                        symbol(&format!("{module}/{}().", func.name)),
                        func_content(func),
                    );
                }
                Thing::Kind(kind) => {
                    out.insert(
                        symbol(&format!("{module}/{}#", kind.name)),
                        kind_content(kind),
                    );
                }
                Thing::Impl(block) => {
                    for method in &block.methods {
                        let written = format!("{module}/impl#[{}]{}().", block.of, method.name);
                        out.insert(symbol(&written), func_content(method));
                    }
                }
                Thing::Module(inner) => {
                    for func in &inner.funcs {
                        let written = format!("{module}/{}/{}().", inner.name, func.name);
                        out.insert(symbol(&written), func_content(func));
                    }
                }
            }
        }
    }
    out
}

/// Every file and module in the model, by its path or symbol, with its
/// surface.
fn containers(model: &Model) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    for file in &model.files {
        out.insert(file_path(&file.stem), surface(&file.things));
        for thing in &file.things {
            if let Thing::Module(module) = thing {
                let inner: Vec<Thing> = module.funcs.iter().cloned().map(Thing::Func).collect();
                out.insert(
                    symbol(&format!("{}/{}/", file.stem, module.name)),
                    surface(&inner),
                );
            }
        }
    }
    out
}

/// What a decision on a part should read, worked out from the model.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Expected {
    Fresh,
    Signature,
    Body,
    Moved(String),
    Gone,
    Ambiguous(BTreeSet<String>),
    Unread,
}

impl Expected {
    const fn name(&self) -> &'static str {
        match self {
            Self::Fresh => "fresh",
            Self::Signature => "signature changed",
            Self::Body => "body changed",
            Self::Moved(_) => "moved",
            Self::Gone => "gone",
            Self::Ambiguous(_) => "ambiguous",
            Self::Unread => "unread",
        }
    }
}

fn read_as(freshness: Freshness) -> Expected {
    match freshness {
        Freshness::Fresh => Expected::Fresh,
        Freshness::SignatureChanged => Expected::Signature,
        Freshness::BodyChanged => Expected::Body,
        Freshness::Moved(node) => Expected::Moved(node.to_string()),
        Freshness::Gone => Expected::Gone,
        Freshness::Ambiguous(nodes) => {
            Expected::Ambiguous(nodes.iter().map(ToString::to_string).collect())
        }
        Freshness::Unread => Expected::Unread,
    }
}

/// Where the same code as `was` stands in `now`, other than at `node`.
fn found<T: PartialEq>(now: &BTreeMap<String, T>, node: &str, was: &T) -> Expected {
    let at: BTreeSet<String> = now
        .iter()
        .filter(|(other, held)| other.as_str() != node && *held == was)
        .map(|(other, _)| other.clone())
        .collect();
    match at.len() {
        0 => Expected::Gone,
        1 => Expected::Moved(at.into_iter().next().expect("one node")),
        _ => Expected::Ambiguous(at),
    }
}

fn expected_item(now: &BTreeMap<String, Content>, node: &str, was: &Content) -> Expected {
    match now.get(node) {
        Some((signature, _)) if *signature != was.0 => Expected::Signature,
        Some((_, body)) if *body != was.1 => Expected::Body,
        Some(_) => Expected::Fresh,
        None => found(now, node, was),
    }
}

fn expected_surface(now: &BTreeMap<String, Vec<String>>, node: &str, was: &[String]) -> Expected {
    match now.get(node) {
        Some(surface) if surface.as_slice() == was => Expected::Fresh,
        Some(_) => Expected::Signature,
        None => found(now, node, &was.to_vec()),
    }
}

fn wordy_end(token: &str) -> bool {
    token
        .chars()
        .next_back()
        .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '"' | '\''))
}

fn wordy_start(token: &str) -> bool {
    token
        .chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '"' | '\''))
}

/// What is written between two tokens: always some spacing, and in a
/// laid-out file now and then nothing, a line break, a blank line or a
/// comment.
fn gap(random: &mut Seeded, before: &str, after: &str, laid_out: bool) -> &'static str {
    // Nothing between two words would join them, and nothing between two
    // marks could make one mark of them.
    let apart = wordy_end(before) != wordy_start(after);
    if !laid_out {
        return " ";
    }
    match random.below(12) {
        0 if apart => "",
        1 => "\n    ",
        2 => "  ",
        3 => " /* note */ ",
        4 => " // note\n",
        5 => "\n\n",
        6 => "\t",
        _ => " ",
    }
}

fn thing_tokens(thing: &Thing) -> Vec<String> {
    match thing {
        Thing::Func(func) => func_tokens(func),
        Thing::Kind(kind) => {
            let mut out = vec![DOC.to_owned()];
            out.extend(kind_signature(kind, true));
            out.extend(kind_body(kind).unwrap_or_default());
            out
        }
        Thing::Impl(block) => {
            let mut out = vec![DOC.to_owned()];
            out.extend(tokens(&["impl", &block.of, "{"]));
            for method in &block.methods {
                out.extend(func_tokens(method));
            }
            out.push("}".to_owned());
            out
        }
        Thing::Module(module) => {
            let mut out = vec![DOC.to_owned()];
            if module.public {
                out.push("pub".to_owned());
            }
            out.extend(tokens(&["mod", &module.name, "{"]));
            for func in &module.funcs {
                out.extend(func_tokens(func));
            }
            out.push("}".to_owned());
            out
        }
    }
}

fn func_tokens(func: &Func) -> Vec<String> {
    let mut out = vec![DOC.to_owned()];
    out.extend(func_signature(func, true));
    out.extend(func_body(func));
    out
}

/// The file as written: in single spaces, or `laid_out` in a layout the
/// seed picks.
fn render(file: &File, random: &mut Seeded, laid_out: bool) -> String {
    let mut written = String::new();
    let mut before = "\n".to_owned();
    for thing in &file.things {
        for token in thing_tokens(thing) {
            if token == DOC {
                if laid_out && random.chance() {
                    written.push_str("\n/// Documents what follows.\n");
                    if random.below(4) == 0 {
                        written.push('\n');
                    }
                } else {
                    written.push('\n');
                }
                before = "\n".to_owned();
                continue;
            }
            if token == SLOT {
                if laid_out && random.chance() && before != "{" {
                    written.push(',');
                    before = ",".to_owned();
                }
                continue;
            }
            written.push_str(gap(random, &before, &token, laid_out));
            written.push_str(&token);
            before = token;
        }
        written.push('\n');
    }
    written
}

fn atom(random: &mut Seeded, params: &[(String, &'static str)], depth: usize) -> Vec<String> {
    match random.below(if depth > 1 { 4 } else { 6 }) {
        0 => vec![random.below(10).to_string()],
        1 if !params.is_empty() => vec![random.pick(params).0.clone()],
        1 | 2 => vec![(*random.pick(STRINGS)).to_owned()],
        3 => vec![(*random.pick(CHARS)).to_owned()],
        4 => {
            let mut out = tokens(&["helper", "("]);
            out.extend(atom(random, params, depth + 1));
            out.push(")".to_owned());
            out
        }
        _ => {
            let mut out = vec!["[".to_owned()];
            out.extend(atom(random, params, depth + 1));
            out.push(",".to_owned());
            out.extend(atom(random, params, depth + 1));
            out.extend([SLOT.to_owned(), "]".to_owned()]);
            out
        }
    }
}

fn body(random: &mut Seeded, params: &[(String, &'static str)]) -> Vec<String> {
    let mut out = Vec::new();
    for at in 0..random.below(4) {
        out.extend(["let".to_owned(), format!("v{at}"), "=".to_owned()]);
        out.extend(atom(random, params, 0));
        if random.chance() {
            out.push((*random.pick(OPERATORS)).to_owned());
            out.extend(atom(random, params, 0));
        }
        out.push(";".to_owned());
    }
    out
}

fn func(model: &mut Model, random: &mut Seeded, receiver: bool) -> Func {
    let mut params = Vec::new();
    for name in PARAMS.iter().take(random.below(3)) {
        params.push(((*name).to_owned(), *random.pick(TYPES)));
    }
    let attributes = match random.below(3) {
        0 => vec![*random.pick(ATTRIBUTES)],
        _ => Vec::new(),
    };
    Func {
        public: random.chance(),
        attributes,
        name: model.name("f"),
        receiver,
        returns: random.chance().then(|| *random.pick(TYPES)),
        body: body(random, &params),
        params,
    }
}

fn kind(model: &mut Model, random: &mut Seeded) -> Kind {
    let fields = (random.below(3) > 0).then(|| {
        FIELDS
            .iter()
            .take(random.below(4))
            .map(|name| (random.chance(), (*name).to_owned(), *random.pick(TYPES)))
            .collect()
    });
    Kind {
        public: random.chance(),
        attributes: if random.below(4) == 0 {
            vec!["non_exhaustive"]
        } else {
            Vec::new()
        },
        name: model.name("K"),
        fields,
    }
}

fn things(model: &mut Model, random: &mut Seeded) -> Vec<Thing> {
    let mut out = Vec::new();
    for _ in 0..2 + random.below(4) {
        match random.below(10) {
            0..=3 => out.push(Thing::Func(func(model, random, false))),
            4..=6 => {
                let kind = kind(model, random);
                let of = kind.name.clone();
                out.push(Thing::Kind(kind));
                if random.below(3) > 0 {
                    let methods = (0..=random.below(2))
                        .map(|_| {
                            let receiver = random.chance();
                            func(model, random, receiver)
                        })
                        .collect();
                    out.push(Thing::Impl(Impl { of, methods }));
                }
            }
            7 | 8 => {
                let funcs = (0..=random.below(3))
                    .map(|_| func(model, random, false))
                    .collect();
                out.push(Thing::Module(Module {
                    public: random.chance(),
                    name: model.name("m"),
                    funcs,
                }));
            }
            _ => {
                let twin = out.iter().find_map(|thing| match thing {
                    Thing::Func(func) => Some(func.clone()),
                    Thing::Kind(_) | Thing::Impl(_) | Thing::Module(_) => None,
                });
                let mut twin = twin.unwrap_or_else(|| func(model, random, false));
                twin.name = model.name("f");
                out.push(Thing::Func(twin));
            }
        }
    }
    out
}

fn model(random: &mut Seeded) -> Model {
    let mut model = Model {
        files: Vec::new(),
        names: 0,
    };
    for _ in 0..3 {
        let stem = model.name("s");
        let things = things(&mut model, random);
        model.files.push(File { stem, things });
    }
    model
}

fn funcs_mut(model: &mut Model) -> Vec<&mut Func> {
    let mut out = Vec::new();
    for file in &mut model.files {
        for thing in &mut file.things {
            match thing {
                Thing::Func(func) => out.push(func),
                Thing::Impl(block) => out.extend(block.methods.iter_mut()),
                Thing::Module(module) => out.extend(module.funcs.iter_mut()),
                Thing::Kind(_) => {}
            }
        }
    }
    out
}

fn kinds_mut(model: &mut Model) -> Vec<&mut Kind> {
    model
        .files
        .iter_mut()
        .flat_map(|file| file.things.iter_mut())
        .filter_map(|thing| match thing {
            Thing::Kind(kind) => Some(kind),
            Thing::Func(_) | Thing::Impl(_) | Thing::Module(_) => None,
        })
        .collect()
}

/// The places of the things at the top of a file that `wanted` picks.
fn places(model: &Model, wanted: impl Fn(&Thing) -> bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (at, file) in model.files.iter().enumerate() {
        for (index, thing) in file.things.iter().enumerate() {
            if wanted(thing) {
                out.push((at, index));
            }
        }
    }
    out
}

fn movable(thing: &Thing) -> bool {
    !matches!(thing, Thing::Impl(_))
}

/// Takes the thing at `place` out of its file, a type with its impls.
fn take_out(model: &mut Model, (at, index): (usize, usize)) -> Vec<Thing> {
    let file = &mut model.files[at];
    let thing = file.things.remove(index);
    let mut out = vec![thing];
    if let Thing::Kind(kind) = &out[0] {
        let name = kind.name.clone();
        let (impls, rest): (Vec<Thing>, Vec<Thing>) = std::mem::take(&mut file.things)
            .into_iter()
            .partition(|thing| matches!(thing, Thing::Impl(block) if block.of == name));
        file.things = rest;
        out.extend(impls);
    }
    out
}

fn rename(thing: &mut Thing, name: String) -> Option<(String, String)> {
    match thing {
        Thing::Func(func) => {
            func.name = name;
            None
        }
        Thing::Module(module) => {
            module.name = name;
            None
        }
        Thing::Kind(kind) => Some((std::mem::replace(&mut kind.name, name.clone()), name)),
        Thing::Impl(_) => None,
    }
}

/// A token of a body changed for another of its kind.
fn change_token(random: &mut Seeded, func: &mut Func) -> bool {
    let changeable: Vec<usize> = func
        .body
        .iter()
        .enumerate()
        .filter(|(_, token)| {
            token.starts_with(['"', '\''])
                || token.chars().all(|c| c.is_ascii_digit())
                || OPERATORS.contains(&token.as_str())
                || PARAMS.contains(&token.as_str())
        })
        .map(|(at, _)| at)
        .collect();
    let Some(&at) = changeable.get(random.below(changeable.len().max(1))) else {
        return false;
    };
    let was = func.body[at].clone();
    let pool: Vec<String> = if was.starts_with('"') {
        tokens(STRINGS)
    } else if was.starts_with('\'') {
        tokens(CHARS)
    } else if was.chars().all(|c| c.is_ascii_digit()) {
        (0..10).map(|digit: u32| digit.to_string()).collect()
    } else if OPERATORS.contains(&was.as_str()) {
        tokens(OPERATORS)
    } else {
        func.params.iter().map(|(name, _)| name.clone()).collect()
    };
    let others: Vec<&String> = pool.iter().filter(|token| **token != was).collect();
    let Some(other) = others.get(random.below(others.len().max(1))) else {
        return false;
    };
    func.body[at] = (*other).clone();
    true
}

/// One seeded edit to the model, said in words for a failure.
fn edit(model: &mut Model, random: &mut Seeded) -> String {
    match random.below(13) {
        0 | 1 => {
            let mut funcs = funcs_mut(model);
            let count = funcs.len();
            let func = &mut funcs[random.below(count)];
            if change_token(random, func) {
                format!("a token changed in the body of {}", func.name)
            } else {
                func.body.extend(tokens(&["let", "w", "=", "1", ";"]));
                format!("a statement added to {}", func.name)
            }
        }
        2 => {
            let fresh = model.name("p");
            let mut funcs = funcs_mut(model);
            let count = funcs.len();
            let func = &mut funcs[random.below(count)];
            func.params.push((fresh, *random.pick(TYPES)));
            format!("a parameter added to {}", func.name)
        }
        3 => {
            let mut funcs = funcs_mut(model);
            let count = funcs.len();
            let func = &mut funcs[random.below(count)];
            func.returns = match func.returns {
                Some(_) => None,
                None => Some(*random.pick(TYPES)),
            };
            format!("the return type of {} changed", func.name)
        }
        4 => {
            let mut funcs = funcs_mut(model);
            let count = funcs.len();
            let func = &mut funcs[random.below(count)];
            func.public = !func.public;
            format!("the visibility of {} changed", func.name)
        }
        5 => {
            let mut funcs = funcs_mut(model);
            let count = funcs.len();
            let func = &mut funcs[random.below(count)];
            if func.attributes.pop().is_none() {
                func.attributes.push(*random.pick(ATTRIBUTES));
            }
            format!("an attribute of {} changed", func.name)
        }
        6 => {
            let mut kinds = kinds_mut(model);
            if kinds.is_empty() {
                return "nothing: no type to change".to_owned();
            }
            let count = kinds.len();
            let kind = &mut kinds[random.below(count)];
            let fields = kind.fields.get_or_insert_with(Vec::new);
            fields.push((
                random.chance(),
                format!("d{}", fields.len()),
                *random.pick(TYPES),
            ));
            format!("a field added to {}", kind.name)
        }
        7 | 8 => {
            let found = places(model, movable);
            let place = *random.pick(&found);
            let fresh = model.name("r");
            let file = &mut model.files[place.0];
            let thing = &mut file.things[place.1];
            if let Some((old, new)) = rename(thing, fresh.clone()) {
                for other in &mut file.things {
                    if let Thing::Impl(block) = other
                        && block.of == old
                    {
                        block.of.clone_from(&new);
                    }
                }
            }
            format!("a part in {} renamed to {fresh}", file.stem)
        }
        9 => {
            let found = places(model, movable);
            let place = *random.pick(&found);
            let taken = take_out(model, place);
            let to = (place.0 + 1 + random.below(model.files.len() - 1)) % model.files.len();
            model.files[to].things.extend(taken);
            format!(
                "a part moved from {} to {}",
                model.files[place.0].stem, model.files[to].stem
            )
        }
        10 => {
            let found = places(model, movable);
            let place = *random.pick(&found);
            take_out(model, place);
            format!("a part deleted from {}", model.files[place.0].stem)
        }
        11 => {
            let found = places(model, |thing| matches!(thing, Thing::Func(_)));
            let Some(&place) = found.get(random.below(found.len().max(1))) else {
                return "nothing: no function to copy".to_owned();
            };
            let Thing::Func(original) = model.files[place.0].things[place.1].clone() else {
                return "nothing: not a function".to_owned();
            };
            let copies = 1 + random.below(2);
            for _ in 0..copies {
                let mut copy = original.clone();
                copy.name = model.name("c");
                let to = random.below(model.files.len());
                model.files[to].things.push(Thing::Func(copy));
            }
            let deleted = random.chance();
            if deleted {
                model.files[place.0].things.remove(place.1);
            }
            format!(
                "{} copied {copies} times{}",
                original.name,
                if deleted { ", then deleted" } else { "" }
            )
        }
        _ => {
            let fresh = model.name("s");
            let at = random.below(model.files.len());
            let old = std::mem::replace(&mut model.files[at].stem, fresh.clone());
            format!("file {old} renamed to {fresh}")
        }
    }
}

/// Each file of the model as the syntax tier reads it.
fn parsed(
    model: &Model,
    random: &mut Seeded,
    laid_out: bool,
) -> Vec<(RepoPath, FileItems, String)> {
    model
        .files
        .iter()
        .map(|file| {
            let text = render(file, random, laid_out);
            let items = read_rust(&text, PACKAGE, &[file.stem.as_str()])
                .unwrap_or_else(|error| panic!("{} reads: {error}\n{text}", file.stem));
            let path = RepoPath::new(&file_path(&file.stem)).expect("a path");
            (path, items, text)
        })
        .collect()
}

/// A decision's part, and the code it was.
enum Was {
    Item(Content),
    Surface(Vec<String>),
}

struct Held {
    node: String,
    was: Was,
    anchor: Anchor,
}

fn commit() -> CommitId {
    CommitId::new(&"c".repeat(40)).expect("forty hex digits")
}

/// A decision held on every function, type, module and file of `model`,
/// through the anchoring a decision is made with.
fn held(model: &Model, random: &mut Seeded) -> Vec<Held> {
    let files = parsed(model, random, true);
    let parts = Parts::new(files.iter().map(|(path, items, _)| (path, items)));
    let mut out = Vec::new();
    let anchor = |node: &str| {
        let asked = Asked::parse(node).expect("a symbol or a path");
        parts
            .named(&asked, Some(&commit()), |_| OnDisk::Nothing)
            .unwrap_or_else(|error| {
                let texts: Vec<&str> = files.iter().map(|(_, _, text)| text.as_str()).collect();
                panic!("{node} is anchored: {error}\n{}", texts.join("\n----\n"))
            })
    };
    for (node, content) in items(model) {
        let anchor = anchor(&node);
        out.push(Held {
            node,
            was: Was::Item(content),
            anchor,
        });
    }
    for (node, surface) in containers(model) {
        let anchor = anchor(&node);
        out.push(Held {
            node,
            was: Was::Surface(surface),
            anchor,
        });
    }
    out
}

/// Reads every decision against `model` as written in a layout the seed
/// picks, and counts each state read; panics where one reads otherwise
/// than the model says.
fn read_all(
    seed: u64,
    said: &[String],
    held: &[Held],
    model: &Model,
    random: &mut Seeded,
    counts: &mut BTreeMap<&'static str, usize>,
) {
    let files = parsed(model, random, true);
    let now = Now::new(files.iter().map(|(path, items, _)| (path, items)));
    let (items_now, containers_now) = (items(model), containers(model));
    for one in held {
        let expected = match &one.was {
            Was::Item(content) => expected_item(&items_now, &one.node, content),
            Was::Surface(surface) => expected_surface(&containers_now, &one.node, surface),
        };
        let read = read_as(
            one.anchor
                .freshness(&now.seen(&one.anchor, |_| OnDisk::Nothing)),
        );
        if read != expected {
            let mut texts = String::new();
            for (path, _, text) in &files {
                let _ = write!(texts, "\n---- {}\n{text}", path.as_str());
            }
            panic!(
                "seed {seed}, after {said:?}: {} read {read:?}, the model says {expected:?}{texts}",
                one.node
            );
        }
        *counts.entry(read.name()).or_default() += 1;
    }
}

/// Runs the share of seeds `share` names: a crate generated, a decision
/// held on every part of it, one to three edits made and every decision
/// read, then every decision read against the crate as it was.
fn gate(share: u64) {
    let mut counts = BTreeMap::new();
    let mut edits = 0_usize;
    for seed in share * SEEDS..(share + 1) * SEEDS {
        let mut random = Seeded(seed);
        let original = model(&mut random);
        let held = held(&original, &mut random);
        let mut edited = original.clone();
        let mut said = Vec::new();
        for _ in 0..=random.below(3) {
            said.push(edit(&mut edited, &mut random));
            edits += 1;
        }
        read_all(seed, &said, &held, &edited, &mut random, &mut counts);
        let mut reverted = BTreeMap::new();
        read_all(
            seed,
            &["reverted".to_owned()],
            &held,
            &original,
            &mut random,
            &mut reverted,
        );
        assert_eq!(
            reverted.keys().copied().collect::<Vec<_>>(),
            ["fresh"],
            "seed {seed}: the crate as it was, laid out again, reads fresh"
        );
    }
    assert!(edits >= 600, "{edits} edits");
    for state in [
        "fresh",
        "signature changed",
        "body changed",
        "moved",
        "gone",
        "ambiguous",
    ] {
        assert!(
            counts.get(state).copied().unwrap_or(0) >= 20,
            "too few read {state}: {counts:?}"
        );
    }
    assert_eq!(counts.get("unread"), None, "{counts:?}");
}

#[test]
fn no_decision_on_code_that_changed_reads_fresh_and_each_reads_as_the_edit_left_it_0() {
    gate(0);
}

#[test]
fn no_decision_on_code_that_changed_reads_fresh_and_each_reads_as_the_edit_left_it_1() {
    gate(1);
}

#[test]
fn no_decision_on_code_that_changed_reads_fresh_and_each_reads_as_the_edit_left_it_2() {
    gate(2);
}

#[test]
fn no_decision_on_code_that_changed_reads_fresh_and_each_reads_as_the_edit_left_it_3() {
    gate(3);
}

#[test]
fn no_decision_on_code_that_changed_reads_fresh_and_each_reads_as_the_edit_left_it_4() {
    gate(4);
}

#[test]
fn no_decision_on_code_that_changed_reads_fresh_and_each_reads_as_the_edit_left_it_5() {
    gate(5);
}

#[test]
fn no_decision_on_code_that_changed_reads_fresh_and_each_reads_as_the_edit_left_it_6() {
    gate(6);
}

#[test]
fn no_decision_on_code_that_changed_reads_fresh_and_each_reads_as_the_edit_left_it_7() {
    gate(7);
}
