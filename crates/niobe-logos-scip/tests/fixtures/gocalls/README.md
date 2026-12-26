<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `gocalls` fixture

A Go module small enough to read whole, written for the compiler tier. It has:

- a method called on a value typed as an interface (`one.Area()` in `Total`) and on one typed as a
  struct (`square.Area()` in `Describe`), which only a reader of the types can follow;
- one package written in two files (`shapes/shape.go` and `shapes/total.go`), and a package
  imported by the module's path from another (`example.com/gocalls/shapes` in `report`);
- a struct's field named where the struct is built (`Square{Side: side}`) and read (`s.Side`);
- a command, `package main`, calling into the module.

`index.scip` is what scip-go 0.2.10 wrote of it, run on a copy outside the repository with the
arguments `logos index --precise` runs it with — a version and a remote given, so it asks git for
neither:

```sh
cp -R crates/niobe-logos-scip/tests/fixtures/gocalls /tmp/gocalls
cd /tmp/gocalls && scip-go index --module-version=. --repository-remote=. \
  --output index.scip --quiet
```

The tables below were written by hand from the source, then checked against that index. Lines are
counted from 1, the copyright header among them. A symbol is written in Logos's form, the scheme
and version left out. The index also holds the standard library's symbols (`fmt`), which the
tables leave out, and each parameter and variable, which scip-go writes as a local. scip-go marks
no occurrence as an import, and every row below is a definition or a reference.

## Files

| File |
| --- |
| `cmd/run/main.go` |
| `report/report.go` |
| `shapes/shape.go` |
| `shapes/total.go` |

## Definitions

A package is defined on the `package` clause of each of its files, as a namespace named by its
import path: `shapes` twice. A struct's field is a term under the struct, and so is an interface's
method.

| File | Line | Symbol |
| --- | --- | --- |
| `cmd/run/main.go` | 5 | ``gomod example.com/gocalls . `example.com/gocalls/cmd/run`/`` |
| `cmd/run/main.go` | 13 | ``gomod example.com/gocalls . `example.com/gocalls/cmd/run`/main().`` |
| `report/report.go` | 5 | ``gomod example.com/gocalls . `example.com/gocalls/report`/`` |
| `report/report.go` | 14 | ``gomod example.com/gocalls . `example.com/gocalls/report`/Describe().`` |
| `report/report.go` | 19 | ``gomod example.com/gocalls . `example.com/gocalls/report`/Named().`` |
| `shapes/shape.go` | 5 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/`` |
| `shapes/shape.go` | 8 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Shape#`` |
| `shapes/shape.go` | 9 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Shape#Area.`` |
| `shapes/shape.go` | 13 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Square#`` |
| `shapes/shape.go` | 14 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Square#Side.`` |
| `shapes/shape.go` | 18 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Square#Area().`` |
| `shapes/shape.go` | 23 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/New().`` |
| `shapes/total.go` | 4 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/`` |
| `shapes/total.go` | 7 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Total().`` |

## References

Every naming of the module's own symbols that is not a definition, but a package named on an
import line or before a name in it (`shapes.New`), which the tables leave out as namespaces. A
method's receiver names its type (`(s Square)`, line 18 of `shapes/shape.go`), and `one.Area()` on
a `Shape` names the interface's method, not `Square`'s.

| File | Line | Symbol |
| --- | --- | --- |
| `cmd/run/main.go` | 14 | ``gomod example.com/gocalls . `example.com/gocalls/report`/Named().`` |
| `report/report.go` | 14 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Square#`` |
| `report/report.go` | 15 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Square#Area().`` |
| `report/report.go` | 20 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/New().`` |
| `report/report.go` | 21 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Shape#`` |
| `report/report.go` | 21 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Square#`` |
| `report/report.go` | 21 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Square#Side.`` |
| `report/report.go` | 22 | ``gomod example.com/gocalls . `example.com/gocalls/report`/Describe().`` |
| `report/report.go` | 22 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Total().`` |
| `shapes/shape.go` | 18 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Square#`` |
| `shapes/shape.go` | 19 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Square#Side.`` |
| `shapes/shape.go` | 19 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Square#Side.`` |
| `shapes/shape.go` | 23 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Square#`` |
| `shapes/shape.go` | 24 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Square#`` |
| `shapes/shape.go` | 24 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Square#Side.`` |
| `shapes/total.go` | 7 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Shape#`` |
| `shapes/total.go` | 10 | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Shape#Area.`` |

## Joined to the syntax tier

The syntax tier places each file in the module its `go.mod` names and the namespace its folder's
import path is, and names each type, function, method and interface method as scip-go defines
them, so every one of the 17 references above joins to a part. A field is no part, and a
reference to one joins to its struct: `Side` four times, to `Square#`. None is on an import line.
A reference to a function, a method or an interface's method is a call, and anything else a
naming.

## Parameters

Each parameter that is a name is a part under its function, a method's receiver first, written with
its type. scip-go writes each as a local defined where its name is, which is how the compiler's
uses of it are found; the text reads the same uses from the function's body, `sum` and `one` in
`Total` bound there and no parameter.

| Function | Parameter | Written | Used |
| --- | --- | --- | --- |
| ``gomod example.com/gocalls . `example.com/gocalls/report`/Describe().`` | `square` | `square shapes.Square` | line 15 |
| ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Square#Area().`` | `s`, the receiver | `s Square` | line 19 twice |
| ``gomod example.com/gocalls . `example.com/gocalls/shapes`/New().`` | `side` | `side float64` | line 24 |
| ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Total().`` | `all` | `all []Shape` | line 9 |

## Values passed

Each argument of a call the compiler resolved, joined to the parameter of the callee it binds to,
the value a method is called on to its receiver. `shapes.New` is called by its package's name,
which binds to nothing, `New` having no receiver. `fmt`'s calls are outside the module.

| From | Line | Call | To |
| --- | --- | --- | --- |
| ``gomod example.com/gocalls . `example.com/gocalls/report`/Describe().`` | 15 | `square.Area()` | `s` |
| ``gomod example.com/gocalls . `example.com/gocalls/report`/Named().`` | 20 | `shapes.New(2)` | `side` |
| ``gomod example.com/gocalls . `example.com/gocalls/report`/Named().`` | 22 | `Describe(*one)` | `square` |
| ``gomod example.com/gocalls . `example.com/gocalls/report`/Named().`` | 22 | `shapes.Total(all)` | `all` |

With `report.go` changed since the compiler read it, none passes a value, and `square`'s use is read
from the text.

## Callers

Each function the module defines and every part that calls it. Read from the text, none is found:
the syntax tier reads no call of a Go file to a part.

| Function | Called by, from the compiler |
| --- | --- |
| ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Shape#Area.`` | ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Total().`` |
| ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Square#Area().`` | ``gomod example.com/gocalls . `example.com/gocalls/report`/Describe().`` |
| ``gomod example.com/gocalls . `example.com/gocalls/shapes`/New().`` | ``gomod example.com/gocalls . `example.com/gocalls/report`/Named().`` |
| ``gomod example.com/gocalls . `example.com/gocalls/shapes`/Total().`` | ``gomod example.com/gocalls . `example.com/gocalls/report`/Named().`` |
| ``gomod example.com/gocalls . `example.com/gocalls/report`/Describe().`` | ``gomod example.com/gocalls . `example.com/gocalls/report`/Named().`` |
| ``gomod example.com/gocalls . `example.com/gocalls/report`/Named().`` | ``gomod example.com/gocalls . `example.com/gocalls/cmd/run`/main().`` |

## Links at the root

The 17 uses rolled up to the root's children, the folders `cmd`, `report` and `shapes`. Within
`shapes`, `Total` reaching `Shape` and its `Area`, and `Square`'s own uses of itself, cross none.

| From | To | Uses | The references |
| --- | --- | --- | --- |
| `cmd` | `report` | 1 | main.go line 14 |
| `report` | `shapes` | 7 | report.go lines 14, 15, 20, 21 three times and 22 naming `Total` |

## Links under `shapes`

`New` and `Square#Area()` name `Square#` in their own file, which no link crosses.

| From | To | Uses | The references |
| --- | --- | --- | --- |
| `shapes/total.go` | `shapes/shape.go` | 2 | lines 7 and 10 |
