// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! A use of a name, read from the text alone, and the paths it may name.

use niobe_logos_core::link::LinkKind;
use niobe_logos_core::{Label, Symbol};

/// One use of a name a file makes, with the paths it may name in the order
/// they are tried. A path is worked out from the file's imports and scope,
/// never from a compiler, so the part it reaches is a guess.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub(crate) from: Option<Symbol>,
    pub(crate) kind: LinkKind,
    pub(crate) line: usize,
    pub(crate) candidates: Vec<Candidate>,
    pub(crate) brings: Brings,
}

/// What an import brings into scope, where that is not what its path ends
/// with: what a path through the module it is written in can then name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Brings {
    /// The path's last name, under that name; what any use but an import
    /// carries too, which brings nothing in.
    #[default]
    LastName,
    /// The path's last name, under this one.
    Renamed(String),
    /// Every name of the module the path names.
    Everything,
}

impl Reference {
    /// The part the use is in; `None` where it is in no part of the file.
    #[must_use]
    pub const fn from(&self) -> Option<&Symbol> {
        self.from.as_ref()
    }

    /// What the use does: calls, references or imports the name.
    #[must_use]
    pub const fn kind(&self) -> LinkKind {
        self.kind
    }

    /// The line the use is on, counted from 1.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// The paths the name may stand for, the likeliest first.
    #[must_use]
    pub fn candidates(&self) -> &[Candidate] {
        &self.candidates
    }
}

/// A path a name may stand for, and the rule that gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub(crate) path: Path,
    pub(crate) rule: Rule,
}

impl Candidate {
    /// The path from a crate's root.
    #[must_use]
    pub const fn path(&self) -> &Path {
        &self.path
    }

    /// The rule the path was worked out by.
    #[must_use]
    pub const fn rule(&self) -> Rule {
        self.rule
    }
}

/// A path from the root of a crate: this one, or another by the name its
/// library is written with in a path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Path {
    pub(crate) root: Root,
    pub(crate) segments: Vec<String>,
}

impl Path {
    /// The crate the path starts at.
    #[must_use]
    pub const fn root(&self) -> &Root {
        &self.root
    }

    /// The names from that crate's root down, the crate itself left out.
    #[must_use]
    pub fn segments(&self) -> &[String] {
        &self.segments
    }
}

/// The crate a path starts at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Root {
    /// The crate the file is in.
    This,
    /// Another crate, by the name a path writes it with.
    Other(String),
    /// The folder of the file the use is written in: a module's import
    /// written from `./` or `../`, its segments the folders and the file
    /// as written, `..` among them, which names a file rather than a part.
    Folder,
    /// Nothing the text says: a module's import written neither from `./`
    /// nor `../`, its segments the specifier's parts as written — `$lib`,
    /// `ui`, `button.svelte` — which an alias the repository's configuration
    /// sets or a workspace package's name may make a file of the
    /// repository's, and which otherwise names a package from outside it.
    Specifier,
}

/// The rule a path was worked out by from the text, which is what a guessed
/// use is labelled with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rule {
    /// What a `use` declaration names.
    UseDeclaration,
    /// A name a `use` declaration brought into scope.
    ImportedName,
    /// A name found in a module a glob `use` brings in.
    GlobImport,
    /// A name declared in the module the use is in.
    SameModule,
    /// A path written from `crate::`, `self::` or `super::`.
    CratePath,
    /// A path whose first name is another crate's.
    OtherCrate,
    /// `Type::method` reaching the method of an impl block of a type of
    /// that name, an inherent one before a trait's, as Rust's lookup does;
    /// in Swift, Objective-C and PHP a call written on a name reaching a
    /// method of the type of that name, as a PHP `new` reaches its
    /// constructor.
    TypeAndMethod,
    /// What a Python `import` or `from … import` statement names.
    ImportStatement,
    /// A name defined in a function around the use, or in the class body
    /// the use is written in, as Python looks a name up.
    EnclosingScope,
    /// `self.name` in a method, reaching what the method's class defines
    /// by that name, as Swift's `self.name(…)`, Objective-C's
    /// `[self name]` and PHP's `$this->name(…)` reach a method of their
    /// own type.
    SelfAttribute,
    /// A name a module imports, reached through that module: as a Python
    /// `__init__.py` or a Rust `pub use` re-exports it.
    ReExport,
    /// The file a module's import names by its path from the importing
    /// file's folder, as a bundler finds it: what a compiler that does not
    /// read the file, such as a Vue component's, leaves unjoined.
    ImportPath,
    /// A name another JVM language's compiler gives a declaration, read
    /// from how Java compiled without that language's classes guesses it:
    /// a Kotlin function called from Java, which javac names as a type of
    /// the function's name.
    JvmName,
    /// An HTTP route one file requests, reaching the handler another
    /// serves it with by its path, written whole in both.
    HttpPath,
    /// A Java or Kotlin `native` method, reaching the function another
    /// language implements it with by the name JNI looks it up by,
    /// `Java_shapes_Native_area`.
    JniName,
    /// A use of code a generator wrote from a schema, reaching the part of
    /// the schema the generator named it after, or the schema itself.
    GeneratedFrom,
    /// The file a module's import names through an alias: a `paths` entry
    /// of the nearest `tsconfig.json` or `jsconfig.json`, or the one a
    /// framework sets by default, SvelteKit's `$lib` or Nuxt's `~`.
    ImportAlias,
    /// The file a module's import names by the name of a package of the
    /// repository's workspace, read from the `package.json` naming it.
    WorkspacePackage,
    /// A name a function's body writes that its parameter of that name
    /// binds, read without the scopes a `let` or a closure opens inside it.
    ParameterName,
    /// A call reaching the one function of the language's files that is
    /// called as it is written, whatever value it is called on: by its
    /// name and argument labels in Swift, its selector in Objective-C and
    /// its name with case ignored in PHP.
    CalledName,
}

impl Rule {
    /// Every rule, for a test to hold each label to [`Label::new`].
    pub const ALL: [Self; 20] = [
        Self::UseDeclaration,
        Self::ImportedName,
        Self::GlobImport,
        Self::SameModule,
        Self::CratePath,
        Self::OtherCrate,
        Self::TypeAndMethod,
        Self::ImportStatement,
        Self::EnclosingScope,
        Self::SelfAttribute,
        Self::ReExport,
        Self::ImportPath,
        Self::JvmName,
        Self::HttpPath,
        Self::JniName,
        Self::GeneratedFrom,
        Self::ImportAlias,
        Self::WorkspacePackage,
        Self::ParameterName,
        Self::CalledName,
    ];

    /// The words the rule is shown by.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::UseDeclaration => "use-declaration",
            Self::ImportedName => "imported-name",
            Self::GlobImport => "glob-import",
            Self::SameModule => "same-module",
            Self::CratePath => "crate-path",
            Self::OtherCrate => "other-crate",
            Self::TypeAndMethod => "type-and-method",
            Self::ImportStatement => "import-statement",
            Self::EnclosingScope => "enclosing-scope",
            Self::SelfAttribute => "self-attribute",
            Self::ReExport => "re-export",
            Self::ImportPath => "import-path",
            Self::JvmName => "jvm-name",
            Self::HttpPath => "http-path",
            Self::JniName => "jni-name",
            Self::GeneratedFrom => "generated-from",
            Self::ImportAlias => "import-alias",
            Self::WorkspacePackage => "workspace-package",
            Self::ParameterName => "parameter-name",
            Self::CalledName => "called-name",
        }
    }

    /// The rule's name as a label, which every rule's name is.
    #[must_use]
    pub fn label(self) -> Option<Label> {
        Label::new(self.name()).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rules_name_is_a_label() {
        for rule in Rule::ALL {
            assert_eq!(
                rule.label().map(|label| label.as_str().to_owned()),
                Some(rule.name().to_owned())
            );
        }
    }
}
