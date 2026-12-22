// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! What a namespace, a type or a function inside a file is called, in a form
//! every indexer of a language agrees on.
//!
//! The form is SCIP's symbol grammar with two fields left out. The scheme
//! names the indexer, so leaving it out lets two indexers of one language —
//! a syntax reader and a compiler — name a symbol alike. The package version
//! is written `.`, SCIP's mark for an empty field, so a release does not
//! orphan every record made about the code before it. What is left is
//! `<manager> <package> . <descriptors>`: `cargo example . header/read().`.
//!
//! SCIP's descriptors already name parameters, type parameters and fields
//! (terms of a type), so those can be named here without a change of form.
//! A package or manager holding a space, which SCIP allows by doubling it,
//! is refused: no package manager Logos reads names one so.

use std::fmt;

use crate::non_empty::NonEmpty;

/// The longest a symbol may be written, in bytes.
pub const LONGEST: usize = 4096;

/// The most descriptors a symbol may have.
pub const DEEPEST: usize = 64;

/// A symbol: the package it is in and the descriptors down to it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Symbol {
    manager: String,
    package: String,
    descriptors: NonEmpty<Descriptor>,
}

/// One step down a symbol, as SCIP writes it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Descriptor {
    /// `name/`: a namespace, such as a Rust module.
    Namespace(Name),
    /// `name#`: a type.
    Type(Name),
    /// `name.`: a term, such as a field, a constant or a free function's
    /// value.
    Term(Name),
    /// `name(disambiguator).`: a method or function, the disambiguator
    /// telling overloads apart.
    Method {
        /// What it is called.
        name: Name,
        /// What tells it from another of the same name, where anything does.
        disambiguator: Option<Name>,
    },
    /// `[name]`: a type parameter.
    TypeParameter(Name),
    /// `(name)`: a parameter.
    Parameter(Name),
    /// `name:`: something an indexer names that is none of the above.
    Meta(Name),
    /// `name!`: a macro.
    Macro(Name),
}

/// A descriptor's name: any characters but controls, never empty.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Name(String);

impl Name {
    /// A name as it reads, unescaped: not empty, and no control character.
    pub fn new(name: &str) -> Result<Self, SymbolError> {
        if name.is_empty() {
            return Err(SymbolError::Empty);
        }
        match name.char_indices().find(|(_, c)| c.is_control()) {
            Some((at, _)) => Err(SymbolError::Control { at }),
            None => Ok(Self(name.to_owned())),
        }
    }

    /// The name as it reads, unescaped.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Descriptor {
    /// The name this descriptor carries.
    #[must_use]
    pub const fn name(&self) -> &Name {
        match self {
            Self::Namespace(name)
            | Self::Type(name)
            | Self::Term(name)
            | Self::Method { name, .. }
            | Self::TypeParameter(name)
            | Self::Parameter(name)
            | Self::Meta(name)
            | Self::Macro(name) => name,
        }
    }
}

impl Symbol {
    /// Reads a symbol written in this crate's form,
    /// `<manager> <package> . <descriptors>`.
    pub fn parse(written: &str) -> Result<Self, SymbolError> {
        let fields = fields(written, 4)?;
        let [manager, package, version, descriptors] = fields[..] else {
            return Err(SymbolError::Fields);
        };
        if version != "." {
            return Err(SymbolError::Version);
        }
        Self::from_parts(manager, package, descriptors)
    }

    /// Reads a symbol as an indexer writes it,
    /// `<scheme> <manager> <package> <version> <descriptors>`, leaving the
    /// scheme and the version out, and a namespace of no name, ``` ``/ ```,
    /// which scip-dotnet writes for C#'s global namespace though SCIP's
    /// grammar names none so: a part in no namespace is named here under
    /// none.
    pub fn from_scip(written: &str) -> Result<Self, SymbolError> {
        let fields = fields(written, 5)?;
        let [_scheme, manager, package, _version, descriptors] = fields[..] else {
            return Err(SymbolError::Fields);
        };
        Ok(Self {
            manager: manager.to_owned(),
            package: package.to_owned(),
            descriptors: Reader::from_indexer(descriptors).all()?,
        })
    }

    /// The symbol of `descriptors` in `package`, where it prints in this
    /// crate's form and reads back as itself: fields with no space or
    /// control character, at most [`DEEPEST`] descriptors and [`LONGEST`]
    /// bytes, and a method's disambiguator a simple name.
    pub fn new(
        manager: &str,
        package: &str,
        descriptors: NonEmpty<Descriptor>,
    ) -> Result<Self, SymbolError> {
        let field =
            |field: &str| !field.is_empty() && !field.chars().any(|c| c == ' ' || c.is_control());
        if !field(manager) || !field(package) {
            return Err(SymbolError::Field);
        }
        if descriptors.len() > DEEPEST {
            return Err(SymbolError::TooDeep);
        }
        let built = Self {
            manager: manager.to_owned(),
            package: package.to_owned(),
            descriptors,
        };
        let written = built.to_string();
        if written.len() > LONGEST {
            return Err(SymbolError::TooLong);
        }
        match Self::parse(&written)? == built {
            true => Ok(built),
            false => Err(SymbolError::Field),
        }
    }

    /// This symbol with `descriptor` after its own, on the terms of
    /// [`Symbol::new`].
    pub fn child(&self, descriptor: Descriptor) -> Result<Self, SymbolError> {
        let mut descriptors: Vec<Descriptor> = self.descriptors.iter().cloned().collect();
        descriptors.push(descriptor);
        let descriptors = NonEmpty::from_vec(descriptors).ok_or(SymbolError::Empty)?;
        Self::new(&self.manager, &self.package, descriptors)
    }

    fn from_parts(manager: &str, package: &str, descriptors: &str) -> Result<Self, SymbolError> {
        Ok(Self {
            manager: manager.to_owned(),
            package: package.to_owned(),
            descriptors: Reader::new(descriptors).all()?,
        })
    }

    /// The package manager, such as `cargo`.
    #[must_use]
    pub fn manager(&self) -> &str {
        &self.manager
    }

    /// The package the symbol is in.
    #[must_use]
    pub fn package(&self) -> &str {
        &self.package
    }

    /// The descriptors, from the package down to the symbol.
    #[must_use]
    pub const fn descriptors(&self) -> &NonEmpty<Descriptor> {
        &self.descriptors
    }

    /// The symbol's own name: its last descriptor's.
    #[must_use]
    pub fn name(&self) -> &Name {
        self.descriptors.last().name()
    }
}

impl fmt::Display for Symbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} . ", self.manager, self.package)?;
        self.descriptors
            .iter()
            .try_for_each(|descriptor| write!(f, "{descriptor}"))
    }
}

impl fmt::Display for Descriptor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Namespace(name) => write!(f, "{name}/"),
            Self::Type(name) => write!(f, "{name}#"),
            Self::Term(name) => write!(f, "{name}."),
            Self::Method {
                name,
                disambiguator,
            } => match disambiguator {
                Some(disambiguator) => write!(f, "{name}({disambiguator})."),
                None => write!(f, "{name}()."),
            },
            Self::TypeParameter(name) => write!(f, "[{name}]"),
            Self::Parameter(name) => write!(f, "({name})"),
            Self::Meta(name) => write!(f, "{name}:"),
            Self::Macro(name) => write!(f, "{name}!"),
        }
    }
}

impl fmt::Display for Name {
    /// The name as SCIP writes it: as it is where every character is one a
    /// simple name may hold, in backticks with each backtick doubled
    /// otherwise.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0.chars().all(simple) {
            true => f.write_str(&self.0),
            false => write!(f, "`{}`", self.0.replace('`', "``")),
        }
    }
}

/// A namespace of no name as scip-dotnet writes it.
const UNNAMED_NAMESPACE: &str = "``/";

/// Whether a simple SCIP name may hold `character`.
fn simple(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '+' | '-' | '$')
}

/// The first `count` space-separated fields of `written`, the last holding
/// the rest, each checked to be a field: not empty, no control character.
fn fields(written: &str, count: usize) -> Result<Vec<&str>, SymbolError> {
    if written.starts_with("local ") {
        return Err(SymbolError::Local);
    }
    if written.len() > LONGEST {
        return Err(SymbolError::TooLong);
    }
    let fields: Vec<&str> = written.splitn(count, ' ').collect();
    if fields.len() < count {
        return Err(SymbolError::Fields);
    }
    let (descriptors, leading) = fields.split_last().ok_or(SymbolError::Fields)?;
    if leading
        .iter()
        .any(|field| field.is_empty() || field.chars().any(char::is_control))
    {
        return Err(SymbolError::Field);
    }
    if descriptors.is_empty() {
        return Err(SymbolError::Empty);
    }
    Ok(fields)
}

/// Reads descriptors one after another, as SCIP's grammar writes them.
struct Reader<'a> {
    text: &'a str,
    at: usize,
    /// Whether a namespace of no name is passed over, as an indexer's is.
    unnamed_left_out: bool,
}

impl<'a> Reader<'a> {
    const fn new(text: &'a str) -> Self {
        Self {
            text,
            at: 0,
            unnamed_left_out: false,
        }
    }

    const fn from_indexer(text: &'a str) -> Self {
        Self {
            text,
            at: 0,
            unnamed_left_out: true,
        }
    }

    fn all(mut self) -> Result<NonEmpty<Descriptor>, SymbolError> {
        let mut read = Vec::new();
        while self.at < self.text.len() {
            // An escaped name holds a character between its backticks, and
            // one that is a backtick is written as two, so two backticks and
            // a slash are a namespace of no name and nothing else.
            if self.unnamed_left_out && self.text[self.at..].starts_with(UNNAMED_NAMESPACE) {
                self.at += UNNAMED_NAMESPACE.len();
                continue;
            }
            if read.len() == DEEPEST {
                return Err(SymbolError::TooDeep);
            }
            read.push(self.descriptor()?);
        }
        NonEmpty::from_vec(read).ok_or(SymbolError::Empty)
    }

    fn descriptor(&mut self) -> Result<Descriptor, SymbolError> {
        if self.take('[') {
            let name = self.name()?;
            self.expect(']')?;
            return Ok(Descriptor::TypeParameter(name));
        }
        if self.take('(') {
            let name = self.name()?;
            self.expect(')')?;
            return Ok(Descriptor::Parameter(name));
        }
        let name = self.name()?;
        let suffix = self.peek().ok_or(self.stopped())?;
        self.at += suffix.len_utf8();
        match suffix {
            '/' => Ok(Descriptor::Namespace(name)),
            '#' => Ok(Descriptor::Type(name)),
            '.' => Ok(Descriptor::Term(name)),
            ':' => Ok(Descriptor::Meta(name)),
            '!' => Ok(Descriptor::Macro(name)),
            '(' => self.method(name),
            _ => {
                self.at -= suffix.len_utf8();
                Err(self.stopped())
            }
        }
    }

    fn method(&mut self, name: Name) -> Result<Descriptor, SymbolError> {
        let disambiguator = self.simple_name();
        self.expect(')')?;
        self.expect('.')?;
        Ok(Descriptor::Method {
            name,
            disambiguator,
        })
    }

    fn name(&mut self) -> Result<Name, SymbolError> {
        if self.peek() == Some('`') {
            return self.escaped_name();
        }
        self.simple_name().ok_or(self.stopped())
    }

    fn simple_name(&mut self) -> Option<Name> {
        let rest = &self.text[self.at..];
        let length = rest.find(|c| !simple(c)).unwrap_or(rest.len());
        let name = &rest[..length];
        self.at += length;
        (!name.is_empty()).then(|| Name(name.to_owned()))
    }

    fn escaped_name(&mut self) -> Result<Name, SymbolError> {
        let start = self.at;
        self.at += 1;
        let mut name = String::new();
        loop {
            let Some(character) = self.peek() else {
                return Err(self.stopped());
            };
            if character == '`' {
                self.at += 1;
                if !self.take('`') {
                    break;
                }
            } else if character.is_control() {
                return Err(SymbolError::Control { at: self.at });
            } else {
                self.at += character.len_utf8();
            }
            name.push(character);
        }
        match name.is_empty() {
            true => Err(SymbolError::Descriptor { at: start }),
            false => Ok(Name(name)),
        }
    }

    fn peek(&self) -> Option<char> {
        self.text[self.at..].chars().next()
    }

    fn take(&mut self, wanted: char) -> bool {
        let found = self.peek() == Some(wanted);
        if found {
            self.at += wanted.len_utf8();
        }
        found
    }

    fn expect(&mut self, wanted: char) -> Result<(), SymbolError> {
        match self.take(wanted) {
            true => Ok(()),
            false => Err(self.stopped()),
        }
    }

    const fn stopped(&self) -> SymbolError {
        SymbolError::Descriptor { at: self.at }
    }
}

/// Why a symbol could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SymbolError {
    /// A SCIP `local` symbol, which names something only inside one file
    /// and so cannot be an identity.
    Local,
    /// Fewer space-separated fields than the form has.
    Fields,
    /// A field is empty or holds a byte a field may not.
    Field,
    /// In this crate's form, the version field is not `.`.
    Version,
    /// No descriptor after the package.
    Empty,
    /// The descriptors do not read as SCIP writes them.
    Descriptor {
        /// Where reading stopped, in bytes from the start of the descriptors.
        at: usize,
    },
    /// A control character inside an escaped name.
    Control {
        /// Where it is, in bytes from the start of the descriptors.
        at: usize,
    },
    /// Longer than [`LONGEST`] bytes.
    TooLong,
    /// More than [`DEEPEST`] descriptors.
    TooDeep,
}

impl fmt::Display for SymbolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Local => f.write_str("a local symbol names something inside one file only"),
            Self::Fields => f.write_str("the symbol has fewer fields than its form"),
            Self::Field => {
                f.write_str("a field of the symbol is empty or holds a space or control")
            }
            Self::Version => f.write_str("the symbol's version is not `.`"),
            Self::Empty => f.write_str("the symbol has no descriptor"),
            Self::Descriptor { at } => write!(f, "the descriptors stop reading at byte {at}"),
            Self::Control { at } => write!(f, "a name holds a control character at byte {at}"),
            Self::TooLong => write!(f, "the symbol is longer than {LONGEST} bytes"),
            Self::TooDeep => write!(f, "the symbol has more than {DEEPEST} descriptors"),
        }
    }
}

impl std::error::Error for SymbolError {}

#[cfg(test)]
mod tests {
    use super::{DEEPEST, Descriptor, LONGEST, Name, Symbol, SymbolError};
    use crate::non_empty::NonEmpty;

    fn name(written: &str) -> Name {
        Name::new(written).expect("a name with no control character")
    }

    #[test]
    fn a_name_is_anything_but_empty_or_a_control_character() {
        assert_eq!(name("Wrap<T>").as_str(), "Wrap<T>");
        assert_eq!(Name::new(""), Err(SymbolError::Empty));
        assert_eq!(Name::new("a\u{7}b"), Err(SymbolError::Control { at: 1 }));
    }

    #[test]
    fn a_symbol_built_from_parts_prints_and_reads_back_as_itself() {
        let descriptors = NonEmpty::from_vec(vec![
            Descriptor::Namespace(name("read")),
            Descriptor::Type(name("impl")),
            Descriptor::TypeParameter(name("&'a str")),
            Descriptor::TypeParameter(name("From<T>")),
            Descriptor::Method {
                name: name("from"),
                disambiguator: None,
            },
        ])
        .expect("five descriptors");
        let built = Symbol::new("cargo", "probe-pkg", descriptors).expect("a symbol in the form");
        let written = built.to_string();
        assert_eq!(
            written,
            "cargo probe-pkg . read/impl#[`&'a str`][`From<T>`]from()."
        );
        assert_eq!(parsed(&written), built);
        let child = parsed("cargo example . header/")
            .child(Descriptor::Type(name("Header")))
            .expect("one more descriptor");
        assert_eq!(child, parsed("cargo example . header/Header#"));
    }

    #[test]
    fn a_symbol_that_would_not_read_back_is_refused() {
        let one = || NonEmpty::one(Descriptor::Type(name("A")));
        assert_eq!(
            Symbol::new("cargo", "two words", one()),
            Err(SymbolError::Field)
        );
        assert_eq!(Symbol::new("", "example", one()), Err(SymbolError::Field));
        assert_eq!(
            Symbol::new("cargo", "a\u{7}", one()),
            Err(SymbolError::Field)
        );
        let odd = NonEmpty::one(Descriptor::Method {
            name: name("f"),
            disambiguator: Some(name("a b")),
        });
        assert!(Symbol::new("cargo", "example", odd).is_err());
        let deep = NonEmpty::from_vec(vec![Descriptor::Namespace(name("a")); DEEPEST + 1])
            .expect("many descriptors");
        assert_eq!(
            Symbol::new("cargo", "example", deep),
            Err(SymbolError::TooDeep)
        );
        let long = NonEmpty::one(Descriptor::Type(name(&"a".repeat(LONGEST))));
        assert_eq!(
            Symbol::new("cargo", "example", long),
            Err(SymbolError::TooLong)
        );
    }

    fn parsed(written: &str) -> Symbol {
        Symbol::parse(written).expect("the symbol is written in the form")
    }

    fn kinds(symbol: &Symbol) -> Vec<String> {
        symbol
            .descriptors()
            .iter()
            .map(|descriptor| match descriptor {
                Descriptor::Namespace(name) => format!("namespace {}", name.as_str()),
                Descriptor::Type(name) => format!("type {}", name.as_str()),
                Descriptor::Term(name) => format!("term {}", name.as_str()),
                Descriptor::Method {
                    name,
                    disambiguator,
                } => format!(
                    "method {} {}",
                    name.as_str(),
                    disambiguator.as_ref().map_or("", |d| d.as_str())
                ),
                Descriptor::TypeParameter(name) => format!("type parameter {}", name.as_str()),
                Descriptor::Parameter(name) => format!("parameter {}", name.as_str()),
                Descriptor::Meta(name) => format!("meta {}", name.as_str()),
                Descriptor::Macro(name) => format!("macro {}", name.as_str()),
            })
            .collect()
    }

    #[test]
    fn a_symbol_reads_as_its_package_and_descriptors() {
        let symbol = parsed("cargo example . header/read().");
        assert_eq!(symbol.manager(), "cargo");
        assert_eq!(symbol.package(), "example");
        assert_eq!(kinds(&symbol), ["namespace header", "method read "]);
        assert_eq!(symbol.name().as_str(), "read");
        assert_eq!(symbol.to_string(), "cargo example . header/read().");
    }

    #[test]
    fn a_methods_identity_names_its_type_and_reads_back_to_itself() {
        let written = "cargo example . header/Header#read().";
        let method = parsed(written);
        assert_eq!(
            kinds(&method),
            ["namespace header", "type Header", "method read "]
        );
        assert_eq!(parsed(&method.to_string()), method);
        assert_eq!(method.to_string(), written);
    }

    #[test]
    fn every_kind_of_descriptor_is_read() {
        let symbol = parsed("cargo example . a/Header#[T]read(+1).(path)LIMIT.meta:emit!");
        assert_eq!(
            kinds(&symbol),
            [
                "namespace a",
                "type Header",
                "type parameter T",
                "method read +1",
                "parameter path",
                "term LIMIT",
                "meta meta",
                "macro emit",
            ]
        );
        assert_eq!(
            symbol.to_string(),
            "cargo example . a/Header#[T]read(+1).(path)LIMIT.meta:emit!"
        );
    }

    #[test]
    fn a_name_with_other_characters_is_escaped_in_backticks() {
        let symbol = parsed("cargo example . `a b`/`x``y`#`é`.");
        assert_eq!(kinds(&symbol), ["namespace a b", "type x`y", "term é"]);
        assert_eq!(symbol.to_string(), "cargo example . `a b`/`x``y`#`é`.");
    }

    #[test]
    fn a_name_escaped_without_need_is_the_plain_name() {
        assert_eq!(
            parsed("cargo example . `read`()."),
            parsed("cargo example . read().")
        );
        assert_eq!(
            parsed("cargo example . `read`().").to_string(),
            "cargo example . read()."
        );
    }

    #[test]
    fn an_indexers_symbol_leaves_its_scheme_and_version_out() {
        let from_indexer = Symbol::from_scip("rust-analyzer cargo example 0.4.1 header/read().")
            .expect("an indexer's symbol");
        assert_eq!(from_indexer, parsed("cargo example . header/read()."));
        let other = Symbol::from_scip("syntax cargo example 0.5.0 header/read().")
            .expect("another reader's symbol");
        assert_eq!(other, from_indexer);
    }

    #[test]
    fn a_namespace_of_no_name_from_an_indexer_is_left_out_and_refused_anywhere_else() {
        let global = Symbol::from_scip("scip-dotnet nuget . . ``/Helper#Run().")
            .expect("scip-dotnet's global namespace");
        assert_eq!(global, parsed("nuget . . Helper#Run()."));
        assert_eq!(
            Symbol::from_scip("scip-dotnet nuget . . a/``/B#").expect("one in the middle"),
            parsed("nuget . . a/B#")
        );
        assert_eq!(
            Symbol::from_scip("scip-dotnet nuget . . ``/"),
            Err(SymbolError::Empty),
            "nothing is left of it"
        );
        assert_eq!(
            Symbol::from_scip("scip-dotnet nuget . . ```a`/B#").expect("a backtick opening a name"),
            Symbol::new(
                "nuget",
                ".",
                NonEmpty::from_vec(vec![
                    Descriptor::Namespace(name("`a")),
                    Descriptor::Type(name("B")),
                ])
                .expect("two descriptors")
            )
            .expect("a symbol")
        );
        assert_eq!(
            Symbol::parse("nuget . . ``/Helper#"),
            Err(SymbolError::Descriptor { at: 0 })
        );
    }

    #[test]
    fn a_local_symbol_is_refused() {
        assert_eq!(Symbol::from_scip("local 12"), Err(SymbolError::Local));
        assert_eq!(Symbol::parse("local 12"), Err(SymbolError::Local));
    }

    #[test]
    fn a_symbol_missing_a_field_or_with_a_version_is_refused() {
        assert_eq!(Symbol::parse("cargo example"), Err(SymbolError::Fields));
        assert_eq!(Symbol::parse("cargo example ."), Err(SymbolError::Fields));
        assert_eq!(
            Symbol::parse("cargo example 0.4.1 header/read()."),
            Err(SymbolError::Version)
        );
        assert_eq!(Symbol::parse("cargo example . "), Err(SymbolError::Empty));
        assert_eq!(
            Symbol::parse("cargo  example . a/"),
            Err(SymbolError::Field)
        );
        assert_eq!(
            Symbol::from_scip("rust-analyzer cargo example"),
            Err(SymbolError::Fields)
        );
    }

    #[test]
    fn descriptors_that_do_not_read_are_refused_where_they_stop() {
        for (descriptors, at) in [
            ("header", 6),
            ("header/read(", 12),
            ("header/read(x", 13),
            ("header/read(x)", 14),
            ("`open/", 6),
            ("[T", 2),
            ("(p", 2),
            ("a/ b/", 2),
            ("a/@", 2),
            ("()", 1),
        ] {
            assert_eq!(
                Symbol::parse(&format!("cargo example . {descriptors}")),
                Err(SymbolError::Descriptor { at }),
                "{descriptors}"
            );
        }
    }

    #[test]
    fn a_control_character_in_an_escaped_name_is_refused() {
        assert_eq!(
            Symbol::parse("cargo example . a/`x\u{1b}`#"),
            Err(SymbolError::Control { at: 4 })
        );
        assert_eq!(
            Symbol::parse("cargo example\u{1b} . a/"),
            Err(SymbolError::Field)
        );
    }

    #[test]
    fn a_symbol_past_its_bounds_is_refused() {
        let long = format!("cargo example . {}/", "a".repeat(LONGEST));
        assert_eq!(Symbol::parse(&long), Err(SymbolError::TooLong));
        let deep = format!("cargo example . {}", "a/".repeat(DEEPEST + 1));
        assert_eq!(Symbol::parse(&deep), Err(SymbolError::TooDeep));
        let deepest = format!("cargo example . {}", "a/".repeat(DEEPEST));
        assert!(Symbol::parse(&deepest).is_ok());
    }

    #[test]
    fn any_symbol_printed_reads_back_as_itself() {
        let names = ["a", "read", "x_1", "+1", "a b", "x`y", "é", "$"];
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = move |bound: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            usize::try_from(seed % bound as u64).expect("a small bound fits")
        };
        for _ in 0..2_000 {
            let depth = next(6) + 1;
            let mut written = String::from("cargo example . ");
            for _ in 0..depth {
                let name = names[next(names.len())];
                let shown = match name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_+-$".contains(c))
                {
                    true => name.to_owned(),
                    false => format!("`{}`", name.replace('`', "``")),
                };
                let suffix = ["/", "#", ".", ":", "!", "().", "(+1)."][next(7)];
                written.push_str(&match next(8) {
                    0 => format!("[{shown}]"),
                    1 => format!("({shown})"),
                    _ => format!("{shown}{suffix}"),
                });
            }
            let symbol = Symbol::parse(&written).expect("every generated symbol is in the form");
            assert_eq!(symbol.to_string(), written);
            assert_eq!(Symbol::parse(&symbol.to_string()), Ok(symbol));
        }
    }
}
