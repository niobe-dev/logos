<!--
SPDX-License-Identifier: Apache-2.0
Copyright (c) Viacheslav Shynkarenko
-->

# The `phpshapes` fixture

A PHP project small enough to read whole, for `tests/php.rs`. Everything below was written by hand
from the source, never from the parser's output, and `tests/php.rs` reads these tables and compares
the syntax tier against them. After changing a source file, work the tables out again by reading
it.

Every symbol is under the manager `composer`, in the package the `name` of the nearest
`composer.json` above the file says. A namespace is a descriptor for each of its names, `App\Shapes`
being `App/Shapes/`, from the `namespace` statement before a declaration or the braced block around
it. A class, an interface, a trait and an enum are each a type; a method is named under its type and
a function under its namespace, each with `()` and no number. A function declared in an `if` at the
top of a file is read as though written at the top. A node's span runs from the comments directly
above it, with no blank line between, to its last line; an attribute above a type is in its span.
Lines are counted from 1, the `<?php` line and the copyright header's two lines among them.

Not nodes, so each line of theirs belongs to the node around it: `use` statements, constants,
properties, enum cases, a trait used, closures, anonymous classes and their methods, and every
function declared inside a function's body.

## Manifests

| Manifest | Package |
| --- | --- |
| `composer.json` | `acme/shapes` |
| `packages/util/composer.json` | `acme/util` |

## Files

| File | Package |
| --- | --- |
| `src/Shapes/Shape.php` | `acme/shapes` |
| `src/Shapes/Square.php` | `acme/shapes` |
| `src/helpers.php` | `acme/shapes` |
| `packages/util/src/Legacy.php` | `acme/util` |
| `templates/page.php` | `acme/shapes` |

## Nodes of `src/Shapes/Shape.php`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `composer acme/shapes . App/Shapes/Shape#` | type | file | 11-21 |
| `composer acme/shapes . App/Shapes/Shape#area().` | function | `composer acme/shapes . App/Shapes/Shape#` | 18-18 |
| `composer acme/shapes . App/Shapes/Shape#named().` | function | `composer acme/shapes . App/Shapes/Shape#` | 20-20 |
| `composer acme/shapes . App/Shapes/Named#` | type | file | 23-32 |
| `composer acme/shapes . App/Shapes/Named#name().` | function | `composer acme/shapes . App/Shapes/Named#` | 28-31 |
| `composer acme/shapes . App/Shapes/Color#` | type | file | 34-43 |
| `composer acme/shapes . App/Shapes/Color#label().` | function | `composer acme/shapes . App/Shapes/Color#` | 39-42 |

## Nodes of `src/Shapes/Square.php`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `composer acme/shapes . App/Shapes/Square#` | type | file | 7-46 |
| `composer acme/shapes . App/Shapes/Square#__construct().` | function | `composer acme/shapes . App/Shapes/Square#` | 16-19 |
| `composer acme/shapes . App/Shapes/Square#area().` | function | `composer acme/shapes . App/Shapes/Square#` | 21-25 |
| `composer acme/shapes . App/Shapes/Square#named().` | function | `composer acme/shapes . App/Shapes/Square#` | 27-30 |
| `composer acme/shapes . App/Shapes/Square#check().` | function | `composer acme/shapes . App/Shapes/Square#` | 32-40 |
| `composer acme/shapes . App/Shapes/Square#jsonSerialize().` | function | `composer acme/shapes . App/Shapes/Square#` | 42-45 |
| `composer acme/shapes . App/Shapes/Polygon#` | type | file | 48-51 |
| `composer acme/shapes . App/Shapes/Polygon#corners().` | function | `composer acme/shapes . App/Shapes/Polygon#` | 50-50 |

## Nodes of `src/helpers.php`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `composer acme/shapes . area_of().` | function | file | 6-10 |
| `composer acme/shapes . outer().` | function | file | 13-20 |

## Nodes of `packages/util/src/Legacy.php`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `composer acme/util . Acme/Util/Text#` | type | file | 6-12 |
| `composer acme/util . Acme/Util/Text#upper().` | function | `composer acme/util . Acme/Util/Text#` | 8-11 |
| `composer acme/util . legacy_helper().` | function | file | 16-18 |

## Nodes of `templates/page.php`

| Symbol | Kind | Parent | Lines |
| --- | --- | --- | --- |
| `composer acme/shapes . title().` | function | file | 5-8 |
| `composer acme/shapes . footer().` | function | file | 13-13 |

## Lines of `src/Shapes/Square.php`

| Lines | Node | Why |
| --- | --- | --- |
| 10-10 | `composer acme/shapes . App/Shapes/Square#` | a trait used |
| 14-14 | `composer acme/shapes . App/Shapes/Square#` | a property |
| 35-35 | `composer acme/shapes . App/Shapes/Square#check().` | a closure |
| 38-38 | `composer acme/shapes . App/Shapes/Square#check().` | an anonymous class's method |
| 47-47 | file | between types |

## Lines of `src/helpers.php`

| Lines | Node | Why |
| --- | --- | --- |
| 5-5 | file | the `if` guarding a function |
| 15-15 | `composer acme/shapes . outer().` | a function declared in a function's body |
