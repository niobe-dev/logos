<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `cscalls` fixture

A C# project small enough to read whole, written for the compiler tier. It has:

- an interface method called through the interface (`shape.Area()` in `Total.Of`), which names
  the interface's method and not the class's;
- a class written in two files, `partial class Square`, its overloads `Scale(double)` and
  `Scale(int)` in the second, and its primary constructor in the first;
- namespaces two deep, `Geo.Shapes` and `Rows.Kinds`, written as a block in `Total.cs` and
  `Report.cs` and for the rest of the file elsewhere, and a class in no namespace at all,
  `Report`;
- a generic class, `Box<T>`, and a property read through it;
- an extension method, `Doubled`, called as a member of the interface it extends;
- an indexer, and a record's positional property read through it (`this[0].Name`);
- the standard library's `List<T>` and `string`, which no file of the project defines.

`index.scip` is what scip-dotnet 0.2.16 wrote of it with .NET SDK 10.0.405 on macOS, run as
`logos index --precise` runs it: in a work directory outside the copy, on the project Logos writes
there of the six files, restore skipped and the `Directory.*` files MSBuild would look for above it
turned off:

```sh
cp -R crates/niobe-logos-scip/tests/fixtures/cscalls /tmp/cscalls
rm /tmp/cscalls/index.scip /tmp/cscalls/README.md
mkdir /tmp/cscalls-work   # logos.csproj, compiling the six files by their whole paths
cd /tmp/cscalls-work && ImportDirectoryBuildProps=false ImportDirectoryBuildTargets=false \
  ImportDirectoryPackagesProps=false scip-dotnet index /tmp/cscalls-work/logos.csproj \
  --output /tmp/cscalls-work/index.scip --working-directory /tmp/cscalls --skip-dotnet-restore
```

It compiled all six without an error, and names itself `scip-dotnet 0.1.0-SNAPSHOT` in the index.
The tables below were written by hand from the source, then checked against that index. Lines are
counted from 1, the copyright header among them. A symbol is written in Logos's form, the scheme
and version left out: scip-dotnet names the project's own package `.` of the manager `nuget`, and
a type by the innermost namespace it is in alone, `Shapes/Square#` for `Geo.Shapes.Square`. It
writes a type in no namespace under a namespace of no name, ``` ``/Report# ```, which SCIP's
grammar does not allow and Logos's reader leaves out: `Report#`. It names a generic by its name
alone, `Box#` for `Box<T>`.

## Files

| File |
| --- |
| `src/App/Program.cs` |
| `src/Geo/IShape.cs` |
| `src/Geo/Square.Scale.cs` |
| `src/Geo/Square.cs` |
| `src/Geo/Total.cs` |
| `src/Report.cs` |

## Definitions

Each type, method and property on the line of its name, and each parameter, which joins the part
the syntax tier reads of it where its function is a part. `Square` is defined in both files it is written in. A primary
constructor defines only its parameters, under `` `.ctor`() ``; an indexer only its parameter,
under `` `this[]` ``; a record's positional parameters are defined as its constructor's, and the
properties they make are never defined. A field is a term, `Report#lines.`.

| File | Line | Symbol |
| --- | --- | --- |
| `src/App/Program.cs` | 8 | `nuget . . App/Program#` |
| `src/App/Program.cs` | 10 | `nuget . . App/Program#Main().` |
| `src/App/Program.cs` | 20 | `nuget . . App/Box#` |
| `src/App/Program.cs` | 20 | ``nuget . . App/Box#`.ctor`().(value)`` |
| `src/App/Program.cs` | 22 | `nuget . . App/Box#Value.` |
| `src/Geo/IShape.cs` | 6 | `nuget . . Shapes/IShape#` |
| `src/Geo/IShape.cs` | 8 | `nuget . . Shapes/IShape#Area().` |
| `src/Geo/IShape.cs` | 10 | `nuget . . Shapes/IShape#Name.` |
| `src/Geo/Square.Scale.cs` | 6 | `nuget . . Shapes/Square#` |
| `src/Geo/Square.Scale.cs` | 8 | `nuget . . Shapes/Square#Scale().` |
| `src/Geo/Square.Scale.cs` | 8 | `nuget . . Shapes/Square#Scale().(by)` |
| `src/Geo/Square.Scale.cs` | 10 | `nuget . . Shapes/Square#Scale(+1).` |
| `src/Geo/Square.Scale.cs` | 10 | `nuget . . Shapes/Square#Scale(+1).(by)` |
| `src/Geo/Square.cs` | 6 | `nuget . . Shapes/Square#` |
| `src/Geo/Square.cs` | 6 | ``nuget . . Shapes/Square#`.ctor`().(side)`` |
| `src/Geo/Square.cs` | 8 | `nuget . . Shapes/Square#Side.` |
| `src/Geo/Square.cs` | 10 | `nuget . . Shapes/Square#Area().` |
| `src/Geo/Square.cs` | 12 | `nuget . . Shapes/Square#Name.` |
| `src/Geo/Total.cs` | 8 | `nuget . . Shapes/Total#` |
| `src/Geo/Total.cs` | 10 | `nuget . . Shapes/Total#Of().` |
| `src/Geo/Total.cs` | 10 | `nuget . . Shapes/Total#Of().(all)` |
| `src/Geo/Total.cs` | 20 | `nuget . . Shapes/Total#Doubled().` |
| `src/Geo/Total.cs` | 20 | `nuget . . Shapes/Total#Doubled().(shape)` |
| `src/Report.cs` | 10 | `nuget . . Kinds/Line#` |
| `src/Report.cs` | 10 | ``nuget . . Kinds/Line#`.ctor`().(Area)`` |
| `src/Report.cs` | 10 | ``nuget . . Kinds/Line#`.ctor`().(Name)`` |
| `src/Report.cs` | 13 | `nuget . . Report#` |
| `src/Report.cs` | 15 | `nuget . . Report#lines.` |
| `src/Report.cs` | 17 | ``nuget . . Report#`this[]`.(at)`` |
| `src/Report.cs` | 19 | `nuget . . Report#Add().` |
| `src/Report.cs` | 19 | `nuget . . Report#Add().(shape)` |
| `src/Report.cs` | 21 | `nuget . . Report#First().` |

## References

Every naming of the package's own symbols that is not a definition. `shape.Area()` names
`IShape`'s `Area`, and `shape.Doubled()` the extension method `Total.Doubled`. A constructor
called is named by its type alone: `new Square(2)` on line 12 of `Program.cs` names `Square#`,
and `new Box<Square>(square)` on line 15 names `Square#` and not `Box#`, nor any constructor. The
indexer's use, `this[0]` on line 21 of `Report.cs`, is named nowhere, and its parameter, used in
its body on line 17, is named as one of `get_Item()`, a method defined nowhere; `.Name` after it
names the record's property `Kinds/Line#Name.`, also defined nowhere. `report.First().Length`
names the standard library's `String#Length.`, which is not among them.

| File | Line | Symbol |
| --- | --- | --- |
| `src/App/Program.cs` | 12 | `nuget . . Shapes/Square#` |
| `src/App/Program.cs` | 12 | `nuget . . Shapes/Square#Scale(+1).` |
| `src/App/Program.cs` | 13 | `nuget . . Report#` |
| `src/App/Program.cs` | 14 | `nuget . . Report#Add().` |
| `src/App/Program.cs` | 15 | `nuget . . Shapes/Square#` |
| `src/App/Program.cs` | 16 | `nuget . . App/Box#Value.` |
| `src/App/Program.cs` | 16 | `nuget . . Report#First().` |
| `src/App/Program.cs` | 16 | `nuget . . Shapes/Total#` |
| `src/App/Program.cs` | 16 | `nuget . . Shapes/Total#Of().` |
| `src/App/Program.cs` | 22 | ``nuget . . App/Box#`.ctor`().(value)`` |
| `src/Geo/Square.Scale.cs` | 8 | `nuget . . Shapes/Square#` |
| `src/Geo/Square.Scale.cs` | 8 | `nuget . . Shapes/Square#` |
| `src/Geo/Square.Scale.cs` | 8 | `nuget . . Shapes/Square#Scale().(by)` |
| `src/Geo/Square.Scale.cs` | 8 | `nuget . . Shapes/Square#Side.` |
| `src/Geo/Square.Scale.cs` | 10 | `nuget . . Shapes/Square#` |
| `src/Geo/Square.Scale.cs` | 10 | `nuget . . Shapes/Square#Scale().` |
| `src/Geo/Square.Scale.cs` | 10 | `nuget . . Shapes/Square#Scale(+1).(by)` |
| `src/Geo/Square.cs` | 6 | `nuget . . Shapes/IShape#` |
| `src/Geo/Square.cs` | 8 | ``nuget . . Shapes/Square#`.ctor`().(side)`` |
| `src/Geo/Square.cs` | 10 | `nuget . . Shapes/Square#Side.` |
| `src/Geo/Square.cs` | 10 | `nuget . . Shapes/Square#Side.` |
| `src/Geo/Total.cs` | 10 | `nuget . . Shapes/IShape#` |
| `src/Geo/Total.cs` | 13 | `nuget . . Shapes/Total#Of().(all)` |
| `src/Geo/Total.cs` | 15 | `nuget . . Shapes/IShape#Area().` |
| `src/Geo/Total.cs` | 20 | `nuget . . Shapes/IShape#` |
| `src/Geo/Total.cs` | 20 | `nuget . . Shapes/IShape#Area().` |
| `src/Geo/Total.cs` | 20 | `nuget . . Shapes/Total#Doubled().(shape)` |
| `src/Report.cs` | 15 | `nuget . . Kinds/Line#` |
| `src/Report.cs` | 17 | `nuget . . Kinds/Line#` |
| `src/Report.cs` | 17 | `nuget . . Report#get_Item().(at)` |
| `src/Report.cs` | 17 | `nuget . . Report#lines.` |
| `src/Report.cs` | 19 | `nuget . . Kinds/Line#` |
| `src/Report.cs` | 19 | `nuget . . Report#Add().(shape)` |
| `src/Report.cs` | 19 | `nuget . . Report#Add().(shape)` |
| `src/Report.cs` | 19 | `nuget . . Report#lines.` |
| `src/Report.cs` | 19 | `nuget . . Shapes/IShape#` |
| `src/Report.cs` | 19 | `nuget . . Shapes/IShape#Name.` |
| `src/Report.cs` | 19 | `nuget . . Shapes/Total#Doubled().` |
| `src/Report.cs` | 21 | `nuget . . Kinds/Line#Name.` |

## Joined to the syntax tier

The syntax tier names a type by every namespace it is in and a generic with its type parameters,
which scip-dotnet does not; so a type, method or property of the compiler's joins the part of its
name whose lines hold where the compiler defines it, in a file whose content is what the compiler
read, and any other name the narrowest part holding where it is defined, or else that file: `Box#`
the part `` `Box<T>` ``, which holds it. scip-dotnet names no generic type where it is used,
`Box<Square>` on line 15 of `Program.cs` among them, only its members. A parameter joins the
parameter of its name written where scip-dotnet defines it, where its function is a part, and what
holds it otherwise, as a primary constructor's does; a field joins its type. `Square`, defined in both its files, joins the part the tree keeps, the
one in `Square.Scale.cs`, the first by path; in `Square.cs` it is no part, so what is written on its
line there is its file's: the base `IShape`, and the primary constructor's parameter, which the
property `Side` uses. A name the compiler never defines joins the part its owner joins:
`Kinds/Line#Name.` the record `Line`. But a parameter of a method no file defines, as `get_Item()`'s
is, is taken for a name the compiler guessed, none of the project's, and joins nothing. A use of a
property, which the syntax tier reads as a function, calls it. Each of the other 38 references joins
a node: 38 uses, none unjoined.

| From | To | Kind | Uses |
| --- | --- | --- | --- |
| `nuget . . App/Program#Main().` | `nuget . . Geo/Shapes/Square#` | references | 2 |
| `nuget . . App/Program#Main().` | `nuget . . Geo/Shapes/Square#Scale(+1).` | calls | 1 |
| `nuget . . App/Program#Main().` | `nuget . . Report#` | references | 1 |
| `nuget . . App/Program#Main().` | `nuget . . Report#Add().` | calls | 1 |
| `nuget . . App/Program#Main().` | ``nuget . . App/`Box<T>`#Value.`` | calls | 1 |
| `nuget . . App/Program#Main().` | `nuget . . Report#First().` | calls | 1 |
| `nuget . . App/Program#Main().` | `nuget . . Geo/Shapes/Total#` | references | 1 |
| `nuget . . App/Program#Main().` | `nuget . . Geo/Shapes/Total#Of().` | calls | 1 |
| ``nuget . . App/`Box<T>`#Value.`` | ``nuget . . App/`Box<T>`#`` | references | 1 |
| `nuget . . Geo/Shapes/Square#Scale().` | `nuget . . Geo/Shapes/Square#` | references | 2 |
| `nuget . . Geo/Shapes/Square#Scale().` | `nuget . . Geo/Shapes/Square#Scale().(by)` | references | 1 |
| `nuget . . Geo/Shapes/Square#Scale().` | `nuget . . Geo/Shapes/Square#Side.` | calls | 1 |
| `nuget . . Geo/Shapes/Square#Scale(+1).` | `nuget . . Geo/Shapes/Square#` | references | 1 |
| `nuget . . Geo/Shapes/Square#Scale(+1).` | `nuget . . Geo/Shapes/Square#Scale().` | calls | 1 |
| `nuget . . Geo/Shapes/Square#Scale(+1).` | `nuget . . Geo/Shapes/Square#Scale(+1).(by)` | references | 1 |
| `src/Geo/Square.cs` | `nuget . . Geo/Shapes/IShape#` | references | 1 |
| `nuget . . Geo/Shapes/Square#Side.` | `src/Geo/Square.cs` | references | 1 |
| `nuget . . Geo/Shapes/Square#Area().` | `nuget . . Geo/Shapes/Square#Side.` | calls | 2 |
| `nuget . . Geo/Shapes/Total#Of().` | `nuget . . Geo/Shapes/IShape#` | references | 1 |
| `nuget . . Geo/Shapes/Total#Of().` | `nuget . . Geo/Shapes/Total#Of().(all)` | references | 1 |
| `nuget . . Geo/Shapes/Total#Of().` | `nuget . . Geo/Shapes/IShape#Area().` | calls | 1 |
| `nuget . . Geo/Shapes/Total#Doubled().` | `nuget . . Geo/Shapes/IShape#` | references | 1 |
| `nuget . . Geo/Shapes/Total#Doubled().` | `nuget . . Geo/Shapes/IShape#Area().` | calls | 1 |
| `nuget . . Geo/Shapes/Total#Doubled().` | `nuget . . Geo/Shapes/Total#Doubled().(shape)` | references | 1 |
| `nuget . . Report#` | `nuget . . Rows/Kinds/Line#` | references | 1 |
| ``nuget . . Report#`this[]`().`` | `nuget . . Rows/Kinds/Line#` | references | 1 |
| ``nuget . . Report#`this[]`().`` | `nuget . . Report#` | references | 1 |
| `nuget . . Report#Add().` | `nuget . . Rows/Kinds/Line#` | references | 1 |
| `nuget . . Report#Add().` | `nuget . . Report#Add().(shape)` | references | 2 |
| `nuget . . Report#Add().` | `nuget . . Report#` | references | 1 |
| `nuget . . Report#Add().` | `nuget . . Geo/Shapes/IShape#` | references | 1 |
| `nuget . . Report#Add().` | `nuget . . Geo/Shapes/IShape#Name.` | calls | 1 |
| `nuget . . Report#Add().` | `nuget . . Geo/Shapes/Total#Doubled().` | calls | 1 |
| `nuget . . Report#First().` | `nuget . . Rows/Kinds/Line#` | references | 1 |

## Parameters

Each parameter of a method, constructor, operator or indexer is a part under it, written from its
modifiers to its default value; a primary constructor's, and a record's positional ones, are none,
as the constructor is no part. Their uses are among the 38 above. The indexer's parameter `at` is
read from the text, used on line 17, but scip-dotnet names that use under `get_Item()`, defined
nowhere, so the compiler's index joins it to nothing.

| Function | Parameter | Written | Used |
| --- | --- | --- | --- |
| `nuget . . Geo/Shapes/Square#Scale().` | `by` | `double by` | line 8 |
| `nuget . . Geo/Shapes/Square#Scale(+1).` | `by` | `int by` | line 10 |
| `nuget . . Geo/Shapes/Total#Of().` | `all` | `IEnumerable<IShape> all` | line 13 |
| `nuget . . Geo/Shapes/Total#Doubled().` | `shape` | `this IShape shape` | line 20 |
| ``nuget . . Report#`this[]`().`` | `at` | `int at` | line 17, from the text alone |
| `nuget . . Report#Add().` | `shape` | `IShape shape` | line 19 twice |

## Values passed

Each argument of a call the compiler resolved, joined to the parameter of the callee it binds to.
`shape.Doubled()` passes `shape` to the extension method's `this` parameter. A constructor called
is named by its type alone, so `new Square(2)`, `new Box<Square>(square)` and `new Line(…)` pass
nothing; `lines.Add` is the standard library's.

| From | Line | Call | To |
| --- | --- | --- | --- |
| `nuget . . App/Program#Main().` | 12 | `.Scale(3)` | `Scale(int)`'s `by` |
| `nuget . . App/Program#Main().` | 14 | `report.Add(square)` | `shape` |
| `nuget . . App/Program#Main().` | 16 | `Total.Of([box.Value])` | `all` |
| `nuget . . Geo/Shapes/Square#Scale(+1).` | 10 | `Scale((double)by)` | `Scale(double)`'s `by` |
| `nuget . . Report#Add().` | 19 | `shape.Doubled()` | `Doubled`'s `shape` |

With `Total.cs` changed since the compiler read it, its parameters' uses are read from its text,
best effort, and the values `Main` passes to `Of` and `Add` passes to `Doubled` are no longer
passed, those calls being unjoined.

## Callers

Each function the project defines that is called, and every part calling it. `Square#Area` is
called by none: the one call of an `Area` names `IShape`'s. Nor is the indexer, whose use
scip-dotnet names nowhere.

| Function | Called by, from the compiler |
| --- | --- |
| ``nuget . . App/`Box<T>`#Value.`` | `nuget . . App/Program#Main().` |
| `nuget . . Geo/Shapes/IShape#Area().` | ``nuget . . Geo/Shapes/Total#Doubled().``, ``nuget . . Geo/Shapes/Total#Of().`` |
| `nuget . . Geo/Shapes/IShape#Name.` | `nuget . . Report#Add().` |
| `nuget . . Geo/Shapes/Square#Scale().` | `nuget . . Geo/Shapes/Square#Scale(+1).` |
| `nuget . . Geo/Shapes/Square#Scale(+1).` | `nuget . . App/Program#Main().` |
| `nuget . . Geo/Shapes/Square#Side.` | ``nuget . . Geo/Shapes/Square#Area().``, ``nuget . . Geo/Shapes/Square#Scale().`` |
| `nuget . . Geo/Shapes/Total#Doubled().` | `nuget . . Report#Add().` |
| `nuget . . Geo/Shapes/Total#Of().` | `nuget . . App/Program#Main().` |
| `nuget . . Report#Add().` | `nuget . . App/Program#Main().` |
| `nuget . . Report#First().` | `nuget . . App/Program#Main().` |

## Links under `src`

The uses rolled up to `App`, `Geo` and `Report.cs`. Nothing under `Geo` uses anything outside it.

| From | To | Uses | The uses |
| --- | --- | --- | --- |
| `src/App` | `src/Geo` | 5 | `Square` twice, `Scale`, `Total` and `Of` |
| `src/App` | `src/Report.cs` | 3 | `Report`, `Add` and `First` |
| `src/Report.cs` | `src/Geo` | 3 | `IShape`, its `Name` and `Doubled` |

## Links under `src/Geo`

| From | To | Uses | The uses |
| --- | --- | --- | --- |
| `src/Geo/Square.Scale.cs` | `src/Geo/Square.cs` | 1 | `Side` |
| `src/Geo/Square.cs` | `src/Geo/IShape.cs` | 1 | the base `IShape` |
| `src/Geo/Total.cs` | `src/Geo/IShape.cs` | 4 | `IShape` and its `Area`, twice each |
