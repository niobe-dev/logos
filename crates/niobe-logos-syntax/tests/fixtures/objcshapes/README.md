<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `objcshapes` fixture

An Objective-C project small enough to read whole, for `tests/objc.rs`. Everything below was written
by hand from the source, never from the parser's output, and `tests/objc.rs` reads these tables and
compares the syntax tier against them. After changing a source file, work the tables out again by
reading it.

Every file is in the package `.` under the manager `objc`, and its module is its path. A class is
a type where it is implemented, and a protocol a type where it is declared. A method is named by its
selector: each keyword followed by a `:` for the argument it takes, in backticks where it holds one
(`` `moveTo:by:`(). ``), and a keyword alone for a method of no arguments (`area().`). A method's
parent is the class or protocol it is written in. A category's implementation is no node: its
methods are named under the class it adds to and their parent is the file. An `@interface` is no
node, nor what it declares. A C function is named by its name, and a `static` one under the
namespace `$anonymous_namespace_` followed by the file's path; its parent is the file. A node's
span runs from the comments directly above it, with no blank line between, to its last line. Lines
are counted from 1, the copyright header's two lines among them.

Not nodes, so each line of theirs belongs to the node around it: imports, variables, properties,
instance variables, and every declaration inside a body.

## Files

| File |
| --- |
| `App/main.m` |
| `Shapes/Shape.m` |
| `Shapes/Square.m` |

## Nodes of `App/main.m`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| ``objc . . `$anonymous_namespace_App/main.m`/helper().`` | function | file | 6-6 |
| `objc . . main().` | function | file | 8-11 |

## Nodes of `Shapes/Shape.m`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `objc . . Shape#` | type | file | 6-11 |
| `objc . . Shape#area().` | function | `objc . . Shape#` | 7-7 |
| ``objc . . Shape#`scaleBy:`().`` | function | `objc . . Shape#` | 9-10 |
| `objc . . Named#` | type | file | 13-15 |
| `objc . . log_shape().` | function | file | 17-19 |

## Nodes of `Shapes/Square.m`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `objc . . area_of().` | function | file | 9-12 |
| ``objc . . `$anonymous_namespace_Shapes/Square.m`/bumped().`` | function | file | 14-16 |
| `objc . . Square#` | type | file | 23-49 |
| ``objc . . Square#`initWithSide:`().`` | function | `objc . . Square#` | 28-31 |
| `objc . . Square#area().` | function | `objc . . Square#` | 33-36 |
| ``objc . . Square#`moveTo:by:`().`` | function | `objc . . Square#` | 38-40 |
| `objc . . Square#unit().` | function | `objc . . Square#` | 42-44 |
| `objc . . Square#secret().` | function | `objc . . Square#` | 46-47 |
| `objc . . Square#draw().` | function | file | 52-53 |

## Lines of `Shapes/Square.m`

| Lines | Node | Why |
| --- | --- | --- |
| 7-7 | file | a variable |
| 19-20 | file | an `@interface` |
| 25-25 | `objc . . Square#` | an instance variable |
| 29-29 | ``objc . . Square#`initWithSide:`().`` | a method's body |
| 50-50 | file | between implementations |
| 52-52 | `objc . . Square#draw().` | a category's method |
