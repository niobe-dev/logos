<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `tsshapes` fixture

A TypeScript and JavaScript repository of two packages and a little besides, small enough to read
whole, for `tests/script.rs`. Everything below was written by hand from the source, never from the
parser's output, and `tests/script.rs` reads these tables and compares the syntax tier against them.
After changing a source file, work the tables out again by reading it.

A file is placed as scip-typescript 0.6.2 places it when handed every folder holding a
`tsconfig.json` as a project: walking up from the file's folder, it is in the package the first
`package.json` that names one names — one naming none is passed over — and in none, written `.`,
where a folder holding a `tsconfig.json` comes first, or the root does. Its module is each folder
from there down, then the file's own name with its extension. A symbol is written in Logos's form, with scip-typescript's shape: a class, interface,
type alias or enum is a type; a function, method, interface method, constructor (`<constructor>`)
and accessor (`<get>area`, `<set>area`) a method; a `namespace`, `declare module` and `declare
global` a namespace, `namespace Deeper.Deepest` two; a `const` or a class field holding a function a
term. A node's span runs from the comments directly above it, or its decorators, or the overload
signatures above it, with no blank line between, to its last line. Lines are counted from 1, the
copyright header's two lines among them.

Not nodes, so each line of theirs belongs to the node around it: imports and re-exports, a class
field or `const` holding anything but a function (`size`, `made`, `#secret`, `count`, `unit`), an
enum's members, an interface's properties (`size`, `extra`), what a function holds (`nested`), what
a block holds (`inBlock`), an anonymous default export, a method named by a number (`42`, counted
as unnamed), and CommonJS's `module.exports`.

## Cross-checked

scip-typescript 0.6.2, run as `scip-typescript index packages/geometry packages/report
packages/nameless .` at the fixture's root once git had a commit of it, defines every symbol below
and no other part, on the first line of the node's own declaration, below any comment, decorator or
overload the span takes in — besides the files, the parameters, and the non-nodes above, and for
`legacy.cjs` an `old0:` for the object `module.exports` is set to. It defines `scale()` three times,
on the lines of its two overloads and of the function, one node here; `Twice#` twice, the second
counted here as a duplicate, so `Twice#b()`, which it defines inside the second, is no node here.
It names `packages/nameless/index.ts`'s package `.`, its `package.json` naming none and its folder
holding a `tsconfig.json`.

## Files

| File | Language | Package | Module |
| --- | --- | --- | --- |
| `packages/geometry/src/shapes/square.ts` | TypeScript | `@shapes/geometry` | `src/shapes/square.ts` |
| `packages/geometry/src/index.ts` | TypeScript | `@shapes/geometry` | `src/index.ts` |
| `packages/geometry/src/view.tsx` | TypeScript | `@shapes/geometry` | `src/view.tsx` |
| `packages/geometry/src/esm.mts` | TypeScript | `@shapes/geometry` | `src/esm.mts` |
| `packages/geometry/src/cjs.cts` | TypeScript | `@shapes/geometry` | `src/cjs.cts` |
| `packages/report/lib/report.js` | JavaScript | `report` | `lib/report.js` |
| `packages/report/lib/legacy.cjs` | JavaScript | `report` | `lib/legacy.cjs` |
| `packages/report/lib/mod.mjs` | JavaScript | `report` | `lib/mod.mjs` |
| `packages/report/lib/card.jsx` | JavaScript | `report` | `lib/card.jsx` |
| `packages/nameless/index.ts` | TypeScript | `.` | `index.ts` |
| `tools/build.js` | JavaScript | `tsshapes` | `tools/build.js` |

## Manifests

| File | Package |
| --- | --- |
| `package.json` | `tsshapes` |
| `packages/geometry/package.json` | `@shapes/geometry` |
| `packages/geometry/tsconfig.json` | none |
| `packages/nameless/package.json` | none |
| `packages/nameless/tsconfig.json` | none |
| `packages/report/package.json` | `report` |
| `packages/report/tsconfig.json` | none |
| `tsconfig.json` | none |

## Nodes of `packages/geometry/src/shapes/square.ts`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Sized#`` | type | file | 4-8 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Sized#measure().`` | function | ``npm @shapes/geometry . src/shapes/`square.ts`/Sized#`` | 7-7 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Id#`` | type | file | 10-10 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Kind#`` | type | file | 12-15 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Square#`` | type | file | 17-42 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Square#`<constructor>`().`` | function | ``npm @shapes/geometry . src/shapes/`square.ts`/Square#`` | 23-23 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Square#`<get>area`().`` | function | ``npm @shapes/geometry . src/shapes/`square.ts`/Square#`` | 24-26 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Square#`<set>area`().`` | function | ``npm @shapes/geometry . src/shapes/`square.ts`/Square#`` | 27-29 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Square#measure().`` | function | ``npm @shapes/geometry . src/shapes/`square.ts`/Square#`` | 30-32 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Square#`#hidden`().`` | function | ``npm @shapes/geometry . src/shapes/`square.ts`/Square#`` | 33-33 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Square#handler.`` | function | ``npm @shapes/geometry . src/shapes/`square.ts`/Square#`` | 34-34 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Square#inner().`` | function | ``npm @shapes/geometry . src/shapes/`square.ts`/Square#`` | 35-40 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Base#`` | type | file | 44-46 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Base#draw().`` | function | ``npm @shapes/geometry . src/shapes/`square.ts`/Base#`` | 45-45 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/scale().`` | function | file | 48-53 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/double.`` | function | file | 59-59 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/triple.`` | function | file | 60-62 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Space/`` | namespace | file | 64-69 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Space/inside().`` | function | ``npm @shapes/geometry . src/shapes/`square.ts`/Space/`` | 65-65 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Space/Deeper/`` | namespace | ``npm @shapes/geometry . src/shapes/`square.ts`/Space/`` | 66-68 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Space/Deeper/Deepest/`` | namespace | ``npm @shapes/geometry . src/shapes/`square.ts`/Space/Deeper/`` | 66-68 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Space/Deeper/Deepest/Inner#`` | type | ``npm @shapes/geometry . src/shapes/`square.ts`/Space/Deeper/Deepest/`` | 67-67 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/`"external"`/`` | namespace | file | 71-73 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/`"external"`/ext().`` | function | ``npm @shapes/geometry . src/shapes/`square.ts`/`"external"`/`` | 72-72 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/global/`` | namespace | file | 75-79 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/global/Window#`` | type | ``npm @shapes/geometry . src/shapes/`square.ts`/global/`` | 76-78 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/sealed().`` | function | file | 87-87 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Twice#`` | type | file | 89-91 |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Twice#a().`` | function | ``npm @shapes/geometry . src/shapes/`square.ts`/Twice#`` | 90-90 |

## Duplicates of `packages/geometry/src/shapes/square.ts`

| Symbol |
| --- |
| ``npm @shapes/geometry . src/shapes/`square.ts`/Twice#`` |

## Nodes of `packages/geometry/src/index.ts`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |

## Nodes of `packages/geometry/src/view.tsx`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``npm @shapes/geometry . src/`view.tsx`/View().`` | function | file | 4-6 |
| ``npm @shapes/geometry . src/`view.tsx`/Arrow.`` | function | file | 8-12 |

## Nodes of `packages/geometry/src/esm.mts`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``npm @shapes/geometry . src/`esm.mts`/esm().`` | function | file | 4-4 |

## Nodes of `packages/geometry/src/cjs.cts`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``npm @shapes/geometry . src/`cjs.cts`/cjs().`` | function | file | 4-4 |

## Nodes of `packages/report/lib/report.js`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``npm report . lib/`report.js`/total().`` | function | file | 4-7 |
| ``npm report . lib/`report.js`/Report#`` | type | file | 9-19 |
| ``npm report . lib/`report.js`/Report#`<constructor>`().`` | function | ``npm report . lib/`report.js`/Report#`` | 11-13 |
| ``npm report . lib/`report.js`/Report#render().`` | function | ``npm report . lib/`report.js`/Report#`` | 14-16 |
| ``npm report . lib/`report.js`/Report#onClick.`` | function | ``npm report . lib/`report.js`/Report#`` | 17-17 |
| ``npm report . lib/`report.js`/Report#`#secret`().`` | function | ``npm report . lib/`report.js`/Report#`` | 18-18 |
| ``npm report . lib/`report.js`/format.`` | function | file | 21-21 |

## Nodes of `packages/report/lib/legacy.cjs`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``npm report . lib/`legacy.cjs`/old().`` | function | file | 4-6 |

## Nodes of `packages/report/lib/mod.mjs`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``npm report . lib/`mod.mjs`/numbers().`` | function | file | 5-7 |

## Nodes of `packages/report/lib/card.jsx`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``npm report . lib/`card.jsx`/Card().`` | function | file | 4-6 |

## Nodes of `packages/nameless/index.ts`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``npm . . `index.ts`/anon().`` | function | file | 4-4 |

## Nodes of `tools/build.js`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``npm tsshapes . tools/`build.js`/build().`` | function | file | 4-4 |

## Lines of `packages/geometry/src/shapes/square.ts`

The narrowest node holding every line of the range; `file` where none does.

| Lines | Narrowest node | Why |
| --- | --- | --- |
| 4-4 | ``npm @shapes/geometry . src/shapes/`square.ts`/Sized#`` | the comment directly above the interface |
| 6-6 | ``npm @shapes/geometry . src/shapes/`square.ts`/Sized#`` | a property, which is no node |
| 13-14 | ``npm @shapes/geometry . src/shapes/`square.ts`/Kind#`` | the enum's members |
| 17-18 | ``npm @shapes/geometry . src/shapes/`square.ts`/Square#`` | the comment and the decorator above the class |
| 20-22 | ``npm @shapes/geometry . src/shapes/`square.ts`/Square#`` | fields holding no function |
| 36-38 | ``npm @shapes/geometry . src/shapes/`square.ts`/Square#inner().`` | a function inside a method |
| 41-41 | ``npm @shapes/geometry . src/shapes/`square.ts`/Square#`` | a method named by a number |
| 48-50 | ``npm @shapes/geometry . src/shapes/`square.ts`/scale().`` | the comment and the overloads above the function |
| 55-57 | file | an anonymous default export |
| 60-60 | ``npm @shapes/geometry . src/shapes/`square.ts`/triple.`` | `unit` beside `triple` on its line |
| 66-66 | ``npm @shapes/geometry . src/shapes/`square.ts`/Space/Deeper/Deepest/`` | two namespaces opened on one line |
| 77-77 | ``npm @shapes/geometry . src/shapes/`square.ts`/global/Window#`` | an interface's property |
| 81-83 | file | a function inside an `if` |
| 85-86 | file | a comment a blank line away from the function |
| 92-94 | file | the interface declared again, a duplicate and no node of its own |

## Lines of `packages/report/lib/report.js`

| Lines | Narrowest node | Why |
| --- | --- | --- |
| 4-4 | ``npm report . lib/`report.js`/total().`` | the comment directly above the function |
| 10-10 | ``npm report . lib/`report.js`/Report#`` | a static field holding no function |
| 12-12 | ``npm report . lib/`report.js`/Report#`<constructor>`().`` | the constructor's body |

## Lines of `packages/report/lib/legacy.cjs`

| Lines | Narrowest node | Why |
| --- | --- | --- |
| 7-8 | file | CommonJS's `module.exports` |
