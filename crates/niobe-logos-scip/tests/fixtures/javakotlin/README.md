<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `javakotlin` fixture

Java and Kotlin in one source tree, each calling the other. It is here to pin down what scip-java
does with a repository that holds both, and how Logos joins the two:

- `App.java` builds a Kotlin `Square`, calls the Kotlin top-level function `largest`, which the
  JVM sees as the static method `ShapeKt.largest`, and calls methods of `Square` and `Shape`;
- `Shape.kt` calls the Java `Units.label` from Kotlin;
- `App.java` calls `Units.label` too, so one use stays within Java.

## How scip-java was run

scip-java 0.14.2, with the JDK's `javac` 27, on a copy outside the repository, three ways.

| Run | What it wrote |
| --- | --- |
| configuration `{}`, Kotlin analysis not installed | no index: it compiled the Java, then stopped with `NoClassDefFoundError: KotlinAnalysisIndexer` on `Shape.kt` |
| configuration `{}`, Kotlin analysis installed | both files: Kotlin read by its Kotlin analysis, which does not see the Java, so `Units.label` called from Kotlin is not in it; Java compiled without the Kotlin |
| configuration naming the two Java files as `sourceFiles` | the two Java files, whether or not Kotlin analysis is installed |

Left to find its sources (`{}`), scip-java takes every `.java` and `.kt` file under the root. The
file the release publishes, `scip-java-v0.14.2`, is a jar of 85 MB that runs itself and holds
Kotlin analysis. A scip-java put together from its Maven artifacts without
`scip-kotlin-analysis` loses every Java file of a repository holding one Kotlin file. The
published jar writes the same occurrences as the one built from the artifacts. It names itself
`0.0.0-SNAPSHOT` in the index's metadata where those name `0.14.2`, so `logos index --precise`
says what the index says. `logos index --precise` hands
it the third configuration: the Java files Logos indexed, and no other. `index.scip` is what that
run wrote:

```sh
cp -R crates/niobe-logos-scip/tests/fixtures/javakotlin /tmp/javakotlin
mkdir /tmp/javakotlin-work
printf '{"sourceFiles":["src/main/java/com/example/app/App.java","src/main/java/com/example/app/Units.java"]}\n' \
  > /tmp/javakotlin-work/scip-java.json
cd /tmp/javakotlin && scip-java index --build-tool=scip \
  --scip-config /tmp/javakotlin-work/scip-java.json --output index.scip \
  --targetroot /tmp/javakotlin-work/target
```

In both Java-compiling runs `javac` reports `package com.example.shapes does not exist` on the
three Kotlin imports, since the Kotlin is not compiled for it, and scip-java writes what it could
resolve. A name it could not resolve is guessed in the package `.` from how it is written.
`Square#` is a guess that happens to match Kotlin's own name. `ShapeKt#largest#` and
`Square#inUnits#` do not: the Kotlin analysis names them `largest().` and `Square#inUnits().`.

`kotlin.scip` is the Kotlin's index, written as `logos index --precise` writes it: `javac` first
compiles what of the Java it can — `Units.java` alone, once `App.java` is refused for the Kotlin
it names — and scip-java's Kotlin analysis, from the published jar, reads the Kotlin with those
classes on its classpath, so it names `Units.label` called from Kotlin:

```sh
mkdir /tmp/javakotlin-work/classes
cd /tmp/javakotlin && javac -d /tmp/javakotlin-work/classes -proc:none -implicit:none -nowarn \
  -encoding UTF-8 src/main/java/com/example/app/Units.java
printf '{"sourceFiles":["src/main/kotlin/com/example/shapes/Shape.kt"],"classpath":["/tmp/javakotlin-work/classes"]}\n' \
  > /tmp/javakotlin-work/scip-java-kotlin.json
scip-java index --build-tool=scip --scip-config /tmp/javakotlin-work/scip-java-kotlin.json \
  --output kotlin.scip --targetroot /tmp/javakotlin-work/target
```

## Files

| Path | Language | Indexed in |
| --- | --- | --- |
| `src/main/java/com/example/app/App.java` | Java | `index.scip` |
| `src/main/java/com/example/app/Units.java` | Java | `index.scip` |
| `src/main/kotlin/com/example/shapes/Shape.kt` | Kotlin | `kotlin.scip` |

## References from the Java

What `index.scip` holds besides definitions, the JDK's names and the packages left out. Lines are
counted from 1, the copyright header among them. A guess is a name no index defines, nor a member
of a type one defines. Logos reads a guess of a Kotlin function's name as the function the Kotlin
analysis names, where it defines one: the method of that name under the class, or under its
companion object, or, under a class named `…Kt`, the top-level function of that name.

| File | Line | Symbol | Read as |
| --- | --- | --- | --- |
| `App.java` | 6 | `com/example/shapes/Shape#` | itself |
| `App.java` | 7 | `com/example/shapes/ShapeKt#` | a guess |
| `App.java` | 8 | `com/example/shapes/Square#` | itself |
| `App.java` | 13 | `com/example/shapes/Square#` | itself |
| `App.java` | 13 | ``com/example/shapes/Square#`<init>`#`` | ``com/example/shapes/Square#`<init>`().`` |
| `App.java` | 14 | `com/example/shapes/Shape#` | itself |
| `App.java` | 14 | `com/example/shapes/ShapeKt#` | a guess |
| `App.java` | 14 | `com/example/shapes/ShapeKt#largest#` | `com/example/shapes/largest().` |
| `App.java` | 15 | `com/example/shapes/Square#inUnits#` | `com/example/shapes/Square#inUnits().` |
| `App.java` | 15 | `com/example/shapes/Shape#area#` | `com/example/shapes/Shape#area().` |
| `App.java` | 15 | `com/example/app/Units#` | itself |
| `App.java` | 15 | `com/example/app/Units#label().` | itself |

`ShapeKt#` is the class the JVM sees `Shape.kt`'s top-level functions in, which the Kotlin
analysis names nowhere: a guess, none of the repository's own, so nothing is unjoined.

## References from the Kotlin

What `kotlin.scip` holds besides definitions, the Kotlin library's names and the packages left out.

| File | Line | Symbol |
| --- | --- | --- |
| `Shape.kt` | 6 | `com/example/app/Units#` |
| `Shape.kt` | 12 | `com/example/shapes/Square#`<init>`().(side)` |
| `Shape.kt` | 12 | `com/example/shapes/Shape#` |
| `Shape.kt` | 13 | `com/example/shapes/Square#side.` |
| `Shape.kt` | 13 | `com/example/shapes/Square#getSide().` |
| `Shape.kt` | 13 | `com/example/shapes/Square#side.` |
| `Shape.kt` | 13 | `com/example/shapes/Square#getSide().` |
| `Shape.kt` | 15 | `com/example/app/Units#` |
| `Shape.kt` | 15 | `com/example/app/Units#label().` |
| `Shape.kt` | 15 | `com/example/shapes/Square#area().` |
| `Shape.kt` | 18 | `com/example/shapes/Shape#` |
| `Shape.kt` | 18 | `com/example/shapes/Shape#` |
| `Shape.kt` | 18 | `com/example/shapes/largest().(shapes)` |

`it.area()` in the lambda `largest` hands `maxByOrNull` is in no occurrence: the Kotlin analysis
names nothing inside the lambda.

## Joined

A use is joined from the narrowest part holding where it is written, or the file where none does:
an import is the file's. A property, its getter and the primary constructor are no parts, so a use
of one joins to the class or function holding it, and so is a parameter of the primary
constructor. A use read through a guess is a
best effort, labelled `jvm-name`; every other is exact. One row for each use.

A function's parameter is a part, and the table leaves its uses out: `Units#label()`'s `value`,
used on line 10 of `Units.java`, and `largest()`'s `shapes`, on line 18 of `Shape.kt`. Nor does it
list the values passed: `Units.label(1.0)` on line 15 of `App.java` and `Units.label(area())` on
line 15 of `Shape.kt` each pass one to `value`, and `ShapeKt.largest(…)` on line 14 of `App.java`
passes one to `shapes`, a best effort as the guessed call is.

| From | To | Kind | Known |
| --- | --- | --- | --- |
| `src/main/java/com/example/app/App.java` | `maven . . com/example/shapes/Shape#` | references | exact |
| `src/main/java/com/example/app/App.java` | `maven . . com/example/shapes/Square#` | references | exact |
| `maven . . com/example/app/App#main().` | `maven . . com/example/shapes/Square#` | references | exact |
| `maven . . com/example/app/App#main().` | `maven . . com/example/shapes/Square#` | calls | jvm-name |
| `maven . . com/example/app/App#main().` | `maven . . com/example/shapes/Shape#` | references | exact |
| `maven . . com/example/app/App#main().` | `maven . . com/example/shapes/largest().` | calls | jvm-name |
| `maven . . com/example/app/App#main().` | `maven . . com/example/shapes/Square#inUnits().` | calls | jvm-name |
| `maven . . com/example/app/App#main().` | `maven . . com/example/shapes/Shape#area().` | calls | jvm-name |
| `maven . . com/example/app/App#main().` | `maven . . com/example/app/Units#` | references | exact |
| `maven . . com/example/app/App#main().` | `maven . . com/example/app/Units#label().` | calls | exact |
| `src/main/kotlin/com/example/shapes/Shape.kt` | `maven . . com/example/app/Units#` | references | exact |
| `maven . . com/example/shapes/Square#` | `maven . . com/example/shapes/Square#` | references | exact |
| `maven . . com/example/shapes/Square#` | `maven . . com/example/shapes/Shape#` | references | exact |
| `maven . . com/example/shapes/Square#area().` | `maven . . com/example/shapes/Square#` | references | exact |
| `maven . . com/example/shapes/Square#area().` | `maven . . com/example/shapes/Square#` | references | exact |
| `maven . . com/example/shapes/Square#inUnits().` | `maven . . com/example/app/Units#` | references | exact |
| `maven . . com/example/shapes/Square#inUnits().` | `maven . . com/example/app/Units#label().` | calls | exact |
| `maven . . com/example/shapes/Square#inUnits().` | `maven . . com/example/shapes/Square#area().` | calls | exact |
| `maven . . com/example/shapes/largest().` | `maven . . com/example/shapes/Shape#` | references | exact |
| `maven . . com/example/shapes/largest().` | `maven . . com/example/shapes/Shape#` | references | exact |

`side` is written twice on line 13, and the Kotlin analysis names each both `Square#side.` and
`Square#getSide().`: each place it is written is one use, of `Square`.

What this leaves out: the `ShapeKt` class Java names, which no part is, and every overload but the
first of a Kotlin function called from Java, since the guess does not say which it is.

## Links under `src/main`

| From | To | Uses |
| --- | --- | --- |
| `src/main/java` | `src/main/kotlin` | 8 |
| `src/main/kotlin` | `src/main/java` | 3 |

## Links under `src/main/java/com/example/app`

| From | To | Uses |
| --- | --- | --- |
| `src/main/java/com/example/app/App.java` | `src/main/java/com/example/app/Units.java` | 2 |
