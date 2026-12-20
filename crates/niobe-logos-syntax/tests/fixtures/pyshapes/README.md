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

## Uses read from the text

Every use the syntax tier reads and joins to a node, worked out from the source by Python's rules: a
name is looked up in the function it is written in, then the functions around it, then the module,
never in a class body from a method inside it; a name a parameter, an assignment or a loop binds is
a variable and no use; and a builtin — `len`, `property` — or a module outside the project — `sys`,
`json`, `functools` — reaches no node. `From` is the narrowest node holding the line, `file` where
none does; `To` is a node, or a file where the use names a module.

`from .read import header` in `src/shapes/__init__.py`, a package's `__init__.py`, names the package
`src.shapes.read` and the module `src.shapes.read.header` in it. `@width.setter` on line 20 names
`width` in the class body it is written in: the getter, a method, so a call; nothing inside it is
called `setter`, which is the property's own. `Local` on line 24 is the class `outer` defines.

| File | Line | From | To | Rule |
| --- | --- | --- | --- | --- |
| `src/shapes/__init__.py` | 6 | file | `src/shapes/read/__init__.py` | import-statement |
| `src/shapes/__init__.py` | 6 | file | `src/shapes/read/header.py` | import-statement |
| `src/shapes/__init__.py` | 18 | ``python shapes . `src.shapes`/_hidden().`` | ``python shapes . `src.shapes`/area().`` | same-module |
| `src/shapes/read/header.py` | 14 | ``python shapes . `src.shapes.read.header`/Header#read().`` | ``python shapes . `src.shapes.read.header`/parse().`` | same-module |
| `src/shapes/read/header.py` | 20 | ``python shapes . `src.shapes.read.header`/Header#`` | ``python shapes . `src.shapes.read.header`/Header#width().`` | enclosing-scope |
| `src/shapes/read/header.py` | 33 | ``python shapes . `src.shapes.read.header`/parse().`` | ``python shapes . `src.shapes.read.header`/parse().helper().`` | enclosing-scope |
| `top.py` | 24 | `python shapes . top/outer().` | `python shapes . top/outer().Local#` | enclosing-scope |

## The compiler's uses

Every reference scip-python 0.6.8 writes to the project's own symbols, run as above, and whether the
syntax tier reads it. A parameter's use joins to its function, an attribute's to its class and a
module's `__init__:` to its file. The relative import on line 6 is named by the words after the dot
(`read/__init__:` and `` `read.header`/__init__: ``),
neither a module the project defines as scip-python names it from the root, so the compiler joins
neither; the syntax tier joins both, to the files they are. Of the sixteen it joins, the syntax
tier reads five; the eleven it misses are variables and attributes, whose meaning a type gives,
and the setter's `def`, which scip-python reads as a use of the getter.

| File | Line | Symbol | Read from the text |
| --- | --- | --- | --- |
| `src/shapes/__init__.py` | 6 | `python shapes . read/__init__:` | not joined by the compiler |
| `src/shapes/__init__.py` | 6 | ``python shapes . `read.header`/__init__:`` | not joined by the compiler |
| `src/shapes/__init__.py` | 14 | ``python shapes . `src.shapes`/area().(w)`` | no: a parameter |
| `src/shapes/__init__.py` | 14 | ``python shapes . `src.shapes`/area().(h)`` | no: a parameter |
| `src/shapes/__init__.py` | 18 | ``python shapes . `src.shapes`/area().`` | yes |
| `src/shapes/read/header.py` | 14 | ``python shapes . `src.shapes.read.header`/parse().`` | yes |
| `src/shapes/read/header.py` | 14 | ``python shapes . `src.shapes.read.header`/Header#read().(data)`` | no: a parameter |
| `src/shapes/read/header.py` | 18 | ``python shapes . `src.shapes.read.header`/Header#width().(self)`` | no: a parameter |
| `src/shapes/read/header.py` | 18 | ``python shapes . `src.shapes.read.header`/Header#size.`` | no: an attribute |
| `src/shapes/read/header.py` | 20 | ``python shapes . `src.shapes.read.header`/Header#width().`` | yes |
| `src/shapes/read/header.py` | 21 | ``python shapes . `src.shapes.read.header`/Header#width().`` | no: the setter's `def` |
| `src/shapes/read/header.py` | 22 | ``python shapes . `src.shapes.read.header`/Header#width().(self)`` | no: a parameter |
| `src/shapes/read/header.py` | 22 | ``python shapes . `src.shapes.read.header`/Header#size.`` | no: an attribute |
| `src/shapes/read/header.py` | 22 | ``python shapes . `src.shapes.read.header`/Header#width().(value)`` | no: a parameter |
| `src/shapes/read/header.py` | 33 | ``python shapes . `src.shapes.read.header`/parse().helper().`` | yes |
| `src/shapes/read/header.py` | 33 | ``python shapes . `src.shapes.read.header`/parse().(data)`` | no: a parameter |
| `src/shapes/read/header.py` | 38 | ``python shapes . `src.shapes.read.header`/cached().(key)`` | no: a parameter |
| `top.py` | 24 | `python shapes . top/outer().Local#` | yes |
