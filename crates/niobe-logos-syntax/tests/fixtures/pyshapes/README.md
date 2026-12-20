<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `pyshapes` fixture

A Python project small enough to read whole, for `tests/python.rs`. Everything below was written by
hand from the source, never from the parser's output, and `tests/python.rs` reads these tables and
compares the syntax tier against them. After changing a source file, work the tables out again by
reading it.

The project is read as `shapes`, the name scip-python is given with `--project-name` when it runs
at the fixture's root. A symbol is written in Logos's form, with scip-python's shape: the module is
one namespace, the file's path from the root with dots, an `__init__.py` naming its folder; a class
is a type and a function or method a method, under the class or function it is written in. A node's
span runs from the comments directly above it, or its decorators, with no blank line between, to its
last line. Lines are counted from 1, the copyright header's two lines among them.

Not nodes, so each line of theirs belongs to the node around it: the imports, the module docstring,
the assignments `UNIT`, `_cache` and the class attribute `size`, and the `if` and `try` statements,
whose functions are named as though written at the module's top.

## Cross-checked

scip-python 0.6.8, run as `scip-python index . --project-name shapes --project-version 0.1.0` at
the fixture's root, defines every symbol below and no other part — it also defines each parameter,
the assignments `UNIT` and `_cache`, the class attribute `size` and a `__init__:` for each module,
which are no nodes here — on the first line of the node's own `def` or `class`, below any comment
or decorator the span takes in. Of `Header`'s two `width` definitions it defines the getter's
alone, on line 17, and reads the setter's `def` on line 21 as a use of it, defining only the
setter's parameters under that name: one node, the first, as the syntax tier keeps it, the second
counted as a duplicate.

## Files

| File | Module |
| --- | --- |
| `src/shapes/__init__.py` | `src.shapes` |
| `src/shapes/read/__init__.py` | `src.shapes.read` |
| `src/shapes/read/header.py` | `src.shapes.read.header` |
| `top.py` | `top` |

## Nodes of `src/shapes/__init__.py`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``python shapes . `src.shapes`/area().`` | function | file | 12-14 |
| ``python shapes . `src.shapes`/_hidden().`` | function | file | 17-18 |

## Nodes of `src/shapes/read/__init__.py`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |

## Nodes of `src/shapes/read/header.py`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``python shapes . `src.shapes.read.header`/Header#`` | type | file | 7-26 |
| ``python shapes . `src.shapes.read.header`/Header#read().`` | function | ``python shapes . `src.shapes.read.header`/Header#`` | 13-14 |
| ``python shapes . `src.shapes.read.header`/Header#width().`` | function | ``python shapes . `src.shapes.read.header`/Header#`` | 16-18 |
| ``python shapes . `src.shapes.read.header`/Header#Inner#`` | type | ``python shapes . `src.shapes.read.header`/Header#`` | 24-26 |
| ``python shapes . `src.shapes.read.header`/Header#Inner#deep().`` | function | ``python shapes . `src.shapes.read.header`/Header#Inner#`` | 25-26 |
| ``python shapes . `src.shapes.read.header`/parse().`` | function | file | 29-33 |
| ``python shapes . `src.shapes.read.header`/parse().helper().`` | function | ``python shapes . `src.shapes.read.header`/parse().`` | 30-31 |
| ``python shapes . `src.shapes.read.header`/cached().`` | function | file | 36-38 |
| ``python shapes . `src.shapes.read.header`/fetch().`` | function | file | 41-42 |

## Duplicates of `src/shapes/read/header.py`

| Symbol |
| --- |
| ``python shapes . `src.shapes.read.header`/Header#width().`` |

## Nodes of `top.py`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `python shapes . top/guarded().` | function | file | 8-9 |
| `python shapes . top/fallback().` | function | file | 15-16 |
| `python shapes . top/outer().` | function | file | 19-24 |
| `python shapes . top/outer().Local#` | type | `python shapes . top/outer().` | 20-22 |
| `python shapes . top/outer().Local#method().` | function | `python shapes . top/outer().Local#` | 21-22 |

## Lines of `src/shapes/read/header.py`

The narrowest node holding every line of the range; `file` where none does.

| Lines | Narrowest node | Why |
| --- | --- | --- |
| 4-4 | file | an import |
| 7-7 | ``python shapes . `src.shapes.read.header`/Header#`` | the comment directly above the class |
| 11-11 | ``python shapes . `src.shapes.read.header`/Header#`` | a class attribute, which is no node |
| 15-15 | ``python shapes . `src.shapes.read.header`/Header#`` | a blank line between two methods |
| 16-16 | ``python shapes . `src.shapes.read.header`/Header#width().`` | the decorator above the getter |
| 21-22 | ``python shapes . `src.shapes.read.header`/Header#`` | the setter, a duplicate and no node of its own |
| 32-32 | ``python shapes . `src.shapes.read.header`/parse().`` | a blank line inside a function |
| 34-35 | file | the blank lines between two functions |
| 36-36 | ``python shapes . `src.shapes.read.header`/cached().`` | the decorator above the function |

## Lines of `top.py`

| Lines | Narrowest node | Why |
| --- | --- | --- |
| 6-6 | file | the `if` holding a function |
| 9-9 | `python shapes . top/guarded().` | the function's body |
| 13-13 | file | the `except` clause's own line |
| 22-22 | `python shapes . top/outer().Local#method().` | three definitions down |
| 24-24 | `python shapes . top/outer().` | after the class inside the function |
