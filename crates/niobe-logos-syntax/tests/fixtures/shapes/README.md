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
| `src/read/uses.rs` | `read::uses` |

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

## Nodes of `src/read/uses.rs`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `cargo shapes . read/uses/make().` | function | file | 10-16 |
| `cargo shapes . read/uses/helper().` | function | file | 18-22 |
| `cargo shapes . read/uses/tests/` | namespace | file | 24-32 |
| `cargo shapes . read/uses/tests/made().` | function | `cargo shapes . read/uses/tests/` | 28-31 |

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

## Uses

Each use the syntax tier resolves, worked out by hand: the line it is on, the part it is in
(`file` where it is in no part), what it does, the part it reaches — a symbol, or a file by its
path — and the rule that resolved it. Each was then checked against rust-analyzer 1.91's index of
the crate, which names every one of these targets on these lines. An item's own name is no use of
it, and `Self` is passed over.

| File | Line | From | Kind | To | Rule |
| --- | --- | --- | --- | --- | --- |
| `src/lib.rs` | 20 | file | references | `cargo shapes . Square#` | same-module |
| `src/lib.rs` | 34 | file | references | `cargo shapes . Square#` | same-module |
| `src/lib.rs` | 48 | file | references | `cargo shapes . Shape#` | same-module |
| `src/lib.rs` | 48 | file | references | `cargo shapes . Square#` | same-module |
| `src/lib.rs` | 51 | `cargo shapes . impl#[Square][Shape]area().` | calls | `cargo shapes . impl#[Square]area().` | type-and-method |
| `src/lib.rs` | 65 | `cargo shapes . Pair#` | references | `cargo shapes . Square#` | same-module |
| `src/lib.rs` | 65 | `cargo shapes . Pair#` | references | `cargo shapes . Square#` | same-module |
| `src/lib.rs` | 69 | file | references | `cargo shapes . Wrap#` | same-module |
| `src/read.rs` | 4 | file | imports | `cargo shapes . Square#` | use-declaration |
| `src/read.rs` | 6 | file | references | `cargo shapes . Square#` | imported-name |
| `src/read/uses.rs` | 6 | file | imports | `cargo shapes . Kind#` | use-declaration |
| `src/read/uses.rs` | 7 | file | imports | `cargo shapes . inner/again/Bottom#` | use-declaration |
| `src/read/uses.rs` | 7 | file | imports | `cargo shapes . inner/deep().` | use-declaration |
| `src/read/uses.rs` | 11 | `cargo shapes . read/uses/make().` | references | `cargo shapes . Kind#` | imported-name |
| `src/read/uses.rs` | 11 | `cargo shapes . read/uses/make().` | references | `cargo shapes . Square#` | crate-path |
| `src/read/uses.rs` | 12 | `cargo shapes . read/uses/make().` | calls | `cargo shapes . inner/deep().` | imported-name |
| `src/read/uses.rs` | 13 | `cargo shapes . read/uses/make().` | references | `cargo shapes . inner/again/Bottom#` | imported-name |
| `src/read/uses.rs` | 14 | `cargo shapes . read/uses/make().` | calls | `cargo shapes . read/uses/helper().` | same-module |
| `src/read/uses.rs` | 15 | `cargo shapes . read/uses/make().` | calls | `cargo shapes . impl#[Square]new().` | type-and-method |
| `src/read/uses.rs` | 18 | `cargo shapes . read/uses/helper().` | references | `cargo shapes . Kind#` | imported-name |
| `src/read/uses.rs` | 21 | `cargo shapes . read/uses/helper().` | calls | `cargo shapes . free().` | crate-path |
| `src/read/uses.rs` | 26 | `cargo shapes . read/uses/tests/` | imports | `src/read/uses.rs` | use-declaration |
| `src/read/uses.rs` | 30 | `cargo shapes . read/uses/tests/made().` | calls | `cargo shapes . read/uses/make().` | glob-import |

Line 51 calls `Square::area`, which both the inherent impl and the `Shape` impl define; a path
call reaches the inherent method, as Rust's own lookup does. rust-analyzer names more than these,
and the syntax tier leaves the rest unresolved rather than guess:

- what the standard library holds (`std::fmt`, `fmt::Display`, `Option`, `String`, `Clone`);
- a method called on a value (`self.area()` on line 44 of `src/lib.rs`);
- the function `times`, declared inside `area`'s body, which is no part;
- what a macro's arguments name (`side!(Square::new(2))`, `write!`, and `super::free()` inside
  `assert_eq!` on line 97 of `src/lib.rs`);
- a path that is not called and names no type (`Kind::Flat` on line 30 of `src/read/uses.rs`);
- the module a `mod` declaration names, and each module a path passes through.
