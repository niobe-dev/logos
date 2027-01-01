<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# Logos

Logos keeps what is known about a codebase where both a coding agent and the engineer working with
it can read it: the code's own structure, what changed it, and what the agents and people working
on it decided and learned. Every fact says where it came from — read off the code, read off a
record of what happened, or claimed by someone — and whether it still holds for the code as it is
now.

It is for the engineer whose agents write most of the code and who still has to know what matters
in it, and for the agent that starts cold and should not have to find out again what the last one
already did.

Logos is a single local binary. It opens no connection, calls no model and sends nothing anywhere.
It is built beside [Niobe](https://github.com/niobe-dev/niobe), a terminal coding agent, and is
meant for any coding agent.

## Status

**Early.** This build indexes a repository's Rust, Python, TypeScript, JavaScript, Go, Java, Kotlin,
Swift, Objective-C, C, C++, C# and PHP files, its Protocol Buffers and GraphQL schemas, the tables, views and routines its SQL creates, its Prisma models, its MDX pages' sections, and the scripts of its Vue, Svelte and Astro components (`logos index`, with `--precise` for the compiler's view through `rust-analyzer` for
Rust, `scip-python` for Python, `scip-typescript` for TypeScript and JavaScript, `scip-go` for Go,
`scip-java` for Java, which compiles with the JDK's `javac` and runs no Maven or Gradle build,
`scip-java` again for Kotlin, its Kotlin analysis handed the classes `javac` built of the Java, and
`scip-clang` for C and C++, handed a compile database Logos writes from the files' paths, never the
repository's own, and `scip-dotnet` for C#, handed a project Logos writes from the files' paths,
with no package restored; without it, the links are read from the text by each language's own
rules, best effort — for Rust and Python; a TypeScript, JavaScript, Go, Java, Kotlin, C, C++ or C#
file's links come from the compiler alone, but that a Java call of a Kotlin function, which `javac`
compiling without the Kotlin can only guess at, is joined to the function, best effort, and that an import written as a path from the file's folder,
`./x` or `../x`, or through an alias a tsconfig's `paths` or SvelteKit's or Nuxt's defaults set, or
by a workspace package's name, is joined to the file it names wherever the compiler did not join it, as it never
does a component's, which no compiler Logos runs reads, and that an HTTP request a TypeScript or
JavaScript client writes, `fetch("/api/shapes")` or `api.get(…)`, is joined, best effort, to the
Python, JavaScript, Go, Rust, Java or Kotlin handler that serves its method and path, and that a
Java or Kotlin `native` method is joined, best effort, to the C, C++ or Rust function JNI finds by
its name, which no compiler follows; Swift's and Objective-C's parts are read and
hashed, but no indexer for either runs without Xcode and the repository's build, so their files'
only links are their calls, each joined best effort to the one function its name and argument
labels, or its selector, name, a call on `self` to its own type's method first, and a `.m` file of
MATLAB is told from Objective-C by its text; PHP's parts are read and hashed too, named as
`scip-php` would name them, which Logos does not run, since it loads the repository's code through
Composer's autoloader, so PHP's only links are its calls too, each joined by its name with case
ignored, `new` to the type's constructor; a call whose value's type would decide which method it
reaches is joined only where one function of the files has its name, and each link says by which
rule it was found; a schema's messages, services and RPCs, or its types and fields,
are read and hashed as parts of their own, the one place two services in different languages both
write down what passes between them, and make no links of their own — a use the compiler resolves
into code protoc's plugins generated from a Protobuf schema the repository holds is joined, best
effort, to the message, service or RPC the generator named it after — as are the tables and their columns, the
views, types, routines, indexes and triggers a SQL file's `CREATE` statements make, in any of the
common dialects, read by their statements rather than by a grammar, and a Prisma schema's models,
views, types and enums and their fields, and an MDX page's sections, its imports and the
components each section uses, while the code generated from a schema —
`.pb.go`, `_pb2.py`, `__generated__/` — is counted as the schema's rather than read), says what the
index covers, the code no language reads among it and the code generated from a schema
(`logos status`) — brought up to date before every answer, from the files as they are saved, and
after a checkout, a merge or a commit too where `logos hooks install` was asked for, the one
command that writes under `.git` — and the
links between the parts under a path (`logos links`), and keeps decisions as records on the part
they are about (`logos decide`, `logos withdraw`, `logos decisions`, `logos init`; the format is in
[`docs/records.md`](docs/records.md)). Where `logos hooks install --agent` was asked for, Claude
Code's agent is handed the decisions on a file as it opens it, without asking
([`docs/hook.md`](docs/hook.md)). It reads from git what kind of work changed each part, and
how many lines, following renames and moved functions, and the session a harness such as Niobe
saw each commit made in (`logos history`), and the lines the agents'
edits changed, from the sessions that made them. It reads the tokens each
model spent from the sessions Niobe recorded in the repository and those the Claude Code CLI keeps
of it, and shares each turn's out among the parts its calls read, searched and edited, an estimate
that says so, beside the measured totals and what no turn tied to code (`logos attention`). `logos node <part>` prints
all of it for one part, named by its path, its symbol, a `path:line` or a name, as text or `--json`.
`logos graph [<part>]` draws one level — the parts directly under a part and the links between
them — in box characters, a part above the parts it uses wherever the links allow, or gives it as
the matrix of its uses where it holds more than 40 parts or no picture keeps every line clear of
the others and of the boxes. None of this needs git: in a folder that is in no repository the files
are found by walking it, and what only git can tell — what kind of work changed a part, and who
recorded a decision — is said not to be read ([`docs/mcp.md`](docs/mcp.md#without-a-git-repository)).
`logos structure` draws the repository above its files and folders:
its components, each with what it is for, and the uses between the code they hold, as
`.logos/structure.toml` names them or, without it, as the packages and the uses between modules
do; the format is in [`docs/structure.md`](docs/structure.md). `logos card <part>` says what a part is — its kind, where it is
written, its signature — and who uses it, the most first; `logos find <text>` lists the parts
whose names hold a text, then the decisions in force whose words do; `logos refs <part>` lists every use of a part by path and line. The
three keep the graph they built in the index and read it back while no file it was built from has
changed, rather than read every file's parts and build it again for each question. Every
line of the three ends in where its fact came from, and each says whether a compiler read it all
as it is now or why it is a best effort. A Rust, Python, TypeScript, JavaScript, Go, Java, Kotlin, C, C++, C#, Swift, Objective-C or PHP function's parameters are parts under it, its
card lists them as written, and `logos refs` on one lists where its function names it and every
call passing it a value. So are a GraphQL field's arguments, a Protocol Buffers RPC's request, a
SQL function's or procedure's parameters, and an added language's where its description says
where they are written; a Prisma schema declares no function, so takes none. In a language whose
parameters are not read, the card says so. And it
reads the reports [code-proof](https://github.com/facebookresearch/code-proof) leaves in a
repository onto the functions they checked, saying whether each function still reads as the run
read it and what holds a decision's rule, a report being its agent's check of its own encoding of
the code and never a proof of the code itself (`logos proofs`). An agent reaches the same through an MCP server
(`logos mcp`, which `logos init` registers for Claude Code and Codex) and a program through
`logos serve`; both are described in [`docs/mcp.md`](docs/mcp.md). A language Logos is not built
with is added without rebuilding it: a description and the WebAssembly build of its tree-sitter
grammar, placed in `~/.config/logos/languages/`, have its files' functions, types and namespaces
read as parts (`logos languages` lists them), and a SCIP indexer the description names joins its
uses to them; the format is in
[`docs/languages.md`](docs/languages.md). `logos index --precise` runs code the repository holds —
rust-analyzer's cargo build runs its build scripts, its procedural macros and what its
`.cargo/config.toml` names, a `rustc-wrapper` among them — so ask for it only in a repository you
would build; [`docs/precise.md`](docs/precise.md) says what each indexer runs. `logos --help` lists
every command.

## Installing

```sh
curl -fsSL https://github.com/niobe-dev/logos/releases/latest/download/install.sh | sh
```

On macOS (arm64, x86_64) or Linux (x86_64, arm64), the script checks the archive against the
SHA-256 published beside it and puts `logos` in `~/.local/bin`; `LOGOS_INSTALL_DIR` puts it
elsewhere and `LOGOS_VERSION` picks a release. It edits no shell profile and asks for no `sudo`.

Logos carries [Niobe](https://github.com/niobe-dev/niobe)'s version: Niobe's installer installs
`logos` beside `niobe` the same way, always at niobe's own version — niobe `x.y.z` with logos
`x.y.z` — and `niobe doctor` says which one a session starts and warns where the two differ.

## Building

Rust 1.95 or later, and `cmake`, which the WebAssembly runtime's build runs to write its C
headers.

```sh
cargo build --release
cargo test --workspace
cargo xtask ci        # the whole gate CI runs, in the same order
```

## Contributing

`CONTRIBUTING.md` is the short version; `AGENTS.md` says how the code is laid out and how to work
in it, and `PRINCIPLES.md` what a good change looks like.

## License

Apache-2.0. See `LICENSE`.
