<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `pycalls` fixture

A Python project small enough to read whole, written for the compiler tier. It has:

- a method called on a parameter typed as the base class (`geometry.total`) and on one typed as
  the subclass (`report.describe`), which only a reader of the types can follow;
- a class imported through a package's re-export (`from geometry import Square`) and a module
  imported under another name (`import geometry.shape as shapes`);
- relative imports (`from .shape import Shape`), whose modules scip-python names apart from how it
  names them where they are defined.

`index.scip` is what scip-python 0.6.8 wrote of it, run on a copy outside the repository so it
reads nothing beside the fixture, with the arguments `logos index --precise` runs it with — the
project named by its folder, the version left empty and an empty environment, so that it starts
neither `git` nor `pip`:

```sh
cp -R crates/niobe-logos-scip/tests/fixtures/pycalls /tmp/pycalls
echo '[]' > /tmp/environment.json
cd /tmp/pycalls && scip-python index . --project-name pycalls --project-version . \
  --environment /tmp/environment.json --output index.scip --quiet
```

The tables below were written by hand from the source, then checked against that index. Lines are
counted from 1, the copyright header among them. A symbol is written in Logos's form, the scheme
and version left out. The index also holds the standard library's symbols, which the tables leave
out. scip-python marks no occurrence as an import, and every row below is a definition or a
reference.

## Files

| File |
| --- |
| `geometry/__init__.py` |
| `geometry/shape.py` |
| `geometry/square.py` |
| `report.py` |
| `stats.py` |

## Definitions

A module is defined on its file's first line as `__init__:` under the module's dotted name. Each
parameter is defined where it is written, `self` among them, and so is an attribute first assigned
in a method (`self.side`) and a module's assignment (`__all__`); a name bound in a comprehension is
local.

| File | Line | Symbol |
| --- | --- | --- |
| `geometry/__init__.py` | 1 | `python pycalls . geometry/__init__:` |
| `geometry/__init__.py` | 10 | `python pycalls . geometry/total().` |
| `geometry/__init__.py` | 10 | `python pycalls . geometry/total().(shapes)` |
| `geometry/__init__.py` | 14 | `python pycalls . geometry/__all__.` |
| `geometry/shape.py` | 1 | ``python pycalls . `geometry.shape`/__init__:`` |
| `geometry/shape.py` | 5 | ``python pycalls . `geometry.shape`/Shape#`` |
| `geometry/shape.py` | 6 | ``python pycalls . `geometry.shape`/Shape#area().`` |
| `geometry/shape.py` | 6 | ``python pycalls . `geometry.shape`/Shape#area().(self)`` |
| `geometry/shape.py` | 9 | ``python pycalls . `geometry.shape`/Shape#sides().`` |
| `geometry/shape.py` | 9 | ``python pycalls . `geometry.shape`/Shape#sides().(self)`` |
| `geometry/square.py` | 1 | ``python pycalls . `geometry.square`/__init__:`` |
| `geometry/square.py` | 7 | ``python pycalls . `geometry.square`/Square#`` |
| `geometry/square.py` | 8 | ``python pycalls . `geometry.square`/Square#__init__().`` |
| `geometry/square.py` | 8 | ``python pycalls . `geometry.square`/Square#__init__().(self)`` |
| `geometry/square.py` | 8 | ``python pycalls . `geometry.square`/Square#__init__().(side)`` |
| `geometry/square.py` | 9 | ``python pycalls . `geometry.square`/Square#side.`` |
| `geometry/square.py` | 11 | ``python pycalls . `geometry.square`/Square#area().`` |
| `geometry/square.py` | 11 | ``python pycalls . `geometry.square`/Square#area().(self)`` |
| `geometry/square.py` | 14 | ``python pycalls . `geometry.square`/Square#sides().`` |
| `geometry/square.py` | 14 | ``python pycalls . `geometry.square`/Square#sides().(self)`` |
| `report.py` | 1 | `python pycalls . report/__init__:` |
| `report.py` | 8 | `python pycalls . report/build().` |
| `report.py` | 12 | `python pycalls . report/describe().` |
| `report.py` | 12 | `python pycalls . report/describe().(square)` |
| `report.py` | 16 | `python pycalls . report/named().` |
| `stats.py` | 1 | `python pycalls . stats/__init__:` |
| `stats.py` | 8 | `python pycalls . stats/of_squares().` |
| `stats.py` | 8 | `python pycalls . stats/of_squares().(count)` |

## References

Every naming of the project's own symbols that is not a definition. A class imported through
`geometry`'s re-export is named where it is defined, `` `geometry.square`/Square# ``; calling a class
names the class, not its `__init__`. A module imported is named by its `__init__:`, but a relative
import names it by the words written after the dots (`shape/__init__:`), which is no module the
project defines. A module's name written through its alias (`shapes.Shape`) names only what it
holds.

| File | Line | Symbol |
| --- | --- | --- |
| `geometry/__init__.py` | 6 | `python pycalls . shape/__init__:` |
| `geometry/__init__.py` | 6 | ``python pycalls . `geometry.shape`/Shape#`` |
| `geometry/__init__.py` | 7 | `python pycalls . square/__init__:` |
| `geometry/__init__.py` | 7 | ``python pycalls . `geometry.square`/Square#`` |
| `geometry/__init__.py` | 10 | ``python pycalls . `geometry.shape`/Shape#`` |
| `geometry/__init__.py` | 11 | ``python pycalls . `geometry.shape`/Shape#area().`` |
| `geometry/__init__.py` | 11 | `python pycalls . geometry/total().(shapes)` |
| `geometry/square.py` | 4 | `python pycalls . shape/__init__:` |
| `geometry/square.py` | 4 | ``python pycalls . `geometry.shape`/Shape#`` |
| `geometry/square.py` | 7 | ``python pycalls . `geometry.shape`/Shape#`` |
| `geometry/square.py` | 9 | ``python pycalls . `geometry.square`/Square#__init__().(self)`` |
| `geometry/square.py` | 9 | ``python pycalls . `geometry.square`/Square#__init__().(side)`` |
| `geometry/square.py` | 12 | ``python pycalls . `geometry.square`/Square#area().(self)`` |
| `geometry/square.py` | 12 | ``python pycalls . `geometry.square`/Square#area().(self)`` |
| `geometry/square.py` | 12 | ``python pycalls . `geometry.square`/Square#side.`` |
| `geometry/square.py` | 12 | ``python pycalls . `geometry.square`/Square#side.`` |
| `report.py` | 4 | ``python pycalls . `geometry.shape`/__init__:`` |
| `report.py` | 5 | `python pycalls . geometry/__init__:` |
| `report.py` | 5 | ``python pycalls . `geometry.square`/Square#`` |
| `report.py` | 8 | ``python pycalls . `geometry.square`/Square#`` |
| `report.py` | 9 | ``python pycalls . `geometry.square`/Square#`` |
| `report.py` | 12 | ``python pycalls . `geometry.square`/Square#`` |
| `report.py` | 13 | ``python pycalls . `geometry.square`/Square#area().`` |
| `report.py` | 13 | `python pycalls . report/describe().(square)` |
| `report.py` | 16 | ``python pycalls . `geometry.shape`/Shape#`` |
| `report.py` | 17 | `python pycalls . report/build().` |
| `stats.py` | 4 | `python pycalls . geometry/__init__:` |
| `stats.py` | 4 | `python pycalls . geometry/total().` |
| `stats.py` | 5 | ``python pycalls . `geometry.square`/__init__:`` |
| `stats.py` | 5 | ``python pycalls . `geometry.square`/Square#`` |
| `stats.py` | 9 | ``python pycalls . `geometry.square`/Square#`` |
| `stats.py` | 9 | `python pycalls . geometry/total().` |
| `stats.py` | 9 | `python pycalls . stats/of_squares().(count)` |

## Joined to the syntax tier

The syntax tier names each class, function and method as scip-python defines it, so every one of
the 33 references above joins to a part or the file holding it — a parameter to its function, an
attribute to its class, a module's `__init__:` to its file — but three. The relative imports'
`shape/__init__:` (`geometry/__init__.py` line 6, `geometry/square.py` line 4) and
`square/__init__:` (`geometry/__init__.py` line 7) name modules the project does not define, so
they are counted as not joined and make no link; the class each of those lines imports is named
right and joins. That leaves 30 uses.

## Callers

Each function the project defines and every function that calls it, read off the references
above: a reference to a method or function inside another function's span is a call. Read from the
text, the first and third are missed — `one.area()` and `square.area()` call a method on a value,
whose class only a type says — and the other two are found.

| Function | Called by, from the compiler |
| --- | --- |
| ``python pycalls . `geometry.shape`/Shape#area().`` | `python pycalls . geometry/total().` |
| `python pycalls . geometry/total().` | `python pycalls . stats/of_squares().` |
| ``python pycalls . `geometry.square`/Square#area().`` | `python pycalls . report/describe().` |
| `python pycalls . report/build().` | `python pycalls . report/named().` |

## Parameters

Each parameter, a part under its function, with the lines its function names it on, which the
compiler names it on too (the references above naming a parameter), and each call passing a value
to it, a value written before a method's name binding `self`. The text reads every use of a
parameter the compiler names, `self` in `self.side = side` among them, and a value passed only by
a call it found (`total(...)`); a call to a class passes nothing here, since the class's
`__init__` is no part the call names.

| Parameter | Written | Line | Named on | Passed a value by, from the compiler |
| --- | --- | --- | --- | --- |
| `geometry/total().(shapes)` | `shapes: list[Shape]` | 10 | 11 | `stats/of_squares().` line 9 |
| ``Shape#area().(self)`` in `geometry/shape.py` | `self` | 6 | none | `geometry/total().` line 11 |
| ``Shape#sides().(self)`` in `geometry/shape.py` | `self` | 9 | none | none |
| ``Square#__init__().(self)`` in `geometry/square.py` | `self` | 8 | 9 | none |
| ``Square#__init__().(side)`` in `geometry/square.py` | `side: int` | 8 | 9 | none |
| ``Square#area().(self)`` in `geometry/square.py` | `self` | 11 | 12 twice | `report/describe().` line 13 |
| ``Square#sides().(self)`` in `geometry/square.py` | `self` | 14 | none | none |
| `report/describe().(square)` | `square: Square` | 12 | 13 | none |
| `stats/of_squares().(count)` | `count: int` | 8 | 9 | none |

The compiler's 30 uses hold the seven uses of parameters; the three values passed are uses beside
them, 33 in all. Read from the text, the 22 uses above, the seven uses of parameters and the one
value passed `total` are 30. A value passed rides on the call passing it, so none is a link of its
own below.

## Links at the root

The 30 uses rolled up to the root's children: `report.py`, `stats.py` and the folder `geometry`.
A use inside one child is no link at this level: the thirteen inside `geometry`, `report.py`'s on
lines 13 (the parameter) and 17, and `stats.py`'s on line 9 naming the parameter. Read from the
text, `report.py -> geometry` has seven uses, `square.area()` on line 13 missed, and
`stats.py -> geometry` all six.

| From | To | Uses | The references |
| --- | --- | --- | --- |
| `report.py` | `geometry` | 8 | lines 4, 5 twice, 8, 9, 12, 13 naming `area`, 16 |
| `stats.py` | `geometry` | 6 | lines 4 twice, 5 twice, 9 naming `Square` and `total` |

## Links under `geometry`

| From | To | Uses | The references |
| --- | --- | --- | --- |
| `geometry/__init__.py` | `geometry/shape.py` | 3 | lines 6, 10 and 11 naming `area` |
| `geometry/__init__.py` | `geometry/square.py` | 1 | line 7 |
| `geometry/square.py` | `geometry/shape.py` | 2 | lines 4 and 7 |

## Read from the text

The uses the syntax tier reads, worked out by Python's rules (the syntax crate's `pyshapes` README
says them): 22, of which 19 are the compiler's and three the relative imports' modules, which the
compiler names by the words after the dot and leaves unjoined. `Square` in `report.py` is imported
from `geometry`, which defines no `Square` but imports it under that name from `.square`, so the use
is followed there. Beside them the text reads the seven uses of parameters the compiler names
and one value passed, which the table under "Parameters" lists. The six the compiler finds and the
text does not are `self.side` twice, `one.area()` and `square.area()`, each a method called on a
value, and the value each of those two calls passes to `self`.

| File | Line | To | Rule |
| --- | --- | --- | --- |
| `geometry/__init__.py` | 6 | `geometry/shape.py` | import-statement |
| `geometry/__init__.py` | 6 | ``python pycalls . `geometry.shape`/Shape#`` | import-statement |
| `geometry/__init__.py` | 7 | `geometry/square.py` | import-statement |
| `geometry/__init__.py` | 7 | ``python pycalls . `geometry.square`/Square#`` | import-statement |
| `geometry/__init__.py` | 10 | ``python pycalls . `geometry.shape`/Shape#`` | imported-name |
| `geometry/square.py` | 4 | `geometry/shape.py` | import-statement |
| `geometry/square.py` | 4 | ``python pycalls . `geometry.shape`/Shape#`` | import-statement |
| `geometry/square.py` | 7 | ``python pycalls . `geometry.shape`/Shape#`` | imported-name |
| `report.py` | 4 | `geometry/shape.py` | import-statement |
| `report.py` | 5 | `geometry/__init__.py` | import-statement |
| `report.py` | 5 | ``python pycalls . `geometry.square`/Square#`` | re-export |
| `report.py` | 8 | ``python pycalls . `geometry.square`/Square#`` | re-export |
| `report.py` | 9 | ``python pycalls . `geometry.square`/Square#`` | re-export |
| `report.py` | 12 | ``python pycalls . `geometry.square`/Square#`` | re-export |
| `report.py` | 16 | ``python pycalls . `geometry.shape`/Shape#`` | imported-name |
| `report.py` | 17 | `python pycalls . report/build().` | same-module |
| `stats.py` | 4 | `geometry/__init__.py` | import-statement |
| `stats.py` | 4 | `python pycalls . geometry/total().` | import-statement |
| `stats.py` | 5 | `geometry/square.py` | import-statement |
| `stats.py` | 5 | ``python pycalls . `geometry.square`/Square#`` | import-statement |
| `stats.py` | 9 | `python pycalls . geometry/total().` | imported-name |
| `stats.py` | 9 | ``python pycalls . `geometry.square`/Square#`` | imported-name |
