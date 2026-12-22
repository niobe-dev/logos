<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `ktshapes` fixture

A Kotlin repository small enough to read whole, for `tests/kotlin.rs`. Everything below was
written by hand from the source, never from the parser's output, and `tests/kotlin.rs` reads these
tables and compares the syntax tier against them. After changing a source file, work the tables
out again by reading it.

Every file is in the package `.`, and its namespaces are the names its `package` header writes,
none for `scripts/Plain.kt`, which declares none. A class, an interface, an enum class, an object,
a companion object (`Companion` where it is given no name) and a type alias is a type under the
type it is written in. A function and a secondary constructor (`<init>`) is a method under its
type, or under the file's namespaces at the top. Functions of one name in one type or one file are
numbered in the order written, the second `(+1)`. A member extension is named as a member; an
extension at the top of a file is named under its receiver's type by that type's last name, with
no number. A class's primary constructor is `<init>()` and no node, so its secondary constructors
are numbered from `(+1)`; a class with none numbers them from `<init>()`. A node's parent is the
type it is written in, a top-level declaration's the file. A node's span runs from the comments
directly above it, with no blank line between, to its last line. Lines are counted from 1, the
copyright header's two lines among them.

Not nodes, so each line of theirs belongs to the node around it: the `package` header and imports,
properties and their accessors, `init` blocks, enum entries and their bodies, and every
declaration inside a function's body.

## Cross-checked

scip-java 0.14.2 with its Kotlin analysis, run as `scip-java index --build-tool=scip --scip-config
<file naming the three files as sourceFiles> --output <file> --targetroot <directory>` at the
fixture's root, defines every symbol below in the files below. It also defines each property, its
getter and setter (`getSide().`, `setScale().`), each enum entry, an object's `INSTANCE.`, a
companion's term `Companion.`, the members a data class and an enum class have unwritten
(`equals().`, `copy().`, `component1().`, `values().`, `entries.`), and the implicit or primary
`` `<init>`(). `` of every class, none of which is a node here. It names `step`, `Local` and the
`label` of `SMALL`'s body as locals.

## Files

| File | Namespaces |
| --- | --- |
| `scripts/Plain.kt` | none |
| `src/main/kotlin/com/example/shapes/Shape.kt` | `com.example.shapes` |
| `src/main/kotlin/com/example/shapes/Square.kt` | `com.example.shapes` |

## Nodes of `scripts/Plain.kt`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `maven . . main().` | function | file | 4-6 |
| `maven . . helper().` | function | file | 8-8 |

## Nodes of `src/main/kotlin/com/example/shapes/Shape.kt`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `maven . . com/example/shapes/Shape#` | type | file | 8-13 |
| `maven . . com/example/shapes/Shape#area().` | function | `maven . . com/example/shapes/Shape#` | 10-10 |
| `maven . . com/example/shapes/Shape#describe().` | function | `maven . . com/example/shapes/Shape#` | 12-12 |
| `maven . . com/example/shapes/Area#` | type | file | 15-15 |
| `maven . . com/example/shapes/largest().` | function | file | 17-18 |
| `maven . . com/example/shapes/largest(+1).` | function | file | 20-20 |
| `maven . . com/example/shapes/Shape#doubled().` | function | file | 22-22 |
| `maven . . com/example/shapes/List#total().` | function | file | 24-24 |
| `maven . . com/example/shapes/Registry#` | type | file | 28-36 |
| `maven . . com/example/shapes/Registry#add().` | function | `maven . . com/example/shapes/Registry#` | 31-33 |
| `maven . . com/example/shapes/Registry#count().` | function | `maven . . com/example/shapes/Registry#` | 35-35 |

## Nodes of `src/main/kotlin/com/example/shapes/Square.kt`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `maven . . com/example/shapes/Square#` | type | file | 6-54 |
| ``maven . . com/example/shapes/Square#`<init>`(+1).`` | function | `maven . . com/example/shapes/Square#` | 8-8 |
| ``maven . . com/example/shapes/Square#`<init>`(+2).`` | function | `maven . . com/example/shapes/Square#` | 10-12 |
| `maven . . com/example/shapes/Square#area().` | function | `maven . . com/example/shapes/Square#` | 24-24 |
| `maven . . com/example/shapes/Square#grow().` | function | `maven . . com/example/shapes/Square#` | 26-26 |
| `maven . . com/example/shapes/Square#grow(+1).` | function | `maven . . com/example/shapes/Square#` | 28-32 |
| `maven . . com/example/shapes/Square#inUnits().` | function | `maven . . com/example/shapes/Square#` | 34-34 |
| `maven . . com/example/shapes/Square#Companion#` | type | `maven . . com/example/shapes/Square#` | 36-38 |
| `maven . . com/example/shapes/Square#Companion#unit().` | function | `maven . . com/example/shapes/Square#Companion#` | 37-37 |
| `maven . . com/example/shapes/Square#Builder#` | type | `maven . . com/example/shapes/Square#` | 40-42 |
| `maven . . com/example/shapes/Square#Builder#build().` | function | `maven . . com/example/shapes/Square#Builder#` | 41-41 |
| `maven . . com/example/shapes/Square#Corner#` | type | `maven . . com/example/shapes/Square#` | 44-44 |
| `maven . . com/example/shapes/Square#Kind#` | type | `maven . . com/example/shapes/Square#` | 46-53 |
| `maven . . com/example/shapes/Square#Kind#label().` | function | `maven . . com/example/shapes/Square#Kind#` | 52-52 |
| `maven . . com/example/shapes/Pair#` | type | file | 56-60 |
| ``maven . . com/example/shapes/Pair#`<init>`().`` | function | `maven . . com/example/shapes/Pair#` | 57-57 |
| ``maven . . com/example/shapes/Pair#`<init>`(+1).`` | function | `maven . . com/example/shapes/Pair#` | 59-59 |

## Lines of `src/main/kotlin/com/example/shapes/Square.kt`

| Lines | Narrowest node | What is written there |
| --- | --- | --- |
| 4-4 | file | the `package` header |
| 7-7 | `maven . . com/example/shapes/Square#` | the class's header and primary constructor |
| 14-18 | `maven . . com/example/shapes/Square#` | a property and its accessors |
| 20-22 | `maven . . com/example/shapes/Square#` | an `init` block |
| 29-30 | `maven . . com/example/shapes/Square#grow(+1).` | a local function and a local class |
| 47-49 | `maven . . com/example/shapes/Square#Kind#` | an enum entry's body |
| 52-52 | `maven . . com/example/shapes/Square#Kind#label().` | a function's one line |
| 55-55 | file | a blank line between classes |
