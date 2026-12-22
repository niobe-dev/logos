<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `cppshapes` fixture

A C and C++ repository small enough to read whole, for `tests/cpp.rs`. Everything below was
written by hand from the source, never from the parser's output, and `tests/cpp.rs` reads these
tables and compares the syntax tier against them. After changing a source file, work the tables
out again by reading it.

Every file is in the package `.` of the manager `.`, and its module is its own path. A namespace
is no node but a prefix of the names declared in it. A class, struct, union or enum written with a
body, a `typedef` and a `using` alias is a type under the type it is written in; a function or
method with a body is a method, as is one declared `= 0`, `= default` or `= delete`, the second of
one name in one scope `(+1)`, in the order written. A constructor is named as its class, a
destructor `~` and its class, an operator `operator` and its symbol. A function written outside
its class is named by the names its declarator qualifies it with — each a type here, as no file
opens a namespace `Shape`, `Builder` or `Box` — and its parent is the file. A `static` function
outside a class, and anything in an anonymous namespace, is under the anonymous namespace of its
file. A node's span runs from the comments directly above it, with no blank line between, to its
last line, a template's parameters inside it. Lines are counted from 1, the copyright header's
two lines among them.

Not nodes, so each line of theirs belongs to the node around it: `#include`s, `#define`s and the
preprocessor's conditions, a declaration that is not a definition — `sides`, `make` and the
`Builder`'s `sides` in their class, `scale`'s two prototypes, `detail::helper`'s,
`counter_bump`'s, and `Box`'s constructor in its class — fields, enumerators, the anonymous struct
`range_t` names, and the specialization `Box<char>`, which is named as the template `Box` is and
is kept once, the second a duplicate, its member `special` with it.

`c/counter.c` is read with tree-sitter's C grammar, every other file with its C++ grammar.

## Cross-checked

scip-clang 0.4.3, run at the fixture's root on a compile database naming `src/shape.cpp` with
`clang++` and `c/counter.c` with `clang`, each with `-I include` and `-iquote` for each directory
holding a header and each above one, defines a symbol for every node below in its file, on the
line of the node's own name, which is inside the node's span, and compiles both without an
error. It names a function by a hash of its type, `shapes/scale(447c67c6676f75c3).` and
`shapes/scale(d8e7e0733fa41c87).` for the two `scale`s, and a constructor written outside its
template by the template, `` shapes/Box#`Box<T>`(…). ``; it names `clamp` and `counted`, which
are `static`, without the anonymous namespace. It also defines each field and enumerator, each
macro by where it is defined (`` `c/counter.h:11:9`! ``), each file as a namespace
(`` `<file>/c/counter.h`/ ``), the namespaces, `range_t`'s anonymous struct as
`$anonymous_type_<hash>_0#`, and `Box<char>` and its `special` under `shapes/Box#` — none of
which is a node here.

## Files

| File | Grammar |
| --- | --- |
| `c/counter.c` | C |
| `c/counter.h` | C++ |
| `include/shapes/shape.hpp` | C++ |
| `src/shape.cpp` | C++ |

## Nodes of `c/counter.c`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `` . . . `$anonymous_namespace_c/counter.c`/clamp(). `` | function | file | 8-10 |
| `. . . counter_bump().` | function | file | 12-15 |
| `. . . on_stop().` | function | file | 17-21 |
| `. . . class().` | function | file | 23-26 |

## Nodes of `c/counter.h`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `. . . counter#` | type | file | 13-16 |
| `. . . counter_t#` | type | file | 18-18 |
| `. . . range_t#` | type | file | 20-23 |
| `. . . direction#` | type | file | 25-25 |

## Nodes of `include/shapes/shape.hpp`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `. . . shapes/Point#` | type | file | 9-13 |
| `. . . shapes/Shape#` | type | file | 15-34 |
| `` . . . shapes/Shape#`~Shape`(). `` | function | `. . . shapes/Shape#` | 18-18 |
| `. . . shapes/Shape#area().` | function | `. . . shapes/Shape#` | 19-19 |
| `. . . shapes/Shape#Builder#` | type | `. . . shapes/Shape#` | 23-30 |
| `. . . shapes/Shape#Builder#build().` | function | `. . . shapes/Shape#Builder#` | 26-26 |
| `` . . . shapes/Shape#`operator=`(). `` | function | `. . . shapes/Shape#` | 33-33 |
| `. . . shapes/twice().` | function | file | 39-42 |
| `. . . shapes/Area#` | type | file | 44-44 |
| `. . . shapes/Kind#` | type | file | 46-46 |

## Nodes of `src/shape.cpp`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `. . . shapes/Square#` | type | file | 10-18 |
| `. . . shapes/Square#Square().` | function | `. . . shapes/Square#` | 12-12 |
| `. . . shapes/Square#area().` | function | `. . . shapes/Square#` | 13-13 |
| `` . . . shapes/Square#`operator==`(). `` | function | file | 20-22 |
| `. . . shapes/Shape#sides().` | function | file | 24-24 |
| `. . . shapes/Shape#make().` | function | file | 26-29 |
| `. . . shapes/Shape#Builder#sides().` | function | file | 31-34 |
| `. . . shapes/scale().` | function | file | 36-36 |
| `. . . shapes/scale(+1).` | function | file | 38-38 |
| `. . . shapes/detail/helper().` | function | file | 41-41 |
| `. . . shapes/Box#` | type | file | 44-52 |
| `. . . shapes/Box#get().` | function | `. . . shapes/Box#` | 48-48 |
| `. . . shapes/Box#Box().` | function | file | 54-55 |
| `` . . . `$anonymous_namespace_src/shape.cpp`/hidden(). `` | function | file | 66-66 |
| `` . . . `$anonymous_namespace_src/shape.cpp`/counted(). `` | function | file | 69-69 |
| `. . . main().` | function | file | 71-75 |

`src/shape.cpp` holds one duplicate, `. . . shapes/Box#`, the specialization at lines 57-61.

## Lines of `src/shape.cpp`

| Lines | Narrowest node | Why |
| --- | --- | --- |
| 1-8 | file | the header, an include and the namespace's opening |
| 11-11 | `. . . shapes/Square#` | an access specifier |
| 13-13 | `. . . shapes/Square#area().` | a method defined in its class |
| 14-14 | `. . . shapes/Square#` | an operator declared in its class and defined below |
| 21-21 | `` . . . shapes/Square#`operator==`(). `` | the operator's body |
| 47-47 | `. . . shapes/Box#` | a constructor declared in its template |
| 55-55 | `. . . shapes/Box#Box().` | the constructor defined outside it |
| 57-61 | file | the specialization, a duplicate |
| 65-67 | file | an anonymous namespace's lines but its function's |
| 72-74 | `. . . main().` | a function's body |
