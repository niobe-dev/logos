<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `tscalls` fixture

A TypeScript and JavaScript repository of two packages and a script beside them, small enough to
read whole, written for the compiler tier. It has:

- a method called on a value typed as an interface (`one.area()` in `total`) and on one typed as a
  class (`square.area()` in `describe`), which only a reader of the types can follow;
- a package imported by its name from the other (`@calls/shapes`, found through `report`'s
  `paths`), and the same package's files imported by a relative path from the script;
- a function held in a `const` (`build`) and called, from TypeScript and from a JavaScript file;
- a class re-exported (`export { Square } from "./square"`) and a constructor's parameter property
  (`public side`);
- a script under the root's `tsconfig.json` in no package, the root's `package.json` naming none.

`index.scip` is what scip-typescript 0.6.2 wrote of it, run on a copy outside the repository with
the arguments `logos index --precise` runs it with — the folder of every `tsconfig.json`, the
deepest first:

```sh
cp -R crates/niobe-logos-scip/tests/fixtures/tscalls /tmp/tscalls
cd /tmp/tscalls && scip-typescript index --output index.scip --no-progress-bar \
  ./packages/report ./packages/shapes .
```

The tables below were written by hand from the source, then checked against that index. Lines are
counted from 1, the copyright header among them. A symbol is written in Logos's form, the scheme
and version left out: `@calls/shapes` is version `1.0.0` in the index and `report`, whose
`package.json` gives none, `HEAD`. The index also holds the TypeScript library's symbols, which the
tables leave out, and the locals `sum` and `one`. scip-typescript marks no occurrence as an import,
and every row below is a definition or a reference.

## Files

| File |
| --- |
| `packages/report/src/legacy.js` |
| `packages/report/src/report.ts` |
| `packages/shapes/src/index.ts` |
| `packages/shapes/src/shape.ts` |
| `packages/shapes/src/square.ts` |
| `scripts/run.ts` |

## Definitions

A file is defined on its first line as a namespace, each folder from its package's `package.json`
down and its own name. Each parameter is defined where it is written; a parameter property
(`public side`) is a parameter and no property of the class.

| File | Line | Symbol |
| --- | --- | --- |
| `packages/report/src/legacy.js` | 1 | ``npm report . src/`legacy.js`/`` |
| `packages/report/src/legacy.js` | 6 | ``npm report . src/`legacy.js`/old().`` |
| `packages/report/src/report.ts` | 1 | ``npm report . src/`report.ts`/`` |
| `packages/report/src/report.ts` | 6 | ``npm report . src/`report.ts`/describe().`` |
| `packages/report/src/report.ts` | 6 | ``npm report . src/`report.ts`/describe().(square)`` |
| `packages/report/src/report.ts` | 10 | ``npm report . src/`report.ts`/build.`` |
| `packages/report/src/report.ts` | 12 | ``npm report . src/`report.ts`/named().`` |
| `packages/shapes/src/index.ts` | 1 | ``npm @calls/shapes . src/`index.ts`/`` |
| `packages/shapes/src/index.ts` | 7 | ``npm @calls/shapes . src/`index.ts`/total().`` |
| `packages/shapes/src/index.ts` | 7 | ``npm @calls/shapes . src/`index.ts`/total().(shapes)`` |
| `packages/shapes/src/shape.ts` | 1 | ``npm @calls/shapes . src/`shape.ts`/`` |
| `packages/shapes/src/shape.ts` | 4 | ``npm @calls/shapes . src/`shape.ts`/Shape#`` |
| `packages/shapes/src/shape.ts` | 5 | ``npm @calls/shapes . src/`shape.ts`/Shape#area().`` |
| `packages/shapes/src/shape.ts` | 8 | ``npm @calls/shapes . src/`shape.ts`/Base#`` |
| `packages/shapes/src/shape.ts` | 9 | ``npm @calls/shapes . src/`shape.ts`/Base#area().`` |
| `packages/shapes/src/shape.ts` | 11 | ``npm @calls/shapes . src/`shape.ts`/Base#sides().`` |
| `packages/shapes/src/square.ts` | 1 | ``npm @calls/shapes . src/`square.ts`/`` |
| `packages/shapes/src/square.ts` | 6 | ``npm @calls/shapes . src/`square.ts`/Square#`` |
| `packages/shapes/src/square.ts` | 7 | ``npm @calls/shapes . src/`square.ts`/Square#`<constructor>`().`` |
| `packages/shapes/src/square.ts` | 7 | ``npm @calls/shapes . src/`square.ts`/Square#`<constructor>`().(side)`` |
| `packages/shapes/src/square.ts` | 11 | ``npm @calls/shapes . src/`square.ts`/Square#area().`` |
| `scripts/run.ts` | 1 | ``npm . . scripts/`run.ts`/`` |
| `scripts/run.ts` | 6 | ``npm . . scripts/`run.ts`/main().`` |

## References

Every naming of the repository's own symbols that is not a definition, but a file named on an
import line, which the tables leave out as namespaces. `new Square(…)` names the class and its
constructor; `this.side` names the constructor's parameter; a name imported through
`@calls/shapes`'s re-export is named where it is defined, `` src/`square.ts`/Square# ``.

| File | Line | Symbol |
| --- | --- | --- |
| `packages/report/src/legacy.js` | 4 | ``npm report . src/`report.ts`/build.`` |
| `packages/report/src/legacy.js` | 7 | ``npm @calls/shapes . src/`shape.ts`/Base#sides().`` |
| `packages/report/src/legacy.js` | 7 | ``npm report . src/`report.ts`/build.`` |
| `packages/report/src/report.ts` | 4 | ``npm @calls/shapes . src/`index.ts`/total().`` |
| `packages/report/src/report.ts` | 4 | ``npm @calls/shapes . src/`square.ts`/Square#`` |
| `packages/report/src/report.ts` | 6 | ``npm @calls/shapes . src/`square.ts`/Square#`` |
| `packages/report/src/report.ts` | 7 | ``npm @calls/shapes . src/`square.ts`/Square#area().`` |
| `packages/report/src/report.ts` | 7 | ``npm report . src/`report.ts`/describe().(square)`` |
| `packages/report/src/report.ts` | 10 | ``npm @calls/shapes . src/`square.ts`/Square#`` |
| `packages/report/src/report.ts` | 10 | ``npm @calls/shapes . src/`square.ts`/Square#`<constructor>`().`` |
| `packages/report/src/report.ts` | 13 | ``npm @calls/shapes . src/`index.ts`/total().`` |
| `packages/report/src/report.ts` | 13 | ``npm report . src/`report.ts`/build.`` |
| `packages/report/src/report.ts` | 13 | ``npm report . src/`report.ts`/build.`` |
| `packages/report/src/report.ts` | 13 | ``npm report . src/`report.ts`/describe().`` |
| `packages/shapes/src/index.ts` | 4 | ``npm @calls/shapes . src/`shape.ts`/Shape#`` |
| `packages/shapes/src/index.ts` | 5 | ``npm @calls/shapes . src/`square.ts`/Square#`` |
| `packages/shapes/src/index.ts` | 7 | ``npm @calls/shapes . src/`shape.ts`/Shape#`` |
| `packages/shapes/src/index.ts` | 8 | ``npm @calls/shapes . src/`index.ts`/total().(shapes)`` |
| `packages/shapes/src/index.ts` | 8 | ``npm @calls/shapes . src/`shape.ts`/Shape#area().`` |
| `packages/shapes/src/shape.ts` | 8 | ``npm @calls/shapes . src/`shape.ts`/Shape#`` |
| `packages/shapes/src/square.ts` | 4 | ``npm @calls/shapes . src/`shape.ts`/Base#`` |
| `packages/shapes/src/square.ts` | 6 | ``npm @calls/shapes . src/`shape.ts`/Base#`` |
| `packages/shapes/src/square.ts` | 12 | ``npm @calls/shapes . src/`square.ts`/Square#`<constructor>`().(side)`` |
| `packages/shapes/src/square.ts` | 12 | ``npm @calls/shapes . src/`square.ts`/Square#`<constructor>`().(side)`` |
| `scripts/run.ts` | 4 | ``npm @calls/shapes . src/`index.ts`/total().`` |
| `scripts/run.ts` | 4 | ``npm @calls/shapes . src/`square.ts`/Square#`` |
| `scripts/run.ts` | 7 | ``npm @calls/shapes . src/`index.ts`/total().`` |
| `scripts/run.ts` | 7 | ``npm @calls/shapes . src/`square.ts`/Square#`<constructor>`().`` |
| `scripts/run.ts` | 10 | ``npm . . scripts/`run.ts`/main().`` |

## Joined to the syntax tier

The syntax tier places each file as scip-typescript does — `scripts/run.ts` in no package, `.` —
and names each class, interface, function, method, constructor and `const` holding a function as
it defines them, so every one of the 29 references above joins to a part: a parameter to its own,
under its function. A reference on an import or re-export line is an import (legacy.js line 4, report.ts
line 4 twice, index.ts lines 4 and 5, square.ts line 4, run.ts line 4 twice): eight. Of the rest, a
reference to a function or method, or to a `const` holding a function by its own name, is a call,
and anything else a naming.

## Parameters

Each parameter of a part that is one name is a part under its function, written with its type and
modifiers. The arrow function `reduce` is handed in `total` is no part, so its `sum` and `one` are
none either.

| Function | Parameter | Written | Used, from the compiler | Used, from the text |
| --- | --- | --- | --- | --- |
| ``npm report . src/`report.ts`/describe().`` | `square` | `square: Square` | line 7 | line 7 |
| ``npm @calls/shapes . src/`index.ts`/total().`` | `shapes` | `shapes: Shape[]` | line 8 | line 8 |
| ``npm @calls/shapes . src/`square.ts`/Square#`<constructor>`().`` | `side` | `public side: number` | line 12 twice, from `area()` | none |

The text reads a name in the function's own body, so `this.side` in another method is no use of
`side` there.

## Values passed

Each argument of a call the compiler resolved, joined to the parameter of the callee it binds to,
by its place; `new Square(…)` calls the constructor.

| From | Line | Call | To |
| --- | --- | --- | --- |
| ``npm report . src/`report.ts`/build.`` | 10 | `new Square(2)` | `side` |
| ``npm report . src/`report.ts`/named().`` | 13 | `describe(build())` | `square` |
| ``npm report . src/`report.ts`/named().`` | 13 | `total([build()])` | `shapes` |
| ``npm . . scripts/`run.ts`/main().`` | 7 | `total([new Square(3)])` | `shapes` |
| ``npm . . scripts/`run.ts`/main().`` | 7 | `new Square(3)` | `side` |

With `report.ts` changed since the compiler read it, its calls are no longer resolved, so only
`run.ts`'s two pass a value, and `square`'s use on line 7 is read from the text. With no compiler,
nothing passes a value.

## Callers

Each function the repository defines and every part or file that calls it. Read from the text,
none is found: the syntax tier reads no call of a TypeScript or JavaScript file to a part.

| Function | Called by, from the compiler |
| --- | --- |
| ``npm @calls/shapes . src/`shape.ts`/Shape#area().`` | ``npm @calls/shapes . src/`index.ts`/total().`` |
| ``npm @calls/shapes . src/`shape.ts`/Base#sides().`` | ``npm report . src/`legacy.js`/old().`` |
| ``npm @calls/shapes . src/`square.ts`/Square#area().`` | ``npm report . src/`report.ts`/describe().`` |
| ``npm @calls/shapes . src/`square.ts`/Square#`<constructor>`().`` | ``npm report . src/`report.ts`/build.``, ``npm . . scripts/`run.ts`/main().`` |
| ``npm @calls/shapes . src/`index.ts`/total().`` | ``npm report . src/`report.ts`/named().``, ``npm . . scripts/`run.ts`/main().`` |
| ``npm report . src/`report.ts`/describe().`` | ``npm report . src/`report.ts`/named().`` |
| ``npm report . src/`report.ts`/build.`` | ``npm report . src/`report.ts`/named().``, ``npm report . src/`legacy.js`/old().`` |
| ``npm . . scripts/`run.ts`/main().`` | `scripts/run.ts` |

## Links at the root

The 29 uses rolled up to the root's children, the folders `packages` and `scripts`. Only
`scripts/run.ts`'s uses of the package on lines 4 and 7 cross them; its line 10 stays in
`scripts`.

| From | To | Uses | The references |
| --- | --- | --- | --- |
| `scripts` | `packages` | 4 | lines 4 twice and 7 twice |

## Links under `packages`

| From | To | Uses | The references |
| --- | --- | --- | --- |
| `packages/report` | `packages/shapes` | 8 | report.ts lines 4 twice, 6, 7 naming `area`, 10 twice and 13 naming `total`; legacy.js line 7 naming `sides` |

## Links under `packages/shapes/src`

| From | To | Uses | The references |
| --- | --- | --- | --- |
| `packages/shapes/src/index.ts` | `packages/shapes/src/shape.ts` | 3 | lines 4, 7 and 8 naming `area` |
| `packages/shapes/src/index.ts` | `packages/shapes/src/square.ts` | 1 | line 5 |
| `packages/shapes/src/square.ts` | `packages/shapes/src/shape.ts` | 2 | lines 4 and 6 |
