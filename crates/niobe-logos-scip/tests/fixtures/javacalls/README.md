<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `javacalls` fixture

A Java project small enough to read whole, written for the compiler tier. It has:

- a method called on a value typed as an interface (`one.area()` in `Shapes.total`) and on one
  typed as a class (`square.area()` in `Report.describe`), which only a reader of the types can
  follow;
- a constructor called by `new` (`new Square(side)`), once in its own class and once in another
  package;
- a public field read from another package (`square.side`);
- types imported by name from another package, and a class of the root package, `App`, calling
  into the others;
- a test naming JUnit, which is not on the classpath, so scip-java guesses at its names, and
  calling an enum's `values()`, which the enum has without its being written.

`index.scip` is what scip-java 0.14.2 wrote of it, run on a copy outside the repository with the
arguments `logos index --precise` runs it with: the build tool that reads a configuration, handed a
file naming the seven Java files, in path order, as its `sourceFiles`, so that `javac` compiles
them with nothing on its classpath and no build of the project's runs:

```sh
cp -R crates/niobe-logos-scip/tests/fixtures/javacalls /tmp/javacalls
mkdir /tmp/javacalls-work
cd /tmp/javacalls && find . -name '*.java' | sed 's|^\./||' | sort \
  | jq -R . | jq -cs '{sourceFiles: .}' > /tmp/javacalls-work/scip-java.json
scip-java index --build-tool=scip \
  --scip-config /tmp/javacalls-work/scip-java.json --output index.scip \
  --targetroot /tmp/javacalls-work/target
```

The tables below were written by hand from the source, then checked against that index. Lines are
counted from 1, the copyright header among them. A symbol is written in Logos's form, the scheme
and version left out. The index also holds the JDK's symbols (`List`, `String`, `System`,
`Override`), in the package `jdk`, which the tables leave out, and each parameter and local
variable, which scip-java writes as a local. It compiles `SquareTest.java` with errors, JUnit not
being on its classpath, and names what it cannot resolve in the package `.`: `org/junit/Test#`
for a type, `SquareTest#assertEquals#` for a method imported statically, `Array#length.` for an
array's length. It defines no package, and names each package on an
import line as namespaces, which the tables leave out too. scip-java marks no occurrence as an
import, and every row below is a definition or a reference.

## Files

| File |
| --- |
| `src/main/java/com/example/App.java` |
| `src/main/java/com/example/report/Report.java` |
| `src/main/java/com/example/shapes/Shape.java` |
| `src/main/java/com/example/shapes/Shapes.java` |
| `src/main/java/com/example/shapes/Square.java` |
| `src/main/java/com/example/shapes/Unit.java` |
| `src/test/java/com/example/shapes/SquareTest.java` |

## Definitions

Each type and method on the line of its name, and a field as a term under its class. A class
written without a constructor has its implicit one, `` `<init>`(). ``, defined at its name: `App`,
`Report`, `Shapes`, `Unit` and `SquareTest`. An enum's constant is a term under it.

| File | Line | Symbol |
| --- | --- | --- |
| `src/main/java/com/example/App.java` | 8 | `maven . . com/example/App#` |
| `src/main/java/com/example/App.java` | 8 | ``maven . . com/example/App#`<init>`().`` |
| `src/main/java/com/example/App.java` | 9 | `maven . . com/example/App#main().` |
| `src/main/java/com/example/report/Report.java` | 10 | `maven . . com/example/report/Report#` |
| `src/main/java/com/example/report/Report.java` | 10 | ``maven . . com/example/report/Report#`<init>`().`` |
| `src/main/java/com/example/report/Report.java` | 11 | `maven . . com/example/report/Report#describe().` |
| `src/main/java/com/example/report/Report.java` | 15 | `maven . . com/example/report/Report#named().` |
| `src/main/java/com/example/shapes/Shape.java` | 6 | `maven . . com/example/shapes/Shape#` |
| `src/main/java/com/example/shapes/Shape.java` | 7 | `maven . . com/example/shapes/Shape#area().` |
| `src/main/java/com/example/shapes/Shapes.java` | 8 | `maven . . com/example/shapes/Shapes#` |
| `src/main/java/com/example/shapes/Shapes.java` | 8 | ``maven . . com/example/shapes/Shapes#`<init>`().`` |
| `src/main/java/com/example/shapes/Shapes.java` | 9 | `maven . . com/example/shapes/Shapes#total().` |
| `src/main/java/com/example/shapes/Square.java` | 6 | `maven . . com/example/shapes/Square#` |
| `src/main/java/com/example/shapes/Square.java` | 7 | `maven . . com/example/shapes/Square#side.` |
| `src/main/java/com/example/shapes/Square.java` | 9 | ``maven . . com/example/shapes/Square#`<init>`().`` |
| `src/main/java/com/example/shapes/Square.java` | 14 | `maven . . com/example/shapes/Square#area().` |
| `src/main/java/com/example/shapes/Square.java` | 18 | `maven . . com/example/shapes/Square#of().` |
| `src/main/java/com/example/shapes/Unit.java` | 6 | `maven . . com/example/shapes/Unit#` |
| `src/main/java/com/example/shapes/Unit.java` | 6 | ``maven . . com/example/shapes/Unit#`<init>`().`` |
| `src/main/java/com/example/shapes/Unit.java` | 7 | `maven . . com/example/shapes/Unit#CM.` |
| `src/main/java/com/example/shapes/Unit.java` | 8 | `maven . . com/example/shapes/Unit#INCH.` |
| `src/test/java/com/example/shapes/SquareTest.java` | 10 | `maven . . com/example/shapes/SquareTest#` |
| `src/test/java/com/example/shapes/SquareTest.java` | 10 | ``maven . . com/example/shapes/SquareTest#`<init>`().`` |
| `src/test/java/com/example/shapes/SquareTest.java` | 12 | `maven . . com/example/shapes/SquareTest#area().` |

## References

Every naming of the project's own symbols that is not a definition, but a package named on an
import line, which the tables leave out as namespaces. A type named on an import line is a
reference (`Report` on line 6 of `App.java`); `new Square(side)` names the constructor and
not the class, and each of `Unit`'s constants its implicit constructor; `one.area()` on a `Shape`
names the interface's method, not `Square`'s; and `Unit.values()` names a method no file defines.
The six guesses are among them: `org/junit/Assert#`, `org/junit/Test#` twice,
`SquareTest#assertEquals#` twice and `Array#length.`.

| File | Line | Symbol |
| --- | --- | --- |
| `src/main/java/com/example/App.java` | 6 | `maven . . com/example/report/Report#` |
| `src/main/java/com/example/App.java` | 10 | `maven . . com/example/report/Report#` |
| `src/main/java/com/example/App.java` | 10 | `maven . . com/example/report/Report#named().` |
| `src/main/java/com/example/report/Report.java` | 6 | `maven . . com/example/shapes/Shapes#` |
| `src/main/java/com/example/report/Report.java` | 7 | `maven . . com/example/shapes/Square#` |
| `src/main/java/com/example/report/Report.java` | 11 | `maven . . com/example/shapes/Square#` |
| `src/main/java/com/example/report/Report.java` | 12 | `maven . . com/example/shapes/Square#area().` |
| `src/main/java/com/example/report/Report.java` | 12 | `maven . . com/example/shapes/Square#side.` |
| `src/main/java/com/example/report/Report.java` | 16 | `maven . . com/example/shapes/Square#` |
| `src/main/java/com/example/report/Report.java` | 16 | `maven . . com/example/shapes/Square#` |
| `src/main/java/com/example/report/Report.java` | 16 | `maven . . com/example/shapes/Square#of().` |
| `src/main/java/com/example/report/Report.java` | 17 | `maven . . com/example/report/Report#describe().` |
| `src/main/java/com/example/report/Report.java` | 17 | `maven . . com/example/shapes/Shapes#` |
| `src/main/java/com/example/report/Report.java` | 17 | `maven . . com/example/shapes/Shapes#total().` |
| `src/main/java/com/example/report/Report.java` | 17 | ``maven . . com/example/shapes/Square#`<init>`().`` |
| `src/main/java/com/example/shapes/Shapes.java` | 9 | `maven . . com/example/shapes/Shape#` |
| `src/main/java/com/example/shapes/Shapes.java` | 11 | `maven . . com/example/shapes/Shape#` |
| `src/main/java/com/example/shapes/Shapes.java` | 12 | `maven . . com/example/shapes/Shape#area().` |
| `src/main/java/com/example/shapes/Square.java` | 6 | `maven . . com/example/shapes/Shape#` |
| `src/main/java/com/example/shapes/Square.java` | 10 | `maven . . com/example/shapes/Square#side.` |
| `src/main/java/com/example/shapes/Square.java` | 15 | `maven . . com/example/shapes/Square#side.` |
| `src/main/java/com/example/shapes/Square.java` | 15 | `maven . . com/example/shapes/Square#side.` |
| `src/main/java/com/example/shapes/Square.java` | 18 | `maven . . com/example/shapes/Square#` |
| `src/main/java/com/example/shapes/Square.java` | 19 | ``maven . . com/example/shapes/Square#`<init>`().`` |
| `src/main/java/com/example/shapes/Unit.java` | 7 | ``maven . . com/example/shapes/Unit#`<init>`().`` |
| `src/main/java/com/example/shapes/Unit.java` | 8 | ``maven . . com/example/shapes/Unit#`<init>`().`` |
| `src/test/java/com/example/shapes/SquareTest.java` | 6 | `maven . . org/junit/Assert#` |
| `src/test/java/com/example/shapes/SquareTest.java` | 8 | `maven . . org/junit/Test#` |
| `src/test/java/com/example/shapes/SquareTest.java` | 11 | `maven . . org/junit/Test#` |
| `src/test/java/com/example/shapes/SquareTest.java` | 13 | `maven . . com/example/shapes/Square#` |
| `src/test/java/com/example/shapes/SquareTest.java` | 13 | `maven . . com/example/shapes/Square#area().` |
| `src/test/java/com/example/shapes/SquareTest.java` | 13 | `maven . . com/example/shapes/Square#of().` |
| `src/test/java/com/example/shapes/SquareTest.java` | 13 | `maven . . com/example/shapes/SquareTest#assertEquals#` |
| `src/test/java/com/example/shapes/SquareTest.java` | 14 | `maven . . Array#length.` |
| `src/test/java/com/example/shapes/SquareTest.java` | 14 | `maven . . com/example/shapes/SquareTest#assertEquals#` |
| `src/test/java/com/example/shapes/SquareTest.java` | 14 | `maven . . com/example/shapes/Unit#` |
| `src/test/java/com/example/shapes/SquareTest.java` | 14 | `maven . . com/example/shapes/Unit#values().` |

## Joined to the syntax tier

The syntax tier names each type, method and constructor written as scip-java defines them. A
name scip-java names and defines nowhere is a guess, and joins nothing: the six above, of the 37
references. Every one of the other 31 joins to a part. A field is no part, and a reference to one
joins to its class: `side` four times, to `Square#`, which is named six times besides. A
constructor written is a part, so `new Square(side)` joins to ``Square#`<init>`().`` and is a call;
one not written is no part, so each of `Unit`'s constants joins to `Unit#`. A method a type has
unwritten joins to the type: `Unit.values()`, to `Unit#`. The syntax tier reads no import of a
Java file, so a type named on an import line is a naming from the file, not an import: three of
them.

## Parameters

Each parameter of a method or constructor is a part under it, written with its type. scip-java
writes each as a local defined where its name is, which is how the compiler's uses of it are found;
the text reads the same uses from the method's body. `this.side = side` in the constructor uses its
parameter once: `this.side` names the field.

| Method | Parameter | Written | Used |
| --- | --- | --- | --- |
| `maven . . com/example/App#main().` | `args` | `String[] args` | nowhere |
| `maven . . com/example/report/Report#describe().` | `square` | `Square square` | line 12 twice |
| `maven . . com/example/report/Report#named().` | `side` | `double side` | lines 16 and 17 |
| `maven . . com/example/shapes/Shapes#total().` | `shapes` | `List<Shape> shapes` | line 11 |
| ``maven . . com/example/shapes/Square#`<init>`().`` | `side` | `double side` | line 10 |
| `maven . . com/example/shapes/Square#of().` | `side` | `double side` | line 19 |

## Values passed

Each argument of a call the compiler resolved, joined to the parameter of the callee it binds to;
`new Square(…)` calls the constructor, `<init>`. `List.of`, `println` and JUnit's `assertEquals`
are outside the project.

| From | Line | Call | To |
| --- | --- | --- | --- |
| `maven . . com/example/App#main().` | 10 | `Report.named(2)` | `named`'s `side` |
| `maven . . com/example/report/Report#named().` | 16 | `Square.of(side)` | `of`'s `side` |
| `maven . . com/example/report/Report#named().` | 17 | `describe(square)` | `square` |
| `maven . . com/example/report/Report#named().` | 17 | `Shapes.total(…)` | `shapes` |
| `maven . . com/example/report/Report#named().` | 17 | `new Square(side)` | the constructor's `side` |
| `maven . . com/example/shapes/Square#of().` | 19 | `new Square(side)` | the constructor's `side` |
| `maven . . com/example/shapes/SquareTest#area().` | 13 | `Square.of(2)` | `of`'s `side` |

With `Report.java` changed since the compiler read it, its four no longer pass a value, the other
three still do, `named`'s `side` read from the changed file's text, and its parameters' uses are read
from that text.

## Callers

Each function the project defines and every part that calls it, and the type a method it has
unwritten is a call to: `Unit#`, called by the test's `Unit.values()` and by its own constants'
implicit constructor. Read from the text, none is found: the syntax tier reads no call of a Java
file to a part.

| Function | Called by, from the compiler |
| --- | --- |
| ``maven . . com/example/shapes/Shape#area().`` | ``maven . . com/example/shapes/Shapes#total().`` |
| ``maven . . com/example/shapes/Square#area().`` | ``maven . . com/example/report/Report#describe().``, ``maven . . com/example/shapes/SquareTest#area().`` |
| ``maven . . com/example/shapes/Square#`<init>`().`` | ``maven . . com/example/shapes/Square#of().``, ``maven . . com/example/report/Report#named().`` |
| ``maven . . com/example/shapes/Square#of().`` | ``maven . . com/example/report/Report#named().``, ``maven . . com/example/shapes/SquareTest#area().`` |
| ``maven . . com/example/shapes/Shapes#total().`` | ``maven . . com/example/report/Report#named().`` |
| ``maven . . com/example/report/Report#describe().`` | ``maven . . com/example/report/Report#named().`` |
| ``maven . . com/example/report/Report#named().`` | ``maven . . com/example/App#main().`` |
| ``maven . . com/example/shapes/Unit#`` | ``maven . . com/example/shapes/SquareTest#area().``, ``maven . . com/example/shapes/Unit#`` |

## Links under `src/main/java/com/example`

The uses under `src/main` rolled up to the children of the folder the package `com.example` is
written in:
`App.java` and the folders `report` and `shapes`. Every file is under it, so no link crosses
any folder above it. Within `report`, `named` calling `describe` crosses none, nor does any
use within `shapes`.

| From | To | Uses | The references |
| --- | --- | --- | --- |
| `src/main/java/com/example/App.java` | `src/main/java/com/example/report` | 3 | App.java lines 6 and 10 twice |
| `src/main/java/com/example/report` | `src/main/java/com/example/shapes` | 11 | Report.java lines 6, 7, 11, 12 twice, 16 three times and 17 but `describe` |

## Links under `src/main/java/com/example/shapes`

`Square`'s own uses of itself and its field, and `Unit`'s of its constructor, cross no link.

| From | To | Uses | The references |
| --- | --- | --- | --- |
| `src/main/java/com/example/shapes/Shapes.java` | `src/main/java/com/example/shapes/Shape.java` | 3 | Shapes.java lines 9, 11 and 12 |
| `src/main/java/com/example/shapes/Square.java` | `src/main/java/com/example/shapes/Shape.java` | 1 | Square.java line 6 |

## Links under `src`

The test's uses of what it tests, the guesses among its references joining nothing.

| From | To | Uses | The references |
| --- | --- | --- | --- |
| `src/test` | `src/main` | 5 | SquareTest.java lines 13 three times and 14 twice |
