<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `csshapes` fixture

A C# repository small enough to read whole, for `tests/csharp.rs`. Everything below was written
by hand from the source, never from the parser's output, and `tests/csharp.rs` reads these tables
and compares the syntax tier against them. After changing a source file, work the tables out
again by reading it.

Every file is in the package `.` of the manager `nuget`, with no module. A namespace is no node but
a prefix of the names declared in it, every one of its names: `namespace Geo.Shapes.More` is
`Geo/Shapes/More/`, and a namespace written inside another is under it. A type in no namespace has
no prefix. A class, struct, interface, enum, record and delegate is a type under the type it is
written in, a generic's type parameters after its name, `` `Generic<T>` ``. A method, a
constructor (`.ctor`, or `.cctor` where it is `static`), a finalizer (`Finalize`), an operator and
a conversion (by the names .NET gives them), a property, an indexer (`` `this[]` ``) and an event
written with accessors are each a function of their type: a method of each that is none of the
last three, and of an indexer, the second of one name `(+1)`, in the order written, and a term of
the rest. A method implementing an interface's explicitly is
named by the interface as written, then its own name. The members of an `extension` block are
the class's it is written in. A node's span runs from the comments directly above it, with no
blank line between, `///` ones among them, to its last line, its attributes inside it. Lines are
counted from 1, the copyright header's two lines among them.

Not nodes, so each line of theirs belongs to the node around it: `using`s, namespaces, the
statements at the top of `src/App/Program.cs`, fields and constants (`name`, `Max`, `X`, `Y`),
events declared as fields (both `Changed`s), enum members, a record's positional parameters, the
local function `Local`, the `extension` block itself, the branch of `#if DEBUG` after `#else`,
which the grammar reads as text, and the second `partial class Twice` in one file, kept once, the
second a duplicate and its method with it.

## Cross-checked

scip-dotnet 0.2.16, run with `--skip-dotnet-restore` from a directory of its own on a project that
names the four files and nothing else, with `--working-directory` the fixture's root, compiles them
without an error and defines a symbol on a line inside the node's span for every node below but
those it defines none for: the operators, the conversions and the indexers, of which it defines
the parameters alone, on the node's line, and `Strings`'s two `extension` members. It names a type
by its innermost namespace alone, `Shapes/Square#` and `Deeper/Cell#`, and a type in no namespace
under an empty one, ``` ``/Helper# ```, and a generic by its name alone, as `Pair#` beside the
non-generic `Pair#` and `` ``/Generic#Inner# ``. It names `Many`'s written constructor `` `.ctor`(+1) ``,
the primary constructor `Many(int size)` being `` `.ctor`() ``, of which it defines the parameter
alone; the event `Moved` a type, `Moved#`; and the explicit implementation
`` `Odd.IWalk.Walk`() `` by the interface's whole name. It also defines each field, constant, enum
member and event declared as a field, each parameter, and `Twice#B().` on line 46 — none of
which is a node here.

## Files

| File | Holds |
| --- | --- |
| `src/App/Program.cs` | statements at the top of the file and types in no namespace |
| `src/Geo/Shape.cs` | a block namespace of every kind of type and member, and one written with three names |
| `src/Geo/Square.Part.cs` | a file-scoped namespace, a second part of a partial class and a `file` class |
| `src/Odd.cs` | a primary constructor, a static one, `#if`, operators, an explicit implementation, an `extension` block, a generic and a type of its name, a partial class written twice and a namespace in a namespace |

## Nodes of `src/App/Program.cs`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `nuget . . Helper#` | type | file | 11-20 |
| `nuget . . Helper#Run().` | function | `nuget . . Helper#` | 13-19 |
| `` nuget . . `Generic<T>`# `` | type | file | 22-26 |
| `` nuget . . `Generic<T>`#Make(). `` | function | `` nuget . . `Generic<T>`# `` | 24-24 |
| `` nuget . . `Generic<T>`#`Inner<U>`# `` | type | `` nuget . . `Generic<T>`# `` | 25-25 |
| `` nuget . . `Generic<T>`#`Inner<U>`#Get(). `` | function | `` nuget . . `Generic<T>`#`Inner<U>`# `` | 25-25 |

## Nodes of `src/Geo/Shape.cs`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `nuget . . Geo/Shapes/IShape#` | type | file | 9-15 |
| `nuget . . Geo/Shapes/IShape#Area().` | function | `nuget . . Geo/Shapes/IShape#` | 12-12 |
| `nuget . . Geo/Shapes/IShape#Name.` | function | `nuget . . Geo/Shapes/IShape#` | 13-13 |
| `nuget . . Geo/Shapes/Shape#` | type | file | 17-49 |
| `` nuget . . Geo/Shapes/Shape#`.ctor`(). `` | function | `nuget . . Geo/Shapes/Shape#` | 19-19 |
| `` nuget . . Geo/Shapes/Shape#`.ctor`(+1). `` | function | `nuget . . Geo/Shapes/Shape#` | 20-20 |
| `nuget . . Geo/Shapes/Shape#Finalize().` | function | `nuget . . Geo/Shapes/Shape#` | 21-21 |
| `nuget . . Geo/Shapes/Shape#Name.` | function | `nuget . . Geo/Shapes/Shape#` | 24-24 |
| `nuget . . Geo/Shapes/Shape#Sides.` | function | `nuget . . Geo/Shapes/Shape#` | 25-25 |
| `` nuget . . Geo/Shapes/Shape#`this[]`(). `` | function | `nuget . . Geo/Shapes/Shape#` | 26-26 |
| `nuget . . Geo/Shapes/Shape#Area().` | function | `nuget . . Geo/Shapes/Shape#` | 30-30 |
| `nuget . . Geo/Shapes/Shape#Describe().` | function | `nuget . . Geo/Shapes/Shape#` | 31-31 |
| `nuget . . Geo/Shapes/Shape#Describe(+1).` | function | `nuget . . Geo/Shapes/Shape#` | 32-32 |
| `nuget . . Geo/Shapes/Shape#Describe(+2).` | function | `nuget . . Geo/Shapes/Shape#` | 33-33 |
| `nuget . . Geo/Shapes/Shape#op_Addition().` | function | `nuget . . Geo/Shapes/Shape#` | 35-35 |
| `nuget . . Geo/Shapes/Shape#op_Implicit().` | function | `nuget . . Geo/Shapes/Shape#` | 36-36 |
| `nuget . . Geo/Shapes/Shape#Nested#` | type | `nuget . . Geo/Shapes/Shape#` | 38-41 |
| `nuget . . Geo/Shapes/Shape#Nested#Inner().` | function | `nuget . . Geo/Shapes/Shape#Nested#` | 40-40 |
| `nuget . . Geo/Shapes/Shape#Raise().` | function | `nuget . . Geo/Shapes/Shape#` | 43-48 |
| `nuget . . Geo/Shapes/Mode#` | type | file | 51-51 |
| `nuget . . Geo/Shapes/Point#` | type | file | 53-57 |
| `` nuget . . Geo/Shapes/Point#`.ctor`(). `` | function | `nuget . . Geo/Shapes/Point#` | 56-56 |
| `nuget . . Geo/Shapes/Size#` | type | file | 59-62 |
| `nuget . . Geo/Shapes/Size#Area().` | function | `nuget . . Geo/Shapes/Size#` | 61-61 |
| `nuget . . Geo/Shapes/Pair#` | type | file | 64-64 |
| `nuget . . Geo/Shapes/Measure#` | type | file | 66-66 |
| `nuget . . Geo/Shapes/Square#` | type | file | 68-73 |
| `` nuget . . Geo/Shapes/Square#`.ctor`(). `` | function | `nuget . . Geo/Shapes/Square#` | 70-70 |
| `nuget . . Geo/Shapes/Square#Side.` | function | `nuget . . Geo/Shapes/Square#` | 71-71 |
| `nuget . . Geo/Shapes/Square#Area().` | function | `nuget . . Geo/Shapes/Square#` | 72-72 |
| `nuget . . Geo/Shapes/Extensions#` | type | file | 75-79 |
| `nuget . . Geo/Shapes/Extensions#Twice().` | function | `nuget . . Geo/Shapes/Extensions#` | 77-77 |
| `nuget . . Geo/Shapes/Extensions#Listed().` | function | `nuget . . Geo/Shapes/Extensions#` | 78-78 |
| `nuget . . Geo/Shapes/More/Hidden#` | type | file | 84-84 |
| `nuget . . Geo/Shapes/More/Hidden#Nothing().` | function | `nuget . . Geo/Shapes/More/Hidden#` | 84-84 |

## Nodes of `src/Geo/Square.Part.cs`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `nuget . . Geo/Shapes/Square#` | type | file | 6-10 |
| `nuget . . Geo/Shapes/Square#Perimeter().` | function | `nuget . . Geo/Shapes/Square#` | 8-8 |
| `nuget . . Geo/Shapes/Square#Changed().` | function | `nuget . . Geo/Shapes/Square#` | 9-9 |
| `nuget . . Geo/Shapes/Secret#` | type | file | 12-15 |
| `nuget . . Geo/Shapes/Secret#Value().` | function | `nuget . . Geo/Shapes/Secret#` | 14-14 |

## Nodes of `src/Odd.cs`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `nuget . . Odd/IWalk#` | type | file | 6-6 |
| `nuget . . Odd/IWalk#Walk().` | function | `nuget . . Odd/IWalk#` | 6-6 |
| `nuget . . Odd/Many#` | type | file | 8-29 |
| `` nuget . . Odd/Many#`.cctor`(). `` | function | `nuget . . Odd/Many#` | 10-10 |
| `` nuget . . Odd/Many#`.ctor`(). `` | function | `nuget . . Odd/Many#` | 11-11 |
| `nuget . . Odd/Many#Mode().` | function | `nuget . . Odd/Many#` | 14-14 |
| `` nuget . . Odd/Many#`this[]`(). `` | function | `nuget . . Odd/Many#` | 18-18 |
| `nuget . . Odd/Many#Moved.` | function | `nuget . . Odd/Many#` | 19-19 |
| `` nuget . . Odd/Many#`IWalk.Walk`(). `` | function | `nuget . . Odd/Many#` | 20-20 |
| `nuget . . Odd/Many#op_Equality().` | function | `nuget . . Odd/Many#` | 21-21 |
| `nuget . . Odd/Many#op_Inequality().` | function | `nuget . . Odd/Many#` | 22-22 |
| `nuget . . Odd/Many#op_UnaryNegation().` | function | `nuget . . Odd/Many#` | 23-23 |
| `nuget . . Odd/Many#op_Explicit().` | function | `nuget . . Odd/Many#` | 24-24 |
| `nuget . . Odd/Many#Size.` | function | `nuget . . Odd/Many#` | 26-28 |
| `nuget . . Odd/Strings#` | type | file | 31-38 |
| `nuget . . Odd/Strings#Length2().` | function | `nuget . . Odd/Strings#` | 35-35 |
| `nuget . . Odd/Strings#Blank.` | function | `nuget . . Odd/Strings#` | 36-36 |
| `` nuget . . Odd/`Pair<T>`# `` | type | file | 40-40 |
| `` nuget . . Odd/`Pair<T>`#Go(). `` | function | `` nuget . . Odd/`Pair<T>`# `` | 40-40 |
| `nuget . . Odd/Pair#` | type | file | 42-42 |
| `nuget . . Odd/Pair#Go().` | function | `nuget . . Odd/Pair#` | 42-42 |
| `nuget . . Odd/Twice#` | type | file | 44-44 |
| `nuget . . Odd/Twice#A().` | function | `nuget . . Odd/Twice#` | 44-44 |
| `nuget . . Odd/Inner/Deeper/Cell#` | type | file | 50-50 |

`src/Odd.cs` holds one duplicate, `nuget . . Odd/Twice#`, the second part at line 46.

## Lines of `src/Geo/Shape.cs`

| Lines | Narrowest node | Why |
| --- | --- | --- |
| 1-8 | file | the header, the `using`s and the namespace's opening |
| 14-14 | `nuget . . Geo/Shapes/IShape#` | an event declared as a field |
| 23-23 | `nuget . . Geo/Shapes/Shape#` | a field |
| 28-28 | `nuget . . Geo/Shapes/Shape#` | a constant |
| 46-47 | `nuget . . Geo/Shapes/Shape#Raise().` | a local function and its call |
| 55-55 | `nuget . . Geo/Shapes/Point#` | two fields |
| 80-83 | file | the namespace's end and the next one's opening |

## Lines of `src/Odd.cs`

| Lines | Narrowest node | Why |
| --- | --- | --- |
| 1-5 | file | the header and the namespace's opening |
| 9-9 | `nuget . . Odd/Many#` | the class's opening |
| 13-13 | `nuget . . Odd/Many#` | `#if DEBUG` |
| 15-17 | `nuget . . Odd/Many#` | the branch after `#else`, read as text |
| 33-34 | `nuget . . Odd/Strings#` | the `extension` block's opening |
| 46-46 | file | the second part of `Twice`, a duplicate |
| 48-49 | file | a namespace in a namespace |
