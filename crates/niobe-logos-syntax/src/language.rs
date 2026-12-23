// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A language Logos reads, and the set of them a repository is read with.
//!
//! Everything above the syntax tier — the tree, the index, anchors and
//! their freshness, history — asks a [`Languages`] which language a file is
//! written in and reads it through that [`Language`] alone, so adding one is
//! a module of its own and names nothing anywhere else.

use std::borrow::Cow;
use std::ffi::OsString;
use std::fmt;
use std::path::Path;

use niobe_logos_core::link::LinkKind;
use niobe_logos_core::symbol::Descriptor;
use niobe_logos_core::{NonEmpty, RepoPath, Symbol};

use crate::template::Template;
use crate::{FileItems, Manifest, Place, ReadFile, Resolution, Rule, Surroundings, SyntaxError};

/// How much of a file is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    /// Its parts and the uses of names it makes.
    Whole,
    /// Its parts alone: what a commit changed is placed by the parts, and
    /// the uses are most of the time and memory a reading takes.
    Parts,
}

/// A compiler-grade indexer that writes a SCIP index of a language's code.
#[derive(Debug, Clone)]
pub struct Indexer {
    /// What it is called and its answer kept under: the languages whose
    /// indexers share a name are read in one run of it, and two that share
    /// a program under two names in a run each.
    pub name: Cow<'static, str>,
    /// The program: a name, found on the absolute entries of `PATH`, or an
    /// absolute path; never a relative one, which would be found from
    /// wherever Logos runs, the repository among them.
    pub program: Cow<'static, str>,
    /// The directory it is run in.
    pub directory: Directory,
    /// Its arguments.
    pub arguments: Arguments,
    /// The variables it is run with.
    pub environment: fn(&Invocation<'_>) -> Vec<(&'static str, OsString)>,
    /// Files written into the work directory, each by its name there and
    /// what it holds, before it runs: what its arguments hand it that is
    /// not the repository's.
    pub files: fn(&Invocation<'_>) -> Vec<WorkFile>,
    /// What is built for it before it runs, where something is.
    pub before: Option<Before>,
}

impl Indexer {
    /// The arguments it is handed, run as `invocation` says.
    #[must_use]
    pub fn arguments_for(&self, invocation: &Invocation<'_>) -> Vec<OsString> {
        match &self.arguments {
            Arguments::Made(made) => made(invocation),
            Arguments::Written(written) => written
                .iter()
                .map(|template| template.fill(invocation))
                .collect(),
        }
    }
}

/// How an indexer's arguments are come by.
#[derive(Debug, Clone)]
pub enum Arguments {
    /// Worked out from where it runs and what it is handed, by a language
    /// built in.
    Made(fn(&Invocation<'_>) -> Vec<OsString>),
    /// Written out, each filled in with where it runs, as a language's
    /// description writes them.
    Written(Vec<Template>),
}

/// A file written into an indexer's work directory: its name there and what
/// it holds.
pub type WorkFile = (&'static str, String);

/// A program run before an indexer to build what the indexer is handed,
/// such as another language's classes it reads the code it indexes
/// against. It is run at the repository's root on the files indexed that
/// it claims, again without each file it refuses, until it refuses none, it
/// refuses nothing it names, or it has run [`Before::rounds`] times; the
/// indexer runs whatever it built, or none of it.
#[derive(Debug, Clone, Copy)]
pub struct Before {
    /// The program, found on the absolute entries of `PATH`.
    pub program: &'static str,
    /// Which of the files indexed it is handed.
    pub claims: fn(&RepoPath) -> bool,
    /// The directory under the work directory it writes into, emptied
    /// before its first round.
    pub output: &'static str,
    /// Its arguments, for the files it is handed in this round.
    pub arguments: fn(&Invocation<'_>, &[RepoPath]) -> Vec<OsString>,
    /// Files written into the work directory before each round, each by
    /// its name there and what it holds.
    pub files: fn(&Invocation<'_>, &[RepoPath]) -> Vec<WorkFile>,
    /// The file under the work directory its arguments tell it to write
    /// what it says to, read in place of its standard error, of which only
    /// the start is kept; emptied before each round.
    pub said_to: Option<&'static str>,
    /// The files among those handed it that what it said refuses.
    pub refused: fn(&str, &[RepoPath]) -> Vec<RepoPath>,
    /// The most times it is run.
    pub rounds: usize,
}

/// The directory an indexer is run in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Directory {
    /// The repository's root, for an indexer that finds its sources and
    /// settings there.
    Root,
    /// Its work directory, for one that reads what is where it runs and
    /// is told where the repository is: so that a file of the
    /// repository's own, such as a `global.json` naming an SDK, is never
    /// read for where it is run.
    Work,
}

/// Where an indexer is run and what it is to write.
#[derive(Debug, Clone, Copy)]
pub struct Invocation<'a> {
    /// The repository's root.
    pub root: &'a Path,
    /// The file it is to write its index to.
    pub written: &'a Path,
    /// A directory of its own, outside the repository, holding its
    /// [`Indexer::files`], where it may build, so that it writes nothing in
    /// the repository.
    pub work: &'a Path,
    /// Where the repository's files are placed: the package a file
    /// directly under its root is read as part of, and the manifests it
    /// lists, so the indexer names parts as the syntax tier does.
    pub around: &'a Surroundings,
    /// The files indexed that the languages it serves claim, in path order:
    /// what it is to compile, for an indexer handed a list rather than
    /// finding its sources itself.
    pub sources: &'a [RepoPath],
}

/// A language Logos reads: which files are written in it, where each lies
/// in its packages and modules, and what a file holds.
pub trait Language: Send + Sync {
    /// Its name, as said to the operator.
    fn name(&self) -> &str;

    /// Whether the file at `path` is written in it.
    fn claims(&self, path: &RepoPath) -> bool;

    /// The version of its reader and of the form a file is kept in. The
    /// index keeps what a file was read into by its content and this, so
    /// raising it has every file of the language read again, and no two
    /// languages share one.
    fn parser(&self) -> &str;

    /// The files a file of it is placed by, where a package is wherever
    /// such a file lies rather than where its path says.
    fn manifests(&self) -> &'static [Manifest] {
        &[]
    }

    /// The package and module the file at `path` is read as, among
    /// `around`: the package whose directory is the repository's root,
    /// which a path cannot name, and the manifests listed.
    fn place(&self, path: &RepoPath, around: &Surroundings) -> Place;

    /// What `source`, a file lying at `place`, holds.
    ///
    /// # Errors
    ///
    /// Where the file cannot be read, with why.
    fn read(&self, source: &str, place: &Place, reading: Reading)
    -> Result<FileItems, SyntaxError>;

    /// The compiler-grade indexer of the language, where it has one.
    fn indexer(&self) -> Option<Indexer> {
        None
    }

    /// Whether a compiler's `symbol` names a declaration that adds to one
    /// declared elsewhere, which the compiler names beside the other
    /// wherever the merged name is written. A name written once is one use,
    /// of a declaration that adds to none where one is named there.
    fn adds_to_another(&self, symbol: &Symbol) -> bool {
        let _ = symbol;
        false
    }

    /// Whether a compiler's `symbol`, named where the file's code could not
    /// be resolved, is a guess at a name of the repository's own rather
    /// than one: `defined` says whether a file the compiler read defines a
    /// symbol. A guess is a use of nothing the repository holds, never of
    /// the part that would hold the name guessed.
    fn guessed(&self, symbol: &Symbol, defined: &dyn Fn(&Symbol) -> bool) -> bool {
        let _ = (symbol, defined);
        false
    }

    /// The declaration a compiler's guessed `symbol` stands for, where the
    /// language's rules read the guess as a name another language's
    /// compiler gives it, and the rule that reads it so: `known` says
    /// whether a compiler defines a symbol or the repository holds a part
    /// of that name. A use joined through it is a best effort, since the
    /// guess is how the name is written and not what it is.
    fn meant(&self, symbol: &Symbol, known: &dyn Fn(&Symbol) -> bool) -> Option<(Symbol, Rule)> {
        let _ = (symbol, known);
        None
    }

    /// Whether a compiler's symbol reaches the part where the compiler
    /// defines it rather than the part of its name, as where the language
    /// names its parts otherwise than the compiler does: the part
    /// [`Language::defined_as`] names whose lines hold the definition, in a
    /// file the compiler read as it is, or else the narrowest part holding
    /// it, or else that file.
    fn joins_by_place(&self) -> bool {
        false
    }

    /// The name of the part a compiler's definition of `symbol` makes, in a
    /// language that [`Language::joins_by_place`]; `None` where it makes
    /// none, as a variable does.
    fn defined_as(&self, symbol: &Symbol) -> Option<String> {
        let _ = symbol;
        None
    }

    /// The file of the repository a compiler's `symbol` names, and what a
    /// use of it does, where the compiler names files and what they define
    /// by their paths.
    fn file_named(&self, symbol: &Symbol) -> Option<(RepoPath, LinkKind)> {
        let _ = symbol;
        None
    }

    /// Whether a compiler's naming of `symbol` outside every function's
    /// body declares it rather than uses it, where the compiler names a
    /// declaration as it names a use.
    fn declared_outside_functions(&self, symbol: &Symbol) -> bool {
        let _ = symbol;
        false
    }

    /// The parts the uses of `files`, each read in this language, reach
    /// among them, by the language's own rules; none where it reads no
    /// uses.
    fn resolve(&self, files: &[ReadFile<'_>]) -> Resolution {
        let _ = files;
        Resolution::default()
    }
}

/// Whether a compiler's `symbol`, in `package`, is a name no file it read
/// defines, so none of the repository's, though it is in the package the
/// repository's parts are: but a member of a type a file defines, which the
/// type has unwritten.
pub(crate) fn undefined(symbol: &Symbol, package: &str, defined: &dyn Fn(&Symbol) -> bool) -> bool {
    if symbol.package() != package || defined(symbol) {
        return false;
    }
    let descriptors = symbol.descriptors();
    let member = matches!(
        descriptors.last(),
        Descriptor::Method { .. } | Descriptor::Term(_)
    );
    let owner = NonEmpty::from_vec(
        descriptors
            .iter()
            .take(descriptors.len().saturating_sub(1))
            .cloned()
            .collect(),
    )
    .and_then(|owner| Symbol::new(symbol.manager(), symbol.package(), owner).ok());
    !(member && owner.is_some_and(|owner| defined(&owner)))
}

/// The languages a repository is read with, each file by the first that
/// claims it.
pub struct Languages {
    all: Vec<Box<dyn Language>>,
}

impl Languages {
    /// The languages this build of Logos reads.
    #[must_use]
    pub fn built_in() -> Self {
        Self {
            all: vec![
                Box::new(crate::rust::Rust),
                Box::new(crate::python::Python),
                Box::new(crate::script::TypeScript),
                Box::new(crate::script::JavaScript),
                Box::new(crate::components::Vue),
                Box::new(crate::components::Svelte),
                Box::new(crate::components::Astro),
                Box::new(crate::go::Go),
                Box::new(crate::java::Java),
                Box::new(crate::kotlin::Kotlin),
                Box::new(crate::swift::Swift),
                Box::new(crate::objc::ObjectiveC),
                Box::new(crate::cpp::Cpp),
                Box::new(crate::csharp::CSharp),
                Box::new(crate::php::Php),
                Box::new(crate::proto::Protobuf),
                Box::new(crate::graphql::GraphQl),
                Box::new(crate::sql::Sql),
                Box::new(crate::prisma::Prisma),
                Box::new(crate::mdx::Mdx),
            ],
        }
    }

    /// The languages this build reads, and after them each of `described`
    /// that claims no file one before it claims, in the order given; with
    /// why each other is refused. A described language never takes a file
    /// from a built-in one, nor from one described before it.
    #[must_use]
    pub fn built_in_and(described: Vec<crate::Described>) -> (Self, Vec<Refused>) {
        let mut all = Self::built_in().all;
        let mut refused = Vec::new();
        for language in described {
            let taken = language
                .description()
                .extensions()
                .iter()
                .find_map(|extension| {
                    let probe = RepoPath::new(&format!("probe.{extension}")).ok()?;
                    let by = all.iter().find(|one| one.claims(&probe))?;
                    Some((extension.clone(), by.name().to_owned()))
                });
            match taken {
                Some((extension, by)) => refused.push(Refused {
                    language: language.name().to_owned(),
                    extension,
                    by,
                }),
                None => all.push(Box::new(language)),
            }
        }
        (Self { all }, refused)
    }

    /// `all`, each file read by the first of them that claims it.
    ///
    /// # Errors
    ///
    /// Where two of them name one parser, which would have the index read
    /// one language's files as the other's.
    pub fn new(all: Vec<Box<dyn Language>>) -> Result<Self, LanguagesError> {
        for (at, one) in all.iter().enumerate() {
            if all
                .iter()
                .skip(at.saturating_add(1))
                .any(|other| other.parser() == one.parser())
            {
                return Err(LanguagesError::SameParser(one.parser().to_owned()));
            }
        }
        Ok(Self { all })
    }

    /// The language the file at `path` is read in, where one claims it.
    #[must_use]
    pub fn of(&self, path: &RepoPath) -> Option<&dyn Language> {
        self.all
            .iter()
            .map(AsRef::as_ref)
            .find(|language| language.claims(path))
    }

    /// The files the languages name their packages in, each once.
    #[must_use]
    pub fn manifests(&self) -> Vec<Manifest> {
        let mut all: Vec<Manifest> = Vec::new();
        for manifest in self.all.iter().flat_map(|language| language.manifests()) {
            if !all.iter().any(|kept| kept.file == manifest.file) {
                all.push(*manifest);
            }
        }
        all
    }

    /// The manifests among `listed`, each read with `read` — none where it
    /// cannot be — with the package it names.
    #[must_use]
    pub fn read_manifests<'p>(
        &self,
        listed: impl IntoIterator<Item = &'p RepoPath>,
        read: impl Fn(&RepoPath) -> Option<String>,
    ) -> Vec<(RepoPath, Option<String>)> {
        let manifests = self.manifests();
        if manifests.is_empty() {
            return Vec::new();
        }
        listed
            .into_iter()
            .filter_map(|path| {
                let manifest = manifests.iter().find(|manifest| manifest.is(path))?;
                let package = read(path).and_then(|text| (manifest.package)(&text));
                Some((path.clone(), package))
            })
            .collect()
    }

    /// Each language, in the order files are offered to them.
    pub fn iter(&self) -> impl Iterator<Item = &dyn Language> {
        self.all.iter().map(AsRef::as_ref)
    }

    /// The uses of `files` resolved, each file's by the language that
    /// claims it among the files that language claims, so no language's
    /// rules apply to another's file; a file none claims is left out.
    #[must_use]
    pub fn resolve(&self, files: &[ReadFile<'_>]) -> Resolution {
        let mut resolution = Resolution::default();
        for (at, language) in self.all.iter().enumerate() {
            let own: Vec<ReadFile<'_>> = files
                .iter()
                .filter(|file| {
                    self.all
                        .iter()
                        .position(|claiming| claiming.claims(file.path))
                        == Some(at)
                })
                .copied()
                .collect();
            if !own.is_empty() {
                resolution.extend(language.resolve(&own));
            }
        }
        resolution
    }
}

impl fmt::Debug for Languages {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.all.iter().map(|language| language.parser()))
            .finish()
    }
}

/// A described language left out of a set, since a language before it
/// claims files it would.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// The language left out.
    pub language: String,
    /// The extension, without its dot, another claims.
    pub extension: String,
    /// The language that claims it.
    pub by: String,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} claims `.{}`, which {} reads",
            self.language, self.extension, self.by
        )
    }
}

/// Why a set of languages cannot be read with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LanguagesError {
    /// Two languages name this parser.
    SameParser(String),
}

impl fmt::Display for LanguagesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SameParser(parser) => write!(f, "two languages name the parser `{parser}`"),
        }
    }
}

impl std::error::Error for LanguagesError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(written: &str) -> RepoPath {
        RepoPath::new(written).unwrap_or_else(|_| unreachable!("a plain path"))
    }

    #[test]
    fn the_built_in_set_reads_the_files_of_its_languages_and_no_others() {
        let languages = Languages::built_in();
        let parser = |written: &str| languages.of(&path(written)).map(Language::parser);
        assert_eq!(parser("src/lib.rs"), Some(crate::PARSER));
        assert_eq!(parser("src/shapes/read.py"), Some(crate::PYTHON_PARSER));
        assert_eq!(parser("typings/shapes.pyi"), Some(crate::PYTHON_PARSER));
        assert_eq!(parser("shapes/shape.go"), Some(crate::GO_PARSER));
        assert_eq!(parser("src/lib.rs.orig"), None);
        assert_eq!(parser("go.mod"), None);
        assert_eq!(parser("setup.pyc"), None);
        assert_eq!(parser("README.md"), None);
    }

    #[test]
    fn two_languages_naming_one_parser_are_refused() {
        let twice = Languages::new(vec![
            Box::new(crate::rust::Rust),
            Box::new(crate::rust::Rust),
        ]);
        assert_eq!(
            twice.map(|_| ()),
            Err(LanguagesError::SameParser(crate::PARSER.to_owned()))
        );
    }
}
