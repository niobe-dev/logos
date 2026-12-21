<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `javakotlin` fixture

Java and Kotlin in one source tree, each calling the other. It is here to pin down what scip-java
does with a repository that holds both, and what Logos keeps of it:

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

## Files

| Path | Language | Read by Logos |
| --- | --- | --- |
| `src/main/java/com/example/app/App.java` | Java | yes |
| `src/main/java/com/example/app/Units.java` | Java | yes |
| `src/main/kotlin/com/example/shapes/Shape.kt` | Kotlin | no |

## References

What `index.scip` holds besides definitions, the JDK's names and the packages left out. Lines are
counted from 1, the copyright header among them.

| File | Line | Symbol | Guess |
| --- | --- | --- | --- |
| `App.java` | 6 | `com/example/shapes/Shape#` | yes |
| `App.java` | 7 | `com/example/shapes/ShapeKt#` | yes |
| `App.java` | 8 | `com/example/shapes/Square#` | yes |
| `App.java` | 13 | `com/example/shapes/Square#` | yes |
| `App.java` | 13 | ``com/example/shapes/Square#`<init>`#`` | yes |
| `App.java` | 14 | `com/example/shapes/Shape#` | yes |
| `App.java` | 14 | `com/example/shapes/ShapeKt#` | yes |
| `App.java` | 14 | `com/example/shapes/ShapeKt#largest#` | yes |
| `App.java` | 15 | `com/example/shapes/Square#inUnits#` | yes |
| `App.java` | 15 | `com/example/shapes/Shape#area#` | yes |
| `App.java` | 15 | `com/example/app/Units#` | no |
| `App.java` | 15 | `com/example/app/Units#label().` | no |

A guess is a name scip-java defines nowhere in the index, or a member of such a name. Every name
of the Kotlin's is one, since no Kotlin file is in the index.

## Joined

The ten guesses join nothing and are none of the repository's own, so nothing is unjoined. The
two names of `Units` join from `main`, the method they are written in.

| From | To | Kind |
| --- | --- | --- |
| `maven . . com/example/app/App#main().` | `maven . . com/example/app/Units#` | references |
| `maven . . com/example/app/App#main().` | `maven . . com/example/app/Units#label().` | calls |

What this leaves out: every use between Java and Kotlin, both ways. Logos reads no Kotlin, so
those uses would have no part to join to even where the names agree.

## Links under `src/main/java/com/example/app`

| From | To | Uses |
| --- | --- | --- |
| `src/main/java/com/example/app/App.java` | `src/main/java/com/example/app/Units.java` | 2 |
