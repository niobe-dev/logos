<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `javashapes` fixture

A Java repository small enough to read whole, for `tests/java.rs`. Everything below was written by
hand from the source, never from the parser's output, and `tests/java.rs` reads these tables and
compares the syntax tier against them. After changing a source file, work the tables out again by
reading it.

Every file is in the package `.`, and its namespaces are the names its `package` declaration
writes, none for `scripts/Plain.java`, which declares none. A class, interface, enum, record and
annotation type is a type under the type it is written in; a method, a constructor (`<init>`)
and an annotation's element a method under its type, the second of one name `(+1)`, in the
order written. A class declared in a method's body, in a lambda of it too, is a type under the
method; one in an anonymous class is no node. A node's parent is the type or method it is
written in, a top-level type's the file. A node's span runs from the comments directly above it,
with no blank line between, to its last line, its annotations inside it. Lines are counted from
1, the copyright header's two lines among them.

Not nodes, so each line of theirs belongs to the node around it: the `package` declaration and
imports, fields and constants, enum constants and their bodies, record components, and a class
that is written without a constructor's implicit one.

## Cross-checked

scip-java 0.14.2, run as `scip-java index --build-tool=scip --scip-config <file holding {}>
--output <file> --targetroot <directory>` at the fixture's root, defines every symbol below in
the files below, on the line of the node's own name, its enclosing range starting at the node's
first annotation or keyword, without the comments above it that the span takes in. It also
defines each field, constant, enum constant and record component, and an implicit constructor
`` `<init>`(). `` at the name of each class written without one — `Sum`, `Step`, `Builder`,
`Kind`, `Helper`, `SquareTest` and `Plain` — none of which is a node here. It defines nothing
for `Hidden`, a class written in an anonymous class, nor for the `label` of `LARGE`'s body. It
compiles `SquareTest.java` with errors, JUnit not being on its classpath, and still defines its
symbols.

## Files

| File | Namespaces |
| --- | --- |
| `scripts/Plain.java` | none |
| `src/main/java/com/example/shapes/Shape.java` | `com.example.shapes` |
| `src/main/java/com/example/shapes/Square.java` | `com.example.shapes` |
| `src/test/java/com/example/shapes/SquareTest.java` | `com.example.shapes` |

## Nodes of `src/main/java/com/example/shapes/Shape.java`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `maven . . com/example/shapes/Shape#` | type | file | 6-16 |
| `maven . . com/example/shapes/Shape#area().` | function | `maven . . com/example/shapes/Shape#` | 10-11 |
| `maven . . com/example/shapes/Shape#describe().` | function | `maven . . com/example/shapes/Shape#` | 13-15 |

## Nodes of `src/main/java/com/example/shapes/Square.java`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `maven . . com/example/shapes/Square#` | type | file | 8-89 |
| ``maven . . com/example/shapes/Square#`<init>`().`` | function | `maven . . com/example/shapes/Square#` | 16-18 |
| ``maven . . com/example/shapes/Square#`<init>`(+1).`` | function | `maven . . com/example/shapes/Square#` | 20-22 |
| `maven . . com/example/shapes/Square#area().` | function | `maven . . com/example/shapes/Square#` | 24-27 |
| `maven . . com/example/shapes/Square#grow().` | function | `maven . . com/example/shapes/Square#` | 29-32 |
| `maven . . com/example/shapes/Square#grow(+1).` | function | `maven . . com/example/shapes/Square#` | 34-36 |
| `maven . . com/example/shapes/Square#total().` | function | `maven . . com/example/shapes/Square#` | 38-53 |
| `maven . . com/example/shapes/Square#total().Sum#` | type | `maven . . com/example/shapes/Square#total().` | 39-41 |
| `maven . . com/example/shapes/Square#total().Step#` | type | `maven . . com/example/shapes/Square#total().` | 44-44 |
| `maven . . com/example/shapes/Square#Builder#` | type | `maven . . com/example/shapes/Square#` | 55-66 |
| `maven . . com/example/shapes/Square#Builder#side().` | function | `maven . . com/example/shapes/Square#Builder#` | 58-61 |
| `maven . . com/example/shapes/Square#Builder#build().` | function | `maven . . com/example/shapes/Square#Builder#` | 63-65 |
| `maven . . com/example/shapes/Square#Kind#` | type | `maven . . com/example/shapes/Square#` | 68-75 |
| `maven . . com/example/shapes/Square#Kind#label().` | function | `maven . . com/example/shapes/Square#Kind#` | 74-74 |
| `maven . . com/example/shapes/Square#Pair#` | type | `maven . . com/example/shapes/Square#` | 77-84 |
| ``maven . . com/example/shapes/Square#Pair#`<init>`().`` | function | `maven . . com/example/shapes/Square#Pair#` | 78-79 |
| ``maven . . com/example/shapes/Square#Pair#`<init>`(+1).`` | function | `maven . . com/example/shapes/Square#Pair#` | 81-83 |
| `maven . . com/example/shapes/Square#Note#` | type | `maven . . com/example/shapes/Square#` | 86-88 |
| `maven . . com/example/shapes/Square#Note#value().` | function | `maven . . com/example/shapes/Square#Note#` | 87-87 |
| `maven . . com/example/shapes/Helper#` | type | file | 91-95 |
| `maven . . com/example/shapes/Helper#unit().` | function | `maven . . com/example/shapes/Helper#` | 92-94 |

## Nodes of `src/test/java/com/example/shapes/SquareTest.java`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `maven . . com/example/shapes/SquareTest#` | type | file | 10-15 |
| `maven . . com/example/shapes/SquareTest#area().` | function | `maven . . com/example/shapes/SquareTest#` | 11-14 |

## Nodes of `scripts/Plain.java`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `maven . . Plain#` | type | file | 4-8 |
| `maven . . Plain#main().` | function | `maven . . Plain#` | 5-7 |

## Lines of `src/main/java/com/example/shapes/Square.java`

The narrowest node holding every line of the range; `file` where none does.

| Lines | Narrowest node | Why |
| --- | --- | --- |
| 1-6 | file | the header, the `package` declaration and an import |
| 8-10 | `maven . . com/example/shapes/Square#` | the Javadoc directly above the class |
| 13-14 | `maven . . com/example/shapes/Square#` | fields, which are no nodes |
| 29-29 | `maven . . com/example/shapes/Square#grow().` | the comment directly above the method |
| 40-40 | `maven . . com/example/shapes/Square#total().Sum#` | a local class's field |
| 42-42 | `maven . . com/example/shapes/Square#total().` | a statement of the method |
| 46-48 | `maven . . com/example/shapes/Square#total().` | an anonymous class and the class in it |
| 69-72 | `maven . . com/example/shapes/Square#Kind#` | the enum's constants, one with a body |
| 71-71 | `maven . . com/example/shapes/Square#Kind#` | a method of a constant's body |
| 90-90 | file | the blank line between the two classes |
