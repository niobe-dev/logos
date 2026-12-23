<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# luacalls

Two Lua files, `geo/shapes.lua` and `report.lua`, and two SCIP indexes of them, as an indexer of a
language added from a description would write them. No published indexer writes SCIP for Lua, so
`make_index.py` writes both by the protocol's field numbers. It finds each occurrence's range by
searching the source line for the name, so the indexes and the sources cannot disagree. To write
them again, run `python3 make_index.py` from this directory.

The files are read with the syntax crate's `lua` fixture, tree-sitter-lua's WebAssembly and its
description, in a repository whose root directory is `repo`. So each part is named `.` (no
manager), `repo`, `.`, then its descriptors.

## Parts

| File | Lines | Part |
| --- | --- | --- |
| `geo/shapes.lua` | 7–9 | `` `geo/shapes`/`M.area`(). `` |
| `geo/shapes.lua` | 11–13 | `` `geo/shapes`/`M.perimeter`(). `` |
| `report.lua` | 6–8 | `report/summary().` |
| `report.lua` | 10–12 | `report/twice().` |

## The indexes

`index.scip` names every part as the description does, after the scheme `scip-lua`.
`index-by-place.scip` names them its own way, in the package `shapes` of the manager `luarocks`
at version `1.0`: `area().`, `perimeter().`, `summary().` and `twice().`. Both define each part
where its name is written, on its first line, and write the same three references.

| Written in | Line | Name | Defined on |
| --- | --- | --- | --- |
| `report.lua` | 7 | `area` | `geo/shapes.lua` 7 |
| `report.lua` | 7 | `perimeter` | `geo/shapes.lua` 11 |
| `report.lua` | 11 | `summary` | `report.lua` 6 |

## The joins

Each reference joins, exactly, a use of the part named by `index.scip`'s symbol, or of the part
whose lines hold `index-by-place.scip`'s definition. Each is a call, since every part reached is
a function:

| From | To |
| --- | --- |
| `report/summary().` | `` `geo/shapes`/`M.area`(). `` |
| `report/summary().` | `` `geo/shapes`/`M.perimeter`(). `` |
| `report/twice().` | `report/summary().` |

Joined by name, `index-by-place.scip` joins none of them: no part is named as it names them.
