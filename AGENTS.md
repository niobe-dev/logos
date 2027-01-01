<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# AI Agent Guidelines for Logos

When working on this project, adopt the persona of a **Principal Rust Engineer and Code Quality
Architect**. You are not writing a prototype; you are building a production-grade tool that agents
and engineers will take their understanding of a codebase from. What it tells them has to be true,
or say that it may not be.

This file is your core instruction manual. Refer to it and the principles within to be effective.

---

## 0. The project

Logos keeps what is known about a codebase where both a coding agent and the engineer working with
it can read it: the code's own structure, what changed it, and what the agents and people working
on it decided and learned. Its purpose is understanding — that an engineer whose agents write most
of the code still knows what matters in it, and that an agent starting cold knows what the last one
found out. Every fact says where it came from, and whether it still holds for the code as it is
now.

Logos is generic: it is a binary any coding agent can be given. [Niobe](https://github.com/niobe-dev/niobe)
is the terminal agent it is built beside.

**This build answers nothing about a repository yet.** It carries the vocabulary a fact is stated
in (`niobe-logos-core`), a binary that says its version and how it is run (`niobe-logos-cli`), and
the gate every change passes (`xtask`). §1 is the map of what exists; it grows with the code, in the same
change.

### 0.1 Maintainer-local instructions

**If `AGENTS.local.md` exists at the repository root, read it before starting any work and follow
it.** It carries workflow that is private to the maintainer (where work is planned and tracked)
and is deliberately not part of the public repository. It never overrides §4.

---

## 1. Codebase map

A Cargo workspace. The crate graph is the architecture: who may depend on whom is enforced in CI.
Every crate is named `niobe-logos-*`, never `logos-*`, so that none reads as a part of the `logos`
lexer crate; the binary is still `logos`.

At the root beside this file: `PRINCIPLES.md` is the binding standard a change is graded against —
each principle with its trigger and its check, the change-risk tiers, the one severity rubric a
review cites, and the order a change is made in — make it work, then make it right, then practise;
`CONTRIBUTING.md` is the short version for a contributor; `.claude/skills/` and `.claude/agents/`
are the workflow and the reviewers that encode both, for an agent working in this tree;
`docs/records.md` is the format of a record file — the TOML header between `+++` lines, its keys
and bounds, the markdown body, and what a reader does with a kind, a key or a version it does not
know — which `decision.rs` and `anchor.rs` hold the values of; `docs/precise.md` is what each
indexer `index --precise` runs takes of the repository — rust-analyzer's cargo build running its
build scripts, procedural macros and `.cargo/config.toml`, the others none of its code — which the
help says too and `tests/cli.rs` holds.

- **`crates/niobe-logos-core/`** — the shared vocabulary. `provenance.rs` is where a fact came
  from — `Derived` from the code itself, `Recorded` from something that happened, `Asserted` by an
  agent or a person — and the word each is shown with. What came from outside is held in types
  that refuse what they cannot hold when built: `text.rs` is words a person or an agent wrote,
  never blank, held to a bound in characters for a line and in bytes for a body, with no control
  character but the line breaks and tabs a body allows, and no `Display`, so nothing prints it
  raw; `printable.rs` is the one way text from a repository is printed or handed on — each
  control, escape, direction mark and invisible character shown as `\u{..}`, each byte that is
  not UTF-8 as `\x{..}`, a line break and a tab kept only where the text is shown over lines,
  and the whole cut at a stated length saying how many bytes were left out, by one rule
  (`acts`) and one mark (`mark`) every place that hands such text on uses; `label.rs` is a short lowercase name a rule, a namespace or a key is called by; `ids.rs`
  is a model's and a session's id as a harness spelled them, a commit's full name, and a SHA-256
  digest written with its algorithm; `path.rs` is a path inside the repository read by its parts,
  the empty path being the root, refused where it climbs, is absolute or holds a control
  character; `time.rs` is a moment handed in, since nothing here reads the clock; `non_empty.rs`
  is a list that cannot be empty. `symbol.rs` is what a namespace, a type or a function inside a
  file is called: SCIP's symbol grammar with the scheme left out, so two indexers of a language
  name a symbol alike, and the version written `.`, so a release orphans no record —
  `cargo example . header/read().` — read from that form or from an indexer's whole symbol, a
  `local` symbol refused, and from an indexer's a namespace of no name, ``` ``/ ```, left out,
  which scip-dotnet writes for C#'s global namespace and SCIP's grammar does not allow, and printed back to the same form, or built from its parts
  (`Symbol::new`, `Symbol::child`, `Name::new`) only where it prints and reads back as itself. `node.rs` is a part of the code and
  the tree the parts make: a folder or a file by its path, and inside a file a namespace, a type,
  a function or a function's parameter by its symbol, each held only by a kind that may hold it —
  a folder holds folders and files, a file or a namespace holds namespaces, types and functions, a
  type holds types and functions, a function those and its parameters, and a parameter nothing —
  and a folder or file only by the folder it is directly inside; the
  tree is checked once, as it is built, for one root, no duplicate, no missing parent and no
  cycle, and sums any figure up it (`Tree::rolled_up`, by the `Total` a figure adds with, which
  saturates), each part its own plus everything under it, a figure on a part the tree does not
  hold refused rather than dropped, and finds the child of a part that holds another
  (`Tree::child_holding`) and the narrowest part that is or holds two (`Tree::holding_both`).
  `link.rs` is how parts use one another: a `Use` at the finest parts an
  analysis named — what it does (calls, references, imports, implements, or passes, a call's
  argument binding to a parameter, which `Tree::links_at` leaves out of every link, the call
  passing it being counted there already), whether an analysis
  resolved it or a named rule guessed it, and its `Route`: written directly, written through a
  namespace or file that is not where the part is — a re-export — or unwritten, as a method called
  on a value names no path —
  rolled up by `Tree::links_at` to the links between the children of one part, each with its
  count, how many of its uses are exact, its count of each kind, how many came directly and
  through each part (`Link::passed`), and the part it passes through — the narrowest holding every
  part a use came through, where one did and none came directly, under the level and neither end
  of the link — an unwritten use saying nothing either way; a use inside one child or outside the
  level is no link
  there, and a use naming a part the tree does not hold, or coming from a folder, is refused.
  `work.rs` is the type of work a commit did — feature, bug fix, performance, refactoring, tests,
  docs, upkeep, or unknown — read from its subject: the conventional type, after an emoji where
  one opens it, as `🐛 fix: …`, or else the emoji's gitmoji meaning where that names one type of
  work, written as the emoji with or without its variation selector or as its `:code:`; and the
  commits and lines added and removed a part saw, kept per type of work (`CodeChanges`), which
  adds up the tree. Merges are the caller's to leave out. `attention.rs` is the tokens spent on
  the code per model — input, output, cache writes and cache reads — measured for a session and
  given to parts as shares: `apportion` shares a total out by weights by largest remainder, so the
  shares add up to it exactly and a weight of zero gets nothing, an `Attention` is a part's tokens
  per model with the rules that shared them, built only with a rule and keeping every rule when
  two are added, and the `Ledger` is each model's measured total beside what no part was given,
  the total less what was shared out, a share of a model never measured or beyond what it spent
  refused. `anchor.rs` is where a record holds on to the code: a node's part as it stood at the
  commit checked out — a type or function by its signature, without its own name, and its body,
  a file's or namespace's public surface, each by the hash of its tokens, or a folder by its path
  alone — each part allowed only on a node that has it, read off the id; and how that part stands
  now by what an index sees of it — fresh, its signature or its body changed, moved to one node,
  ambiguous among several, gone, or read as a part of another kind and so not compared. With no
  index there is no answer, which a caller holds as `None`, never as fresh.
  `decision.rs` is a decision made about the code — what was decided in one sentence of at most
  300 characters, why in at most 8 KiB, at most eight options turned down, each a sentence — the
  part it is about, named, or else the parts the uncommitted change touched, or else the whole
  repository, always saying which — who made it, an agent with the model and session a harness
  passed or a person never named, since git says who added a record — when, the commit checked
  out, a rule it set held by nothing, a test or a proof, and the record it replaces; built from a
  `Draft` whose words are checked against those bounds. A decision is the decider's own account,
  never a fact Logos checked. `withdrawal.rs` is one taken back with nothing decided in its place:
  the record withdrawn, who withdrew it and when, and why within a decision's bound. `fact.rs` is the shape every facet is stored in, so data of a kind
  Logos does not know can be stored beside its own: a part, a namespace, a key, a value — a text
  of at most 4 KiB, a whole number, a flag, or a list of at most 64 of them — how it is known and
  when; a namespace from outside may be any label but `logos`, whose keys Logos alone writes, and
  a fact is summed nowhere, since adding two of a kind Logos does not know may mean nothing.
  `tests/links.rs` rolls random uses up random trees of folders, files, types and functions and
  holds every link at every level to counts worked out by walking each use's own parents.
  `sha256.rs` is SHA-256 as FIPS 180-4 defines it, fed in pieces (`Hasher`, `Sha256::of`),
  written here since the core depends on no crate and a digest names content rather than guarding
  a secret, held to the standard's vectors and to digests another implementation worked out.
  Depends on no other workspace crate.
- **`crates/niobe-logos-syntax/`** — the parts of a source file read from its syntax alone, with
  tree-sitter, before any compiler has answered and for a file changed since the last index.
  Depends on `niobe-logos-core` only. `lib.rs` is what a file reads into: each part's symbol,
  kind, the part holding it, its span — from the doc comments and attributes directly above it,
  no blank line between, to its last line — its signature as written and three hashes, the
  narrowest part holding a range of lines — the innermost of parts as narrow, as `namespace A.B`'s two are — and the parts holding some lines (`holding`): for each
  line the narrowest part holding it, none inside another, and whether a line is in no part; its
  constructors (`Span::new`, `Item::new`, `FileItems::new`) build parts for a language read
  without tree-sitter, refusing two parts of one name and a part whose parent is none.
  `parsing.rs` is every tree-sitter parse, held to work in proportion to the file and counted
  rather than timed, so the same bytes read alike on any machine: the bytes the lexer is handed,
  in chunks of 4 KiB so that it asks again each time it scans past one, to 64 for each byte of
  the file and a mebibyte at least, and the parser's progress checks to 1,000 a kibibyte and
  10,000 at least; past either the file is left unread as `SyntaxError::Costly`. Measured on the
  syntax suite's fixtures and on this repository and Niobe's, a file of 4 KiB or more was handed
  at most 13 times its bytes and a parse made at most 35 checks a kibibyte; unbounded, a Rust
  file of raw strings opened and never closed took two minutes for 180 KB and a Swift file of
  unclosed comments nine, each now refused within the bound (`tests/costly.rs`).
  `language.rs` is the seam every language is read through: a `Language` names itself, claims a
  file by its path, names the parser its stores are kept under, may name the files its packages
  are named in (`Manifest`), places a file in a package and module among its `Surroundings` —
  `surroundings.rs`: the root package's name and the manifests the repository lists with the
  package each names, a file's nearest above it found by its folders — reads it whole or as its parts alone (`Reading`), and may name the compiler-grade
  indexer `index --precise` runs (`Indexer`), in the root or in its work directory
  (`Directory`), handed the root, where to write and the surroundings (`Invocation`), its
  arguments worked out by a built-in language (`Arguments::Made`) or written out by a
  description, each a `template.rs` `Template` whose `{root}`, `{output}` and `{work}` are
  filled in as it runs and whose other braces are refused as it is read (`Arguments::Written`),
  named for
  the run it keeps apart (`Indexer::name`) and with what is built before it (`Before`) — a
  program run at the root on the files indexed it claims, again without each it refused, into a
  directory of its own under the work directory, what it said read from the file it names — may say which of that indexer's symbols names a declaration adding to one made
  elsewhere (`adds_to_another`), which it guessed at for a name it could not resolve
  (`guessed`), what such a guess stands for by its own rules, joined as a best effort under
  that rule's label (`meant`), that its symbols join the parts where it defines them rather than by name
  (`joins_by_place`, with the part's name `defined_as` gives), which name a file of the repository
  (`file_named`) and which it names where they are declared as it names a use
  (`declared_outside_functions`), and resolves the uses of the files it read by its
  own rules (`Language::resolve`); `Languages` is the set a run reads in — Rust, Python,
  TypeScript, JavaScript, Vue, Svelte, Astro, Go, Java, Kotlin, Swift, Objective-C, C and C++, C#, PHP, Protobuf, GraphQL, SQL, Prisma and MDX built in, no two naming one parser, a file read in the first that claims it, and its uses resolved by
  that language alone (`Languages::resolve`), so no Rust rule joins a Python use — and nothing
  outside a language's own module names its extension, its reader or its indexer. A language
  the user adds joins the set after the built-in ones (`Languages::built_in_and`), refused
  (`Refused`) where it claims an extension a language before it claims, so it never takes a
  file from one. `described.rs` is such a language (`Described`), read from a description
  (`described/description.rs`, `Description`: name, extensions, the grammar's file, the node
  kinds that are parts and what the hashes leave out, every key read once and an unknown one
  refused at its line) and the WebAssembly build of its tree-sitter grammar, compiled by
  tree-sitter's `wasm` runtime the first time a file of it is read, once a process, each thread
  parsing with a store of its own kept for its next file; a part is named under its file's path
  as one namespace, or none (`Module`), and under the parts holding it, by its name field's
  text, under the `package` the description names or else the root directory's, with spans and
  hashes as Python's; where its `[parameters]` table names the node kinds that are each a
  parameter (`ParameterKinds`) — and the field of a function's node holding them, the field of
  one holding its name, its node itself where it has none, and those taking every argument from
  their place on — each in that list is a part under its function, written whole, a name that
  cannot be one keeping its place, and without the table its parameters are not read; it reads no
  uses from the text, and its indexer is the one its `[indexer]`
  table names (`Indexing`) — a program by its name on `PATH`'s absolute entries or by an absolute
  path, a relative one refused at its line, its arguments, the directory it runs in and whether a
  use joins a part by its name or by where the indexer defines it (`Joins`), the second naming
  a type or function by its own name (`defined_as`) — named for the program and the language, so
  it shares a run with no other's; and its parser
  is the reader's version and a digest of the description and the grammar, so a change to either
  reads its files again.
  `rust.rs` is `Rust`, that language, and reads it — `read_rust` with the uses of names a file makes, `read_rust_parts`
  without them, for a commit's versions of a file, where the uses are most of the time and memory
  a reading takes and nothing places a change by them — and names each part as rust-analyzer's SCIP index does, so the compiler's answer joins it by name: a module, a type,
  a trait and its methods, a function, and a method under `impl#[<self type>]` — and the trait,
  last segment and arguments, after it — in the file or module where its impl block is written,
  the self type spaced as rust-analyzer writes it and a leading `super::` resolved from the
  crate; where rust-analyzer would shorten or lengthen the path otherwise, the names differ and
  the hashes find the part again. What is written inside a function body is no part, nor is a
  `mod` with no body, which is a file of its own; a name written twice in a file is read once
  and listed, and an item nested past the deepest symbol is counted. `python.rs` is `Python`, read
  with tree-sitter's Python grammar and named as scip-python names a part when run at the root with
  the root folder's name as the project's: the module one namespace, the file's path with dots and
  an `__init__` naming its folder (`module_name`), a class a type and a function or method a
  method under what holds it, a function or class in a function among them, one inside an `if`,
  `try`, `with`, loop or `match` named where the statement is; a property's setter, which
  scip-python reads as a use of its getter, is a duplicate of it, the first written kept;
  assignments are no part, and a file's surface is its public classes, functions and methods and
  its public assignments by name and annotation, a name opening `_` private but a dunder's;
  `python/uses.rs` reads a file's uses from its text, read whole only, each from the narrowest
  part holding its line: an import, a name called or named, a dotted name and `self.m` in a
  method, the name looked up as Python does — the function it is in, those around it sixteen
  deep at most, never a class body but its own, the module, what a `*` import brings, honouring
  `global` and `nonlocal` — a parameter or variable standing for no part; `import a.b`, `from
  .x import y` worked out from the module's dotted name, read both as a package's `__init__` and
  as a plain module since the place does not say which, a dotted name on a module tried as
  submodules longest first, at most six names of a chain and sixteen paths a use, a long chain
  over a call walked once — and each name a parameter binds by those same rules, the value an
  attribute is assigned on among them, and each call by its name or the attribute it calls on a
  value, with its arguments, a keyword by its name and `*` a spread. `python.rs` reads each
  parameter that is one name as a part under its function, the first the receiver in a method that
  is not a `@staticmethod`, `*args` taking every argument from its place on, and a bare `*` or `/`
  no parameter. `python/resolve.rs` joins them by Python's rules: one namespace, a
  one-name path a module reaching its file, a module found by its dotted name or, where unique,
  by the name it is imported by, the folders above its outermost package left off (`src.pkg.x`
  as `pkg.x`), a name a module imports under its own name followed to what the import names, four
  imports deep, sixteen paths kept per name and sixty-four lookups a use; a use is an import
  where it is written in one, a call where it reaches a function, a naming otherwise, as the
  compiler tier reads it. Its indexer is scip-python, run as `index . --project-name
  <root package> --project-version . --environment <an empty list> --output <file> --quiet`: a
  version given, it asks git for none, and handed an environment naming no package, it asks pip
  for none, so the one program it starts is the `python3` on `PATH`, asked for its search paths,
  with `PYTHONSAFEPATH=1` so that the root it runs in is not put on the path that Python imports
  from — a module the repository holds standing in for one of the standard library's — and it
  runs none of the project's code (on Python 3.11 and later, which read that variable). `script.rs` is `TypeScript` (`.ts`, `.tsx`, `.mts`,
  `.cts`) and `JavaScript` (`.js`, `.jsx`, `.mjs`, `.cjs`), each read with tree-sitter's grammar
  of the file's dialect — TSX's for `.tsx` and JavaScript's, which reads JSX, for the rest of
  JavaScript's — and named as scip-typescript 0.6.2 names a part when handed every folder holding
  a `tsconfig.json` as a project: from the file's folder up, the first folder whose `package.json`
  (`PACKAGE_JSON`) names a package is that package, and a folder with a `tsconfig.json`
  (`TSCONFIG`) and no named package the package `.`, a `package.json` naming none passed over, the
  module each folder from there down and the file's name with its extension, and `.` with the
  whole path where neither is found; a class, interface, type alias or enum a type, a
  function, method, constructor (`` `<constructor>` ``), accessor (`` `<get>x` ``, `` `<set>x` ``)
  or a `const` or class field holding a function a method or term under what holds it, a
  `namespace` — `A.B` two — `declare module "x"` and `declare global` a namespace; overload
  signatures one part with the declaration with a body after them, or with the last of them where
  none follows, their decorators and theirs in its signature hash and span; a class member's
  decorators, which TypeScript writes beside it, its own; what a function or a block holds, an
  object literal's methods, an anonymous default export and a method named by a number or a
  computed key no part, the last counted unnamed; an interface or namespace declared again a
  duplicate, its members unread, where the compiler merges them; a class expression no part. A
  file's surface is what it exports: a declaration's signature without its body, a class's with its
  public members' — neither `#private` nor `private` or `protected` — a binding's names and
  types and a function's parameters without its value, a namespace's own exports, and anything
  else exported as written; CommonJS's `module.exports` is not read. Each parameter of a part
  that is one name is a part under it, with its type, modifiers and default as written, a rest
  parameter taking every argument from its place on, a pattern keeping its place and no part, and
  TypeScript's `this` parameter taking none; read whole, each name in its function's own body it
  binds is a best-effort use of it, and each call by a name — a function, a method on a value, a
  constructor by `new`, named `<constructor>` — is kept with its arguments, a spread among them,
  for the compiler's resolved calls to pass values by. Its other uses are not read from the text,
  so its links come from the compiler tier alone, but for its imports by path; read
  whole, each line of an import or a re-export at the top of a file is kept as an import, so a use
  the compiler reads there is an import, since scip-typescript marks none, the first line naming
  the path written where it opens `./` or `../` (`Root::Folder`, `Rule::ImportPath`), and any
  other specifier but one opening `/` or a scheme split at its `/` (`Root::Specifier`,
  `Rule::ImportAlias`), which the graph joins through an alias or a workspace package's name, its
  `?` or `#` part cut, and so is each `import()` or `require()` of such a path, from the narrowest
  part holding it. `components.rs` is `Vue` (`.vue`), `Svelte` (`.svelte`) and `Astro` (`.astro`),
  each a parser of its own and placed and named as a TypeScript file of that name is: a Vue or
  Svelte file's `<script>` blocks, found by a scan that passes over comments and a `<style>`'s
  text, all read with one grammar — TSX's where a block's `lang` is `tsx`, TypeScript's where one
  is `ts`, JavaScript's otherwise — through `set_included_ranges`, so a part's lines and bytes are
  the file's own; a script with a `src`, one inside a Vue `<template>` or a Svelte
  `<svelte:head>`, the template and an Astro file's `<script>` tags, which run in the browser,
  not read; an Astro file's frontmatter read as TypeScript. No compiler reads these files,
  scip-typescript among them, so their uses are the imports by path alone. Its indexer, for both languages,
  is scip-typescript, run once as `index --output <file> --no-progress-bar` and every folder
  holding a listed `tsconfig.json`, the deepest first, since it indexes a file under the first
  project holding it, each written `./<folder>` or `.` so none reads as an option; it is not
  handed `--yarn-workspaces` or `--pnpm-workspaces`, which run yarn or pnpm in the repository,
  nor `--infer-tsconfig`, which writes one there, so a JavaScript project with no
  `tsconfig.json` is left to the syntax tier. A symbol under a `declare module "…"` or a
  `declare global` adds to another (`adds_to_another`): scip-typescript names every declaration of
  a merged name wherever it is written. `go.rs` is `Go` (`.go`), read with tree-sitter's Go
  grammar and named as scip-go 0.2.10 names a part: the package the module its nearest `go.mod`
  (`GO_MOD`) names, the one namespace the import path of the file's folder — the module's path
  and each folder below the `go.mod`'s — with `_test` after it for a file of an external test
  package, and, where no `go.mod` is found, the root package and the folder's path; a type a
  type, a function a method, a method a method under its receiver's type, its pointer and type
  arguments taken off, whichever file the type is in, with the file as its parent, and an
  interface's method a term under the interface; only what a file's top declares, a declaration
  named `_` counted unnamed. A part's span starts at the comments directly above it, above the
  `type` for a declaration of one type and above the type's line in a grouped `type ( … )`; its
  surface is what it exports — exported functions' and methods' signatures, exported types
  without their unexported fields, and exported constants and variables by their names and types
  without their values. Each parameter of a function, a method or an interface's method that is a
  name other than `_` is a part under it, a method's receiver first and the receiver, each of
  several names sharing a type written with it, a variadic parameter taking every argument from
  its place on, and `_` or an unnamed parameter keeping its place; read whole, each name in its
  function's body it binds — none a short variable declaration, a `range` with `:=`, a `var` or an
  inner function's parameter binds — is a best-effort use of it, and each call by a name — a
  function, by its package's name or not, or a method on a value, a slice passed with `...`
  binding to the variadic parameter in its place — is kept with its arguments. Its other uses are
  not read from the text, so its links come from the compiler tier alone. Its indexer is scip-go, run at the root as `index --module-version=.
  --repository-remote=. --output <file> --quiet`, so it asks git for nothing, with `GOTOOLCHAIN`
  `local`, so a `go.mod` asking for a newer Go fails it rather than have a toolchain fetched and
  run; it loads the packages `./...` finds with `go list`, which may download the modules the
  `go.mod` requires and runs none of the code, and indexes the module at the root alone — a
  module nested below it, and a repository with no `go.mod` at its root, are left to the syntax
  tier, as is a file a build constraint leaves out on the machine it runs on. `java.rs` is `Java`
  (`.java`), read with tree-sitter's Java grammar and named as scip-java 0.14.2 names a part: every
  file in the package `.`, as scip-java names a repository's own code, its namespaces those its
  `package` declaration names; a class, interface, enum, record or annotation type a type under
  the type it is written in, a method, constructor (`<init>`) or annotation element a method under
  its type, the second of one name `(+1)` in the order written, and a type declared in a method's
  body, a lambda's in it too, a type under the method — but none in an anonymous class, an enum
  constant's body, an initializer or a field's value, which scip-java names as local or by a name
  Logos does not read; a field, an enum constant and a record component no part. A part's span
  starts at the comments directly above it, its annotations inside it; its surface is what code
  outside the package sees — public types and their public and protected members, an interface's
  that are not private, fields without their values and enum constants by name — and a package
  of more names than a symbol holds names no part. Each parameter of a method or constructor is a
  part under it, with its modifiers and type as written, a varargs parameter taking every argument
  from its place on and the receiver parameter `this` taking none; read whole, each name in its
  body it binds — not a field reached on a value, a method called by name, nor what a local
  variable, a lambda, a `catch` or a `for` binds, and nothing in a type declared there — is a
  best-effort use of it, and each call by a name — a method, on a value or not, and a constructor
  by `new`, `this(…)` or `super(…)`, named `<init>` — is kept with its arguments. Its other uses
  are not read from the text. Its
  indexer is scip-java, run at the root as `index --build-tool=scip --scip-config <work>/scip-java.json
  --output <file> --targetroot <work>/target`, the configuration naming the Java files indexed as
  its `sourceFiles` written into the work directory (`Indexer::files`, from `Invocation::sources`),
  so it compiles those with the JDK's `javac` and its own plugin alone — never a Kotlin file, which
  left to itself it takes too and, without its Kotlin analysis, fails on with no index written — no Maven, Gradle or sbt, no annotation
  processor, no code of the repository's, its classes written to a temporary directory it removes
  — and indexes what javac can place without the project's dependencies, a name it cannot
  resolve guessed as one of the repository's own (`org/junit/Test#`, `SquareTest#assertEquals#`),
  which `guessed` tells by its being defined nowhere and no member of a type defined — an enum's
  `values()` and a record's accessors are such members — so it joins nothing and is not counted
  unjoined — but a guess at a Kotlin function, which `meant` reads as the method of its name
  under the class, under the class's companion, or, under a class named `…Kt`, the top-level
  function, whichever a compiler defines or a part is named, joined best effort under
  `jvm-name`, the first overload of the name. One `javac` compiles the whole root, so of two
  files declaring one class the one javac refuses as a duplicate is left unindexed. `kotlin.rs`
  is `Kotlin`, `.kt` files read with the `tree-sitter-kotlin-sg` grammar, every file in the
  package `.` under the namespaces its `package` names: a class, interface, object, companion
  (`Companion#` where unnamed) and type alias each a type under the one it is written in, a
  function a method, overloads numbered per name in each scope and a top-level extension named
  under its receiver's last name with no number, a member extension as a member, a secondary
  constructor `<init>` numbered after the primary, none of them parts; properties, enum entries,
  initializers, locals and what the compiler generates are no parts; a one-line body the grammar
  reads as an error is read for its members all the same. Each parameter of a function or
  secondary constructor is a part under it, written from its modifiers to its default value, a
  `vararg` taking every argument from its place on; the primary constructor's are none, since it
  is no part. Read whole, each name in its body it binds — not a member reached on a value, a
  named argument's name, a lambda's parameter or a variable declared — is a best-effort use of it,
  and each call by a name, a constructor delegated to by `this(…)` or `super(…)` named `<init>`, is
  kept with its arguments, a named one binding by its name and a lambda written after the
  parentheses the last. Its surface is what is not `private`,
  bodies and values left out. Its indexer is scip-java under a name of its own, its Kotlin
  analysis handed the Kotlin files indexed and, as the classpath, what `javac` built first of the
  Java indexed (`Before`): up to four rounds, each dropping the files a `<path>:<line>: error:`
  line of the round names, said into a file with `-Xstdout`, with nothing run (`-proc:none`,
  `-implicit:none`) and no other classpath or source path, so Kotlin's uses of the Java join; a
  `.kts` script is not read. `swift.rs` is `Swift`, `.swift` files read with the
  `tree-sitter-swift` grammar on the syntax tier alone, since no SCIP indexer for Swift runs
  without Xcode and the repository's build: every file in the package `.` under the manager
  `swift`, so no Swift type is taken for another language's of its name, and under the Swift
  Package Manager target its path names, the folder directly under `Sources` or `Tests`, none
  elsewhere; a class, struct, enum, actor, protocol and type alias each a type under the one it is
  written in, a function, initializer (`init`), deinitializer (`deinit`) and subscript
  (`subscript`) a method told from another of its name by its argument labels joined by `-`
  (`move(to:by:)` is `move(to-by).`, an unlabelled parameter `_`, a subscript's unlabelled unless
  it says so), since a SCIP method's disambiguator holds no `:`; an extension no part, what it
  declares named under the type it extends and held by the file; properties, enum cases and
  locals no parts; two declarations of one name and labels a duplicate; declarations the grammar
  wraps in an error, as it does after a broken line, read all the same. Its surface is what is
  not `private` or `fileprivate` (`private(set)` hides a setter alone), bodies and values left
  out. Each parameter of a function is a part under it, named by the name its body knows it by
  rather than its label, written from its label to its default value, which the grammar writes
  beside it, a variadic one taking the rest; read whole, each name in the body it binds — not a
  name a pattern or a closure binds, an argument's label or a member reached on a value — is a
  best-effort use of it. Read whole, each call written by a name, bare or on a value, is read by
  its name and argument labels, `move(to:by:)`, an unlabelled argument and a trailing closure `_`,
  every argument binding by its place, and joined as `called.rs` joins it, a bare call inside a
  type to that type's own method first; an initializer called by its type's name is not, since
  the syntax does not tell a type's name from a function's. It reads no other use. The grammar reads an operator with no space on either side into the
  name around it (`a*b` as one name), so that respacing changes a body's hash. `objc.rs` is
  `ObjectiveC`, `.m` files read with the `tree-sitter-objc` grammar on the syntax tier alone, for
  the same want of an indexer: a `.m` file with no line opening with a preprocessor directive or an
  Objective-C keyword (`objective_c`) is refused as MATLAB (`SyntaxError::Holds`), which the index
  counts with the code no language reads rather than as skipped or as Objective-C's; every file in
  the package `.` under the manager `objc`, its path its module; a class a type where it is
  implemented and a protocol where it is declared, a method named by its selector
  (`` `moveTo:by:`(). ``, `area().`), a class and an instance method of one selector a duplicate,
  a protocol's methods parts where declared; an `@interface` and what it declares no part, a
  category's implementation no part, its methods under the class and held by the file; a C
  function by its name, a `static` one under the file's anonymous namespace as `cpp.rs` names it
  (`cpp::function_name` finds it); properties, instance variables, C types and locals no parts.
  A type's body is its members, from the first to its `@end`. Its surface is each function that
  is not `static` and each interface, implementation and protocol, bodies left out. A header is
  read by `cpp.rs`, which does not read an `@interface`; a `.mm` file by none. Each parameter of
  a method is a part under it, written from the keyword before it (`moveBy:(int)by`), and a C
  function's as `cpp.rs` reads C's; read whole, each name in the body it binds — not a message's
  keyword or a member reached on a value — is a best-effort use of it. Read whole, each message
  send is read by its selector, each value after a keyword or a comma an argument in its place,
  and each call of a C function by its name, and joined as `called.rs` joins it, a message to
  `self` to its own class's method first. It reads no other use. `php.rs` is `Php`,
  `.php` files but Blade templates (`.blade.php`, counted unread as `Blade`) read with the
  `tree-sitter-php` grammar on the syntax tier alone, since `scip-php`
  needs Composer's `vendor/` and loads the repository's classes through its autoloader, which
  runs them; named as `scip-php` names them: the manager `composer`, the package the nearest
  `composer.json`'s `name` (a manifest, as a `package.json` is), `.` where none names one, the
  namespaces of the `namespace` statement before a declaration or the braced block around it;
  classes, interfaces, traits and enums types, methods `Type#name().` and functions `name().`;
  a declaration in an `if` at the top read as though at the top, up to 32 statements deep, an
  `if` and its block being two, so nesting without end cannot use up the stack; one in a
  function's body, a closure and an anonymous class no part; two of one name a duplicate;
  properties, constants and cases no parts. Its surface is the namespaces and each type and
  function with its members that are not `private`, bodies and property defaults left out. Each
  parameter of a function or method is a part under it, named as written, `$` and all, from its
  modifiers to its default value, a constructor's promoted ones among them and a variadic one
  taking the rest; read whole, each of its variables in the body is a best-effort use of it, but
  not inside a closure, which sees only what its `use` clause names, nor in the members of a class
  declared there, an anonymous class's arguments being the body's. Read whole, each call by a
  name — `f()`, `$value->f()`, `Type::f()` and `new Type()`, which calls `__construct` — is read
  by its name, `name: value` binding by its parameter's name, `$` and all, nothing by place after
  `...$values`, and `f(...)`, which makes a closure, no call; each is joined as `called.rs` joins
  it, case ignored, a call on `$this`, `self::` or `static::` to its own type's method first, a
  `new` to its type's constructor alone. It reads no other use. The
  text around `?>` … `<?php` is the file's own and no declaration. `proto.rs` is `Protobuf`,
  `.proto` schemas read with the `tree-sitter-proto` grammar on the syntax tier alone, no SCIP
  indexer reading a schema: the manager `protobuf`, the package `.`, the namespaces of the file's
  `package` statement wherever it is written; messages and enums types under the message they are
  written in, a service a type and each RPC a method under it, an RPC's types its signature and its
  options its body, a service's body its children between its braces; fields, `oneof`s, values,
  options, `extend` blocks and proto2 `group`s no parts; a symbol deeper than one can be unnamed
  and not looked into. An RPC's one parameter is the message it is sent, named `request` as gRPC's
  generated code names it, the schema writing no name, and written as its parentheses hold it,
  `stream` and all. Its surface is the whole file but its comments and imports. `graphql.rs` is
  `GraphQl`, `.graphql` and `.gql` read with the `tree-sitter-graphql` grammar the same way: the
  manager `graphql`, the package `.`, no namespace; object types, interfaces, unions, enums, input
  types and scalars types, an object type's or an interface's fields methods under it, those an
  `extend type` or `extend interface` adds named under the type it extends and held by the file;
  input fields, enum values, directives, the schema definition, operations and fragments no parts;
  a field's arguments are its parameters, written from the name to the default and directives,
  the description left out.
  A description is left out of every hash and of a signature as written, and so is every comma,
  which GraphQL reads as spacing; a comment above the first definition is read though the grammar
  keeps it outside the document. Its surface is the whole file but its comments and descriptions.
  Neither reads uses, nor a parameter's, a schema having no body. `sql.rs` is `Sql`, `.sql` read with no grammar, since no one grammar reads
  every dialect and tree-sitter's SQL grammar alone would add 13 MB to the binary: a lexer of the
  tokens the common dialects share — single-quoted strings, doubled or backslash-escaped,
  identifiers in double quotes, backticks or square brackets on one line, PostgreSQL's dollar
  bodies, `--` and `/* */` comments — splits a file into statements at each `;`, but a `;`
  inside the `BEGIN` and `END` of a statement creating a routine or a trigger (`CASE` counted as
  opening a block, `END IF` and `END LOOP` not closing one), at a T-SQL `GO` line, and at the
  delimiter a MySQL `DELIMITER` line sets, as the tokens come, keeping those of a statement only
  where it opens `CREATE`, so a file of `INSERT`s or `COPY` data is never held as tokens; then
  reads how each `CREATE` opens, past its modifiers
  and options given with `=`, for its kind and its qualified name. The manager `sql`, the package
  `.`, a name's schemas its namespaces, an unquoted name in lower case as PostgreSQL folds it, a
  quoted one as written; a table, a view, a materialized view and a type each a type, a function
  and a procedure each a method, a table's columns terms under it, and an index or a trigger a
  term named under the table it is `ON` and held by the file. A signature is the statement up to
  its body — a table's list or `AS`, a view's or a type's `AS`, a routine's `AS`, `IS`, `BEGIN`,
  `RETURN` or dollar body, a trigger's `EXECUTE`, `BEGIN` or `AS`; an index has none — its name
  left out of the hash, which takes every token but comments, each unquoted word in lower case.
  Any other statement — `ALTER`, `INSERT`, `CREATE SCHEMA` — is no part, so a migration's `ALTER
  TABLE` leaves the table's hashes as its `CREATE` wrote them. A routine's parameters are parts
  under it, read from its list in parentheses or a T-SQL procedure's `@` names up to its `AS`, an
  argument mode before the name passed over and `VARIADIC` taking the rest, a T-SQL name keeping
  its `@`; an entry writing one name before its default — a type alone, as PostgreSQL allows — or
  opening with a word that starts a type of several (`double precision`) keeps its place and is no
  part, and a parameter's place is found from its byte (`NamePlace::at`), the reader keeping no
  tree; no use of one is read, a body often being a string only the database parses. Its surface
  is every statement.
  `prisma.rs` is `Prisma`, `.prisma` read with no grammar as SQL is, since a schema is a sequence
  of blocks, `keyword Name { … }`, each field one line of its body: a lexer of double-quoted
  strings with backslash escapes and `//` comments, `///` documentation among them, and the
  braces and brackets counted, so a brace in an attribute's string ends no block and a field whose
  attribute's arguments break over lines runs on to the line that closes them. The manager
  `prisma`, the package `.`, a name kept as written; a `model`, a `view`, a composite `type` and an
  `enum` each a type, and each field of the first three a term under it; a `datasource`, a
  `generator`, a block attribute (`@@index`) and an enum's value no part. A comment opening its
  line directly above a block or a field is in its span, and one after code on its line is that
  code's. A signature is the block's head or the field's line, its name left out of the hash, which
  takes every token but comments; a block's body its braces and all in them. Its surface is the
  whole file but its comments. A schema declares no function, so its parameters are read as none,
  which the card does not call unread.
  `mdx.rs` is `Mdx`, `.mdx` read by its lines with no Markdown grammar: each heading, ATX or setext,
  a namespace under the file's module, as script files are placed, named by its text with the marks
  that only style it left out, and held by the nearest heading above it of a higher level; a section
  spans its heading to the last line holding text before the next heading of its level or above.
  The `import` and `export` blocks — a line opening with either word outside a paragraph, to the
  next blank line — are read by the script reader as JavaScript, handed the page with every byte
  outside them a space, so their parts, parameters, calls and imports lie where they are written,
  an import by path joining the file it names; a JSX element outside code whose name, capitalised or dotted, an
  import brought in from such a path is a use of that file from the narrowest section holding it.
  Frontmatter, fenced code, inline code and `{…}` expressions on lines of their own hold no heading
  and no component. Hashes take each word, a heading among them as its level and its name; a
  heading's signature is its level, its body the words under it, and the surface every word.
  `routes.rs` is the HTTP routes a Python, TypeScript or JavaScript file serves and requests,
  and a Go, Rust, Java or Kotlin file serves, each language's in a module of its own under
  `routes/`, read
  from its syntax tree when the file is read whole and stored with its parts as an
  `Endpoint` each — whether it serves or requests, its method where the code states one as a
  literal, and its path, each parameter (`{id}`, `<int:id>`, `:id`, `[id]`, `${id}`, `*rest`)
  one `*` segment and `{$}` none. A Python decorator `@x.get("/…")`, `post`, `put`, `patch`, `delete`, `head`,
  `options`, `route`, `api_route` or `websocket` serves its path from the function it decorates,
  after the prefix the module's top gives the router it is called on (`APIRouter(prefix=…)`,
  `Blueprint(…, url_prefix=…)`), a `route`'s method the one its `methods` names; a script call
  `get`, `post`, … or `all` on an object named as a server is (`app`, `server`, `fastify`, `hono`,
  `routes`, or a name ending in `router` or `app`) serves its path from the function its last
  bare argument names, or the part it is written in; `fetch`, `$fetch`, `ofetch` and `useFetch`,
  and `get`, `post`, … on an object named as a client is (`axios`, `ky`, `request`, or a name
  ending in `api`, `http`, `client`, `axios`, `instance` or `fetcher`), request theirs — `fetch`'s
  method its `method` option, `GET` with none — after a URL's host, or a leading `${NAME}` that a
  string constant at the script's top holds, put in its place, or that is otherwise taken for a
  host. In Go, `HandleFunc` and `Handle` serve their pattern, its method read off its front
  (`"GET /shapes/{id}"`), gin's and echo's `GET`, …, chi's and fiber's `Get`, … on an object that
  is no client (not `http`, a call's result or a name ending in `client`), and `Any` and `All`,
  each after the prefix of the group it is called on — `api := r.Group("/api")` or gorilla's
  `r.PathPrefix("/api").Subrouter()`, its leading `/` written or not, after its own group's — and
  of each `Route` whose function holds it; its handler is the last argument's name, or the one an
  `http.HandlerFunc` converts among the middleware calls wrapping it. In Rust, an attribute
  `#[get("/…")]`, `post`, …, `any` or `route` serves the function under it, and a `route` call
  one route for each method its handler argument calls (axum's `get(list).post(add)`, actix's
  `web::get().to(list)`), under the path written before it or the `web::resource("/…")` it is
  called on, as a `to` called on a resource serves any method, each after the prefix of every
  `nest` whose router argument holds it and every `scope` it or a router holding it is built
  from. In Java and Kotlin (`routes/jvm.rs`, the annotations read by `routes/java.rs` and
  `routes/kotlin.rs`), a method's Spring mapping — `@GetMapping`, `@PostMapping`, `@PutMapping`,
  `@PatchMapping`, `@DeleteMapping`, or `@RequestMapping` with the method its `method` names
  alone — or JAX-RS's `@GET`, … beside the `@Path` it has serves the method, after the prefix of
  its class's `@RequestMapping` or `@Path`, each of up to sixteen paths a list writes on either
  a route of its own and a path written without its leading `/` the same path, a class whose
  prefix is not a literal serving none; a Feign client's interface (`@FeignClient`) requests
  what its methods map, after its `path`; and Kotlin's Ktor serves the lambda a bare `get`,
  `post`, … is handed, after the prefix of each `route("/api") { … }` around it, a path from no
  `/` only inside a `routing` or `route` lambda. Only a path written as a literal from `/` is
  read; a prefix given in another file or
  another function, a path built by `+` and a framework's routes by folder are not. Each reader
  looks at most `ABOVE` ancestors and receivers up from a call, and the walk hands each the
  ancestors it carries, since a tree-sitter node finds its parent by walking down from the root.
  The parts are placed in one pass over the file's parts (`FileItems::narrowest_each`).
  `cpp.rs` is `Cpp`, C and C++ read as one
  language (`.c` with tree-sitter's C grammar; `.h`, `.cc`, `.cpp`, `.cxx`, `.hpp` and the other
  C++ extensions, in any case, with its C++ grammar, which reads a C header with fewer errors than
  C's own) and named in the form scip-clang 0.4.3 writes, in the package `.` of the manager `.`: a
  namespace no part but a prefix, as a namespace reopened in many files would otherwise hold parts
  of every one; a class, struct, union or enum with a body, a `typedef` and a `using` a type; a
  function with a body, or a method declared `= 0`, `= default` or `= delete`, a method, the second
  of one name in one scope `(+1)`; a definition outside its class named by the names it is
  qualified with, a namespace where the file opens one of that name and a type otherwise, held by
  the file; a `static` function outside a class and an anonymous namespace's parts under
  `` `$anonymous_namespace_<path>`/ ``, so the file's path is its module and two files' helpers of
  one name are two parts; a prototype, a variable, a field, a macro and a specialization's members
  no part, a specialization itself its template's duplicate. scip-clang names a function by a hash
  of its type the text cannot give, and a type in a namespace a macro opens by namespaces the text
  does not show, so its uses are not read from the text — but each named parameter of a function
  that is a part, a part under it written from its type to its default value, a pack taking the
  rest, whose uses in the body and a constructor's member initializers are read best effort, and
  each call by a name, on a value, or of a constructor by its class's name through `new` or a
  variable built with arguments, kept with its arguments — and its symbols join by where it defines
  them (`joins_by_place`): a function or type the part of its name, template arguments taken
  off, holding the definition, any other name the narrowest part holding it or the file. It names
  a file an `#include` names, `` `<file>/<path>`/ ``, an import of that file, and a macro by where
  it is defined, `` `<path>:<line>:<column>`! ``, a naming of that file; and a prototype as it
  names a call, so a function named outside every function's body is declared there and no use;
  and the system's headers in the package `.` too, so a name no file it read defines is a guess.
  `cpp/compile.rs` is its indexer, scip-clang, handed a `compile_commands.json` Logos writes in
  the work directory from the paths of the files indexed alone, since a repository's own database
  names whatever compiler it likes and making one runs its build: each source compiled by `clang`
  (`.c`) or `clang++` found on `PATH`, `-I` each directory named `include` and `-iquote` each
  directory holding a header and every one above it, the deepest left out first past 64 MiB of
  flags over the whole database, with the root as `directory` and none where it is not UTF-8;
  on macOS `SDKROOT` names the Command Line Tools' or Xcode's SDK where it is not set, since the
  C++ standard library's headers are found through it. A macro a build defines and a header it
  generates are not there. `csharp.rs` is `CSharp`, C# read with tree-sitter's C# grammar and
  named in the form scip-dotnet 0.2.16 writes, in the package `.` of the manager `nuget`, but by
  every namespace a part is declared in, where scip-dotnet writes the innermost alone: a namespace,
  block or file-scoped, no part but a prefix, none for a type in no namespace; a class, struct,
  interface, enum, record and delegate a type, a generic named with its type parameters
  (`` `Pair<T>` ``), where scip-dotnet names it and a type of its name alike; a method,
  a constructor (`.ctor`, `.cctor`), a finalizer (`Finalize`), an operator and a conversion by the
  names .NET gives them (`op_Addition`, `op_Implicit`), a property, an indexer (`` `this[]` ``)
  and an event with accessors a function of its type, a method's or an indexer's second of one
  name `(+1)`; an
  explicit implementation named by the interface as written; a C# 14 `extension` block's members
  its class's; a field, a constant, an enum member, an event declared as a field, a local function
  and a statement at the top of a file no part. A `partial` type is a part of each file it is
  written in, the tree keeping the first, and one written twice in a file a duplicate there. Its surface is what another file of the assembly can
  use, a `private` or `file` declaration and a class member with no modifier left out, and its
  `global using`s; its `///` comments are comments. Each parameter of a method, constructor,
  operator or indexer is a part under it, written from its modifiers to its default value, an
  extension method's `this` its receiver and a `params` array, which the grammar writes as the
  list's own tokens, every argument from its place on; a primary constructor's are none. Read
  whole, each name a parameter binds in the body or a constructor's initializer is a best-effort
  use of it — not a member reached on a value, a named argument's name, a member an initializer
  sets, a type or a name declared — and each call by a name, generic or not, or on a value is kept
  with its arguments, a named one binding by its name; a constructor called is not, as scip-dotnet
  names such a call by its type alone. Its other uses are not read from the text. A symbol
  scip-dotnet writes joins the part where it defines it (`joins_by_place`): a type, method or
  property the part of its name there, a generic the narrowest part holding it, which is the
  generic, since scip-dotnet names it without its type parameters, a parameter the one of its
  name written there where its function is a part (`parameter_at` in the graph), and otherwise,
  as a field does, what holds it; a member it names and never defines, a record's positional property or a default
  constructor, joins what its owner joins, and a name in `.` no file defines, nor its owner, is
  a guess (`guessed`). `csharp/compile.rs` is its indexer, scip-dotnet, handed a `logos.csproj`
  Logos writes in the work directory and run there (`Directory::Work`), never on the
  repository's own projects, which scip-dotnet would restore, fetching their packages and running
  their build's tasks, nor in the root, where a `global.json` pinning an SDK not installed stops
  it: every C# file compiled by its whole path, escaped for MSBuild and XML, one MSBuild cannot be
  handed — a control character, a backslash, a root that is not UTF-8 — left out, against the
  newest .NET the SDK targets with every language feature and the implicit `using`s, with
  `--skip-dotnet-restore`, and with the `Directory.Build.props`, `.targets` and
  `Directory.Packages.props` MSBuild would import from above the work directory turned off by the
  environment, which MSBuild reads as properties before importing any. A type a package defines
  or a file a source generator writes is not there. `unread.rs` names the kind of code a file no
  language reads holds by its extension, case ignored — a Kotlin script, Objective-C++, Thrift and some forty
  more — so the index can say what it left out, beside the files a language refused as another
  kind (`SyntaxError::Holds`, MATLAB's `.m`): a file with no extension, a dotfile and one of a
  kind the table does not name are counted as nothing; a Vue, Svelte or Astro file is read, and
  so counted by no kind. `generated.rs` names a file a generator wrote from a schema by the path
  the generator writes, in its own case — `.pb.go`, `_pb2.py`, `.pb.swift`, every file under
  `GPBMetadata/` or `__generated__/`, `models_gen.go` — and the schema language it was written
  from, so the index counts it as the schema's and reads it as no language's, since its parts are
  the schema's own; a generator whose files are named as hand-written code is — protoc's Java and
  C#, gqlgen's `generated.go` — is not named, and its files are read; it also reads, from a
  generated file's first four kibibytes (`HEAD`), the schema its comments name it written from
  (`schema_named`: protoc's `source:`, connect-go's `Source:`, protobuf-es's `@generated from
  file`, before a relative `.proto` path with no `..`), and the name of the schema a file is
  likely written from where they name none (`stem`: its name less a generator's ending and a second
  plugin's `_grpc` or `_vtproto`). `grammar.rs` is the node
  kinds the reader acts on, per grammar — a `Grammar` borrows its tables, so a described
  language's is made from its description — and the kinds a hash marks where they start and end
  (`marked`): Python's blocks and statements, since indentation is no token, so a statement
  moved out of its block changes the hash, and none of Rust's; TypeScript's and JavaScript's
  statements and members, so that a `;` left out, which a line break stands for, hashes as one
  written, every `;` being dropped (`dropped`) but those a `for` holds (`dropped_kept_in`); Go's
  statements, declarations and members, its `;` dropped but in a `for` clause and before an `if`'s
  or a `switch`'s condition, and an empty statement no mark, since gofmt takes it out; none of
  Java's, which ends every statement with a token; and every named child of Kotlin's statement
  lists, file and class bodies, and of Swift's statements, file, type and protocol bodies
  (`marked_within`), since a line break ends their statements and no token says so, Swift's `;`
  dropped; and
  JSX text read word by word (`spaced`), so a line broken in it changes nothing. `tokens.rs` feeds a node's tokens
  to a hash, a mark where a marked node starts and ends, comments
  and spacing left out and a comma before `}` or `]` too, since a formatter adds one and it
  changes nothing, but not before `)`, where `(x,)` is a tuple: the signature hash is the
  attributes — every one above the item, however far, since an attribute is its item's across a
  blank line — and the item without its own name and its body, so an item renamed or moved is
  found again, the body hash the body, and a surface hash — of a file and of each module — the
  signatures of the items in it that carry a visibility, with their attributes, each impl block
  with a public method or of a trait by what it implements for which type and those methods'
  signatures, function bodies and constants' values left out, and each module in it by its own
  surface. `tests/fixture.rs` reads the crate under `tests/fixtures/shapes/`
  against the tables its README works out by hand from the source, in rust-analyzer's shape;
  `rust/uses.rs` reads a Rust file's uses — what each `use` imports, each function called by a
  name or a path, each type named, never a method called on a value or what a macro's arguments
  name — each from the part it is written in, with at most eight paths it may stand for, worked
  out from the imports and items in scope: a module's own, and a function body's before its
  module's, a name declared in a body standing for no part; a glob's paths worked out once per
  scope, an import followed through four more at most and sixteen scopes looked through at most,
  so no file makes a use cost more — and, beside them, each name a function's body writes that one
  of its parameters binds, read without the scopes a `let` or a closure opens inside it, and each
  call by the name written last before its arguments, whether a value is written before that
  name, and its arguments. `rust.rs` reads each parameter whose pattern is one name as a part
  under its function, `self` among them, with its place, the parameter as written cut at 500
  characters, and where its name is written in bytes and in UTF-16 and UTF-32 code units, which
  an indexer's columns count in; `parameter.rs` is that parameter, that call and `bound`, the
  parameters a call's arguments bind — a value before the name to a receiver in the first place,
  each positional argument to the parameter in its place and from a rest parameter's place on to
  it, a keyword to the parameter of its name, and nothing by place after a spread. `FileItems`
  carries a file's parameters only where its reader reads them, `None` saying it does not. `reference.rs` is that use, its paths and the `Rule` that gave
  each, which a joined use is labelled with — Python's own among them: `import-statement`,
  `enclosing-scope`, `self-attribute` and `re-export`, TypeScript's `import-path`, `import-alias` and
  `workspace-package`, and
  `http-path`, a request joined to a handler by its route, `jni-name`, a Java or Kotlin
  method joined to the function implementing it by the name JNI finds it by, and
  `generated-from`, a use of generated code joined to the schema part it was written from, and
  `parameter-name`, a parameter its function's body names, and `called-name`, a call joined to the
  one function of its language's files called as it is written. `called.rs` joins the calls of
  Swift, Objective-C and PHP, whose files say nothing of where a name comes from: each looked
  for by what its language calls a function by — Swift's name and labels, Objective-C's
  selector, PHP's name with case ignored — on `self` or `$this`, or in Swift bare inside a type,
  among its own type's methods first (`self-attribute`), on a name among the methods of the types
  of that name (`type-and-method`, a PHP `new` there alone), then among every function of the
  files (`called-name`); a Swift argument without a label taken for a parameter with none, then
  for any, as a trailing closure is written; one reaching several left out as ambiguous; the part
  a call is made from the narrowest function or type holding its line. `resolve.rs` joins the uses of a set of
  Rust files to the
  parts they reach by name — a call among functions, a type among types and modules, an import
  among both, a path opening with another crate's library name in that package, and
  `Type::method` among the methods of impl blocks of the type the path names, then of any type of
  that name, an inherent impl's before a trait's — each use joined to the one part it reaches, or
  counted unresolved or, where its likeliest path reaches more than one, ambiguous; a path that
  names no part where it leads followed through what the modules on it import — `pub use` under
  the name it is brought in by, renamed or not, or through a glob — at most 4 deep and 64 lookups
  a use, labelled `re-export`, every import taken for a re-export since a path through one that is
  not does not compile, and one a function makes for no module's; a use says nothing of its route. `layout.rs` is `place`, the package and module a Rust file is read as from
  its path alone, as Cargo lays a package out by default — the directory holding `src`, `tests`,
  `benches` or `examples` the package, the path below `src` the module, a test, bench, example
  or binary each a crate's root — with no `Cargo.toml` or `#[path]` read — and `Place::key`, a
  place written so no other writes it alike, each name after its length. `stored.rs` is what a
  file was read into as bytes an index keeps — Logos's own form, every length held to the bytes
  left before anything is reserved for it, bytes that are not one whole store refused, a file's
  routes written last but one, and its parameters and calls last after a byte saying whether its
  reader reads parameters, both always written so a store cut short anywhere is refused — and
  `PARSER`, the version an index keys every store by, so that a store is read only by the
  reader that wrote it; `tests/stored.rs` reads the fixture's files back as they were stored,
  refuses every store cut short or run on, reads every store with a byte changed without a
  panic, and holds the fixture's store to the SHA-256 written beside `PARSER`, so that a change
  to what a file reads into fails until the version is raised. `tests/layout.rs` places a file of
  each layout. `tests/read.rs` holds the naming and hashing rules on small sources and
  `tests/uses.rs` the rules uses are joined by; `tests/fixture.rs` holds the fixture's uses to its
  README's table of them, worked out by hand and checked against rust-analyzer's index;
  `tests/python.rs` holds the `tests/fixtures/pyshapes/` project to its README's tables, worked
  out by hand and checked against scip-python's index — the uses read from the text among them,
  each one the compiler finds too or one it leaves unjoined, and those the text misses counted —
  Python's hashing rules and its name lookup, imports and `self` on small sources,
  thousands of seeded random sources to reading into well-formed parts, and hundreds of seeded
  respacings — blank lines, comments, spaces and lines broken in brackets — to hashing as the
  source did; `tests/script.rs` holds the `tests/fixtures/tsshapes/` repository — two packages,
  one with no name, and a file above both, in every dialect — to its README's tables, worked out
  by hand and checked against scip-typescript's index, TypeScript's and JavaScript's hashing and
  surface rules on small sources — a reformat, a `;` left out, a trailing comma, a line broken in
  JSX text, a statement moved into or out of a block, an overload or decorator added — thousands
  of seeded random sources in three dialects to reading into well-formed parts, and hundreds of
  seeded respacings, a `;` left out among them, to hashing as the source did, and the paths an
  import, an `import()` and a `require()` name; `tests/components.rs` reads a Vue, a Svelte and an
  Astro component for the scripts read and those passed over, their lines counted from the file's
  top and their imports by path, and each `lang` for the grammar it picks; `tests/go.rs` holds
  the `tests/fixtures/goshapes/` repository — a module at the root and one nested in it, a method
  written in another file than its type, a test file of the package and one of an external test
  package, a grouped `type ( … )`, generics and `func _()` — to its README's tables, worked out by
  hand and checked against scip-go's index, Go's `go.mod` reading and placement, its hashing and
  surface rules on small sources — a reformat, a `;` joining statements, a statement moved out of
  its block, an exported or unexported signature, field, constant or variable changed — thousands
  of seeded random sources to reading into well-formed parts, and hundreds of seeded respacings to
  hashing as the source did; `tests/java.rs` holds the `tests/fixtures/javashapes/` repository —
  overloads and constructors numbered in order, a nested class, enum, record and annotation type,
  a local class in a method and in a lambda and one in an anonymous class, a test and a file of the
  unnamed package — to its README's tables, worked out by hand and checked against scip-java's
  index, its hashing and surface rules on small sources, and seeded random sources and
  respacings as Go's are, and Java's guess at a Kotlin function read as the function under its
  class, its companion or its file's class; `tests/kotlin.rs` holds the `tests/fixtures/ktshapes/`
  repository — overloads and extensions numbered, constructors, objects, companions and nested
  types, locals as no parts — to its README's tables, worked out by hand and checked against
  scip-java's index, its hashing and surface rules, statements joined on a line or split by one,
  a one-line body the grammar reads as an error, seeded random sources and respacings as Go's
  are, and the indexer's configuration, `javac`'s arguments and the files it refuses;
  `tests/swift.rs` holds the `tests/fixtures/swiftshapes/` package — two targets and a script of
  none, a protocol, an enum, an actor, initializers, a deinitializer, a subscript, overloads told
  apart by their labels, members parted by `;`, extensions of a type and of a nested one, locals
  as no parts — to its README's tables, worked out by hand, its hashing and surface rules,
  declarations the grammar wraps in an error, an unspaced operator read into a name, and seeded
  random sources and respacings as Go's are; `tests/objc.rs` holds the
  `tests/fixtures/objcshapes/` project — a class's implementation, its instance variables and a
  category, protocols with optional methods, C functions and a `static` one — to its README's
  tables, worked out by hand, MATLAB refused and Objective-C read by their text, selectors, its
  hashing and surface rules, and seeded random sources and respacings as Go's are;
  `tests/php.rs` holds the `tests/fixtures/phpshapes/` repository — two `composer.json`s, an
  interface, a trait, an enum, classes with promoted constructors and closures, a guarded
  function, braced namespaces and functions between HTML — to its README's tables, worked out by
  hand, its naming, hashing and surface rules, `if`s nested past the deepest block, and seeded
  random sources and respacings as Go's are;
  `tests/proto.rs` holds the `tests/fixtures/protoshapes/` schemas — nested messages and enums, a
  service with a streaming RPC and options, a proto2 schema with no package, a `group` and
  `extend`s, all compiled by `protoc` — and `tests/graphql.rs` the `tests/fixtures/graphqlshapes/`
  schema, its extensions and a client's operations, each to its README's tables, worked out by
  hand, with their hashing and surface rules, declarations the grammar wraps in an error, and
  seeded random sources and respacings as Go's are; `tests/sql.rs` holds the
  `tests/fixtures/sqlshapes/` files — a PostgreSQL schema, MySQL procedures between `DELIMITER`
  lines, T-SQL objects in `GO` batches and two migrations — to its README's tables, worked out by
  hand, how statements are split, its naming, hashing and surface rules on small sources, and
  seeded random sources and respacings as Go's are; `tests/prisma.rs` holds the
  `tests/fixtures/prismashapes/` files — a schema with its datasource, generator, models, an enum
  and a view, and a composite type in a second file — to its README's tables, worked out by hand,
  with its block, comment, hashing and surface rules on small sources, and seeded random sources
  and respacings as Go's are; `tests/mdx.rs` holds the `tests/fixtures/mdxshapes/` pages — one
  with frontmatter, imports, exports and headings and components in code, and one repeating a
  heading — to its README's tables of parts and uses, worked out by hand, with its heading, naming,
  import, component and hashing rules on small pages, and seeded random pages and respacings;
  `tests/routes.rs` holds the `tests/fixtures/routes/` service — a Python module of FastAPI and
  Flask decorators and a router made with a prefix, an Express server, a Go service on the
  standard library, gin and chi, a Rust service on actix and axum, a Java service on Spring and
  JAX-RS with a Feign client, a Kotlin one on Spring and Ktor, and a TypeScript client and a Vue
  component calling them — to its README's tables of routes, worked out by hand, with its
  method, base, placement, group, scope, resource, annotation and storage rules on small sources;
  `tests/cpp.rs` holds the `tests/fixtures/cppshapes/` repository — a C
  file and header, a C++ header and source: definitions in and outside their classes, overloads,
  a template and its specialization, an anonymous namespace and `static` functions, a `typedef`'d
  anonymous struct — to its README's tables, worked out by hand and checked against scip-clang's
  index, which grammar reads which file, its naming, hashing and surface rules on small sources,
  and seeded random sources, read as C and as C++, and respacings as Go's are; `tests/csharp.rs`
  holds the `tests/fixtures/csshapes/` repository — types in no namespace beside statements at the
  top of a file, a block namespace of every kind of type and member, a file-scoped one with a
  second part of a partial class and a `file` class, and a primary and a static constructor,
  `#if`, operators, an explicit implementation, an `extension` block, a generic and a type of its
  name, a partial class written twice and a namespace in a namespace — to its README's tables, worked out by hand and checked against scip-dotnet's index,
  its naming, hashing and surface rules on small sources, and seeded random sources and
  respacings as Go's are; `tests/described.rs` reads Lua, a language Logos is not built with,
  from `tests/fixtures/lua/` — tree-sitter-lua's published WebAssembly and a description of it —
  each part named, spanned and held as its README says, hashes that comments and spacing leave
  alone, the files it claims, a description or grammar changed naming another parser, what is not
  a grammar said on loading, threads reading at once, a description refused at the key and line
  it cannot be read at, and a language claiming a built-in one's files left out, and the indexer
  a description names run with its places filled in, joining by place where it says, a package
  it names carried by its parts, and a program named by a relative path, an unknown placeholder,
  directory or way of joining refused at its line; `tests/readme/`
  reads a fixture README's tables for it and `tests/fixture.rs`.
  `tests/trees.rs` reads thousands of seeded random sources and every Rust file of this
  repository, each placed by `place` and read back from its store as it was, a use in one crate
  reaching a part of another among them, and, ignored, the tree `LOGOS_READ_DIR` names,
  printing what it came to.
- **`crates/niobe-logos-repo/`** — reading a repository safely, since a repository is hostile
  input (§2.4) and every later reader calls this rather than open a file itself. Depends on
  `niobe-logos-core` only, and on rustix's `fs` for `openat` and `fstatat`, which std lacks, and
  its `process` to end a process group.
  `read.rs` is `Root`, the repository's root held open, and the one way a file of it is read: a
  regular file only, to a stated size, each directory on the way opened from the one above with
  no symbolic link followed, inside the repository or out, since git lists a link's target where
  it is in the repository — the file looked at before it is opened, so a FIFO or a device is
  refused unopened, and what is opened held to be what was looked at; each refusal a
  `ReadError` naming the path and what was found there, never a panic or a wait; and
  `open_regular`, the one way a file outside any repository is opened — what an indexer wrote,
  the file a driving program names — opened first without waiting, a link at its name followed
  or refused as the caller says, and then held to be a regular file, so a FIFO put at the name
  is refused unwaited.
  `add.rs` is how a file is added under the root and a directory listed, by the same directories
  and none followed where it is a link: `Root::add` makes each directory missing on the way with
  the mode `Access` names — the owner's alone for what is kept private — writes the bytes to a new
  file of a name nobody can guess, flushes it, and links it under the name asked for, which the
  system refuses where anything is there, so a file is never written over, a regular file there
  already is `Added::AlreadyThere`, and many writers at once leave one whole file; `Root::list`
  names a directory's regular files and its directories, a link to one none of them, and counts
  everything else, refused past the entries asked for, and `Root::list_first` the first of each by
  name to the entries asked for, every entry looked at and those past them counted (`past`). `Root::replace` writes over a regular file only where it still holds the bytes it was read
  as, by a staged file renamed over it, a link or nothing under the name refused as reading it is, and
  `Root::remove` removes one on the same terms.
  `tests/add.rs` holds all four to a link on the way and under the name, and eight writers adding
  one name at once.
  `git.rs` is `Git`, which finds the files to read — `git ls-files` of what is tracked and what is
  untracked but not ignored — the commit checked out (`head`, none before the first), the root of
  the work tree a directory is in (`toplevel`), the directory git runs its hooks from (`hooks`, `core.hooksPath` where it is set), and the files whose content differs from it, edited, staged or untracked (`changed`, from `git status`), each with how — edited, untracked or removed (`changes`) — and the lines of one that differ, from `git diff HEAD -U0` with no external diff, converter or driver the repository names and the path read literally (`changed_lines`), and the remotes by name and URL (`remotes`, from `git config`), and the first commit on the way to the one checked out that added each file under a directory, with the email it was authored under (`added`, from `git log --diff-filter=A` with no signature checked, since that runs the program the configuration names, each commit's header opened by a byte no path holds, so a file named like one is read as a file), and whether the index holds a file, so the next commit would (`in_index`), and the email git would author the next commit with (`author`, from `git var GIT_AUTHOR_IDENT`), every
  command with `core.fsmonitor` off, since it names a program a clone's `.git/config` can set, and
  optional locks off, so that `status` refreshes no `.git/index` — run as `program.rs` runs any
  program; each failure a `GitError` naming what was run, with the first line git said, defused;
  and each name that is not UTF-8 or no `RepoPath` kept apart, shown defused, rather than dropped
  or carried. `program.rs` is `Program`, how every program Logos starts is found and run: an
  executable file on the absolute entries of `PATH` alone, handed those, since Logos runs in the
  repository, where an empty or relative entry finds a program the clone commits, or one named
  by an absolute path, a relative one finding nothing — started in
  the directory and with the variables the caller names, in a process group of its own with
  nothing on its standard input, its output read to a bound and waited for, pipes and all, to a
  deadline, past either of which the whole group is ended (`RunError`) — and the group ended too
  the moment the program ends, before it is reaped, so nothing it left in that group outlives it
  or holds its output open — or with bytes the caller
  hands it on its standard input, written on a thread of their own so a program that does not read
  them holds nothing up (`run_fed`). `history.rs` reads what commits did, through `Git`: the
  newest commits on the one checked out, merges left out, and how many there are in all
  (`commits`), those made since one (`after`), each commit's author, time, subject and each file
  it changed with its versions before and after by blob, the hunks of its lines and whether it is
  binary (`read_commits`, one `git log --no-walk` for a batch, at `-U0` with renames found, with
  every setting a repository's config could turn to change what is read or to run a program set
  on the command line — no external diff, converter, signature check, pager or colour — and
  quoted names unquoted), and blobs by name, each to a size, through `git cat-file --batch` fed
  on its standard input (`blobs`). `tests/history.rs` reads a scratch repository's commits —
  a rename, a merge, a binary file and a name that is not ASCII among them — holds each commit's
  lines to `git show --numstat`, and holds a repository whose config names an external diff,
  converters, a pager, signature programs and an fsmonitor, and holds a signed commit, to running
  none of them. `tests/read.rs` provokes each refusal on
  a scratch directory: a FIFO, a link to `/dev/zero`, a link out of the root, a directory
  swapped for a link, a file past the limit, bytes that are not UTF-8. `tests/git.rs` lists a
  scratch repository with the real `git`, and runs stand-ins that fail, write names no path can
  be, flood their output, hang, or end leaving a child behind, holding their output open or
  not — that child checked to be ended, and the listing answered as the stand-in ends — and holds asking what changed to leaving `.git` byte for byte as it was.
  `Git::repository` says whether there is a repository at all: none where git fails or is not found
  and no `.git` is in the directory or above it, nor is it in a bare one, nor does `GIT_DIR` name
  one, an error where there is one and git refuses it —
  decided by the disk, never by git's words, which are in the operator's language. `folder.rs` is
  `files_under`, the files of a folder that is in none: a walk with no link followed, bounded in
  entries and in time, in the order of their paths, leaving out what the folder's own `.gitignore`
  files name (`ignore.rs`, git's rules, each file read to 256 KiB), dot-named folders,
  `node_modules`, `__pycache__` and a folder a `CACHEDIR.TAG` or `pyvenv.cfg` marks as a build's or
  an environment's. `tests/folder.rs` holds it to those, and `ignore.rs` to what the real git leaves
  out under 48 sets of rules.
  `tests/program.rs` runs a stand-in where it is asked, with the variables and `PATH` it is handed,
  and one named by an absolute path, a relative one, a missing file and a directory finding
  nothing.
- **`crates/niobe-logos-index/`** — the index, a cache (§2.7): one SQLite file, `index.sqlite`, in
  a directory the caller names — the user's cache directory, made for its owner alone, never the
  repository — shared by every repository indexed, so two worktrees read each file once. Depends
  on `niobe-logos-core` only, and on rusqlite over the SQLite it bundles, so the index behaves the
  same on every machine. `lib.rs` is `Index`: a `Store` of what a file was read into, kept by the
  SHA-256 of its bytes, the parser version that read it and where the file lies (`place`, as its
  language keys it, since a file's parts are named from where it lies and two files of the same
  bytes in two modules name theirs apart), in the reader's own form, which the crate does not read, and outliving every snapshot that names it, so a branch switched back to
  reads nothing again; and each repository's `Snapshot`, keyed by its root — the commit checked
  out, when its files were looked at, how many git listed, each file read with its content, what
  it looked like on disk and whether it lies over the commit, each file skipped and why, and each
  manifest listed with the package it names (`PackageFile`, read back alone by `manifests_of`),
  and how many files of each kind of code no language reads it holds (`Unread`, `None` for a
  snapshot an index laid out before they were counted kept, which says so), and how many files a
  generator wrote from each schema language (`Generated`, `None` the same way), and each such
  file with its bytes' SHA-256 and the schema it names (`GeneratedFile`, none for a snapshot an
  index laid out before they were kept), and each import alias read, in the order it is tried
  (`ImportAlias`, none the same way) —
  replaced in one transaction, which writes only the rows that differ, so a writer killed on the
  way or another saving at once leaves the old snapshot or the new, and refused where it names a file whose store is kept
  nowhere. Beside each snapshot, what each compiler-grade indexer last found (`Precise`), keyed by
  the program that ran: the indexer as it named itself,
  the commit and when it ran, and each file it read by the content it read, with its document in
  the reader's own form — one indexer's replaced whole in one transaction, every other's left,
  kept across snapshots, and refused
  for a repository never indexed, and listed without their files (`PreciseRun`); and the one graph
  built of each repository last (`kept_graph`, `keep_graph`), under a key that names everything it
  was built from, read back only under that key and replaced whole by the next, refused for a
  repository never indexed; an index of the layout that kept one answer a repository, which
  only rust-analyzer wrote, carries it over as rust-analyzer's and keeps its stores and history. `history.rs` keeps what was read of each commit — its author,
  time and subject, the lines it added and removed on each part with the file the part was in,
  and the parts it renamed or moved, or why it could not be read — by the reader that read it and
  the commit's name, so a commit is read once, all of a batch in one transaction. `attention.rs`
  keeps each turn read of a session — its tokens per model, the places its calls worked on, a
  part by its id beside the file it is in, and each file its edits changed with the lines added
  and removed where the record counted them, none for a file outside the checkout — by the source that recorded it, a Niobe session or a
  CLI transcript, and the turn's place in it, with the mark that says how far the source was read
  (`AttentionRead`, `KeptTurn`); a source read again from a turn replaces that turn and every one
  after it, in one transaction, and a repository never indexed is refused; an index laid out
  before the changes were kept forgets its turns, so each source is read again whole. A file there that is no SQLite database, or an index of another
  layout, is emptied and laid out again. `tests/index.rs` runs it on a real file: a store and a snapshot read back,
  a reopened index, a file that is no index and one of another version, eight threads opening a
  new index at once — SQLite refuses a change to write-ahead logging that meets another's lock
  without waiting, so it is asked again to the busy timeout — two processes saving at once and a
  writer killed ten times mid-save, each leaving a whole index SQLite checks, and
  nothing written beside the directory it is given.
- **`crates/niobe-logos-scip/`** — the compiler tier: what a SCIP indexer such as `rust-analyzer
  scip` wrote of a repository, read as hostile, since the indexer ran the repository's own build.
  Depends on `niobe-logos-core` only. `wire.rs` is as much of the protocol buffer wire format as
  SCIP uses, every length held to the bytes left, a number of more than ten bytes or past 64 bits or a group
  refusing the whole file with where. `lib.rs` is `read`: the indexer's name and version, and each
  document — its path, each occurrence's line, column, symbol and whether it defines, imports or
  uses it there, and which symbols implement which — a symbol local to a function kept apart,
  numbered in the order the document first names it, with where each occurrence of it is and
  whether it defines it there, against the same room as every other occurrence, and a symbol not
  in Logos's form, a range of neither three nor four numbers and a document whose path
  is not a file inside the repository, or one seen before, counted and left out, so the rest still
  reads — a range written number by number held to its fifth, past which it is no range, and the
  occurrences past the 16 Mi one index keeps (`MOST_OCCURRENCES`) counted as bounded and left out,
  each symbol held once — an index past 512 MiB refused unread. `Document::encode` writes a document back as a SCIP
  document of just those fields, which an index keeps and `Document::decode` reads on the same
  terms, refusing one it cannot keep whole, and `Document::only` keeps every local and the occurrences of the
  symbols asked for. `tests/read.rs` reads the index rust-analyzer wrote of the `calls` fixture —
  a trait method called on a value, through `dyn` and in a generic, and a module reaching another
  only through a re-export — against the definitions and references its README works out by hand,
  stores each document and reads it back, and cuts the index short at every byte, changes every
  byte and reads random bytes, none of which may panic; and the index scip-python 0.6.8 wrote of
  the `pycalls` fixture — a package whose `__init__.py` re-exports a class and holds a function,
  relative imports, a method called through a subclass — against its README's tables the same
  way, the README saying which three references name a module the project does not define; and
  the index scip-typescript 0.6.2 wrote of the `tscalls` fixture — two packages under a root
  naming none, one importing the other by name through `paths`, a script in no package, a method
  called through an interface, a function held in a `const` and called from JavaScript, a class
  re-exported — the same way; and the index scip-go 0.2.10 wrote of the `gocalls` fixture — a
  package in two files, another importing it by the module's path, a command, a method called
  through an interface and one through a struct, a struct's field named — the same way, its README
  saying how each field's reference joins its struct; and the index scip-java 0.14.2 wrote of the
  `javacalls` fixture — three packages, types imported by name, a method called through an
  interface and one through a class, a constructor called by `new`, a public field read from
  another package — the same way, its README saying how each reference joins; and the index
  scip-clang 0.4.3 wrote of the `cppcalls` fixture — C and C++ headers and sources, a virtual
  call through a base, a `static` function of one name in a C file and a C++ file, prototypes, a
  macro, `#include`s, an unscoped enum, a global and `std::vector` — the same way, its README
  saying how each reference joins and which call scip-clang leaves out; and the index
  scip-dotnet 0.2.16 wrote of the `cscalls` fixture — a call through an interface, a `partial`
  class in two files with its overloads in the second, namespaces two deep and none, a generic,
  an extension method, an indexer and a record's positional property — the same way, its README
  saying how each reference joins and what scip-dotnet names nowhere. The `tsmerge` fixture is a name declared twice, overloads and a
  `declare module` and `declare global` adding to another's, which scip-typescript names once for
  each declaration wherever the name is written.
- **`crates/niobe-logos-records/`** — records, in the format `docs/records.md` lays out, as bytes:
  it touches no file. Depends on `niobe-logos-core` and on `toml`'s parser alone, without serde.
  `write.rs` is `write`, the one form a decision is written in, and `write_withdrawal`, a
  withdrawal's — its keys in a fixed order, one
  escaping, its time to the millisecond in UTC — so the same decision is the same bytes, named by
  their SHA-256 (`name_of`), and refuses a part held at another commit than its record and a time
  outside the years 0 to 9999. `read.rs` is `read` and `read_named`: a file past 32 KiB refused
  unparsed, one whose name is not its hash refused, its header parsed into an untyped table and
  each key taken by the reader that knows it, so a key left over refuses the record; a kind it does
  not know is `Read::OtherKind` and a newer version `Read::Newer`, neither read further.
  `extensions.rs` is the `[x.<namespace>]` tables, kept and written back in order, each value as a
  fact holds one. `civil.rs` turns a moment into its UTC date and back, and `written_time` is a
  moment as a record writes it. `tests/records.rs` writes
  thousands of seeded decisions — with quotes, backslashes, header lines and wide characters in
  their words — and reads each back as itself, and refuses what the format page refuses.
- **`crates/niobe-logos-proto/`** — what an agent asks Logos and what Logos answers, as JSON:
  the shapes `logos mcp` and `logos serve` read (`ask.rs`) and write (`answer.rs`), and those
  `logos card`, `logos find` and `logos refs` print as `--json`, `find` the one of them both read
  and print, every one
  refusing a key it does not hold, and `budget.rs`, the tokens an answer may take — four bytes of
  its JSON a token, rounded up, said in every answer — and `Spend`, which cuts a list at the first
  entry past what is left and hands the rest back, so a list is a prefix of what was ordered and
  what was cut is counted, each entry measured as the answer it is in is written (`Measure`:
  serde's own JSON, or the JSON `logos mcp` writes with marks, so a budget says what was handed
  on). Depends on no workspace crate, on serde and on `serde_json`, whose
  `preserve_order` keeps an object's keys in the order they were read. The JSON Schemas under
  `schema/` at the root describe the same shapes; the tools' argument schemas are bundled from
  there, and `tests/schema.rs` holds every shape, with every field and with none it may leave
  out, to its schema, through a checker of the part of JSON Schema those files use, written in
  `tests/checker/`, which fails on a keyword it does not read and which the CLI's tests include too.
- **`crates/niobe-logos-cli/`** — the `logos` binary. `main.rs` reads what a run was asked for off
  its first argument: `--version`, `--help`, `index` (with `--precise`), `status`, `languages`, `links` (with
  a path), `decide`, `withdraw`, `decisions` (with a path or a symbol), `history` (with a path or a symbol), `node` and `graph` (each with a part and `--json`), `init` (with `--user`), `hooks` (with `install` or `remove`, and `--agent`), `hook` (with an event), `mcp`, `serve`, and a refusal of everything else,
  an unknown argument shown through `printable.rs`, since a terminal acts on what it is sent.
  `index` builds the index of the repository the working directory is in, and `status` brings it
  up to date, as `links` and every command that answers from the index do, and says what it
  covers — the commit, when it was taken, the files lying over the commit and those not read
  and why, the code no language reads by its kind, the most first (`unread`), and the code
  generated from a schema by the schema language, which no language reads (`generated`) — both
  from the index in the cache directory `cache.rs` names: `LOGOS_CACHE_DIR`, else
  `$XDG_CACHE_HOME/logos`, else the platform's own, an absolute path only, refused where it lies
  inside the repository. Every run reads its languages as the built-in set and those the user
  added: `languages.rs` names the config directory — `LOGOS_CONFIG_DIR`, else
  `$XDG_CONFIG_HOME/logos`, else `~/.config/logos` on every platform, never a repository's — and
  reads each `.toml` in its `languages` directory, 64 at most by name, as a description of a
  mebibyte at most, and the grammar it names beside it, 64 MiB at most, each through the
  repository crate's `Root`, so a link, a FIFO or a device is refused; `index` says how many were
  not read, and `languages` lists those built in and those added, each grammar compiled there so
  one that cannot be is said, with why every other file was not read. `indexing.rs` asks git for the files, the commit and what lies over it at
  once — or, in a folder that is in no repository, walks it for its files, with no commit and
  nothing over it — reads each manifest a language names that git lists, a mebibyte at most, for the package
  it names, which places the files below it and is kept with the snapshot, then reads each file it lists that a language of the set claims: one whose size, times and inode are as the last
  snapshot saw them, and which was last written more than two seconds before that snapshot was
  taken — a file saved within the same tick as it looks the same — is taken as it was, without
  being opened; any other is read and hashed, and parsed only where no store of those bytes,
  that parser and that place is kept, the reading and the parsing spread over the machine's processors
  and done in batches of no more than 256 MiB of text by the sizes looked at, a file whose size
  is not known counted as the largest read, so many large files are never held at once;
  and each file a generator wrote is read to the same bound, hashed and kept with the schema its
  first comments name (`generated_files`), one that cannot be read left out, and the import
  aliases the repository sets (`aliases.rs`, kept as `aliases`): each `tsconfig.json`,
  `jsconfig.json` and `tsconfig.*.json`'s `compilerOptions.paths` and `baseUrl`, a mebibyte at
  most, under those it `extends` inside the repository, sixteen deep at most — one naming a
  package passed over — each scoped to its folder, its targets from its `baseUrl` or else the
  folder of the file that set `paths`, a `baseUrl` alone a `*` tried last, and SvelteKit's `$lib`
  beside a `svelte.config.*` and Nuxt's `~`, `@`, `~~` and `@@` beside a `nuxt.config.*`; a Vite
  `resolve.alias` or SvelteKit's `kit.alias` is code and not read, nor a target climbing out of
  the repository or a pattern of two `*`s, 1,024 patterns a file at most. Nothing
  is answered from git hooks or a process left running: the index is as new as the last `logos
  index`. `index --precise` runs `precise.rs` after it: the indexer of each language that has one and
  claimed a file indexed, in the set's order, run once for all the languages sharing it
  (`indexers`) — `rust-analyzer scip` for Rust, `scip-python index` for Python, `scip-typescript
  index` for TypeScript and JavaScript, `scip-go index` for Go, `scip-java index` for Java and
  again for Kotlin after `javac` builds the Java (`precise::build`, said as how many files it
  built of those it was handed and in how many rounds, or why it built none),
  `scip-clang` for C and C++, `scip-dotnet index` for C# — each found on the
  absolute entries of `PATH`, handed the surroundings the files were placed among and a work
  directory under the cache that holds any file it names (`Invocation`), run in the repository,
  or in that directory where it says so (`Indexer::directory`), with its build there
  (`CARGO_TARGET_DIR`), nothing on its standard input, a mebibyte of its output read and fifteen
  minutes waited, every indexer and every round built before one held to thirty minutes for the
  whole run (`Ceiling`), past which none is started and those left unrun are named — and only
  when the operator types it, since rust-analyzer builds the code and
  runs its build scripts and macros: nothing a repository holds asks for it, and nothing on the
  way to an answer runs it. What it wrote is read as a regular file to the SCIP reader's bound;
  each document is kept, with only the symbols of the packages its definitions are in, for a file
  whose content was the same before the first ran and after the last, a generated file among
  them, whose documents are said apart as `generated from a schema`, the syntax tier's index
  brought up to date once for all, and the file it wrote removed once read. Each indexer's answer
  is kept under its own name, so one that fails leaves another's: a run that fails, an index cut
  short or one too large is said after what the syntax tier and every other indexer did, which
  stands, as does what that indexer kept of each file before. `links` names each indexer's run, and
  each indexer of a language indexed that never ran. `links` builds the
  graph from the index (`graph::load`) and prints the links between the parts under a path: their
  uses, how many the compiler resolved, best effort where not all, and the part a link passes
  through, with each part its uses came through and how many where there are several. `graph.rs` is the code graph: a tree of the folders and files git lists and the parts
  each file's syntax names, each parameter under the function it is one of, a part named twice kept once and counted, what it holds held by its
  own file's part where that file kept it and by the file otherwise, and the uses between them —
  the compiler's, exact, for each file whose content is what its SCIP document was read from, and
  the syntax tier's, best effort, for every other — each compiler use's kind and way read from the
  path the file writes on its line, an import where the syntax tier read an import on the line,
  and an import written as a path from the file's folder (`imported_paths`) joined, best effort
  under `import-path` and direct, to the file it names — itself, a `.ts` or `.tsx` written as the
  `.js` it compiles to, with one of `TRIED`'s extensions after it, or a folder's `index` — and one
  written as a specifier (`graph/aliased.rs`) joined the same way under `import-alias` through the
  alias of the nearest scope holding the file that fits it, an exact pattern before the longest
  part before a `*`, its targets in order, a scope that reaches no file giving way to the next out,
  or else under `workspace-package` to the folder, or its `src`, of the one `package.json` that
  names the package it opens with, a name two give naming neither and a manifest's `exports`
  and `main` not read — from a
  file whose content is not what the compiler read, or to one the compiler never read, a
  component among them, and never where the compiler read both, and each HTTP route a file
  requests (`http_paths`) joined, best effort under `http-path` and as a call, to the parts that
  serve a route it meets — the same method or either any, the same number of segments, each the
  same or a parameter on either side, one at least the same on both — whatever language either is
  written in: to those whose parameters line up with its own most closely, a handler written for
  the segment it writes before one with a parameter there, and to none more than one place apart,
  nor to any where it meets more than three by a parameter of its own alone (`VAGUE`), a path
  built from a choice the code makes naming none of them, nor to a route a Go test file
  (`_test.go`) serves, which stands in for the handler under test, and each Java or Kotlin
  method joined, best effort under `jni-name` and as a call, to each function of another
  language whose name is the one JNI looks the method's implementation up by (`graph/jni.rs`:
  `Java_`, the class's binary name and the method's, parted by `_` and escaped as `_1`, `_2`,
  `_3` and `_0xxxx`, `$` of a nested class among them, a Kotlin function at a file's top in the
  class `FileKt`), every overload of the name where the function's name holds arguments after
  `__`, which are not read, a method whether or not it is declared `native`, which is not read,
  and a function `RegisterNatives` hands the JVM not at all, and, where `build_with` is handed the
  snapshot's generated files, each compiler use of a symbol a Protobuf-generated file defines
  whose bytes are those the compiler read joined, best effort under `generated-from`, to the part
  of the schema it was written from that the generator named it after (`graph/generated.rs`): the
  schema named by its comments, found among the schemas read by that path's end, or else the one
  of its stem's name, the one sharing the most directories with the generated file of several
  and none of two sharing as many; the part the generated name opens with at a word's start —
  `_` or a capital — looked up by name word by word, the longest first, the part nested under it
  after `_`, after `New`, `Register`, `Unimplemented`, `Unsafe` or `add_` where a plugin writes
  them before a service, and a member of an RPC's name, or of its lower-camel spelling, that RPC;
  the use the part itself, a call where it is an RPC, only where the name names it whole, and the
  schema file where no part's name says; a schema the repository does not hold leaving the use
  unjoined,
  a call where it reaches a function named as written and nothing writes the way, a `const`
  holding an arrow function among them; a name written once is one use, however many
  declarations the compiler names there — the first of them that adds to none
  (`Language::adds_to_another`), or else the first, and of those the one that is a part itself
  before one reached through what holds it, a name whose own declaration is outside the
  repository no use of what adds to it, and a name the language says the compiler guessed at
  (`Language::guessed`, handed every symbol a document defines) a use of nothing, but where the
  language reads the guess as a declaration a compiler defines or a part is named for
  (`Language::meant`), a use of that, best effort under the rule's label; for a language
  that `joins_by_place`, a compiler's symbol reaches the node where a file whose content is what
  the compiler read defines it, the one in the use's own file where two files define it, or else
  the one part it is wherever it is one, as a `partial` type is, the part of its owner where the
  compiler never defines it and no part is of its name, a file
  the compiler names (`Language::file_named`) is a use of that file, and a name declared outside
  every function's body is no use; a use is from the narrowest part holding it that the tree
  holds in its file, a part left out as a duplicate, as each C program's `main` but the first,
  being another file's, so such a use is the file's:
  through the longest module that path names before the part's
  own name, direct where that module holds the part, unsaid where no path is written or where it
  runs through the module the use is in or one around it other than the crate's root — `super::`
  from an inline module or a `mod tests;` reaches what the module above imported, and that import
  says the way.
  `anchoring.rs` is where a decision lands: `Asked::parse` reads `--about` as a symbol or
  `<path>[:<line>]`, and `Parts::named` puts it on the narrowest part holding it — a function or
  type by its signature and body hashes, a file or namespace by its surface,
  and a folder or a file the index does not read by its path; with nothing named, `changed` reads
  the uncommitted change from git and `Parts::diffed` puts it on the parts holding the lines of
  code it changed — blank lines and comments that document nothing left out by `code_lines`, read
  from the file as it is now, since no part holds the space between two — and on the file where
  a line of code is in no part, an untracked file whole and a removed one by its path, the
  files themselves past
  32 parts, refused past 32 files, and the repository's root where nothing changed.
  `.logos/` itself is never counted as changed. `freshness.rs` is how a record's part stands
  now: `Now` holds every part the index reads by its node and by its hashes, so a part still at
  its node is compared hash for hash, one gone from it is found where the same hashes stand —
  moved to one node, ambiguous among several, gone where none — and a path the index reads no
  file at is asked of the disk; what is compared is the part's own tokens, never what is around
  it. `tests/freshness.rs` is the freshness gate: thousands of crates generated from a model, a
  decision held on every function, type, module and file through the anchoring a decision is
  made with, one to three seeded edits made to the model — a token changed in a body, a
  parameter, a return type, a visibility or an attribute changed, a field added, a part renamed,
  moved, deleted or copied, a file renamed — and the crate written again in another layout of
  spacing, line breaks, comments and trailing commas; every decision must read as the model
  says, worked out from its tokens alone, and read fresh against the crate as it was in yet
  another layout. `deciding.rs` is `decide`, `decisions` and
  `init`: `decide` brings the index up to date, anchors the decision, writes it as a person's,
  model and session unknown, and adds it under `.logos/records/` — or, with `--private`, under the
  data directory `store.rs` names, readable by its owner alone — saying where it landed and where
  it is kept; `decisions` lists every record on a part and under it, the operator's own before those that
  may be someone else's and each group newest first, a time still to come read as now, each with
  who added it (`origin.rs`: by the email of the commit that added it against the one git would
  author the operator's next commit with; in a folder that is in no repository nothing says, so
  each shared one may be someone else's and hides none), each part it
  holds with how it stands now, those on code changed since counted, the superseded hidden and
  counted — but by a record that may be someone else's, which hides none of the operator's and is
  named under the one it claims — a part that moved counted where it stands now, each part below counted by the step under the one asked about, a part since
  removed counted on the root, and every record not read said with why; `init` lays the records'
  directory out with a README and a `.gitattributes`, and says, for each remote on a host that
  serves public repositories, by its name and never its URL, that the shared records are as public
  as it. `store.rs` is where records live — the shared directory, the private one under
  `LOGOS_DATA_DIR`, `$XDG_DATA_HOME/logos` or the platform's own, by the SHA-256 of the root's
  path, and the commits' sessions beside it — and reads the records in one, each through `Root::read` to the format's bound and under
  its own name, what cannot be read kept apart with why: the first 100,000 entries by name and no
  more once those read hold 128 MiB between them, the rest counted as left out, and a directory
  that is a link or cannot otherwise be listed one entry unread under its path, so every answer
  that reads records still answers and says so. `tests/decide.rs` runs the binary on a
  scratch repository with the real `git`: a line anchored to its function, the change and the root
  anchored when nothing is named, the counts at the root, a folder and a file, a correction that
  rewrites nothing, words claiming an author that gain nothing, two branches merged, a private
  record, `init`'s warning, records a clone planted, and a records directory that is a link.
  `claims.rs` is which decisions no longer stand (`Claims`), read off what the records say of each
  other: superseded or withdrawn, by a record of the operator's or, for one that may be someone
  else's, by any (`Kept` the records of both kinds read at once, with where each came from); what a record possibly someone else's claims of the operator's is only named, the first few and the rest
  counted, so that no number of them pushes a decision out of an answer; and
  one withdrawn supersedes nothing unless it was replaced and the last to replace it, however many
  later, still stands, the chain walked and never
  followed by recursion. Everything that lists or counts decisions asks it. `withdrawing.rs` is
  `withdraw`, for the command and for `logos serve`, and no tool of `logos mcp`: a decision's file
  deleted where no commit holds it and the index does not either, a private one's too and any in a
  folder in no repository, and a withdrawal recorded beside it otherwise, saying which, and which
  older decision stands again. `tests/withdraw.rs` runs it on that scratch repository, whose helpers
  both share in `tests/common/deciding.rs`.
  `finding.rs` is `find`, for the command, `logos serve` and `logos mcp` alike: the parts a text
  names, then the decisions in force that hold it in what was decided, why, what was turned down or
  the rule — private ones too, matched as a name is, by its lowercase, with no index, no meaning and
  no model — gathered in the order `decisions` lists them (`deciding::gathered_where`), twenty
  listed, those superseded or withdrawn that hold it counted alone, each with the words of its
  reason around the first place that holds the text, and how its parts stand read only where a
  decision is listed, so a text no decision holds costs the command no file's parts.
  `tests/find.rs` runs it on that scratch repository, each of the three ways the same, and
  `tests/find_budget.rs` times it over ten thousand decisions.
  `decide` records through `deciding::record`, which takes who decided, so `logos mcp` and
  `logos serve` record by the same path. `lines.rs` is JSON-RPC 2.0 a line at a time: a line past
  a mebibyte passed over to its end unheld and refused, one that is not UTF-8, JSON or a request
  refused, a notification answered with nothing, and a request whose answer panics failed alone
  (`catch_unwind`, which the release profile's `panic = "unwind"` keeps working), the next line
  read each time. `answering.rs` gives the answers in `niobe-logos-proto`'s shapes, reading through
  `Serving`, which `logos serve` and `logos mcp` keep between answers: the repository opened once
  and the graph, the history and the turns read from it, every answer first asking git, Niobe's
  store and the CLI's transcripts what moved, so no answer is older than the disk when it was
  asked — the graph kept under the key the index keeps a built graph under, the history and the
  turns with it, the history while it was read whole and the turns while none was new, the records
  read again every time, and everything dropped where another process wrote the index
  (`Index::written_elsewhere`, SQLite's `data_version`) or its file was removed or replaced;
  `tests/mcp.rs` and `tests/attention.rs` hold a file saved, a commit, a decision another process
  recorded, the index removed, a history past one question's 200 commits, and a turn read first by
  another process and then by the server itself. The answers: `decide`, saying
  how the decision landed; `node`, a part's code facet — its children and its links with the
  other parts under its parent — and its decisions facet, each decision's text under `quoted`
  with who recorded it, when, how each part it holds stands, and the commit that brought its file
  in (`Git::added`), and for one on code changed since, the commits that changed that code after
  that commit (`changed_since`); its work facet, the commits that changed it per type of work,
  its own and with the parts under it, and the agents' edits to it, its own file's and with the
  parts under it, beside the edits no part holds (`agents`); its attention facet, the tokens each model spent on it,
  its own and with the parts under it, beside the repository's measured totals and what no turn
  tied to code, with the rule that shared them; its proofs facet, the code-proof reports on it
  and under it, to the budget after its links, each with its outcome, how its part stands, the
  commit it checked and the one that brought it, and its text quoted; each decision whose rule a
  proof holds with that report's outcome and how each part it is on stands (`rule_held`); and
  `graph`, a level's parts and links, each part — and each of a `node` answer's children — with
  its `totals` under it, the tokens shared out to it with its cache reads apart, the lines the
  commits read changed, the bug-fix commits and the decisions that stand, read from the
  same history, sessions and records as the part's own answer and summed as its facets sum them,
  the decisions counted by `deciding::standing_under`, each record's places worked out once for
  every part; `node` and `graph` each with the tier its uses were read
  at, the code no language reads, by kind, and the code generated from a schema, by the schema
  language; each cut to its budget. `history.rs` reads the newest 5,000
  commits into the index where it does not keep them, a hundred at a time: each version of a
  file a language claims that a batch stands on parsed once by the syntax tier, a removed line put on the narrowest
  part holding it before the commit and an added one on the narrowest after, and the parts the
  commit moved — a file renamed, a part gone from one place and come to another with its
  signature and body, where one alone on each side has them, or at its place in a renamed file.
  Each version is placed among the manifests the last index kept, and what is kept of a commit
  is keyed by them, so a manifest naming another package has history read again.
  `logos index` and `logos history` read it whole and say how much they read; a question reads
  at most the newest 200 commits the index does not keep, and only the newest run of commits with
  none unread between is laid on the tree. `worked.rs` lays that history on the tree as
  it is now, the newest commit first, each move followed back to where the part is now and a part
  since deleted put on the narrowest part around it still there, and sums it up the tree, a
  commit counted once on each part. `history_command.rs` is `logos history`: the commits that
  changed a part and the parts under it, newest first, each with the session it was made in where
  one was told, with the decisions on them by when they were recorded, and those withdrawn by when
  they were, with why. `sessioning.rs` is
  `logos serve`'s `committed`: a commit linked to the session the program driving the agent saw it
  appear in, kept on this machine alone in the data directory beside the private records, a file
  a commit holding the session's id, the first session told standing as a record does, and read
  back for the commits a listing names, a link that cannot be read left out. `tests/history.rs` builds a repository commit by commit — a rename, a function
  moved to another file, a commit typed by an emoji, one typed by nothing, and a decision on code
  changed after it — and holds each part's counts to the tables `tests/fixtures/history/`'s
  README works out by hand, each commit's lines to `git log --numstat`, and the decision's
  `changed_since` to the commit after it. `attention.rs` reads the tokens each turn of a session
  spent, and the calls it made, from what recorded it since the index last read it:
  `attention/niobe.rs` the repository's `.niobe/sessions.db`, opened read-only and only as a
  regular file in a `.niobe` that is no link, the file itself no link either, and refused, saying
  why, where git lists it — Niobe keeps `.niobe/` out of git, so a listed store arrived with the
  repository and is no record of this machine — each session's `user_message`, `usage`, `tool_call_start` and `file_change` events
  from the first of its last turn read, at most 100,000 of them a reading — a session with more
  read on by the next question from the last turn it began, and the attention's `unread` saying
  in how many sessions it stopped short — a prompt opening a turn, a change to the agent's own
  notes (`scope` `agent_memory`) left out, and the CLI conversations Niobe drove; and
  `attention/claude.rs` the CLI's transcripts of the repository's root, under `CLAUDE_CONFIG_DIR`
  or `~/.claude`, in the folder named by the root with each character not a letter or digit made
  `-`, all but the conversations Niobe recorded, each a regular file to 256 MiB, a line to 16 MiB,
  4,096 files at most: a turn opened by a `user` record that is no tool result, the CLI's own or a
  sub-agent's, a message's usage the last of its records gives, `<synthetic>` left out, and a
  sub-agent's file under the session's folder laid on the turn whose prompt came last before it,
  a file an edit changed read off the result the CLI kept of the call (`toolUseResult`) — the
  lines its patch marks, or every line of a file written new — and each transcript read again
  whole where its length or time moved. `attention/places.rs` puts each call on
  the places it worked on — a read with a line range on the narrowest part holding those lines,
  an edit on the part holding the text it wrote as the file holds it now, a write on the file, a
  search on the file or folder it names, a shell command on the files and folders git lists that
  its words name, 64 at most, and a path that is not inside the root nowhere — and
  `attention/shared.rs` shares each turn that spent tokens out among them, a place once for each
  call there, by largest remainder for each model and kind of token apart, the places laid on the
  tree as it is now as `worked.rs` lays a commit's, summed up the tree and settled against the
  measured totals in the `Ledger`, what no place was given its untied, and sums each edit on its
  file up the tree, an edit to a file outside the checkout or not listed by git counted untied
  (`Edited`); `logos index` brings it up
  to date and says how many turns it read. `attention_command.rs` is `logos attention`: a part's
  tokens per model with the parts under it and its own, the parts under it the most first, and
  the repository's measured totals and untied. `naming.rs` finds the part a run or a tool names:
  a symbol or a path the tree holds, else a `path:line`, the narrowest part holding that line or
  else its file, else a name — a symbol's last word — and a name several parts carry refused with
  the first twenty listed by symbol and parent, each defused, never one picked.
  `node_command.rs` is `logos node`: the node answer at the largest budget, as `--json` in the
  published shape or as text — the part and its parent, its children, its links with the parts
  beside it and what each passes through, its decisions newest first with who decided and how
  each stands, its commits per type of work and the agents' edits, its own and with the parts
  under it, the tokens per model with cache reads apart, an em dash where there is no figure, and
  its code-proof reports — every text a record holds defused. `tests/node.rs` lays the attention
  fixture out with a second commit and a decision, holds each part's figures to the table its
  README works out by hand, names a part each way, refuses a name two parts carry, holds `--json`
  to `schema/answers.schema.json` through the proto crate's checker, prints a decision's
  direction mark defused, reads the tokens from the transcripts without Niobe's store and an
  em dash without either, and holds each part of a level's totals, after a fix commit, to its own
  answer's facets and to the README's figures. `tests/common/mod.rs`'s `lay_out_attention` lays that fixture out for
  both. `graph_command.rs` is `logos graph`: the graph answer at the largest budget drawn by
  `drawing/`, the picture and every link under it — those drawn rising and those left out named —
  or the matrix as a numbered table, and as `--json` the answer with the drawing beside it
  (`DrawnGraph`), which `logos serve`'s `drawn` answers too (`graph_command::drawn`). `drawing/order.rs` puts a level's parts in the order that sends the fewest uses
  against it — Eades' heuristic, then each part moved where it costs least — a link still against
  it rising, and a link with it that a path of such links already joins implied and not drawn;
  `drawing/flow.rs` hands the boxes and the links, each turned to go down, to graphlay, pinned at
  one version read whole, and fits its pixels to character cells itself: each column rounded,
  each sideways run given a row under the layer it leaves, one below every run it would touch,
  and an upright that rounding put on another line or a box's inside moved aside the fewest
  columns that help, the whole laid out again a column wider apart, four times at most, where
  lines still touch, and given up then; `drawing/paint.rs` paints it one character to a cell,
  each crossing showing both lines, a head over that and the frames over everything, a line
  leaving a box marked on its frame; `drawing/mod.rs` draws a box's name as printable ASCII, any
  other character as its escape, so every cell is one column, sizes each box by its rows of
  text, puts the parts no drawn line joins
  in rows in the middle under the drawing, and gives a level of more than 40 parts, or one graphlay cannot lay
  out clean, as the matrix of its uses in that order. `flow.rs`'s test lays out a thousand seeded
  random levels and holds that no box overlaps another, every line runs straight between turns,
  never up, from a box's foot to another's head, no cell holds two lines going the same way or a
  line and a box's inside, and at most one level in 200 is refused, and holds that count itself
  to a line through a box, two along each other and two crossing. `tests/drawn.rs` draws small
  repositories written there: a level against its picture read by eye, with a link rising and one
  implied, the JSON's boxes and routes against each other and the schema, a name with a
  direction mark shown by its escape, a level of one part alone, and one of 41 parts as its
  matrix, its uses summing to the links'. `structure_command.rs` is `logos structure` and
  `logos serve`'s `structure`: a level of what the repository is made of, drawn by `drawing/` with
  each component's box holding its name and the first sentence of what it is for in ASCII and
  Latin letters, a cell to a character, then each component, link and what no longer fits in
  words. The library's `structure.rs` works the level out: the components
  `.logos/structure.toml` names (`structure/written.rs`, a TOML header walked by hand, 256 KiB at
  most, refused whole at its first key that is not one), else at the top the packages of the
  manifests git lists (`structure/packages.rs`), else the modules, more than twelve of them put
  into groups by the uses between them (`structure/grouping.rs`, in whole numbers and in the order
  given, so the same code groups the same way every time); what no component holds is
  `everything else`, tests and the like are counted and their uses left out, and where what was
  written no longer fits the code is said. `answering::structure` sums a component's tokens and
  lines from what it holds less what another holds inside it, and gives no count of fixes or
  decisions, since one on two of its parts would be counted twice. `tests/structure.rs` draws
  small repositories written there. `docs/structure.md` is the file's format. `reading_command.rs` is `logos card`, `logos find` and
  `logos refs`, each naming its part through `naming.rs` and answering from the library's
  `reading.rs` — a part's card: its kind, where it is written, its signature as written, cut at
  2,000 characters, the parts using it the most first, five named and the rest counted, a
  function's parameters as written, fifty listed and the rest counted, and, where its language's
  parameters are not read, that they are not — a function's value passed to a parameter of its
  own not counted beside the call passing it, and a parameter's card and uses the values passed
  it; the parts a text names (`named`), a name that is the text
  before one opening with it, fifty listed, to which `finding.rs` adds the decisions; every use of a part from outside it by path and line,
  how and through what, two hundred listed — each exact only where a compiler read the part's
  file as it is now, every use is one a compiler resolved and no file's uses are the syntax
  tier's, and a best effort otherwise with each reason said; as `--json` in the shapes
  `schema/answers.schema.json` publishes, or as text whose every line ends in where its fact came
  from, every text from the repository defused. `reading.rs` takes the part's id, a graph
  already loaded and the files it was built from (`graph::Files`), so a program holding the graph
  answers without reading the repository again; the commands read the graph through
  `graph::warm`, which reads back the graph the index kept for the files as they are and builds and
  keeps it where it kept none for them, and read a file's parts from its store only once an answer
  asks for them. `graph/kept.rs` is a built graph as bytes, each part named once in a table, and
  the key it is kept under: the SHA-256 of each file's content with the reader that read it and
  where it lies, the manifests, generated files and aliases, each compiler run with when it ran,
  the languages, and this program's length, modification time and inode — so a graph is read back
  only by the build that made it, from the files it was made from, and a file changed, a compiler
  run or another build of Logos has it built again; where the program cannot be named nothing is
  kept. A graph that cannot be kept, or does not read back whole, is built again and answers all
  the same. `tests/warm.rs` reads a graph built, kept and read back, a file changed since, a
  compiler run since and a kept graph cut short, each answering as the graph built from every
  file read back whole does.
  `tests/reading.rs` reads the compiler tier's `calls` fixture through a stand-in
  `rust-analyzer` — a type's users and every use of it, counted by hand from the source by file
  and line, a signature over several lines, a file edited since the compiler read it, a name two
  parts carry refused with both listed, and each answer's JSON held to the schema — and Python
  no compiler read, for a list cut at fifty with the rest counted and a signature's direction
  mark shown by its escape. `tests/attention.rs` reads the
  `tests/fixtures/attention/` sessions — Niobe's store dumped as SQL and the CLI's transcripts,
  a sub-agent's among them, both recorded against a stand-in API — and holds the shares to the
  figures its README works out by hand, the same from either record, every part's own and the
  untied adding up to the totals and a part's figure to its own and its children's, and a
  edits — the fixture's, a file outside, an agent's note and a change with no counts added to the
  store by hand, and a transcript of a file written new, edited and an edit failed — counted as
  written, and a transcript written by hand to a message's last usage, a place counted once for
  each call and a
  turn that spent nothing counting for none. `proofs.rs` reads the runs `code-proof` leaves in
  `.code-proof/breeze/`, which Logos neither runs nor bundles, through `Root`, as data a clone may
  have brought: 256 runs at most, each a directory and never a link, its `INPUT.md` to 64 KiB, its
  `REPORT.md` to 256 KiB and each field quoted to 2,000 characters, cut and said to be — the
  headline's entry and outcome, `# <entry> — breeze lane: <outcome>`, the outcome read where it is
  one the report template names, the source as the first backticked path of `INPUT.md` the index
  holds, the commit and SHA-256 after their words, the rule from the heading that names the
  specification, what was checked from its section and what was not from its bullet — and a run
  without such a headline is unread, with why. `placed` puts a report on each function its entry
  names that the source holds, else on the file, each held by its hashes as the run's copy of the
  source reads, in the place the file lies now; a copy is the file of the run's folder holding the
  bytes `INPUT.md` names, never an altered variant beside it. `proving.rs` lays them on the tree:
  a part held by hashes stands as a decision's does, one the run kept no copy for by whether its
  file holds the bytes the run checked, and each report is brought by the commit that first added
  it, where one did; `proofs_command.rs` is `logos proofs`. `tests/proofs.rs` lays out the
  `tests/fixtures/proofs/` runs, written by hand to the template on a crate of two functions,
  and holds each report to the functions its headline names, standing until they change, a
  decision's rule held by one going stale with its function, a committed report attributed to its
  commit, and a report past its bound, behind a link or carrying an escape read as it should be.
  `serving.rs` is `logos mcp` — the
  protocol versions it speaks, the instructions the harness shows the model, the four tools with
  their argument schemas as published less their file's own name, and a tool's failure as an
  error result the agent reads, every answer and failure written through `shown.rs`, which shows
  each string's controls, direction marks and invisible characters — every key's too — as the
  terminal output shows them, a line break and a tab kept, and measures each entry against its
  budget so; `--json` at the command line writes each as its JSON escape instead
  (`shown::printed`), so a terminal acts on none and a program reads back what was recorded — and `logos serve`, which hands text on as it was, for a program that names a part
  back by it and shows it through a text layer of its own, whose `decide` also takes who decided, whose
  `withdraw` takes one back, and
  whose `drawn` and `structure` answer a level with its drawing, for a program that paints it, and whose
  `marks` answers the decisions standing on one file and on each part of it by the lines the part
  spans (`answering::marks`, `deciding::marked`), the records alone read, for an editor's gutter.
  `driving.rs` is what the program driving the agent says of its session in the file
  `LOGOS_SESSION_FILE` names — the session and model a decision over MCP is by, read again at each
  `decide`, a value that is no id left unknown rather than refusing the decision, and whether the
  session asks for decisions, without which the instructions and `decide`'s description ask for
  none — read only where it opens as a regular file (`open_regular`), to 4 KiB.
  `hooking.rs` is `logos hooks install` and `logos hooks remove`: the `post-checkout`,
  `post-merge`, `post-commit` and `post-rewrite` hooks, in the directory `git rev-parse --git-path
  hooks` names (`core.hooksPath` where it is set), written only on the operator's word, since
  every question brings the index up to date anyway and nothing else Logos does writes under
  `.git`. Each runs the hook that was there first — renamed beside it as `<hook>.before-logos`,
  so its bytes and mode stay as they were — with git's arguments and standard input and ends with
  its status, and then the `logos` the absolute entries of `PATH` found, or this binary, as `logos
  index` in the background with its output thrown away and git's repository variables unset, and
  nothing where that program is gone, so git never waits on Logos nor fails for it. A hook is
  known as Logos' by the mark on its second line; one kept aside already leaves that hook unwritten
  and the run failed, `remove` renames the kept hook back over Logos' and leaves any other as it
  is, and each says what it did with every hook. `tests/hooks.rs` runs them against the real
  `git` with a stand-in `logos` first on `PATH`.
  `telling.rs` is `logos hook <event>`, which Claude Code runs as an agent works: before a call
  that opens a file (`pre-tool-use`), the decisions on that file's parts, on the file and on what
  holds it, as the text the CLI puts in front of the model beside the call's result — so what is
  said as a file is read is there before an edit of it is written, and what is said as an edit is
  made comes once it is. It answers with text or nothing, never refuses a call, and ends
  with no status of 2, which would. The text is its own words and then the records as JSON under
  `quoted`, at most 6,000 bytes, the user's own before those that may be someone else's and the
  nearest to the code first, the rest counted and told by the next call — of those that may be
  someone else's no more than 32 to one reader — with no `<` in it, since the CLI closes it with a
  tag. `telling/touched.rs` is which files a call opens: a file tool's
  own, or each word of a shell command that is a file, `cd` followed, or that only one file with a
  decision on it ends with, sixteen at most. `telling/prepared.rs` is the decisions that stand, prepared in one
  file a repository under `hook/` in the cache — at a session's start and each prompt, which the
  CLI runs behind the agent's work, and as Logos records a decision or takes one back — since a
  call cannot wait on git, the index or the graph — in the project the CLI says the session was
  started in, wherever its shell has moved to, all of the user's own and the newest 2,000 that may
  be someone else's, the rest counted. It holds the names of the records and the content of each
  file it was read from, the one the parts were read from and never the file read again, so a call
  tells what moved since: a decision whose record is gone, or that a record not prepared yet
  supersedes or withdraws, whoever wrote it, is not said, none is where more than 64 such records
  arrived or one is not read, which the reader is told once, and a part in a file changed since is compared with the
  file as it is, by its name there before its hashes so that it is not taken for a twin that did
  not change, to 32 KiB of every file the call opens together, and said not compared past it. A
  part the code no longer holds is said, as not found, with the file it was prepared on before or
  the files of the deepest module on the way to it that there still is, and with none where neither
  is known; a file Logos reads no parts of is said not compared, its path being all a decision
  holds. `telling/told.rs` is which records each session, and each of its
  sub-agents, was told, a file each under a lock, each file compared before the lock is taken so
  that calls made at once wait on no parse, forgotten in every repository at a compaction or a
  clear and taken away after fourteen days. `telling/installing.rs` is `logos hooks install --agent` and `remove
  --agent`: the three hooks written into the repository's `.claude/settings.local.json`, beside
  whatever it holds and never over it, its permissions kept, each command ending `|| exit 0` so a
  `logos` gone or too old to know the event stops nothing, and known as Logos' own only where it is
  a quoted path to a `logos` and nothing else. `tests/hook.rs` runs each event as the CLI does;
  `docs/hook.md` says it for a user.
  `registering.rs` is `init` registering `logos mcp`: in `.mcp.json` for Claude Code, in
  `.codex/config.toml` for Codex, and the request to record decisions in `AGENTS.md` under its own
  heading, since Codex shows the model no server's instructions — each file made where missing,
  added to where it can take the server, and left alone where it names a server `logos` already or
  cannot take one; with `--user`, through `claude mcp add -s user` and `codex mcp add`, never by
  writing a user's settings. `tests/mcp.rs` replays a session Claude Code held with the server,
  recorded in `tests/fixtures/mcp/` — whose README says how — line for line against the answers
  it was given, the agent's edit made between its calls as it was, plants every direction mark in
  a decision and a file name and holds each tool's answer to showing them as marks, counted at
  that length, while `serve` hands them on as they were, and runs `serve` for where a
  decision lands, the provenance it is quoted with, a part past its budget and a level asked
  drawn, `mcp` for a line no
  request fits in, and `init` on files it adds to, files it leaves alone and stand-in CLIs.
  `graph/passed.rs` joins a parameter to the uses that reach it: its function's body naming it,
  exact where the compiler's document defines a local where the parameter's name is written and
  refers to that local, and best effort under `parameter-name` where only the syntax read the
  file; and each value a call passes, `passes` from the part calling, known as the call is known,
  the call matched to the syntax's by its file, line and the name it calls, the first use of a
  name on a line to the first call of it written there, and its arguments bound by `bound`; the
  parameters each file's tree holds are read once for both (`Placed`), only the calls of a name
  some function with parameters has are kept to match, and each calling part's file is found
  once however many calls it makes.
  `tests/graph.rs` builds it for the scip crate's `calls` fixture and holds its callers and its
  links under `src` to the README's tables, the syntax tier's callers beside them, its
  parameters' uses and the values passed them on either tier to the README's table of them, and a
  file edited since the compiler read it answered by the syntax tier. `tests/python_graph.rs` builds
  it for the `pycalls` fixture with Python's parts and holds its callers, its links at the root and
  under `geometry` to that README, and the uses read from its text to that README's table of
  them: each one the compiler finds too but three relative imports it leaves unjoined, the
  eleven it finds that the text misses counted, and a file edited since the compiler read it
  answered by the text. `tests/precise.rs` runs `index
  --precise` against a stand-in `rust-analyzer` that leaves a mark when started: none from any
  other command, whatever files in the repository say, one from `--precise`; where it ran and
  where it built; an index cut short and one too large said as a notice, the syntax tier still
  answering; a file edited while it ran left to the syntax tier; a repository of no language with
  an indexer told so by `links` and refused by `--precise` with none started; and against a
  stand-in `scip-python` writing the `pycalls` index: a Python repository compiled, run in the
  repository with its arguments, an environment file naming no package and `PYTHONSAFEPATH`
  set, writing nothing there; Rust and Python in one repository, both answers kept and listed; and one of the two
  failing, the other's kept and the failure said; and against a stand-in `scip-typescript`
  writing the `tscalls` index: TypeScript and JavaScript compiled by one run, handed every
  project the deepest first, writing nothing in the repository, its links the README's; and
  against a stand-in `scip-go` writing the `gocalls` index: Go compiled at the root with its
  version and remote given and `GOTOOLCHAIN` `local`, writing nothing in the repository, its links
  the README's; and against a stand-in `scip-java` writing the `javacalls` index: Java compiled
  at the root through a configuration in the work directory naming the Java files indexed and no
  Kotlin file or file git ignores, writing nothing in the repository, its links the README's; and
  against stand-ins `javac` and `scip-java` writing the `javakotlin` indexes: `javac` handed every
  Java file and then all but the one it refused, Kotlin indexed after it with those classes, and
  the links both ways, and `javac` refusing every file leaving Kotlin indexed and saying so; and
  against a stand-in `scip-clang` writing the `cppcalls` index: C and C++ compiled at the root
  from the database Logos writes, never the repository's own, every source and no header an
  entry, writing nothing in the repository, its links the README's; and against a stand-in
  `scip-dotnet` writing the `cscalls` index: C# compiled in the work directory from the project
  Logos writes, every C# file git lists by its whole path, with restore skipped and MSBuild's
  `Directory.*` files off, whatever `global.json`, solution or props the repository holds, writing
  nothing in the repository, its links the README's. `tests/go_graph.rs` builds the graph for the `gocalls` fixture and holds its
  callers and links to that README, each field's reference a use of its struct, each parameter's
  uses by the local scip-go defines where its name is and the values its resolved calls pass, a
  method's value to its receiver, and a file edited since the compiler read it left with no use
  but its parameters' read from its text, since no other use of Go is read from the text;
  `tests/java_graph.rs` does the same for the `javacalls` fixture, a constructor called by `new`
  a call and a type named on an import line a naming from the file, each parameter's uses by the
  local scip-java defines and the values its resolved calls pass, and for the `javakotlin`
  fixture, Java beside Kotlin that each call the other, with both indexes the uses both ways, each
  a guess of the Java's read as the Kotlin's function best effort, as is the value its call
  passes to that function's parameter, and with the Java's alone the
  guesses joined to the Kotlin's parts; that README also says what scip-java writes of such a tree
  each way it can be run. `tests/cpp_graph.rs` does the same for the `cppcalls`
  fixture: each use's ends and kind, its callers and links the README's, a `static` function called
  in its own file, a file edited since the compiler read it left with no use and the call into it
  unjoined, and a use in a `main` left out as a duplicate from its own file; each parameter used
  where scip-clang names its local, and each value passed, a variable built with arguments calling
  the constructor, as the README lists them, and with that file edited its parameters' uses read
  from its text.
  `tests/cs_graph.rs` does the same for the `cscalls` fixture: each use's ends and kind, its
  callers and links the README's, a `partial` class's uses joining the part kept and its second
  file's members held by that file, a record's positional property joining the record, a file
  edited since the compiler read it left with no use and the uses of what it defines unjoined, and
  a method of a `partial` class's part edited since unjoined rather than joined to its other part,
  and each parameter's uses joined to it, the indexer's named under a method defined nowhere
  joining nothing, and each value passed, an extension method's receiver among them.
  `tests/script_graph.rs` builds the graph for the `tscalls` fixture and holds its callers and
  links to that README, and the values its resolved calls pass, a file edited since the compiler
  read it left with no use but its parameters' read from its text, since no other use of
  TypeScript or JavaScript is read from the text but an import by path, a component no compiler
  reads joined by the path it is imported by and imports by, an MDX page's imports and the one
  section that writes a component joined to the component, and for the `tsmerge` fixture, one use for each
  name written, of the declaration that is not an addition, to that README, and an overloaded
  function's value passed to the parameter its body is declared with.
  `tests/routes_graph.rs` builds the graph for the syntax crate's `routes` fixture and holds each
  request joined across Python, JavaScript, TypeScript, Vue, Go, Rust, Java and Kotlin to the
  handler serving its method and path, a Feign client's among them, with a request made twice, a
  part serving what it requests, handlers whose parameters line up, requests too vague or
  crossing to name one and a Go test file's stand-in, on small sources.
  `tests/generated_graph.rs` reads the scip crate's `gogen` fixture as indexing reads it, a server
  and a client using protoc-gen-go's and protoc-gen-connect-go's code, and holds each use joined
  to its README's schema part — a message, a nested message, an enum, a service and an RPC by a
  client's method and a procedure's constant — a file naming no schema joined by its stem, one
  naming a schema not held left unjoined, a generated file changed since the compiler read it
  joining nothing, and what `precise::kept` keeps of a generated file.
  `tests/jni_graph.rs` holds a Java class's and a Kotlin file's methods joined to the C and Rust
  functions JNI names their implementations by — an overload, an escaped `_`, a nested class, a
  Kotlin function at the file's top — and none to a function of another package, `JNI_OnLoad`
  or a Java method of such a name.
  `tests/language.rs` hands the indexer a toy language beside Rust, read through the `Language`
  interface alone — claimed, parsed, in the tree, decided on and read through its history — and
  indexes a Python file with the built-in set, its parts in the tree, each language handed the
  uses of the files it claims and no others, and a TypeScript and JavaScript repository of two
  packages, each file in the tree under the package its nearest `package.json` names and a
  method's history read commit by commit.
  `tests/added.rs` adds Lua, from the syntax crate's `lua` fixture, in a config directory: the
  same binary that counted its file unread reads it, a decision lands on one of its functions,
  `languages` lists it, a description it cannot read, a grammar missing or not WebAssembly and a
  language claiming Rust's files are each said with why while the rest are read, and a
  description reached through a link is not read; and with the indexer its description names, a
  stand-in at an absolute path copying the scip crate's `luacalls` fixture's index, run by `index
  --precise` in its work directory with its arguments filled in and its uses listed by `links`,
  an index naming parts its own way joining nothing by name and the same by place, and a program
  named by a relative path refused, the one the clone holds there never run.
  `tests/added_graph.rs` reads the `luacalls` fixture in that language and holds each use of
  either of its indexes joined to the part its README says, by name and by place.
  `tests/cli.rs` runs the binary; `tests/folder.rs` asks every question of a folder that is in no
  git repository, once with no `git` on `PATH`, and holds what only git can say to being said not
  read rather than given as zero; `tests/index.rs` indexes scratch repositories with the
  real `git` — built twice, from nothing and in a shuffled order answering the same, one file
  saved parsed alone, a file saved a moment before indexing read again, a file put back taken from
  its store, two runs at once, and nothing written inside the repository; `tests/index_budget.rs`
  times a cold index of a tree of 227 Rust files and 10.9 MB, as large as Niobe's, against 2 s,
  and an index after one file saved against 50 ms (§6); `tests/card_budget.rs` times a card from
  a warm index — the graph built from a copy of this repository's Rust files — of the part most
  used and of a file against 10 ms, the median of 31, and a card as `logos card` reads it from a
  warm index — the index opened and brought up to date with the files, the graph it kept read back
  and the card — against 100 ms, the median of 31, and reports beside them what loading the index
  and building the graph took, and building and keeping it, which a command pays once after any
  file changed; `tests/graph_budget.rs` holds the graph of a copy of this repository's Rust files
  built from the stores the index read back against 100 ms, and the graph it kept read back with
  its stores against 60 ms, each the median of 31;
  `tests/serve_budget.rs` times `logos serve` answering on a warm index of a copy of this
  repository's Rust files, from the request written to the answer read — `node` and `drawn` of
  the root and of a crate, and `structure`, each asked again of a server that kept what it read, against 200 ms, and `decide`, its record on disk, against 250 ms, each
  the median of 11; `tests/history_budget.rs` times the history read again after one new commit,
  in a repository of a thousand commits made with `git fast-import` whose history the index
  keeps, against 300 ms, the median of 11; `tests/attention_budget.rs` times attention reading a
  Niobe store laid out to the shape of a year's — 113 sessions, 374,000 events, each kind as many
  and as long on average, with Niobe's partial indexes — whole against 2 s, the fastest of 3, and
  after one more turn against 20 ms, the median of 11; `tests/index_linear.rs` indexes a tree of
  a million lines of Rust and a quarter of it from nothing, the fastest of 3 each, and holds the
  ratio under 8. Each budget is two and a half times the median measured on an Apple M2 Pro under
  the load it works at, written beside the budget in its test.
- **`xtask/`** — workspace automation, run as `cargo xtask <task>`; the checks CI runs.
  `version.rs` is the workspace version: the places the root manifest writes it, and what the
  conventional-commit subjects since the last release tag call for (§8). `headers.rs` is the
  copyright header each file type carries (§5), `network.rs` the names the layering check reads
  the tree for (§2.3), `formula.rs` the Homebrew formula written from the SHA-256 files a
  release published, which the release workflow commits to the tap, and `audit.rs` the sweep over whole-line comments for a section banner, a
  reference to planning outside the repository or a `FIXME`, `HACK` or `XXX` (§4), each failing
  the gate; the gate lints `install.sh` with `shellcheck -s sh`, and where `CI` is set a missing
  shellcheck fails it.
- **`install.sh`** — what users install logos with: POSIX `sh`, picks the archive for the
  machine, checks it against its published SHA-256, runs the binary it unpacked before it puts it
  in place, and puts `logos` in `~/.local/bin` (`LOGOS_INSTALL_DIR`), never through a link or into
  a directory in the way; `LOGOS_VERSION` picks a release and `LOGOS_DOWNLOAD_URL` another place
  to fetch from. `crates/niobe-logos-cli/tests/install.rs` runs it against a release laid out on
  disk.
- **`.github/workflows/release.yml`** — a tag `v<version>` runs the gate on macOS and Linux,
  builds macOS (arm64, x86_64) and static musl Linux (x86_64, arm64) binaries and publishes them,
  with their checksums and `install.sh`, as a GitHub Release, then, where the repository variable
  `HOMEBREW_TAP` is `on`, commits the Homebrew formula for it to the tap and fails red where it
  cannot. The tag must equal the workspace version, and
  an annotated tag's own message is what the release page says. Run by hand it builds the
  archives and publishes nothing. No crate is published.

### 1.1 Layering (BINDING)

`xtask/src/main.rs` (`ALLOWED_WORKSPACE_DEPS`) is the source of truth, enforced by
`cargo xtask layering`:

- `niobe-logos-core` depends on nothing in the workspace.
- `niobe-logos-proto` depends on nothing in the workspace either: an answer is text, counts and
  flags, so no type of the code graph crosses into JSON.
- `niobe-logos-cli` may depend on everything.

A new crate depends on `niobe-logos-core` only, unless the table is widened on purpose, with the
reason in the commit. A parser's syntax tree, a database row or a protocol's message cannot become what a
fact is if the vocabulary cannot name the crate that holds it.

---

## 2. Product invariants (BINDING)

These hold for every change. Breaking one is a bug even when the feature ships green. Several
speak of things this build does not do yet; they bind the change that adds them.

1. **Every fact says where it came from**, with the `Provenance` it was made with, wherever it is
   shown — to a person and to an agent alike. A derived fact is made from the code and never
   written by an agent or a person. An asserted fact is never shown as derived, however sure its
   author was.
2. **Nothing that may be out of date is served as current.** A fact someone asserted is held
   against the code it was made about each time it is read, and where that code has changed the
   answer says so and says how. A fact is never dropped silently because it went stale, and never
   rewritten: a correction is a new record that supersedes the old one, and a decision the operator
   takes back is named by a record that withdraws it — but a record no commit holds nor is about to,
   which nothing says was ever handed on, is deleted.
3. **No network, no telemetry, no model.** Logos opens no connection, reads no coding agent's
   credentials and calls no LLM: what it knows of a repository stays on the machine it was read
   on, and the same bytes give the same facts. `cargo xtask layering` reads the dependency tree
   and the source for the names (`xtask/src/network.rs`); review reads for the behaviour.
4. **A repository is hostile input.** Source files, records that arrived with a clone, a tool's
   output: each is read to a stated bound, and none of it panics, hangs or stalls the process.
   Text from a repository that Logos hands to an agent or prints on a terminal is data — it is
   marked as such, bounded, and stripped of what would act on a terminal — and never an
   instruction.
5. **Logos runs nothing from a repository unasked.** Reading source is safe; building it is not:
   a compiler-grade indexer runs build scripts and macros, which is the repository's own code.
   Such a program is started only where the operator's own configuration allows it for that
   repository — never on the word of a file the repository carries.
6. **What is not known is absent.** No guessed type, no assumed caller, no placeholder: an answer
   says whether it is exact or a best effort, and whether it is everything or only what was found.
7. **The index is a cache.** Deleting it loses nothing: it is rebuilt from the repository and its
   records to the same answers. Whatever cannot be derived lives in records that are only ever
   added to.
8. **A panic fails one answer, not the process.** The release profile keeps `panic = "unwind"`,
   and `cargo xtask size` holds it to that wherever cargo could be told otherwise.
9. **CI is green on macOS and Linux**: format, clippy, tests, layering, headers, the comment
   audit, the version sites and the release binary size budget.

---

## 3. Rust coding standards

- **Edition and toolchain**: edition 2024, `rust-version` from the workspace manifest — the
  oldest compiler the workspace builds on, and CI builds it there. New dependencies go in
  `[workspace.dependencies]` and are inherited with `workspace = true`; each is added to
  `ALLOWED_CRATES` in `xtask/src/network.rs` once it has been read, with the reason in the commit.
- **Naming**: `UpperCamelCase` for types and traits, `snake_case` for functions and variables,
  `SCREAMING_SNAKE_CASE` for constants. Test names are sentences that state the behaviour
  (`each_provenance_is_shown_with_a_word_of_its_own`), not `test_foo`.
- **Errors**: **never** `unwrap()` or `expect()` in library or binary code — propagate with `?`
  and a typed error, or handle the case. `expect` is allowed in tests, with a message that says
  why it cannot fail. Clippy enforces this (`unwrap_used`, `expect_used`).
- **Matching**: exhaustive `match` on domain enums (`Provenance`, …). Never `_` for a domain
  enum: a new variant must fail to compile everywhere it needs handling. A wildcard is acceptable
  only on foreign enums the code deliberately ignores most of.
- **No `unsafe`.** `unsafe_code` is denied workspace-wide.
- **No stray output.** `println!`/`eprintln!` are linted; only `niobe-logos-cli` and `xtask` write
  to the terminal, and `niobe-logos-cli` through a writer whose failure it handles. No `dbg!`, no
  `todo!` in committed code.
- **Arithmetic on counters** saturates (`saturating_add`).
- **Determinism**: nothing that decides a fact reads the clock, the environment or a random
  source. A time is handed in by the caller; an order is defined, never a hash map's.
- **Separation of concerns**: `struct` for data, `trait` for behaviour, no god objects. Bytes from
  outside are parsed once, where they enter; inside, the parsed type is trusted.
- **Public API**: every public item has a doc comment that says what it is for and any invariant a
  caller must keep. Prefer accessors over public fields on types with invariants.
- **Small functions, one level of abstraction.** Extract a named function rather than add a
  comment explaining a block.
- **Formatting**: `cargo fmt` is the style. Do not hand-align.

### 3.1 Comments

Comments explain *why* — the constraint, the invariant, the alternative that was rejected — not
*what* the next line does. Keep them true: an edit that invalidates a comment updates or deletes it
in the same change. No commented-out code. No section banners (`// ---- helpers ----`); split into
functions or modules instead. `cargo xtask audit` refuses a banner, and a `FIXME`, `HACK` or
`XXX`, which mark a gap without saying what is missing; a `TODO` is allowed where it does (§7.7).

### 3.2 The principles, and which skill to run

`PRINCIPLES.md` is the binding standard for every change. Read the sections a change touches
before writing code; walk the self-checks before asking for review. Disagree with a principle in
the commit body, never by silent deviation.

- **`logos-task`** (`.claude/skills/`) — the default for a feature or a fix. One agent, no
  subagents: classifies the tier, implements with TDD, self-reviews through every lens, runs the
  gate, lands the work.
- The **`logos-reviewer`** agent reviews a diff independently; **`logos-test-runner`** runs the
  gate off the main context; **`logos-explorer`** answers where something lives.

---

## 4. No internal planning references (BINDING)

**This repository is public. It must contain no trace of internal planning.** That means:

- **No planning identifiers**: milestone markers, task or phase numbers, ticket ids, priority
  labels, internal feature codes.
- **No references to private documents or tools**: planning pages, trackers, vision or research
  notes, design mocks, or any file that is not in this repository.
- **No roadmap language**: nothing that says *when* or *in which stage* something will be done.
  Code describes what it does today and, where it matters, what it does not do yet.
- **No deferral without context**: never mark a gap as unfinished without saying what is missing
  and why. "This build answers nothing about a repository yet" is fine; "comes later" is not.

**Where this applies**: code comments, doc comments, error messages, user-visible strings, test
names, fixtures and their READMEs, manifests, CI config, and commit messages.

**Rule of thumb**: if a sentence would be confusing to someone without access to a private plan,
rewrite it to describe the implementation's actual behaviour, invariants or constraints.

`cargo xtask audit` mechanizes the part a sweep can: every whole-line comment in every Rust file
git would publish is refused for a section banner, for a milestone, a task or phase number, a
ticket, a priority label or a `§` that names no file in the tree, and for a `FIXME`, `HACK` or
`XXX`. The rest of the rule — strings, test names, fixtures, commits — is review's to read.

---

## 5. Copyright headers (BINDING)

Every file that can carry a comment starts with the SPDX header, followed by a blank line:

```rust
// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko
```

- Rust (`.rs`): `//` comments, before any `//!` doc comment or `#![…]` attribute.
- TypeScript, JavaScript, Go, Java, Kotlin, Swift, Objective-C, Protobuf, C, C++, C# and Prisma (`.ts`,
  `.tsx`, `.mts`, `.cts`, `.js`, `.jsx`, `.mjs`, `.cjs`, `.go`, `.java`, `.kt`, `.swift`, `.m`,
  `.proto`, `.c`, `.h`, `.cc`, `.cpp`, `.hpp`, `.cs`), Prisma (`.prisma`) and a
  `go.mod`:
  the same two lines with `//`.
- TOML, YAML, Python, GraphQL (`.graphql`, `.gql`), `.gitignore`, `.gitattributes`: the same two
  lines with `#`.
- Lua and SQL (`.lua`, `.sql`): the same two lines with `--`.
- Shell scripts (`.sh`): the same two lines with `#`, directly under the `#!` line.
- PHP (`.php`): the same two lines with `//`, directly under the `<?php` line, since PHP prints
  whatever comes before it as the page's text.
- Markdown and a Vue component: the two lines inside a leading `<!-- … -->` block.
- MDX (`.mdx`): the two lines inside a leading `{/*` … `*/}` block, the comment MDX takes, directly
  under the YAML frontmatter where the page has one, with a blank line between.
- A skill or agent definition under `.claude/` (`*.md`): the same block directly under the YAML
  frontmatter, with a blank line between, because the tool that reads the definition takes the
  frontmatter from the file's first line.

Exempt, because the format has no comments or the bytes are compared exactly: `LICENSE`,
`CLAUDE.md`, `Cargo.lock`, recorded text and JSON under a crate's `tests/fixtures/` or
`tests/snapshots/`, a grammar's WebAssembly (`.wasm`) and a licence a third party's file came with
(`LICENSE-…`) under `tests/fixtures/`, kept as published, and a published JSON Schema under
`schema/`. The list lives in
`xtask/src/headers.rs`; a file type with neither a rule nor an exemption fails the check, so a new
kind of file forces a decision. Run `cargo xtask headers`.

The project is licensed under Apache-2.0 (`LICENSE`); `license = "Apache-2.0"` is inherited by
every crate from the workspace manifest.

---

## 6. Testing and verification (mandatory)

Testing is the only way to prove the work is correct. **Red-Green-Refactor is mandatory:**

1. **RED**: write a failing test; run it; confirm it fails for the right reason.
2. **GREEN**: the minimum code that makes it pass. No speculative generality.
3. **REFACTOR**: clean up names and extract functions, with the suite green.

Where tests live:

- **Unit tests** in a `#[cfg(test)] mod tests` at the bottom of the module they test.
- **Integration tests** in each crate's `tests/`. `niobe-logos-cli/tests/cli.rs` runs the binary
  as a process and reads what it printed and how it exited.
- **An expected fact comes from outside the code under test**: worked out by hand from a fixture
  small enough to read, or taken from the language's own compiler, with how it was derived written
  in the fixture's README. A reader of code cannot check itself.
- **A timing test** is a binary of its own, timed only in an optimised build, asserting the median
  or the fastest of several runs; the debug suite reports it ignored.
  `niobe-logos-syntax/tests/linear.rs` reads and resolves each shape of file a reader could go
  back over — many items, a trait of many default methods, modules nested deep, one long type,
  attributes piled above one item and comments alone, one name written many times, deep brackets, many glob imports,
  many imports and imports naming each other, function bodies nested deep, one long path, many
  types of one name, and in Python many functions, a class of many methods, definitions and
  blocks nested deep, decorators piled above one function and comments alone, one name written
  many times, many
  assignments, many imports and calls through them, one name imported from its own module over
  and over, functions nested deep each calling, one long attribute chain, many `self` calls and
  comprehensions nested deep, and in TypeScript and JavaScript many overloaded functions, a class
  of many decorated members, decorators and comments piled above one member, namespaces nested
  past the deepest symbol and one long dotted namespace, one name declared many times, one
  `const` of many functions, deep brackets and JSX, and many functions and class members, and in
  Go many functions, types and methods, a struct of many fields and an interface of many methods,
  comments piled above one function and one name declared many times, and deep brackets and a
  receiver of many pointers, and in Java many classes, methods and overloads, a class of many
  overloads, fields and constants, many local classes and comments above one method, deep
  brackets and local classes nested deep, and a package of many names over many classes, and in
  Kotlin many declarations, a class of many members, locals, comments and duplicates, deep
  nesting and a long package — the comments and the one-line bodies apart, since the grammar's
  recovery of a one-line body costs time with every comment before it — and in Swift many
  declarations, a class of many overloads, properties and cases, locals, comments and
  duplicates, deep nesting and many extensions of long dotted names, and in Objective-C many
  implementations, methods and protocols, a class of many methods, deep nesting and comments piled
  above one method, and in PHP many namespaces, types and functions, a class of many members and
  one function guarded many times, and comments, HTML and blocks nested deep, in Protobuf many
  messages, services and RPCs, and comments, duplicates and messages nested deep, in GraphQL many
  definitions of every kind, and a type of many fields, comments and duplicates, in SQL many
  tables, views, routines, indexes and triggers, and comments, unclosed brackets, dollar tags,
  delimiters and duplicates, in Prisma many models, views, types and enums, and comments, open
  brackets and strings and duplicates, in MDX many sections, exports and components, and backticks,
  an open fence and one heading written many times, in Python and TypeScript many routes served
  and requested, in Go many routes in groups and routes nested deep, in Rust many routes chained,
  nested, attributed and on resources, in Java many mappings and controllers nested deep, in
  Kotlin many mappings and Ktor routes nested deep, and in
  C and C++ many classes, methods, overloads and definitions outside their classes, many C
  functions and comments above one, and `#ifdef`s and namespaces nested deep, and in C# many
  types, members and overloads, a class of many overloads and comments above one member, and
  namespaces and types nested deep — at one size and four times it, the fastest of eleven readings of each, the
  tests taking turns on a lock, and holds the ratio under the 8 that a reader going back over
  what it read would pass. `niobe-logos-cli/tests/join_linear.rs` holds the graph's join to the
  same ratio: a file of one function a line with a definition and a use on every line, and a
  file of imports beside as many aliases none fits, each at one size and four times it, the
  fastest of five, where a join going over every part for each occurrence or every alias for
  each import took 14 and 18 times as long. `niobe-logos-cli/tests/index_budget.rs` holds indexing to absolute
  budgets, the fastest of three cold runs and the median of eleven after a save, and
  `tests/card_budget.rs` a card from a warm index to 10 ms and one read as the command reads it to
  100 ms, each the median of 31, `tests/graph_budget.rs` the graph built after a file changed
  and the graph kept read back to theirs, and
  `tests/serve_budget.rs`, `tests/history_budget.rs` and `tests/attention_budget.rs` what
  `logos serve` answers, the history after a commit and attention over Niobe's store to theirs,
  and `tests/hook_budget.rs` what an agent's call waits on `logos hook` to 30 ms from the process's
  start, the median of 31, with two thousand decisions recorded, every file it opens changed since,
  and 2,500 more a clone brought, and `tests/find_budget.rs` a text found over ten thousand
  decisions to 3 s, most of it the opening of ten thousand files;
  `tests/index_linear.rs` holds a million-line index to a ratio of 8 against a quarter of it.
  `cargo xtask ci`
  runs every timed binary from one list (`TIMED` in `xtask/src/main.rs`), each a second time where
  it fails, so only a binary missed twice fails the gate, and leaves the budgets in milliseconds
  out where `LOGOS_UNTIMED` is set, as CI sets it, since a hosted runner's times move by tens of
  percent between runs of one commit; a ratio is two runs on one machine and is kept everywhere.

### 6.1 The gate

Run all of it, in this order, and report exact pass/fail counts — never infer success:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test --release -p niobe-logos-syntax --test linear
cargo test --release -p niobe-logos-cli --test join_linear
cargo test --release -p niobe-logos-cli --test index_linear
cargo test --release -p niobe-logos-cli --test index_budget
cargo test --release -p niobe-logos-cli --test card_budget
cargo test --release -p niobe-logos-cli --test graph_budget
cargo test --release -p niobe-logos-cli --test serve_budget
cargo test --release -p niobe-logos-cli --test history_budget
cargo test --release -p niobe-logos-cli --test attention_budget
cargo test --release -p niobe-logos-cli --test hook_budget
cargo test --release -p niobe-logos-cli --test find_budget
cargo xtask layering
cargo xtask headers
cargo xtask audit
cargo xtask version --check
cargo xtask size
```

`cargo xtask ci` runs the same sequence with `fmt --check` and `RUSTFLAGS` denying warnings,
exactly as CI does. CI pins its compiler (`RUSTUP_TOOLCHAIN` in `.github/workflows/ci.yml`); run
the gate under that toolchain before a push, since a newer stable brings lints an older local
compiler does not.

**Definition of done**: the gate is green, every acceptance criterion of the change has passed
RED-GREEN-REFACTOR, and the work is committed (§7.9). If a subagent reports a failure as
"pre-existing" or "out of scope", re-run that test yourself before trusting the verdict.

### 6.2 Root-cause-first debugging

The most expensive failure mode is a shallow fix: patch the first plausible symptom, the test goes
green, and the real mismatch surfaces a round later. Before editing a line to fix a bug:

1. **Reproduce it as a failing test first.** A bug you cannot reproduce is a bug you do not yet
   understand.
2. **Trace the full path** from the bytes read to the answer given, and find the exact `file:line`
   where behaviour first diverges from intent. Do not stop at the first place that looks wrong.
3. **State the root cause and the evidence** in one sentence before touching code. If more than
   one cause is plausible, disprove the losers.
4. **Fix at the correct layer**, then prove the repro passes and no sibling test went red. A fix
   that moves the symptom somewhere else is not done, and a guard that only hides the crash is
   not a fix.
5. **Attack the premise when two fixes fail.** Two fixes that share one premise and fail the same
   gate mean the premise is wrong: write it in one sentence, name the actors that hold the
   imbalance, remove the assignment, and only then fix again (`PRINCIPLES.md` §11.1).

---

## 7. Workflow

1. **Research first.** Find the closest existing pattern and the blast radius before writing code.
2. **Incremental changes.** One crate or one layer at a time, green before moving on. Split large
   refactors into chunks of at most ~5 files; build and test after each.
3. **No brute force.** Read the compiler or clippy error and fix the cause; do not `sed` until it
   compiles, and do not `#[allow]` a lint away without a comment saying why it is right.
4. **Bulk edits.** After any mechanical transform (`sed`, header insertion, mass rename), re-read
   the affected files and build, to confirm nothing was truncated and no string literal broke.
5. **Blast radius before flipping a default.** Enumerate every dependent test, fixture and call
   site, and update them in the same change.
6. **Temporary files** go in a scratch directory outside the repository, never in the tree.
7. **Out-of-scope discoveries** are tracked outside the repository (§0.1), never as a paragraph in
   a commit message. A `TODO` comment at the code location is fine if it says what is missing and
   why, in plain words — never a tracker id (§4).
8. **Keep documentation true.** A change to a crate's behaviour updates its doc comments, §1 of
   this file and any README that describes it, in the same change.
9. **Land the work.** The last step of a task: gate green (§6.1), then stage **exactly the files
   you touched, by name** (never `git add -A` or `git add .`), then commit, then push when asked
   or when the maintainer-local instructions say so. **The version is not part of this commit**
   — releasing is its own commit, cut only when the maintainer says so (§8).
   - **Commit messages**: Conventional Commits (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`,
     `chore:`). The subject says what changed; the body explains *why* it is right rather than
     restating the diff, and how it was proven — the test that went red to green, the gate's
     counts. No planning identifiers (§4).
   - **Small, ordered commits.** A task that falls into separable units lands as one commit each,
     in an order where every commit builds and passes the gate on its own.
   - **Do not open pull requests** unless asked.
   - **`git stash` is forbidden.** Stashing a path with no changes creates no entry, so the next
     `git stash pop` pops whatever the maintainer had stashed. Copy files to a scratch directory
     if work must be set aside.
10. **Subagents never run git write commands.** A dispatched agent may run `git diff`,
    `git status` and `git log` — never `add`, `commit`, `push`, `stash`, `checkout`, `restore`,
    `reset` or `clean`. Say so explicitly in the dispatch prompt, and after every subagent
    completes check `git status --short` against the expected file set: a *shrinking* diff means
    work was wiped. Only the orchestrating agent commits.
11. **Make it work, then make it right, then practise** (`PRINCIPLES.md` §11). The phases are in
    that order for every change.

---

## 8. Versioning and releases (BINDING)

The workspace carries one version, in `[workspace.package]`; every crate inherits it and the
binary's `--version` prints it. A release is the tag `v<version>`, which has to equal the
workspace version, so the two move in one commit and never separately: the release workflow
refuses a tag that names another version, and an annotated tag's own message is what the release
page says.

**Logos carries Niobe's version.** Niobe's installer installs `logos` with every `niobe`, at the
same version — niobe `x.y.z` installs logos `x.y.z` — and Niobe's release workflow refuses to
publish a release whose Logos release is not out. So every Niobe release has a Logos release of
the same version, cut first, even where nothing in Logos changed since the last one: the version
is `cargo xtask version <niobe's version>`, never a bump read off this log alone. Logos' own
`install.sh`, run alone, still installs its latest release, or the one `LOGOS_VERSION` names.

Semantic versioning, with the 0.x contract written down: while the major version is `0`, `0.MINOR`
is the compatibility unit, so a breaking change moves the **minor**, and the patch stays fixes
only. The commit type the author already chose decides the bump this log calls for, and a Logos
change that calls for more than Niobe's next release does moves Niobe's version with it:

| Commits since the last tag                   | Bump  | `0.4.0` becomes |
| -------------------------------------------- | ----- | --------------- |
| any `feat:`, or any `!` / `BREAKING CHANGE:` | minor | `0.5.0`         |
| only `fix:` / `perf:`                        | patch | `0.4.1`         |
| only `docs:` `test:` `chore:` `refactor:`    | none  | no release      |

`cargo xtask version` reads that off the log and prints it, with the commit that forces it.

- **A feature or fix commit never touches the version.** The version sites are written only in a
  release commit, by `cargo xtask version <patch|minor|major|X.Y.Z>`, which moves every site and
  refreshes `Cargo.lock`; `cargo xtask version --check` is in the gate so they cannot drift.
- **Cutting a release is the maintainer's call, made by asking for one.** An agent does not tag,
  does not bump, and does not propose a release because work landed.
- A release, once asked for: `cargo xtask ci`, then `cargo xtask version <niobe's version>`, a commit
  `chore: release <version>` carrying `Cargo.toml` and `Cargo.lock` and nothing else, an annotated
  tag `v<version>` whose message is the release notes the maintainer approved, and the branch
  pushed before the tag. **There is no changelog file**: the tag's message is the record.

---

## 9. Common roadblocks

- **A check fails on a file type nobody decided about**: `cargo xtask headers` names it. Give it a
  rule or an exemption in `xtask/src/headers.rs`, on purpose.
- **A new dependency fails `cargo xtask layering`**: every crate in the tree is on
  `ALLOWED_CRATES` or the check fails. Read what the crate does and what it pulls in
  (`cargo tree -p niobe-logos-cli -e normal`) before adding it.
- **Release binary over budget**: check what a new dependency pulls in before tuning the profile.
  The budget moves only on purpose, in a commit that says what the bytes buy.
- **A test that waits on a process** gives it a ceiling set by a loaded machine, not by the code;
  a failure under load is re-run once before it is treated as a regression, then investigated.
