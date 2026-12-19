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
  (`facade`).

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
