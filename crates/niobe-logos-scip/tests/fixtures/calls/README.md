<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `calls` fixture

A crate small enough to read whole, written for the compiler tier. It has:

- a trait method called on a value of one type (`report::describe`), through `dyn`
  (`stats::largest`) and inside a generic (`geometry::total`);
- a trait's associated function called through a type parameter (`T::sides()`);
- a module, `report`, that names the shapes only through another module's re-exports
  (`facade`), and a module inside it, `report::named`, that names them through `super::`.

`index.scip` is what `rust-analyzer scip` 1.91.0 (f8297e35 2025-10-28) wrote of the crate. It was
run on a copy outside the repository with `CARGO_TARGET_DIR` set outside it too, since the indexer
builds the crate and writes a `target` directory where it is run:

```sh
cp -R crates/niobe-logos-scip/tests/fixtures/calls /tmp/calls
cd /tmp/calls && CARGO_TARGET_DIR=/tmp/calls-target rust-analyzer scip . --output index.scip
```

The tables below were written by hand from the source, then checked against that index. Lines are
counted from 1, the copyright header among them; rust-analyzer counts from 0. A symbol is written
in Logos's form, the scheme and version left out. The index also holds symbols local to a function
and the standard library's, which the tables leave out, as `tests/read.rs` does. rust-analyzer
marks no occurrence as an import and writes no implementation, so every row below is a definition
or a reference.

## Files

| File |
| --- |
| `src/lib.rs` |
| `src/stats.rs` |
| `src/report.rs` |
| `src/geometry.rs` |
| `src/geometry/square.rs` |
| `src/facade.rs` |

## Definitions

A module is defined on the first line of its own file.

| File | Line | Symbol |
| --- | --- | --- |
| `src/lib.rs` | 1 | `cargo calls . crate/` |
| `src/stats.rs` | 1 | `cargo calls . stats/` |
| `src/stats.rs` | 10 | `cargo calls . stats/of_squares().` |
| `src/stats.rs` | 15 | `cargo calls . stats/largest().` |
| `src/report.rs` | 1 | `cargo calls . report/` |
| `src/report.rs` | 9 | `cargo calls . report/build().` |
| `src/report.rs` | 14 | `cargo calls . report/describe().` |
| `src/report.rs` | 19 | `cargo calls . report/named/` |
| `src/report.rs` | 21 | `cargo calls . report/named/built().` |
| `src/geometry.rs` | 1 | `cargo calls . geometry/` |
| `src/geometry.rs` | 9 | `cargo calls . geometry/Shape#` |
| `src/geometry.rs` | 11 | `cargo calls . geometry/Shape#area().` |
| `src/geometry.rs` | 14 | `cargo calls . geometry/Shape#sides().` |
| `src/geometry.rs` | 20 | `cargo calls . geometry/total().` |
| `src/geometry/square.rs` | 1 | `cargo calls . geometry/square/` |
| `src/geometry/square.rs` | 9 | `cargo calls . geometry/square/Square#` |
| `src/geometry/square.rs` | 11 | `cargo calls . geometry/square/Square#side.` |
| `src/geometry/square.rs` | 16 | `cargo calls . geometry/square/impl#[Square]new().` |
| `src/geometry/square.rs` | 22 | `cargo calls . geometry/square/impl#[Square][Shape]area().` |
| `src/geometry/square.rs` | 26 | `cargo calls . geometry/square/impl#[Square][Shape]sides().` |
| `src/facade.rs` | 1 | `cargo calls . facade/` |

## References

Every naming of the crate's own symbols that is not a definition and not a module named on the way
to something in it (`crate::geometry::` in `use crate::geometry::Shape`). `Self` inside
`impl Square` names the impl block, `impl#[Square]`. A field written once as `Self { side }` is
named both as the field and as the parameter it takes its value from; the parameter is local.

| File | Line | Symbol |
| --- | --- | --- |
| `src/stats.rs` | 6 | `cargo calls . geometry/square/Square#` |
| `src/stats.rs` | 7 | `cargo calls . geometry/Shape#` |
| `src/stats.rs` | 7 | `cargo calls . geometry/total().` |
| `src/stats.rs` | 10 | `cargo calls . geometry/square/Square#` |
| `src/stats.rs` | 11 | `cargo calls . geometry/total().` |
| `src/stats.rs` | 15 | `cargo calls . geometry/Shape#` |
| `src/stats.rs` | 16 | `cargo calls . geometry/Shape#area().` |
| `src/report.rs` | 6 | `cargo calls . geometry/Shape#` |
| `src/report.rs` | 6 | `cargo calls . geometry/square/Square#` |
| `src/report.rs` | 9 | `cargo calls . geometry/square/Square#` |
| `src/report.rs` | 10 | `cargo calls . geometry/square/Square#` |
| `src/report.rs` | 10 | `cargo calls . geometry/square/impl#[Square]new().` |
| `src/report.rs` | 14 | `cargo calls . geometry/square/Square#` |
| `src/report.rs` | 15 | `cargo calls . geometry/square/impl#[Square][Shape]area().` |
| `src/report.rs` | 21 | `cargo calls . geometry/square/Square#` |
| `src/report.rs` | 22 | `cargo calls . report/build().` |
| `src/geometry.rs` | 20 | `cargo calls . geometry/Shape#` |
| `src/geometry.rs` | 21 | `cargo calls . geometry/Shape#area().` |
| `src/geometry.rs` | 22 | `cargo calls . geometry/Shape#sides().` |
| `src/geometry/square.rs` | 6 | `cargo calls . geometry/Shape#` |
| `src/geometry/square.rs` | 14 | `cargo calls . geometry/square/Square#` |
| `src/geometry/square.rs` | 16 | `cargo calls . geometry/square/impl#[Square]` |
| `src/geometry/square.rs` | 17 | `cargo calls . geometry/square/impl#[Square]` |
| `src/geometry/square.rs` | 17 | `cargo calls . geometry/square/Square#side.` |
| `src/geometry/square.rs` | 21 | `cargo calls . geometry/Shape#` |
| `src/geometry/square.rs` | 21 | `cargo calls . geometry/square/Square#` |
| `src/geometry/square.rs` | 23 | `cargo calls . geometry/square/Square#side.` |
| `src/geometry/square.rs` | 23 | `cargo calls . geometry/square/Square#side.` |
| `src/facade.rs` | 6 | `cargo calls . geometry/Shape#` |
| `src/facade.rs` | 7 | `cargo calls . geometry/square/Square#` |

## Callers

Each function the crate defines and every function that calls it, read off the references above:
a reference to a method or function inside another function's span is a call. The syntax tier
reads the text alone, so it finds a call only where a path names the function: `square.area()`,
`one.area()` and `T::sides()` name no path it can follow — it reads `T` as a crate — while
`Square::new` in `report` is written through `facade`, whose re-export it follows to the type.
`crates/niobe-logos-cli/tests/graph.rs` holds the code graph to both columns.

| Function | Called by, from the compiler | Called by, from the syntax tier |
| --- | --- | --- |
| `geometry/Shape#area().` | `geometry/total().`, `stats/largest().` | none |
| `geometry/Shape#sides().` | `geometry/total().` | none |
| `geometry/total().` | `stats/of_squares().` | `stats/of_squares().` |
| `geometry/square/impl#[Square]new().` | `report/build().` | `report/build().` |
| `geometry/square/impl#[Square][Shape]area().` | `report/describe().` | none |
| `geometry/square/impl#[Square][Shape]sides().` | none | none |
| `report/build().` | `report/named/built().` | `report/named/built().` |
| `report/describe().`, `report/named/built().`, `stats/of_squares().`, `stats/largest().` | none | none |

## Parameters

Each parameter whose pattern is one name, read by the syntax tier as a part under its function,
with the lines its function's body names it on and each call passing a value to it. The compiler's
uses of a parameter are the references to the local rust-analyzer defines where the parameter's
name is written; a call passes a value to each parameter its arguments bind, a value written
before a method's name binding `self`. The syntax tier reads the same uses from the text, and a
value passed only by a call it found (`total(all)` and `Square::new(3)`); none of these are in the 30 references
above, which leave out what is local to a function.

| Parameter | Written | Line | Named on | Passed a value by |
| --- | --- | --- | --- | --- |
| `geometry/Shape#area().(self)` | `&self` | 11 | none | `geometry/total().` line 21, `stats/largest().` line 16 |
| `geometry/total().(all)` | `all: &[T]` | 20 | 21 | `stats/of_squares().` line 11 |
| `geometry/square/impl#[Square]new().(side)` | `side: u32` | 16 | 17 | `report/build().` line 10 |
| `geometry/square/impl#[Square][Shape]area().(self)` | `&self` | 22 | 23 twice | `report/describe().` line 15 |
| `report/describe().(square)` | `square: &Square` | 14 | 15 | none |
| `stats/of_squares().(all)` | `all: &[Square]` | 10 | 11 | none |
| `stats/largest().(all)` | `all: &[&dyn Shape]` | 15 | 16 | none |

That is 7 parameters, 7 uses by their functions and 5 values passed, 12 uses beside the 30; a
value passed rides on the call passing it, so none is a link of its own below.

## Links under `src`

The 30 references above, each a use, rolled up to the children of `src`: the files `lib.rs`,
`facade.rs`, `geometry.rs`, `report.rs` and `stats.rs`, and the folder `geometry`, which holds
`square.rs`. A use inside one child is no link at this level: the three in `geometry.rs` (lines
20, 21, 22), the seven in `square.rs` (lines 14, 16, 17 twice, 21 naming `Square`, 23 twice) and
the one on line 22 of `report.rs`. That leaves 19, each counted once below.

A use's way is read from the path written on its line: the longest module the path names before
the part's own name, direct where that module holds the part. `report.rs` writes every path to the
shapes through `crate::facade`; `square.area()` on its line 15 writes no path, and
`super::Square` on its line 21 writes one through `report.rs` itself, whose own import is where
that name came in, so neither says anything of the way, and both of its links name `facade.rs`.

| From | To | Uses | The references | Through |
| --- | --- | --- | --- | --- |
| `facade.rs` | `geometry.rs` | 1 | line 6 | — |
| `facade.rs` | `geometry` | 1 | line 7 | — |
| `geometry` | `geometry.rs` | 2 | `square.rs` lines 6 and 21 naming `Shape` | — |
| `report.rs` | `geometry.rs` | 1 | line 6 naming `Shape` | `facade.rs` |
| `report.rs` | `geometry` | 7 | line 6 naming `Square`, 9, 10 twice, 14, 15, 21 | `facade.rs` |
| `stats.rs` | `geometry.rs` | 5 | line 7 twice, 11, 15, 16 | — |
| `stats.rs` | `geometry` | 2 | lines 6 and 10 | — |
