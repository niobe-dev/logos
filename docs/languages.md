<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# Adding a language

Logos is built with Rust, Python, TypeScript, JavaScript, Go, Java, Kotlin, Swift, Objective-C, C, C++,
C# and PHP, reads Protocol Buffers and GraphQL schemas, what SQL creates and Prisma's
models, reads MDX pages by their headings, and reads the
scripts of Vue, Svelte and Astro components as TypeScript or JavaScript. You can add
another language without rebuilding Logos. You need two files in your config directory: a
description of the language, and the WebAssembly build of its tree-sitter grammar.

The config directory is `LOGOS_CONFIG_DIR` where that is set. Otherwise it is `logos` under
`XDG_CONFIG_HOME`, and otherwise `~/.config/logos`, on every platform. Languages go in its
`languages` directory:

```
~/.config/logos/languages/
  lua.toml
  tree-sitter-lua.wasm
```

`logos languages` lists the languages read, built in and added. It compiles each added grammar, and
says why any file there is not read.

## What an added language reads

An added language's files are read for their parts: the functions, types and namespaces its
description names.

- **Names.** Each part is named under the parts holding it and under its file.
- **Spans.** A part's span runs from the comments directly above it to its last line.
- **Hashes.** Each part gets a hash of its signature and a hash of its body, with comments and
  spacing left out. These hashes are what anchors, freshness and history follow.

Where the description says where a function's parameters are written, each is a part under its
function too, listed on the function's card as written. Without that, the card says its
parameters were not read.

An added language reads no uses of names from its text. Its files make links in `logos links`
only where its description names a compiler-grade indexer, a program that writes a
[SCIP](https://github.com/scip-code/scip) index of them, which `logos index --precise` runs. See
[The indexer](#the-indexer).

## Where the grammar runs

The grammar runs in tree-sitter's WebAssembly runtime, inside Logos:

- It reaches no file, process, network or clock.
- It is compiled the first time a file of the language is read, once per process.

## Where languages come from

Languages come only from your own config directory, never from a repository's files. So a
repository you clone can neither add a language nor change how one is read.

Each file is read only where it is a regular file reached with no symbolic link:

- a description of at most 1 MiB;
- a grammar of at most 64 MiB.

At most 64 descriptions are read, in the order of their names.

An added language that claims an extension a built-in language claims is not read. Neither is one
that claims an extension a language added before it claims. A language Logos is built with always
reads its own files.

No language, built in or added, reads a file a schema's generator wrote — `shapes.pb.go`,
`shapes_pb2.py`, anything under `__generated__/` or `GPBMetadata/`. Such a file is counted as
generated from its schema, whose own reader names its parts.

## The description

Here is the description of Lua:

```toml
name = "Lua"
extensions = ["lua"]
grammar = "tree-sitter-lua.wasm"

[parts]
function_declaration = "function"
```

A key Logos does not know is refused, with its line, rather than passed over. So a misspelt key is
reported instead of silently taking its default.

| Key | | What it says |
| --- | --- | --- |
| `name` | required | The language's name, as Logos says it. |
| `extensions` | required | The extensions its files end in, without the dot. Case is ignored. |
| `grammar` | required | The grammar's `.wasm` file, in the same directory as the description. |
| `grammar_name` | optional | The name the grammar was generated with, as in its `tree_sitter_<name>` function. By default it is the grammar file's name without `tree-sitter-` and `.wasm`, with each `-` written as `_`. |
| `module` | optional | What a file's parts are named under. With `"path"`, the default, they are named under the file's path without its extension, as one namespace. With `"none"`, nothing: every file's parts are named as though all were in one file. |
| `manager` | optional | The package manager written in a part's name. `.` by default, which is how SCIP writes none. |
| `package` | optional | The package written in a part's name. By default it is the name of the repository's root directory. |
| `name_field`, `body_field` | optional | The fields of a part's node that hold its name and its body. `name` and `body` by default. |
| `[parts]` | required | Each node kind that is a part, and what it is: `"namespace"`, `"type"` or `"function"`. |
| `[syntax]` | optional | What the hashes leave out. See the table below. |
| `[parameters]` | optional | Where a function's parameters are written. See the table below. |
| `[indexer]` | optional | The language's compiler-grade indexer. See [The indexer](#the-indexer). |

The keys of `[syntax]`:

| Key | What it says |
| --- | --- |
| `comments` | The node kinds that are comments. `["comment"]` by default. |
| `separator` | The separator a formatter adds or takes away before a closer. `","` by default. |
| `quiet_before` | Those closers. `["}", "]"]` by default. |
| `marked` | The node kinds whose bounds are hashed as well as their tokens, for a language that writes blocks with indentation. None by default. |

The keys of `[parameters]`:

| Key | | What it says |
| --- | --- | --- |
| `kinds` | required | The node kinds that are each one parameter, found directly in the list. |
| `field` | optional | The field of a function's node that holds the list. `parameters` by default. |
| `name_field` | optional | The field of a parameter's node that holds its name. `name` by default. A parameter's node with no such field is its own name, as an identifier is. |
| `rest` | optional | Those of `kinds` that take every argument from their place on. None by default. |

For Lua:

```toml
[parameters]
kinds = ["identifier", "vararg_expression"]
rest = ["vararg_expression"]
```

A parameter keeps its place among its function's parameters even where its name cannot be read,
so the ones after it are still counted where they are. Its uses are not read: a description says
nothing of the language's scopes.

### How a part is named and hashed

A part's name is the text of its name field. Its signature is the text before its body field.

The signature's hash leaves out the part's own name. So a function renamed with nothing else
changed is found again by its hashes.

### Finding the node kinds

A grammar's node kinds are listed in its `src/node-types.json`. You can also see them with
`tree-sitter parse` on a file.

### When files are read again

A file of an added language is read again whenever its description or grammar changes, since the
index keeps what it read by both.

## The indexer

An `[indexer]` table names a program that writes a SCIP index of the language's files.
`logos index --precise` runs it, and joins each use the index names to the part it reaches:

```toml
[indexer]
program = "scip-lua"
arguments = ["index", "--output", "{output}", "{root}"]
directory = "work"
joins = "name"
```

| Key | | What it says |
| --- | --- | --- |
| `program` | required | The program. A name is looked for on the absolute entries of `PATH`. An absolute path is run where it points. A relative path is refused, since it would be looked for wherever Logos runs, and a cloned repository could put a program there. |
| `arguments` | optional | What the program is handed. `{root}` is the repository's root, `{output}` the file it is to write the index to, and `{work}` a directory of its own outside the repository. `{{` and `}}` are braces. Anything else in braces is refused. None by default. |
| `directory` | optional | Where the program runs: `"root"`, the repository's root, or `"work"`, its own directory. `"root"` by default. |
| `joins` | optional | How a use the index names joins a part. See below. `"name"` by default. |

The index names each part with a SCIP symbol: a package manager, a package and the part's
descriptors.

- **`joins = "name"`** is for an indexer that names parts as the description does. Set `manager`
  and `package` to what the indexer writes, and a use joins the part of that name.
- **`joins = "place"`** is for an indexer that names parts its own way. A use joins the part whose
  lines hold where the indexer defines what it names. Where two parts hold that line, the one of
  the same name wins.

The program is run only by `logos index --precise`, with nothing on its input, in a process group
of its own, and ended past fifteen minutes. It runs with Logos's environment, `PATH` kept to its
absolute entries. What it writes inside the repository is its own doing, so run it in `"work"`
where it can be told where the repository is.

[What `logos index --precise` runs](precise.md) says what every indexer runs.

## Where to get a grammar

Many grammar projects publish a `tree-sitter-<name>.wasm` with each release. You can also build
one from a grammar's source with `tree-sitter build --wasm`.
