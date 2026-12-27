// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The file that describes a language Logos was not built with, read key
//! by key: a key this version does not know is refused rather than passed
//! over, so a misspelt one is said rather than read as its default.
//!
//! ```toml
//! name = "Lua"
//! extensions = ["lua"]
//! grammar = "tree-sitter-lua.wasm"
//!
//! [parts]
//! function_declaration = "function"
//! ```
//!
//! The keys:
//!
//! - `name`: the language's name, as said to the operator.
//! - `extensions`: the extensions its files end in, without the dot, case
//!   ignored.
//! - `grammar`: the WebAssembly build of its tree-sitter grammar, a file
//!   in the same directory as the description.
//! - `grammar_name` (optional): the name the grammar was generated with, as
//!   in its `tree_sitter_<name>` function; by default the grammar file's
//!   name without `tree-sitter-` and `.wasm`, each `-` an `_`.
//! - `module` (optional): `"path"`, where a file's parts are named under its
//!   path without the extension, or `"none"`, where they are named as
//!   though every file were one; `"path"` by default.
//! - `manager` (optional): the package manager its parts' names carry, `.`
//!   by default, as SCIP writes none.
//! - `package` (optional): the package its parts' names carry; by default
//!   the name of the repository's root directory.
//! - `name_field`, `body_field` (optional): the fields of a part's node
//!   that hold its name and its body, `name` and `body` by default.
//! - `[parts]`: each node kind that is a part, and what it is:
//!   `"namespace"`, `"type"` or `"function"`.
//! - `[syntax]` (optional): what the hashes leave out. `comments`, the
//!   node kinds that are comments, `["comment"]` by default; `separator`,
//!   the separator a formatter adds or takes away before a closer, `","` by
//!   default; `quiet_before`, those closers, `["}", "]"]` by default; and
//!   `marked`, the node kinds whose bounds are hashed as well as their
//!   tokens, where the language writes them with indentation, none by
//!   default.
//! - `[parameters]` (optional): where a function's parameters are written,
//!   each a part under it. `kinds`, the node kinds that are each one
//!   parameter; `field`, the field of a function's node holding the list
//!   they are written in, `parameters` by default; `name_field`, the field
//!   of a parameter's node holding its name, `name` by default, a
//!   parameter's node with no such field being its name itself, as an
//!   identifier is; and `rest`, those of `kinds` that take every argument
//!   from their place on, none by default. A parameter whose name cannot be
//!   read keeps its place without being a part. Without the table, the
//!   language's parameters are not read, which its parts' cards say.
//! - `[indexer]` (optional): its compiler-grade indexer, which writes a
//!   SCIP index of its files, run by `logos index --precise`. `program`,
//!   a program's name, found on the absolute entries of `PATH`, or an
//!   absolute path, never a relative one; `arguments`, each with `{root}`,
//!   `{output}` and `{work}` filled in with the repository's root, the
//!   file it is to write and a directory of its own outside the
//!   repository; `directory`, where it is run, `"root"` or `"work"`,
//!   `"root"` by default; and `joins`, `"name"` where it names each part as
//!   `manager` and `package` do, so a use joins the part of its name, or
//!   `"place"` where it names them its own way, so a use joins the part
//!   whose lines hold where the indexer defines it; `"name"` by default.

use std::fmt;

use niobe_logos_core::Sha256;
use toml::de::{DeTable, DeValue};

use crate::grammar::{Grammar, Shape};
use crate::language::Directory;
use crate::template::Template;

/// The most entries a list or table of a description may hold: far more
/// than a grammar has node kinds, and few enough that a description cannot
/// make each file's read a search of thousands.
const MOST: usize = 1024;

/// The longest name or key a description may give, in bytes.
const LONGEST: usize = 256;

/// A language as its file describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Description {
    digest: Sha256,
    name: String,
    extensions: Vec<String>,
    grammar: String,
    grammar_name: String,
    module: Module,
    manager: String,
    package: Option<String>,
    indexer: Option<Indexing>,
    parameters: Option<ParameterKinds>,
    name_field: String,
    body_field: String,
    parts: Vec<(String, Shape)>,
    comments: Vec<String>,
    separator: String,
    quiet_before: Vec<String>,
    marked: Vec<String>,
}

/// A language's compiler-grade indexer, as its description names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Indexing {
    program: String,
    arguments: Vec<Template>,
    directory: Directory,
    joins: Joins,
}

impl Indexing {
    /// The program: a name found on the absolute entries of `PATH`, or an
    /// absolute path.
    #[must_use]
    pub fn program(&self) -> &str {
        &self.program
    }

    /// Its arguments.
    #[must_use]
    pub fn arguments(&self) -> &[Template] {
        &self.arguments
    }

    /// Where it is run.
    #[must_use]
    pub const fn directory(&self) -> Directory {
        self.directory
    }

    /// How a use it names joins a part.
    #[must_use]
    pub const fn joins(&self) -> Joins {
        self.joins
    }
}

/// Where an added language's description says a function's parameters
/// are written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterKinds {
    field: String,
    kinds: Vec<String>,
    name_field: String,
    rest: Vec<String>,
}

impl ParameterKinds {
    /// The field of a function's node that holds its parameter list.
    #[must_use]
    pub fn field(&self) -> &str {
        &self.field
    }

    /// Whether a node of `kind` in that list is one parameter.
    #[must_use]
    pub fn is_parameter(&self, kind: &str) -> bool {
        self.kinds.iter().any(|one| one == kind)
    }

    /// The field of a parameter's node that holds its name.
    #[must_use]
    pub fn name_field(&self) -> &str {
        &self.name_field
    }

    /// Whether a parameter of `kind` takes every argument from its place on.
    #[must_use]
    pub fn is_rest(&self, kind: &str) -> bool {
        self.rest.iter().any(|one| one == kind)
    }
}

/// How a use an added language's indexer names joins a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joins {
    /// By its name: the indexer names each part as the description does.
    Name,
    /// By where the indexer defines what it names: the part whose lines
    /// hold the definition, as an indexer that names parts its own way.
    Place,
}

/// What a file's parts are named under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Module {
    /// The file's path from the repository's root, without its extension,
    /// as one namespace.
    Path,
    /// Nothing: every file's parts are named as though they were one
    /// file's, as a language with no modules has them.
    None,
}

impl Description {
    /// The language `text`, a description file, describes.
    ///
    /// # Errors
    ///
    /// Where it is not TOML, misses a key it needs, holds a key no
    /// description has, or a value that cannot be what its key says; with
    /// the line and key.
    pub fn parse(text: &str) -> Result<Self, DescriptionError> {
        let table = DeTable::parse(text).map_err(|error| DescriptionError {
            line: error.span().map(|span| line_of(text, span.start)),
            key: String::new(),
            why: error.message().to_owned(),
        })?;
        let mut top = Fields::new(text, table.get_ref(), "");
        let name = top.string("name", None)?;
        let extensions = top.strings("extensions", None)?;
        let grammar = top.string("grammar", None)?;
        let grammar_name = top.string("grammar_name", Some(""))?;
        let module = top.string("module", Some("path"))?;
        let manager = top.string("manager", Some("."))?;
        let package = top.string("package", Some(""))?;
        let name_field = top.string("name_field", Some("name"))?;
        let body_field = top.string("body_field", Some("body"))?;
        let parts = top.table("parts")?;
        let syntax = top.table("syntax")?;
        let indexer = top.table("indexer")?;
        let parameters = top.table("parameters")?;
        let at = top.line_of("module");
        top.finish()?;
        let module = match module.as_str() {
            "path" => Module::Path,
            "none" => Module::None,
            _ => {
                return Err(DescriptionError {
                    line: at,
                    key: "module".to_owned(),
                    why: "is `path` or `none`".to_owned(),
                });
            }
        };
        let parts = match parts {
            Some(parts) => read_parts(text, parts)?,
            None => return Err(missing("parts", "a table")),
        };
        let (comments, separator, quiet_before, marked) = match syntax {
            Some(syntax) => read_syntax(text, syntax)?,
            None => (
                vec!["comment".to_owned()],
                ",".to_owned(),
                vec!["}".to_owned(), "]".to_owned()],
                Vec::new(),
            ),
        };
        let indexer = indexer
            .map(|indexer| read_indexer(text, indexer))
            .transpose()?;
        let parameters = parameters
            .map(|parameters| read_parameters(text, parameters))
            .transpose()?;
        let description = Self {
            digest: Sha256::of(text.as_bytes()),
            grammar_name: match grammar_name.is_empty() {
                true => default_grammar_name(&grammar),
                false => grammar_name,
            },
            name,
            extensions,
            grammar,
            module,
            manager,
            package: (!package.is_empty()).then_some(package),
            indexer,
            parameters,
            name_field,
            body_field,
            parts,
            comments,
            separator,
            quiet_before,
            marked,
        };
        description.check(text, &table)?;
        Ok(description)
    }

    /// Refuses what each key's value cannot be, past being a string.
    fn check(
        &self,
        text: &str,
        table: &toml::Spanned<DeTable<'_>>,
    ) -> Result<(), DescriptionError> {
        let fields = Fields::new(text, table.get_ref(), "");
        let wrong = |key: &str, why: &str| DescriptionError {
            line: fields.line_of(key),
            key: key.to_owned(),
            why: why.to_owned(),
        };
        if self.name.chars().any(char::is_control) {
            return Err(wrong("name", "holds a control character"));
        }
        if self.extensions.is_empty() {
            return Err(wrong("extensions", "names none"));
        }
        if let Some(extension) = self
            .extensions
            .iter()
            .find(|extension| !is_extension(extension))
        {
            let why = match extension.starts_with('.') {
                true => format!("`{extension}` is written without its dot"),
                false => format!("`{extension}` is not an extension"),
            };
            return Err(wrong("extensions", &why));
        }
        if !is_grammar_file(&self.grammar) {
            return Err(wrong(
                "grammar",
                "is the name of a `.wasm` file in the description's directory",
            ));
        }
        if !self
            .grammar_name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        {
            return Err(wrong(
                "grammar_name",
                "is written in letters, digits and `_`, as a grammar's name is",
            ));
        }
        if self
            .manager
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(wrong("manager", "holds a space or a control character"));
        }
        if self
            .package
            .as_deref()
            .is_some_and(|package| package.chars().any(|c| c.is_whitespace() || c.is_control()))
        {
            return Err(wrong("package", "holds a space or a control character"));
        }
        Ok(())
    }

    /// The SHA-256 of the description's text.
    #[must_use]
    pub const fn digest(&self) -> &Sha256 {
        &self.digest
    }

    /// The language's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The extensions its files end in, without the dot.
    #[must_use]
    pub fn extensions(&self) -> &[String] {
        &self.extensions
    }

    /// The name of its grammar's WebAssembly file, beside the description.
    #[must_use]
    pub fn grammar(&self) -> &str {
        &self.grammar
    }

    /// The name its grammar was generated with.
    #[must_use]
    pub fn grammar_name(&self) -> &str {
        &self.grammar_name
    }

    /// What a file's parts are named under.
    #[must_use]
    pub const fn module(&self) -> Module {
        self.module
    }

    /// The package manager its parts' names carry.
    #[must_use]
    pub fn manager(&self) -> &str {
        &self.manager
    }

    /// The package its parts' names carry, where it names one rather than
    /// leaving it to the repository's root directory.
    #[must_use]
    pub fn package(&self) -> Option<&str> {
        self.package.as_deref()
    }

    /// Its compiler-grade indexer, where it names one.
    #[must_use]
    pub const fn indexer(&self) -> Option<&Indexing> {
        self.indexer.as_ref()
    }

    /// Where a function's parameters are written, where it says.
    #[must_use]
    pub const fn parameters(&self) -> Option<&ParameterKinds> {
        self.parameters.as_ref()
    }

    /// The field of a part's node that holds its name.
    #[must_use]
    pub fn name_field(&self) -> &str {
        &self.name_field
    }

    /// The field of a part's node that holds its body.
    #[must_use]
    pub fn body_field(&self) -> &str {
        &self.body_field
    }

    /// Its node kinds, borrowed as the reader's table borrows them.
    pub(crate) fn table(&self) -> Table<'_> {
        Table {
            items: self
                .parts
                .iter()
                .map(|(kind, shape)| (kind.as_str(), *shape))
                .collect(),
            comments: self.comments.iter().map(String::as_str).collect(),
            separator: self.separator.as_bytes(),
            quiet_before: self.quiet_before.iter().map(String::as_bytes).collect(),
            marked: self.marked.iter().map(String::as_str).collect(),
        }
    }
}

/// A description's node kinds, as slices a [`Grammar`] can be made of.
pub(crate) struct Table<'a> {
    items: Vec<(&'a str, Shape)>,
    comments: Vec<&'a str>,
    separator: &'a [u8],
    quiet_before: Vec<&'a [u8]>,
    marked: Vec<&'a str>,
}

impl Table<'_> {
    /// The table as the reader reads it: no attribute, visibility, dropped
    /// token, spaced kind or kind whose children are marked, which no
    /// description names.
    pub(crate) fn grammar(&self) -> Grammar<'_> {
        Grammar {
            items: &self.items,
            comments: &self.comments,
            attribute: "",
            visibility: "",
            separator: self.separator,
            quiet_before: &self.quiet_before,
            marked: &self.marked,
            marked_within: &[],
            dropped: b"",
            dropped_kept_in: &[],
            spaced: &[],
        }
    }
}

/// Why a description cannot be read, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DescriptionError {
    /// The line, counted from 1, where it is known.
    pub line: Option<usize>,
    /// The key, its table before it; empty where the file is not TOML.
    pub key: String,
    /// What is wrong.
    pub why: String,
}

impl fmt::Display for DescriptionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(line) = self.line {
            write!(f, "line {line}: ")?;
        }
        if !self.key.is_empty() {
            write!(f, "`{}` ", self.key)?;
        }
        f.write_str(&self.why)
    }
}

impl std::error::Error for DescriptionError {}

fn missing(key: &str, what: &str) -> DescriptionError {
    DescriptionError {
        line: None,
        key: key.to_owned(),
        why: format!("is missing: it is {what}"),
    }
}

/// The line `offset` is on in `text`, counted from 1.
fn line_of(text: &str, offset: usize) -> usize {
    text.as_bytes()
        .get(..offset)
        .map_or(0, |before| {
            before.iter().filter(|&&byte| byte == b'\n').count()
        })
        .saturating_add(1)
}

/// The grammar's name a file named `grammar` is generated with:
/// `tree-sitter-lua.wasm` was generated as `lua`.
fn default_grammar_name(grammar: &str) -> String {
    let stem = grammar.strip_suffix(".wasm").unwrap_or(grammar);
    stem.strip_prefix("tree-sitter-")
        .unwrap_or(stem)
        .replace('-', "_")
}

/// Whether `extension` is one: letters, digits, `_`, `-` and `+`, with no
/// dot before it, as a file's last extension is written.
fn is_extension(extension: &str) -> bool {
    !extension.is_empty()
        && extension
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'+'))
}

/// Whether `grammar` names a `.wasm` file in the description's own
/// directory: no directory before it, and not hidden.
fn is_grammar_file(grammar: &str) -> bool {
    grammar.len() > ".wasm".len()
        && grammar.ends_with(".wasm")
        && !grammar.starts_with('.')
        && !grammar.contains(['/', '\\'])
        && !grammar.chars().any(char::is_control)
}

fn read_parts(text: &str, parts: &DeTable<'_>) -> Result<Vec<(String, Shape)>, DescriptionError> {
    let fields = Fields::new(text, parts, "parts");
    if fields.entries.is_empty() {
        return Err(missing("parts", "a table naming at least one node kind"));
    }
    if fields.entries.len() > MOST {
        return Err(fields.wrong("", &format!("names more than {MOST} node kinds")));
    }
    let mut read = Vec::new();
    for (kind, _, value) in &fields.entries {
        let shape = match value {
            DeValue::String(shape) => match shape.as_ref() {
                "namespace" => Some(Shape::Namespace),
                "type" => Some(Shape::Type),
                "function" => Some(Shape::Function),
                _ => None,
            },
            _ => None,
        };
        let Some(shape) = shape else {
            return Err(fields.wrong(kind, "is `namespace`, `type` or `function`"));
        };
        if kind.is_empty() || kind.len() > LONGEST {
            return Err(fields.wrong(kind, "is no node kind"));
        }
        read.push(((*kind).to_owned(), shape));
    }
    Ok(read)
}

fn read_indexer(text: &str, indexer: &DeTable<'_>) -> Result<Indexing, DescriptionError> {
    let mut fields = Fields::new(text, indexer, "indexer");
    let program = fields.string("program", None)?;
    let arguments = fields.strings("arguments", Some(&[]))?;
    let directory = fields.string("directory", Some("root"))?;
    let joins = fields.string("joins", Some("name"))?;
    let wrong = |key: &str, why: &str| fields.wrong(key, why);
    if !is_program(&program) {
        return Err(wrong(
            "program",
            "is a program's name, found on the absolute entries of PATH, or an absolute path: never a relative one, which would be found from wherever Logos runs",
        ));
    }
    let arguments = arguments
        .iter()
        .map(|argument| match argument.contains('\0') {
            true => Err(wrong("arguments", "holds a NUL, which no argument can")),
            false => {
                Template::parse(argument).map_err(|error| wrong("arguments", &error.to_string()))
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    let directory = match directory.as_str() {
        "root" => Directory::Root,
        "work" => Directory::Work,
        _ => return Err(wrong("directory", "is `root` or `work`")),
    };
    let joins = match joins.as_str() {
        "name" => Joins::Name,
        "place" => Joins::Place,
        _ => return Err(wrong("joins", "is `name` or `place`")),
    };
    fields.finish()?;
    Ok(Indexing {
        program,
        arguments,
        directory,
        joins,
    })
}

/// Whether `program` names one Logos can find without the directory it
/// runs in: a name with no directory before it, found on `PATH`'s absolute
/// entries, or an absolute path with no `.` or `..` in it.
fn is_program(program: &str) -> bool {
    if program.chars().any(char::is_control) {
        return false;
    }
    match program.strip_prefix('/') {
        Some(rest) => rest
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != ".."),
        None => !program.contains('/') && program != "." && program != "..",
    }
}

fn read_parameters(
    text: &str,
    parameters: &DeTable<'_>,
) -> Result<ParameterKinds, DescriptionError> {
    let mut fields = Fields::new(text, parameters, "parameters");
    let kinds = fields.strings("kinds", None)?;
    let field = fields.string("field", Some("parameters"))?;
    let name_field = fields.string("name_field", Some("name"))?;
    let rest = fields.strings("rest", Some(&[]))?;
    if kinds.is_empty() {
        return Err(fields.wrong("kinds", "names none"));
    }
    if let Some(stray) = rest.iter().find(|one| !kinds.contains(one)) {
        return Err(fields.wrong(
            "rest",
            &format!("`{stray}` is not one of `kinds`, which a rest parameter is"),
        ));
    }
    fields.finish()?;
    Ok(ParameterKinds {
        field,
        kinds,
        name_field,
        rest,
    })
}

type Syntax = (Vec<String>, String, Vec<String>, Vec<String>);

fn read_syntax(text: &str, syntax: &DeTable<'_>) -> Result<Syntax, DescriptionError> {
    let mut fields = Fields::new(text, syntax, "syntax");
    let comments = fields.strings("comments", Some(&["comment"]))?;
    let separator = fields.string("separator", Some(","))?;
    let quiet_before = fields.strings("quiet_before", Some(&["}", "]"]))?;
    let marked = fields.strings("marked", Some(&[]))?;
    fields.finish()?;
    Ok((comments, separator, quiet_before, marked))
}

/// A table's keys, each taken once by the reader that knows it, so that
/// one left over is one no description has.
struct Fields<'a> {
    text: &'a str,
    within: &'static str,
    entries: Vec<(&'a str, usize, &'a DeValue<'a>)>,
    taken: Vec<bool>,
}

impl<'a> Fields<'a> {
    fn new(text: &'a str, table: &'a DeTable<'a>, within: &'static str) -> Self {
        let entries: Vec<(&'a str, usize, &'a DeValue<'a>)> = table
            .iter()
            .map(|(key, value)| (key.get_ref().as_ref(), key.span().start, value.get_ref()))
            .collect();
        let taken = vec![false; entries.len()];
        Self {
            text,
            within,
            entries,
            taken,
        }
    }

    fn full(&self, key: &str) -> String {
        match (self.within.is_empty(), key.is_empty()) {
            (true, _) => key.to_owned(),
            (false, true) => self.within.to_owned(),
            (false, false) => format!("{}.{key}", self.within),
        }
    }

    fn line_of(&self, key: &str) -> Option<usize> {
        self.entries
            .iter()
            .find(|(name, _, _)| *name == key)
            .map(|&(_, at, _)| line_of(self.text, at))
    }

    fn wrong(&self, key: &str, why: &str) -> DescriptionError {
        DescriptionError {
            line: self.line_of(key),
            key: self.full(key),
            why: why.to_owned(),
        }
    }

    fn take(&mut self, key: &str) -> Option<&'a DeValue<'a>> {
        let at = self.entries.iter().position(|(name, _, _)| *name == key)?;
        if let Some(taken) = self.taken.get_mut(at) {
            *taken = true;
        }
        self.entries.get(at).map(|&(_, _, value)| value)
    }

    /// The string at `key`, or `default` where there is none and it has
    /// one.
    fn string(&mut self, key: &str, default: Option<&str>) -> Result<String, DescriptionError> {
        match self.take(key) {
            Some(DeValue::String(value)) if value.is_empty() => Err(self.wrong(key, "is empty")),
            Some(DeValue::String(value)) if value.len() > LONGEST => {
                Err(self.wrong(key, &format!("is longer than {LONGEST} bytes")))
            }
            Some(DeValue::String(value)) => Ok(value.as_ref().to_owned()),
            Some(_) => Err(self.wrong(key, "is a string")),
            None => default
                .map(str::to_owned)
                .ok_or_else(|| missing(&self.full(key), "a string")),
        }
    }

    /// The strings at `key`, or `default` where there are none and it has
    /// some.
    fn strings(
        &mut self,
        key: &str,
        default: Option<&[&str]>,
    ) -> Result<Vec<String>, DescriptionError> {
        let Some(value) = self.take(key) else {
            return default
                .map(|all| all.iter().map(|&one| one.to_owned()).collect())
                .ok_or_else(|| missing(&self.full(key), "a list of strings"));
        };
        let DeValue::Array(values) = value else {
            return Err(self.wrong(key, "is a list of strings"));
        };
        if values.len() > MOST {
            return Err(self.wrong(key, &format!("holds more than {MOST} entries")));
        }
        values
            .iter()
            .map(|value| match value.get_ref() {
                DeValue::String(one) if !one.is_empty() && one.len() <= LONGEST => {
                    Ok(one.as_ref().to_owned())
                }
                _ => Err(self.wrong(
                    key,
                    &format!("is a list of strings, none empty or longer than {LONGEST} bytes"),
                )),
            })
            .collect()
    }

    /// The table at `key`, where there is one.
    fn table(&mut self, key: &str) -> Result<Option<&'a DeTable<'a>>, DescriptionError> {
        match self.take(key) {
            Some(DeValue::Table(table)) => Ok(Some(table)),
            Some(_) => Err(self.wrong(key, "is a table")),
            None => Ok(None),
        }
    }

    /// Refuses the first key nobody took.
    fn finish(self) -> Result<(), DescriptionError> {
        match self
            .entries
            .iter()
            .zip(&self.taken)
            .find(|(_, taken)| !**taken)
        {
            Some(((name, _, _), _)) => Err(self.wrong(name, "is no key of a description")),
            None => Ok(()),
        }
    }
}
