<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `shapes` fixture

A crate small enough to read whole, for `tests/fixture.rs`. Everything below was written by hand
from the source, never from the parser's output, and `tests/fixture.rs` reads these tables and
compares the syntax tier against them. After changing a source file, work the tables out again by
reading it.

The package is `shapes`. A symbol is written in Logos's form, with rust-analyzer's shape: a method
is named by the impl block it is written in, `impl#[<self type>]` and `[<trait>]` after it for a
trait impl, in the module that holds the impl. A node's span runs from the outer doc comments and
attributes directly above it, with no blank line between, to its last line. Lines are counted
from 1, the copyright header's three lines among them.

Not nodes, so each line of theirs belongs to the node around it: the constant `MOST`, the
associated constant `SIDES` in the trait and in its impl, the macro `side!`, the function `times`
inside `area`, the `use` declarations and the `mod read;` declaration, whose module is the file
`src/read.rs`. An impl block is no node either: a line of it outside its methods belongs to the
file or namespace that holds it.

## Files

| File | Module |
| --- | --- |
| `src/lib.rs` | the crate root |
| `src/read.rs` | `read` |

## Nodes of `src/lib.rs`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `cargo shapes . Square#` | type | file | 13-18 |
| `cargo shapes . impl#[Square]new().` | function | file | 21-24 |
| `cargo shapes . impl#[Square]area().` | function | file | 26-31 |
| `cargo shapes . impl#[Square][Display]fmt().` | function | file | 35-37 |
| `cargo shapes . Shape#` | type | file | 40-46 |
| `cargo shapes . Shape#area().` | function | `cargo shapes . Shape#` | 42-42 |
| `cargo shapes . Shape#twice().` | function | `cargo shapes . Shape#` | 43-45 |
| `cargo shapes . impl#[Square][Shape]area().` | function | file | 50-52 |
| `cargo shapes . Kind#` | type | file | 55-58 |
| `cargo shapes . Bits#` | type | file | 60-63 |
| `cargo shapes . Pair#` | type | file | 65-65 |
| `cargo shapes . Wrap#` | type | file | 67-67 |
| ``cargo shapes . impl#[`Wrap<T>`]get().`` | function | file | 70-72 |
| `cargo shapes . free().` | function | file | 81-83 |
| `cargo shapes . inner/` | namespace | file | 85-91 |
| `cargo shapes . inner/deep().` | function | `cargo shapes . inner/` | 86-86 |
| `cargo shapes . inner/again/` | namespace | `cargo shapes . inner/` | 88-90 |
| `cargo shapes . inner/again/Bottom#` | type | `cargo shapes . inner/again/` | 89-89 |
| `cargo shapes . tests/` | namespace | file | 93-99 |
| `cargo shapes . tests/works().` | function | `cargo shapes . tests/` | 95-98 |

## Nodes of `src/read.rs`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `cargo shapes . read/impl#[Square]read().` | function | file | 7-9 |

## Lines of `src/lib.rs`

The narrowest node holding every line of the range; `file` where none does.

| Lines | Narrowest node | Why |
| --- | --- | --- |
| 5-5 | file | a blank line between two items |
| 11-11 | file | the constant, which is no node |
| 14-14 | `cargo shapes . Square#` | the attribute above the struct |
| 19-19 | file | the blank line between the struct and its impl |
| 20-20 | file | the impl block's own first line |
| 22-23 | `cargo shapes . impl#[Square]new().` | inside one method |
| 23-28 | file | across two methods of one impl |
| 25-25 | file | the blank line between two methods of an impl |
| 28-28 | `cargo shapes . impl#[Square]area().` | inside the function nested in a method |
| 41-41 | `cargo shapes . Shape#` | the trait's associated constant |
| 44-44 | `cargo shapes . Shape#twice().` | the body of a trait's default method |
| 49-49 | file | the associated constant in the trait impl |
| 87-87 | `cargo shapes . inner/` | a blank line inside an inline module |
| 89-89 | `cargo shapes . inner/again/Bottom#` | a struct two modules down |
| 97-97 | `cargo shapes . tests/works().` | the body of a test |

## Lines of `src/read.rs`

| Lines | Narrowest node | Why |
| --- | --- | --- |
| 5-5 | file | a blank line before the impl |
| 8-8 | `cargo shapes . read/impl#[Square]read().` | inside the method |
