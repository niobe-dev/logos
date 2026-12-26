<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `cppcalls` fixture

A C and C++ project small enough to read whole, written for the compiler tier. It has:

- a virtual method called through a pointer to its base class (`all[at]->area()` in
  `geo::total`), which names the base's method and not the override;
- a constructor declared in a header and defined in a source (`Square::Square`), called from a
  third file, and an inline method (`Square::side`) called from an out-of-line one;
- a `static` function of one name and one type, `floor_of`, in a C file and in a C++ file,
  which scip-clang names alike;
- prototypes in headers, which scip-clang names as it names a call;
- a macro defined in a C header and used from C and from C++, and `#include`s, which scip-clang
  names by the file's path;
- an enumerator of an unscoped C enum and a variable written at the top of a C file, which no
  part of the syntax tier's is;
- the C++ standard library's `std::vector`, which no file of the project defines;
- a C function, `clamp`, called from C++ through an `extern "C"` header.

`index.scip` is what scip-clang 0.4.3 wrote of it on macOS, with `SDKROOT` naming the Command
Line Tools' SDK, run at a copy's root outside the repository with the compile database
`logos index --precise` writes: `c/util.c` compiled by `clang` and the three sources under
`src` by `clang++`, each with `-I include` and `-iquote` for `.`, `c`, `include` and
`include/geo`, the directories holding a header and every one above them:

```sh
cp -R crates/niobe-logos-scip/tests/fixtures/cppcalls /tmp/cppcalls
rm /tmp/cppcalls/index.scip /tmp/cppcalls/README.md
mkdir /tmp/cppcalls-work   # compile_commands.json as above, "directory" /tmp/cppcalls
cd /tmp/cppcalls && scip-clang --compdb-path /tmp/cppcalls-work/compile_commands.json \
  --index-output-path index.scip --no-progress-report
```

It compiled all four without an error. The tables below were written by hand from the source,
then checked against that index. Lines are counted from 1, the copyright header among them. A
symbol is written in Logos's form, the scheme and version left out: scip-clang names no package
manager and no package, so each opens `. . .`, and names a function by a hash of its type, so
`area` and `side`, both `int () const`, carry one hash. It names each file a namespace,
`` `<file>/<path>`/ ``, defined on its first line and named where an `#include` names it — six
times, `<vector>` not among them — and each namespace written, `geo/` and `std/`; the
references below leave out every namespace. It defines each macro where it is written, by its
place, and each header guard among them.

## Files

| File |
| --- |
| `c/util.c` |
| `c/util.h` |
| `include/geo/shape.hpp` |
| `include/geo/square.hpp` |
| `src/main.cpp` |
| `src/square.cpp` |
| `src/total.cpp` |

## Definitions

Each function with a body, and each method declared `= 0` or `= default`, on the line of its
name; a prototype is no definition. An unscoped enum's enumerators are named outside it, as C
scopes them. `floor_of` is defined twice, once in each file it is
`static` in, under one name.

| File | Line | Symbol |
| --- | --- | --- |
| `c/util.c` | 1 | ``. . . `<file>/c/util.c`/`` |
| `c/util.c` | 6 | `. . . MODE_HIGH.` |
| `c/util.c` | 6 | `. . . MODE_LOW.` |
| `c/util.c` | 6 | `. . . mode#` |
| `c/util.c` | 8 | `. . . clamped.` |
| `c/util.c` | 10 | `. . . floor_of(7864480464b09eea).` |
| `c/util.c` | 14 | `. . . clamp(7864480464b09eea).` |
| `c/util.h` | 1 | ``. . . `<file>/c/util.h`/`` |
| `c/util.h` | 5 | ``. . . `c/util.h:5:9`!`` |
| `c/util.h` | 7 | ``. . . `c/util.h:7:9`!`` |
| `include/geo/shape.hpp` | 1 | ``. . . `<file>/include/geo/shape.hpp`/`` |
| `include/geo/shape.hpp` | 5 | ``. . . `include/geo/shape.hpp:5:9`!`` |
| `include/geo/shape.hpp` | 7 | `. . . geo/` |
| `include/geo/shape.hpp` | 9 | `. . . geo/Shape#` |
| `include/geo/shape.hpp` | 11 | ``. . . geo/Shape#`~Shape`(ced63f7c635d850d).`` |
| `include/geo/shape.hpp` | 12 | `. . . geo/Shape#area(455f465bc33b4cdf).` |
| `include/geo/square.hpp` | 1 | ``. . . `<file>/include/geo/square.hpp`/`` |
| `include/geo/square.hpp` | 5 | ``. . . `include/geo/square.hpp:5:9`!`` |
| `include/geo/square.hpp` | 9 | `. . . geo/` |
| `include/geo/square.hpp` | 11 | `. . . geo/Square#` |
| `include/geo/square.hpp` | 15 | `. . . geo/Square#side(455f465bc33b4cdf).` |
| `include/geo/square.hpp` | 18 | `. . . geo/Square#side_.` |
| `src/main.cpp` | 1 | ``. . . `<file>/src/main.cpp`/`` |
| `src/main.cpp` | 7 | `. . . main(b126dc7c1de90089).` |
| `src/square.cpp` | 1 | ``. . . `<file>/src/square.cpp`/`` |
| `src/square.cpp` | 6 | `. . . geo/` |
| `src/square.cpp` | 8 | `. . . geo/Square#Square(d4f767463ce0a6b3).` |
| `src/square.cpp` | 10 | `. . . geo/Square#area(455f465bc33b4cdf).` |
| `src/total.cpp` | 1 | ``. . . `<file>/src/total.cpp`/`` |
| `src/total.cpp` | 8 | `. . . floor_of(7864480464b09eea).` |
| `src/total.cpp` | 12 | `. . . geo/` |
| `src/total.cpp` | 14 | `. . . geo/total(f05e811774c51e79).` |

## References

Every naming of the package's symbols that is not a definition, but a namespace. Four are
prototypes: `clamp` on line 13 of `util.h`, `total` on line 15 of `shape.hpp`, and the
constructor and `area` on lines 13 and 14 of `square.hpp`. Three are the standard library's:
`std::vector`, its constructor and `push_back`. `all[at]->area()` names `Shape`'s `area`.
`main`'s call of `clamp`, on line 10 of `main.cpp`, is not among them: scip-clang names a
function by a hash of its type as the unit compiling it spells it, and the C unit defining
`clamp` and the C++ unit calling it spell `int (int)` apart, so the call names a function no
unit defines, which scip-clang leaves out of its index.

| File | Line | Symbol |
| --- | --- | --- |
| `c/util.c` | 11 | `. . . MODE_LOW.` |
| `c/util.c` | 15 | `. . . clamped.` |
| `c/util.c` | 16 | ``. . . `c/util.h:7:9`!`` |
| `c/util.c` | 16 | `. . . floor_of(7864480464b09eea).` |
| `c/util.h` | 13 | `. . . clamp(7864480464b09eea).` |
| `include/geo/shape.hpp` | 11 | `. . . geo/Shape#` |
| `include/geo/shape.hpp` | 15 | `. . . geo/Shape#` |
| `include/geo/shape.hpp` | 15 | `. . . geo/total(f05e811774c51e79).` |
| `include/geo/square.hpp` | 11 | `. . . geo/Shape#` |
| `include/geo/square.hpp` | 13 | `. . . geo/Square#Square(d4f767463ce0a6b3).` |
| `include/geo/square.hpp` | 14 | `. . . geo/Square#area(455f465bc33b4cdf).` |
| `include/geo/square.hpp` | 15 | `. . . geo/Square#side_.` |
| `src/main.cpp` | 8 | `. . . geo/Square#` |
| `src/main.cpp` | 8 | `. . . geo/Square#Square(d4f767463ce0a6b3).` |
| `src/main.cpp` | 9 | `. . . geo/Shape#` |
| `src/main.cpp` | 10 | ``. . . `c/util.h:7:9`!`` |
| `src/main.cpp` | 10 | `. . . geo/total(f05e811774c51e79).` |
| `src/square.cpp` | 8 | `. . . geo/Square#` |
| `src/square.cpp` | 8 | `. . . geo/Square#side_.` |
| `src/square.cpp` | 10 | `. . . geo/Square#` |
| `src/square.cpp` | 11 | `. . . geo/Square#side(455f465bc33b4cdf).` |
| `src/square.cpp` | 11 | `. . . geo/Square#side_.` |
| `src/total.cpp` | 14 | `. . . geo/Shape#` |
| `src/total.cpp` | 15 | `. . . std/__1/vector#` |
| `src/total.cpp` | 15 | `. . . std/__1/vector#vector(2bc793370ed35a25).` |
| `src/total.cpp` | 17 | `. . . geo/Shape#area(455f465bc33b4cdf).` |
| `src/total.cpp` | 17 | `. . . std/__1/vector#push_back(fe7a8a4d1eddb70).` |
| `src/total.cpp` | 23 | `. . . floor_of(7864480464b09eea).` |

## Joined to the syntax tier

The syntax tier cannot write scip-clang's hashes, and puts each `static` function under its
file's anonymous namespace, which scip-clang does not; so a function or type of the compiler's
joins the part of its name whose lines hold where the compiler defines it, in a file whose
content is what the compiler read, and any other name the narrowest part holding where it is
defined, or else that file. `floor_of`, defined in two files, joins the one in the file the use
is written in. A field joins its class: `side_` four times, to `Square#`. `MODE_LOW` joins the
enum it is written in, `mode#`, and `clamped`, which no part holds, `c/util.c`. A prototype is
written outside every function's body and is no use: the four above. The standard library's
three are names no file defines, so none of the project's, and join nothing. Each of the other
21 references joins a node — 18 a part, `clamped` its file, the two uses of `TWICE` the file the
macro is defined in — and each of the six `#include`s the file it names: 27 uses, none
unjoined.

| From | To | Kind | Uses |
| --- | --- | --- | --- |
| `c/util.c` | `c/util.h` | imports | 1 |
| `. . . clamp().` | `c/util.h` | references | 1 |
| `. . . clamp().` | ``. . . `$anonymous_namespace_c/util.c`/floor_of().`` | calls | 1 |
| `. . . clamp().` | `c/util.c` | references | 1 |
| ``. . . `$anonymous_namespace_c/util.c`/floor_of().`` | `. . . mode#` | references | 1 |
| `include/geo/shape.hpp` | `. . . geo/Shape#` | references | 1 |
| ``. . . geo/Shape#`~Shape`().`` | `. . . geo/Shape#` | references | 1 |
| `include/geo/square.hpp` | `include/geo/shape.hpp` | imports | 1 |
| `. . . geo/Square#` | `. . . geo/Shape#` | references | 1 |
| `. . . geo/Square#side().` | `. . . geo/Square#` | references | 1 |
| `src/main.cpp` | `include/geo/square.hpp` | imports | 1 |
| `src/main.cpp` | `c/util.h` | imports | 1 |
| `. . . main().` | `. . . geo/Square#` | references | 1 |
| `. . . main().` | `. . . geo/Square#Square().` | calls | 1 |
| `. . . main().` | `. . . geo/Shape#` | references | 1 |
| `. . . main().` | `c/util.h` | references | 1 |
| `. . . main().` | `. . . geo/total().` | calls | 1 |
| `src/square.cpp` | `include/geo/square.hpp` | imports | 1 |
| `. . . geo/Square#Square().` | `. . . geo/Square#` | references | 2 |
| `. . . geo/Square#area().` | `. . . geo/Square#` | references | 2 |
| `. . . geo/Square#area().` | `. . . geo/Square#side().` | calls | 1 |
| `src/total.cpp` | `include/geo/shape.hpp` | imports | 1 |
| `. . . geo/total().` | `. . . geo/Shape#` | references | 1 |
| `. . . geo/total().` | `. . . geo/Shape#area().` | calls | 1 |
| `. . . geo/total().` | ``. . . `$anonymous_namespace_src/total.cpp`/floor_of().`` | calls | 1 |

## Parameters

Each named parameter of a function with a body is a part under it, written from its type to its
name; a prototype's are none, as the prototype is no part, so `clamp`'s and `total`'s are those of
their definitions, and the constructor's those of `Square::Square` in `square.cpp`. These uses are
not among the 27 above: scip-clang writes each parameter as a local defined where its name is,
which is how the compiler's uses of it are found, and the text reads the same uses from the
function's body and a constructor's member initializers. `side_(side)` uses the parameter once:
`side_` names the field.

| Function | Parameter | Written | Used |
| --- | --- | --- | --- |
| ``. . . `$anonymous_namespace_c/util.c`/floor_of().`` | `value` | `int value` | line 11 twice |
| `. . . clamp().` | `value` | `int value` | line 16 |
| `. . . geo/Square#Square().` | `side` | `int side` | line 8 |
| ``. . . `$anonymous_namespace_src/total.cpp`/floor_of().`` | `value` | `int value` | line 9 twice |
| `. . . geo/total().` | `all` | `const Shape* const* all` | line 17 |
| `. . . geo/total().` | `count` | `int count` | line 16 |

## Values passed

Each argument of a call the compiler resolved, joined to the parameter of the callee it binds to;
`geo::Square square(3)` calls the constructor, as scip-clang names it. `main`'s call of `clamp`,
which scip-clang leaves out, passes nothing, nor do `TWICE`, a macro, and `push_back`, outside the
project.

| From | Line | Call | To |
| --- | --- | --- | --- |
| `. . . main().` | 8 | `geo::Square square(3)` | the constructor's `side` |
| `. . . main().` | 10 | `geo::total(all, 1)` | `all` |
| `. . . main().` | 10 | `geo::total(all, 1)` | `count` |
| `. . . clamp().` | 16 | `floor_of(value)` | `value` in `util.c` |
| `. . . geo/total().` | 23 | `floor_of(sum)` | `value` in `total.cpp` |

With `total.cpp` changed since the compiler read it, the uses of its parameters are read from its
text, best effort, and only the constructor's and `clamp`'s values are still passed: `main`'s call of
`total` is unjoined, and nothing in `total.cpp` is joined.

## Callers

Each function the project defines that is called, and every part calling it. `Square#area` is
called by none: the one call of an `area` names `Shape`'s. Nor is `clamp`, whose call from C++
scip-clang leaves out. Read from the text, none is found: the syntax tier reads no use of a C or
C++ file but its parameters'.

| Function | Called by, from the compiler |
| --- | --- |
| ``. . . `$anonymous_namespace_c/util.c`/floor_of().`` | `. . . clamp().` |
| ``. . . `$anonymous_namespace_src/total.cpp`/floor_of().`` | `. . . geo/total().` |
| `. . . geo/Shape#area().` | `. . . geo/total().` |
| `. . . geo/Square#Square().` | `. . . main().` |
| `. . . geo/Square#side().` | `. . . geo/Square#area().` |
| `. . . geo/total().` | `. . . main().` |

## Links under the root

The uses rolled up to the folders `c`, `include` and `src`. Nothing under `include` uses
`src`, the prototypes there being no uses, and nothing under `c` uses anything outside it.

| From | To | Uses | The uses |
| --- | --- | --- | --- |
| `src` | `c` | 2 | main.cpp's `#include` of `util.h` and its `TWICE` |
| `src` | `include` | 12 | square.cpp's six, main.cpp's `#include`, `Square` and `Shape`, total.cpp's `#include`, `Shape` and `area` |

## Links under `src`

| From | To | Uses | The uses |
| --- | --- | --- | --- |
| `src/main.cpp` | `src/square.cpp` | 1 | the constructor |
| `src/main.cpp` | `src/total.cpp` | 1 | `total` |

## Links under `include/geo`

| From | To | Uses | The uses |
| --- | --- | --- | --- |
| `include/geo/square.hpp` | `include/geo/shape.hpp` | 2 | its `#include` and the base class |
