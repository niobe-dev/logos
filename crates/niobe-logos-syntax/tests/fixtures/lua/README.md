<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# A language added without rebuilding Logos: Lua

Lua is not a language Logos is built with. This directory holds what a user
places in `~/.config/logos/languages/` to add it. `tests/described.rs` reads
it here, and `niobe-logos-cli`'s `tests/added.rs` copies it into a config
directory.

## Files

- `tree-sitter-lua.wasm`: the WebAssembly build of tree-sitter-lua 0.5.0, as
  the project publishes it with each release
  (`github.com/tree-sitter-grammars/tree-sitter-lua`, release `v0.5.0`), 54,603
  bytes, SHA-256
  `df08a1704e504c70b8dba4a3e6f8e0c99a4fb94e1b1693d2969f53141d09f0d4`. It is MIT
  licensed; `LICENSE-tree-sitter-lua` is its licence as published.
- `lua.toml`: the description. It says which files are Lua's (`.lua`), names
  the grammar, and says that a `function_declaration` node is a function. Its
  module is the file's path, by default.
- `shapes.lua`: a Lua file to read.

## Parts of `shapes.lua`, read as `geo/shapes.lua` in a repository named `repo`

Found by hand from the source. Each part is named `. repo . ` (no manager,
the repository's folder as the package), then the file's path without `.lua`
as one namespace, then the function's name as written after `function`. A
name holding `.` or `:` is escaped with backticks, as SCIP writes such a name.

| Part | Lines | Held by |
| --- | --- | --- |
| `` `geo/shapes`/`M.area`(). `` | 7–11 (the two comments above it, then the function) | the file |
| `` `geo/shapes`/`M:scale`(). `` | 13–18 | the file |
| `` `geo/shapes`/`M:scale`().clamp(). `` | 14–16 | `M:scale` |
| `` `geo/shapes`/helper(). `` | 20–22 | the file |

The second `function M.area` (lines 24–26) has the same name as the first, so
it is a duplicate and not a part. The comment on line 4 is not part of
`M.area`'s span, because `local M = {}` on line 5 stands between them.
