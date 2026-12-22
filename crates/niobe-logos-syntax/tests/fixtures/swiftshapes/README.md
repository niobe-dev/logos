<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `swiftshapes` fixture

A Swift package small enough to read whole, for `tests/swift.rs`. Everything below was written by
hand from the source, never from the parser's output, and `tests/swift.rs` reads these tables and
compares the syntax tier against them. After changing a source file, work the tables out again by
reading it.

Every file is in the package `.` under the manager `swift`. A file's namespace is its Swift Package
Manager target, the folder directly under `Sources` or `Tests` that it is in, and none for
`Scripts/plain.swift`, which is under neither. A class, a struct, an enum, an actor, a protocol and
a type alias is a type under the type it is written in. A function, an initializer (`init`), a
deinitializer (`deinit`) and a subscript (`subscript`) is a method under its type, or under the
file's namespace at the top, told from another of its name by its argument labels joined by `-`:
`move(to:by:)` is `move(to-by).`, a parameter with no label `_`, a subscript's parameter unlabelled
unless it says otherwise, and a function of no parameters `area().`. An extension is no node: what
it declares is named under the type it extends and its parent is the file. A node's parent is the
type it is written in, a top-level declaration's or an extension member's the file. A node's span
runs from the comments directly above it, with no blank line between, to its last line; an
attribute is part of what it is written on. Lines are counted from 1, the copyright header's two
lines among them.

Not nodes, so each line of theirs belongs to the node around it: imports, properties and their
accessors, enum cases, and every declaration inside a function's body.

## Files

| File | Namespaces |
| --- | --- |
| `Scripts/plain.swift` | none |
| `Sources/Shapes/Shape.swift` | `Shapes` |
| `Sources/Shapes/Square.swift` | `Shapes` |
| `Tests/ShapesTests/SquareTests.swift` | `ShapesTests` |

## Nodes of `Scripts/plain.swift`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `swift . . main().` | function | file | 4-6 |
| `swift . . helper().` | function | file | 8-8 |

## Nodes of `Sources/Shapes/Shape.swift`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `swift . . Shapes/Shape#` | type | file | 6-13 |
| `swift . . Shapes/Shape#area().` | function | `swift . . Shapes/Shape#` | 10-10 |
| `swift . . Shapes/Shape#scaled(by).` | function | `swift . . Shapes/Shape#` | 12-12 |
| `swift . . Shapes/Area#` | type | file | 15-15 |
| `swift . . Shapes/largest(_).` | function | file | 17-20 |
| `swift . . Shapes/largest(of-_).` | function | file | 22-24 |
| `swift . . Shapes/Shape#describe().` | function | file | 27-29 |
| `swift . . Shapes/Kind#` | type | file | 32-42 |
| `swift . . Shapes/Kind#next().` | function | `swift . . Shapes/Kind#` | 36-41 |

## Nodes of `Sources/Shapes/Square.swift`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `swift . . Shapes/Square#` | type | file | 6-51 |
| `swift . . Shapes/Square#init(side).` | function | `swift . . Shapes/Square#` | 10-12 |
| `swift . . Shapes/Square#init().` | function | `swift . . Shapes/Square#` | 14-16 |
| `swift . . Shapes/Square#deinit().` | function | `swift . . Shapes/Square#` | 18-20 |
| `swift . . Shapes/Square#area().` | function | `swift . . Shapes/Square#` | 22-25 |
| `swift . . Shapes/Square#scaled(by).` | function | `swift . . Shapes/Square#` | 27-29 |
| `swift . . Shapes/Square#move(to-by).` | function | `swift . . Shapes/Square#` | 31-36 |
| `swift . . Shapes/Square#subscript(_).` | function | `swift . . Shapes/Square#` | 38-40 |
| `swift . . Shapes/Square#bump().` | function | `swift . . Shapes/Square#` | 42-42 |
| `swift . . Shapes/Square#default().` | function | `swift . . Shapes/Square#` | 42-42 |
| `swift . . Shapes/Square#Corner#` | type | `swift . . Shapes/Square#` | 44-46 |
| `swift . . Shapes/Square#Edge#` | type | `swift . . Shapes/Square#` | 48-50 |
| `swift . . Shapes/Square#Corner#distance(to).` | function | file | 54-56 |
| `swift . . Shapes/Counter#` | type | file | 59-65 |
| `swift . . Shapes/Counter#add(_).` | function | `swift . . Shapes/Counter#` | 62-64 |

## Nodes of `Tests/ShapesTests/SquareTests.swift`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `swift . . ShapesTests/SquareTests#` | type | file | 7-11 |
| `swift . . ShapesTests/SquareTests#testArea().` | function | `swift . . ShapesTests/SquareTests#` | 8-10 |

## Lines of `Sources/Shapes/Square.swift`

| Lines | Node | Why |
| --- | --- | --- |
| 4-4 | file | an import |
| 7-8 | `swift . . Shapes/Square#` | properties |
| 11-11 | `swift . . Shapes/Square#init(side).` | an initializer's body |
| 33-35 | `swift . . Shapes/Square#move(to-by).` | a function declared in a body |
| 49-49 | `swift . . Shapes/Square#Edge#` | enum cases |
| 53-53 | file | an extension's opening line |
| 55-55 | `swift . . Shapes/Square#Corner#distance(to).` | a function an extension declares |
| 60-60 | `swift . . Shapes/Counter#` | an actor's property |
