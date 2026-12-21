<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `goshapes` fixture

A Go repository small enough to read whole, for `tests/go.rs`. Everything below was written by
hand from the source, never from the parser's output, and `tests/go.rs` reads these tables and
compares the syntax tier against them. After changing a source file, work the tables out again by
reading it.

The repository's root holds a `go.mod` naming the module `example.com/goshapes`, and `tools/`
holds another naming `example.com/goshapes/tools`. A file's package is the module its nearest
`go.mod` names, and its one namespace the import path of its folder: the module's path, then
each folder below the `go.mod`'s. A file of an external test package — a `_test.go` file whose
`package` clause ends `_test` — is in that import path with `_test` after it. A type is a type, a
function a method, a method a method under its receiver's type whichever file the type is in, and
an interface's method a term under the interface. A method's parent is the file, since it is not
written inside its type; an interface's method's is the interface. A node's span runs from the
comments directly above it, with no blank line between, to its last line: above the `type` for a
declaration of one type, above the type's own line inside a grouped `type ( … )`. Lines are
counted from 1, the copyright header's two lines among them.

Not nodes, so each line of theirs belongs to the node around it: the `package` clause, imports,
`const` and `var`, a struct's fields, an interface's embedded interface (`fmt.Stringer`), and a
grouped `type ( … )` itself. `func _()` names nothing and is counted as unnamed.

## Cross-checked

scip-go 0.2.10, run as `scip-go index --module-version=. --repository-remote=. --output <file>`
at the fixture's root, defines every symbol below for the files of the root's module, on the line
of the node's own name, its enclosing range taking in the comments the span takes in. It also
defines each package, field, `const` and `var`, which are no nodes here, and defines `init().`
once in each of `shapes/shape.go` and `shapes/more.go`: one symbol written in two files, which
the code graph keeps once. It defines nothing for `func _()` and nothing in `tools/`, a module
`./...` from the root leaves out.

## Files

| File | Package | Namespace |
| --- | --- | --- |
| `cmd/demo/main.go` | `example.com/goshapes` | `example.com/goshapes/cmd/demo` |
| `shapes/external_test.go` | `example.com/goshapes` | `example.com/goshapes/shapes_test` |
| `shapes/more.go` | `example.com/goshapes` | `example.com/goshapes/shapes` |
| `shapes/shape.go` | `example.com/goshapes` | `example.com/goshapes/shapes` |
| `shapes/shape_test.go` | `example.com/goshapes` | `example.com/goshapes/shapes` |
| `tools/gen/gen.go` | `example.com/goshapes/tools` | `example.com/goshapes/tools/gen` |

## Nodes of `shapes/shape.go`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Shape#`` | type | file | 9-15 |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Shape#Area.`` | function | ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Shape#`` | 11-12 |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Shape#Perimeter.`` | function | ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Shape#`` | 13-13 |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Square#`` | type | file | 17-21 |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes`/label#`` | type | file | 23-23 |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes`/label#String().`` | function | file | 25-25 |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Square#Area().`` | function | file | 27-30 |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Square#Grow().`` | function | file | 32-32 |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes`/New().`` | function | file | 34-37 |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Kind#`` | type | file | 44-45 |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Alias#`` | type | file | 46-46 |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Pair#`` | type | file | 49-49 |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Pair#Swap().`` | function | file | 51-51 |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Map().`` | function | file | 53-59 |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes`/init().`` | function | file | 61-61 |

## Nodes of `shapes/more.go`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Square#Perimeter().`` | function | file | 6-7 |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes`/init().`` | function | file | 9-9 |

## Nodes of `shapes/shape_test.go`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes`/TestArea().`` | function | file | 8-12 |

## Nodes of `shapes/external_test.go`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``gomod example.com/goshapes . `example.com/goshapes/shapes_test`/TestNew().`` | function | file | 12-12 |

## Nodes of `cmd/demo/main.go`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``gomod example.com/goshapes . `example.com/goshapes/cmd/demo`/main().`` | function | file | 9-13 |

## Nodes of `tools/gen/gen.go`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``gomod example.com/goshapes/tools . `example.com/goshapes/tools/gen`/Generate().`` | function | file | 6-7 |

## Lines of `shapes/shape.go`

The narrowest node holding every line of the range; `file` where none does.

| Lines | Narrowest node | Why |
| --- | --- | --- |
| 4-5 | file | the package's comment and clause |
| 7-7 | file | an import |
| 9-9 | ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Shape#`` | the comment directly above the interface |
| 11-11 | ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Shape#Area.`` | the comment directly above the interface's method |
| 14-14 | ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Shape#`` | an embedded interface, which is no node |
| 19-20 | ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Square#`` | the struct's fields |
| 29-29 | ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Square#Area().`` | a method's body |
| 39-41 | file | a `const`, a blank line and a `var` |
| 43-43 | file | the grouped `type (`'s own line |
| 47-47 | file | the group's closing `)` |
| 55-57 | ``gomod example.com/goshapes . `example.com/goshapes/shapes`/Map().`` | a loop inside a function |
| 63-63 | file | `func _()`, which names nothing |
